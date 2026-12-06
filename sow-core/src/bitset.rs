use serde::{Deserialize, Serialize};

/// A highly-optimized, flat bitset for tracking boolean state across a large ID space (like map tiles).
/// It stores bits sequentially in a flat `Vec<u64>` to eliminate pointer chasing and cache misses.
///
/// For network efficiency via Serde, `serialize` and `deserialize` convert this dense
/// array into a sparse `Vec<u32>` payload, sending only the active indices over the wire.
#[derive(Clone, Debug, Default)]
pub struct DenseBitSet {
    /// Each u64 holds 64 bits. Total length = (max_capacity + 63) / 64.
    pub blocks: Vec<u64>,
    /// Directory of non-empty data blocks. One bit represents one `blocks` entry.
    /// This stays local and is not part of the sparse wire representation.
    non_empty_blocks: Vec<u64>,
}

impl PartialEq for DenseBitSet {
    fn eq(&self, other: &Self) -> bool {
        self.blocks == other.blocks
    }
}

impl DenseBitSet {
    /// Creates an empty BitSet.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the bit at `idx` to 1. Returns `true` if it was not already set.
    #[inline]
    pub fn insert(&mut self, idx: u32) -> bool {
        let idx = idx as usize;
        let block = idx / 64;
        let bit = idx % 64;

        if block >= self.blocks.len() {
            self.blocks.resize(block + 1, 0);
        }
        self.ensure_directory();

        let old = self.blocks[block];
        let mask = 1 << bit;
        self.blocks[block] = old | mask;
        if old == 0 {
            self.non_empty_blocks[block / 64] |= 1 << (block % 64);
        }
        (old & mask) == 0
    }

    /// Clears the bit at `idx` to 0. Returns `true` if it was previously set.
    #[inline]
    pub fn remove(&mut self, idx: u32) -> bool {
        let idx = idx as usize;
        let block = idx / 64;
        let bit = idx % 64;

        if block < self.blocks.len() {
            let old = self.blocks[block];
            let mask = 1 << bit;
            if (old & mask) != 0 {
                let new = old & !mask;
                self.blocks[block] = new;
                if new == 0 && block / 64 < self.non_empty_blocks.len() {
                    self.non_empty_blocks[block / 64] &= !(1 << (block % 64));
                }
                return true;
            }
        }
        false
    }

    /// Keeps set indices accepted by `keep` while visiting only set bits.
    pub fn retain(&mut self, mut keep: impl FnMut(u32) -> bool) {
        for directory_idx in 0..self.non_empty_blocks.len() {
            let mut occupied_blocks = self.non_empty_blocks[directory_idx];
            while occupied_blocks != 0 {
                let block_offset = occupied_blocks.trailing_zeros() as usize;
                occupied_blocks &= occupied_blocks - 1;
                let block_idx = directory_idx * 64 + block_offset;
                let Some(block) = self.blocks.get_mut(block_idx) else {
                    continue;
                };

                let mut set_bits = *block;
                let mut retained_bits = set_bits;
                while set_bits != 0 {
                    let bit = set_bits.trailing_zeros() as usize;
                    let mask = 1u64 << bit;
                    set_bits &= set_bits - 1;
                    if !keep((block_idx * 64 + bit) as u32) {
                        retained_bits &= !mask;
                    }
                }
                *block = retained_bits;
                if retained_bits == 0 {
                    self.non_empty_blocks[directory_idx] &= !(1 << block_offset);
                }
            }
        }
    }

    /// Checks if the bit at `idx` is set.
    #[inline]
    pub fn contains(&self, idx: u32) -> bool {
        let idx = idx as usize;
        let block = idx / 64;
        if block < self.blocks.len() {
            let bit = idx % 64;
            (self.blocks[block] & (1 << bit)) != 0
        } else {
            false
        }
    }

    /// Returns an iterator over all set indices.
    /// Iteration is absolutely deterministic and spatially ordered (from index 0 to max).
    pub fn ones(&self) -> impl Iterator<Item = u32> + '_ {
        self.non_empty_block_indices().flat_map(|b_idx| {
            let block = self.blocks[b_idx];
            let mut val = block;
            let offset = 0;
            std::iter::from_fn(move || {
                if val == 0 {
                    None
                } else {
                    let trailing = val.trailing_zeros();
                    val &= !(1 << trailing); // clear the lowest set bit
                    let global_idx = (b_idx * 64 + offset + trailing as usize) as u32;
                    Some(global_idx)
                }
            })
        })
    }

    /// Collect at most `limit` set indices, starting at `start_idx` and
    /// wrapping once through the bitset. The result stays deterministic while
    /// avoiding a full materialization when callers only need a small sample.
    pub fn sample_ones(&self, start_idx: u32, limit: usize, out: &mut Vec<u32>) {
        self.sample_ones_scan::<false>(start_idx, limit, out);
    }

    /// Same as [`Self::sample_ones`], returning the number of non-empty data
    /// blocks considered. The count is for local diagnostics only.
    pub fn sample_ones_with_work(&self, start_idx: u32, limit: usize, out: &mut Vec<u32>) -> u64 {
        self.sample_ones_scan::<true>(start_idx, limit, out)
    }

    // The compile-time flag removes the block count from ordinary samples.
    fn sample_ones_scan<const COUNT_BLOCKS: bool>(
        &self,
        start_idx: u32,
        limit: usize,
        out: &mut Vec<u32>,
    ) -> u64 {
        out.clear();
        if limit == 0 || self.blocks.is_empty() {
            return 0;
        }

        let block_count = self.blocks.len();
        let start_block = (start_idx as usize / 64) % block_count;
        let start_bit = start_idx as usize % 64;
        let start_directory = start_block / 64;
        let mut examined = 0;
        let mut wrapped_start_blocks = 0u64;

        for directory_idx in start_directory..self.non_empty_blocks.len() {
            let mut blocks = self.non_empty_blocks[directory_idx];
            if directory_idx == start_directory {
                wrapped_start_blocks = blocks & ((1u64 << (start_block % 64)) - 1);
                blocks &= u64::MAX << (start_block % 64);
            }
            while blocks != 0 {
                let offset = blocks.trailing_zeros() as usize;
                blocks &= blocks - 1;
                let block_idx = directory_idx * 64 + offset;
                if COUNT_BLOCKS {
                    examined += 1;
                }
                let mut bits = self.blocks[block_idx];
                if block_idx == start_block && start_bit > 0 {
                    bits &= u64::MAX << start_bit;
                }
                while bits != 0 {
                    let bit = bits.trailing_zeros() as usize;
                    out.push((block_idx * 64 + bit) as u32);
                    if out.len() == limit {
                        return examined;
                    }
                    bits &= bits - 1;
                }
            }
        }

        for directory_idx in 0..start_directory {
            let mut blocks = self.non_empty_blocks[directory_idx];
            while blocks != 0 {
                let offset = blocks.trailing_zeros() as usize;
                blocks &= blocks - 1;
                let block_idx = directory_idx * 64 + offset;
                if COUNT_BLOCKS {
                    examined += 1;
                }
                let mut bits = self.blocks[block_idx];
                while bits != 0 {
                    let bit = bits.trailing_zeros() as usize;
                    out.push((block_idx * 64 + bit) as u32);
                    if out.len() == limit {
                        return examined;
                    }
                    bits &= bits - 1;
                }
            }
        }

        let mut blocks = wrapped_start_blocks;
        while blocks != 0 {
            let offset = blocks.trailing_zeros() as usize;
            blocks &= blocks - 1;
            let block_idx = start_directory * 64 + offset;
            if COUNT_BLOCKS {
                examined += 1;
            }
            let mut bits = self.blocks[block_idx];
            while bits != 0 {
                let bit = bits.trailing_zeros() as usize;
                out.push((block_idx * 64 + bit) as u32);
                if out.len() == limit {
                    return examined;
                }
                bits &= bits - 1;
            }
        }

        if start_bit > 0 && out.len() < limit && self.blocks[start_block] != 0 {
            if COUNT_BLOCKS {
                examined += 1;
            }
            let mut bits = self.blocks[start_block] & ((1u64 << start_bit) - 1);
            while bits != 0 {
                let bit = bits.trailing_zeros() as usize;
                out.push((start_block * 64 + bit) as u32);
                if out.len() == limit {
                    return examined;
                }
                bits &= bits - 1;
            }
        }
        examined
    }

    /// Return the first set index at or after `start_idx`, wrapping once.
    pub fn first_one_from(&self, start_idx: u32) -> Option<u32> {
        self.first_one_from_with_work(start_idx).0
    }

    /// Same as [`Self::first_one_from`], returning the number of non-empty data
    /// blocks considered for local diagnostics.
    pub fn first_one_from_with_work(&self, start_idx: u32) -> (Option<u32>, u64) {
        if self.blocks.is_empty() {
            return (None, 0);
        }

        let block_count = self.blocks.len();
        let start_block = (start_idx as usize / 64) % block_count;
        let start_bit = start_idx as usize % 64;
        let mut examined = 0;
        for block_idx in self.non_empty_block_indices() {
            if block_idx < start_block {
                continue;
            }
            examined += 1;
            let mut bits = self.blocks[block_idx];
            if block_idx == start_block && start_bit > 0 {
                bits &= u64::MAX << start_bit;
            }
            if bits != 0 {
                return (
                    Some((block_idx * 64 + bits.trailing_zeros() as usize) as u32),
                    examined,
                );
            }
        }

        for block_idx in self.non_empty_block_indices() {
            if block_idx >= start_block {
                break;
            }
            examined += 1;
            let bits = self.blocks[block_idx];
            if bits != 0 {
                return (
                    Some((block_idx * 64 + bits.trailing_zeros() as usize) as u32),
                    examined,
                );
            }
        }

        if start_bit > 0 && self.blocks[start_block] != 0 {
            examined += 1;
            let bits = self.blocks[start_block] & ((1u64 << start_bit) - 1);
            if bits != 0 {
                return (
                    Some((start_block * 64 + bits.trailing_zeros() as usize) as u32),
                    examined,
                );
            }
        }
        (None, examined)
    }

    /// Counts total set bits.
    pub fn count_ones(&self) -> usize {
        self.non_empty_block_indices()
            .map(|idx| self.blocks[idx].count_ones() as usize)
            .sum()
    }

    /// Returns true if no bits are set.
    pub fn is_empty(&self) -> bool {
        self.non_empty_blocks.iter().all(|&b| b == 0)
    }

    /// Clears all set bits while keeping the backing allocation intact.
    pub fn reset_zeroed(&mut self, block_count: usize) {
        self.blocks.resize(block_count, 0);
        self.blocks.fill(0);
        let dir_len = (block_count + 63) / 64;
        self.non_empty_blocks.resize(dir_len, 0);
        self.non_empty_blocks.fill(0);
    }

    /// Rebuilds the local directory after a caller has edited `blocks` directly.
    pub fn rebuild_index(&mut self) {
        self.non_empty_blocks
            .resize((self.blocks.len() + 63) / 64, 0);
        self.non_empty_blocks.fill(0);
        for (idx, &block) in self.blocks.iter().enumerate() {
            if block != 0 {
                self.non_empty_blocks[idx / 64] |= 1 << (idx % 64);
            }
        }
    }

    fn ensure_directory(&mut self) {
        let needed = (self.blocks.len() + 63) / 64;
        if self.non_empty_blocks.len() < needed {
            self.non_empty_blocks.resize(needed, 0);
        }
    }

    fn non_empty_block_indices(&self) -> impl Iterator<Item = usize> + '_ {
        self.non_empty_blocks
            .iter()
            .enumerate()
            .flat_map(|(directory_idx, &directory)| {
                let mut bits = directory;
                std::iter::from_fn(move || {
                    if bits == 0 {
                        None
                    } else {
                        let bit = bits.trailing_zeros() as usize;
                        bits &= bits - 1;
                        Some(directory_idx * 64 + bit)
                    }
                })
            })
    }
}

#[cfg(test)]
mod tests {
    use super::DenseBitSet;

    fn reference_sample(bits: &DenseBitSet, start: u32, limit: usize) -> Vec<u32> {
        if limit == 0 || bits.blocks.is_empty() {
            return Vec::new();
        }
        let all: Vec<_> = bits.ones().collect();
        let start_block = (start as usize / 64) % bits.blocks.len();
        let normalized = start_block * 64 + start as usize % 64;
        let split = all.partition_point(|&idx| (idx as usize) < normalized);
        all[split..]
            .iter()
            .chain(all[..split].iter())
            .copied()
            .take(limit)
            .collect()
    }

    #[test]
    fn bounded_sampling_wraps_without_exceeding_limit() {
        let mut bits = DenseBitSet::new();
        bits.insert(1);
        bits.insert(65);
        bits.insert(130);

        let mut out = Vec::new();
        bits.sample_ones(65, 2, &mut out);
        assert_eq!(out, [65, 130]);

        bits.sample_ones(130, 3, &mut out);
        assert_eq!(out, [130, 1, 65]);

        bits.sample_ones(0, 1, &mut out);
        assert_eq!(out, [1]);

        bits.sample_ones(67, 3, &mut out);
        assert_eq!(out, [130, 1, 65]);
    }

    #[test]
    fn first_one_from_wraps_and_empty_is_none() {
        let mut bits = DenseBitSet::new();
        bits.insert(9);
        bits.insert(70);
        assert_eq!(bits.first_one_from(70), Some(70));
        assert_eq!(bits.first_one_from(71), Some(9));
        assert_eq!(DenseBitSet::new().first_one_from(0), None);
    }

    #[test]
    fn sparse_high_block_sampling_keeps_order_after_remove() {
        let mut bits = DenseBitSet::new();
        bits.insert(1);
        bits.insert(50_000);
        bits.insert(100_000);

        let mut out = Vec::new();
        bits.sample_ones(50_000, 3, &mut out);
        assert_eq!(out, [50_000, 100_000, 1]);

        bits.remove(50_000);
        bits.sample_ones(50_000, 3, &mut out);
        assert_eq!(out, [100_000, 1]);
        assert_eq!(bits.first_one_from(50_000), Some(100_000));
    }

    #[test]
    fn directory_sampling_matches_wrapped_reference_order() {
        let mut bits = DenseBitSet::new();
        for idx in (0..1_000_000u32).step_by(997) {
            bits.insert(idx);
        }
        for idx in [63, 64, 4095, 4096, 262_143, 262_144, 999_999] {
            bits.insert(idx);
        }

        let starts = [
            0,
            1,
            63,
            64,
            4095,
            4096,
            262_143,
            262_144,
            999_999,
            1_000_000,
            u32::MAX,
        ];
        let limits = [0, 1, 2, 17, 256, 2048];
        let capacity = bits.blocks.len() * 64;
        let mut actual = Vec::new();

        for start in starts {
            for limit in limits {
                bits.sample_ones(start, limit, &mut actual);
                let expected = reference_sample(&bits, start, limit);
                assert!(
                    actual == expected,
                    "start={start} limit={limit} actual_len={} expected_len={} first_mismatch={:?}",
                    actual.len(),
                    expected.len(),
                    actual
                        .iter()
                        .zip(&expected)
                        .position(|(actual, expected)| actual != expected)
                        .map(|index| (index, actual[index], expected[index]))
                );
            }
        }
        assert!(capacity >= 1_000_000);
    }

    #[test]
    fn directory_sampling_matches_reference_for_empty_and_dense_sets() {
        let empty = DenseBitSet::new();
        let mut dense = DenseBitSet::new();
        for idx in 0..=16_384 {
            dense.insert(idx);
        }

        let starts = [0, 1, 63, 64, 4095, 4096, 16_383, 16_384, 16_385, u32::MAX];
        let limits = [0, 1, 64, 256, 20_000];
        let mut actual = Vec::new();

        for bits in [&empty, &dense] {
            for start in starts {
                for limit in limits {
                    bits.sample_ones(start, limit, &mut actual);
                    let expected = reference_sample(bits, start, limit);
                    assert_eq!(actual, expected, "start={start} limit={limit}");
                }
            }
        }
    }
}

// Custom Serialize: send only active indices (Sparse)
impl Serialize for DenseBitSet {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        // Serialize as a Vec<u32> to keep network payload small
        let indices: Vec<u32> = self.ones().collect();
        indices.serialize(serializer)
    }
}

// Custom Deserialize: reconstruct dense bitset from sparse indices
impl<'de> Deserialize<'de> for DenseBitSet {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let indices = Vec::<u32>::deserialize(deserializer)?;
        let mut bitset = DenseBitSet::new();
        // Presize if possible based on max index to avoid resizing
        if let Some(&max) = indices.iter().max() {
            bitset.blocks.resize((max as usize / 64) + 1, 0);
        }
        for idx in indices {
            bitset.insert(idx);
        }
        Ok(bitset)
    }
}
