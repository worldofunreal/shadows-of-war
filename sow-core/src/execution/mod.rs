use crate::engine::SowEngine;
use crate::game::GameState;
use crate::map::TerrainType;
use crate::rng::NextIntExt;
use std::cmp::Ordering;
use std::collections::BinaryHeap;
use wyrand::WyRand;

mod airdrops;
pub mod combat;
#[cfg(test)]
mod hero_ability_tests;
pub mod hero_effects;
pub mod income;
pub mod income_rates;
pub mod nukes;
pub mod sam;

/// Fraction of refunded troops lost when retreating from an attack on another player.
pub const RETREAT_PENALTY_VS_PLAYER: f64 = 0.25;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PrioritizedTile {
    pub priority: i64,   // Lower is processed first
    pub insert_seq: u32, // Deterministic BFS tie-breaker
    pub x: u32,
    pub y: u32,
}

impl Ord for PrioritizedTile {
    fn cmp(&self, other: &Self) -> Ordering {
        // Reverse order so lowest priority behaves as max in BinaryHeap (Min-Heap)
        match other.priority.cmp(&self.priority) {
            Ordering::Equal => {
                // Return exact Insertion Time inverse!
                // Older items (smallest insert_seq) pop FIRST, guaranteeing deterministic BFS organicity!
                match other.insert_seq.cmp(&self.insert_seq) {
                    Ordering::Equal => {
                        // Flawless Secondary Tie-Breaker: Coordinate space is immutable and unique per tile
                        match other.y.cmp(&self.y) {
                            Ordering::Equal => other.x.cmp(&self.x),
                            ord => ord,
                        }
                    }
                    ord => ord,
                }
            }
            ord => ord,
        }
    }
}

impl PartialOrd for PrioritizedTile {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Fixed-point unit vector scale for deterministic integer directional bias.
pub const ATTACK_DIR_SCALE: i64 = 1024;
/// Bounded angular priority penalty scale: 0° => 0, 90° => +W, 180° => +2*W.
/// Bounded so BFS advancing (`tick * 4`) naturally widens the push without 1-tile DFS spikes.
pub const DIRECTIONAL_ATTACK_WEIGHT: i64 = 64;
/// Bounded proximity penalty toward the tapped tile (`3` points per tile beyond the
/// far-tap floor, capped at `96`), disambiguating opposite borders and keeping taps beyond
/// ~24 tiles active without removing radial pull toward the tapped tile.
pub const DIRECTIONAL_DIST_STEP: i64 = 3;
pub const DIRECTIONAL_DIST_MAX: i64 = 96;
const DIRECTIONAL_FAR_FLOOR_OFFSET: i64 = 24;
/// Priority points behind the queue's head at which a frontier tile stops pulling the attack
/// badge. Two directional weights: a focused push leads the badge (the far flank sits up to
/// `2 * W + DIST_MAX` behind) while a 90-degree flank still pulls half as hard.
const ANCHOR_PRIORITY_BAND: i64 = 2 * DIRECTIONAL_ATTACK_WEIGHT;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AttackFocus {
    pub origin_x: i32,
    pub origin_y: i32,
    pub dir_x: i32,
    pub dir_y: i32,
    pub target_x: i32,
    pub target_y: i32,
}

#[inline]
pub(crate) fn isqrt_u128(n: u128) -> u128 {
    if n < 2 {
        return n;
    }
    let mut x = 1u128 << ((128 - n.leading_zeros()).div_ceil(2));
    loop {
        let next = (x + n / x) >> 1;
        if next >= x {
            return x;
        }
        x = next;
    }
}

/// Deterministic integer directional + proximity penalty in `[0, 2 * DIRECTIONAL_ATTACK_WEIGHT + DIRECTIONAL_DIST_MAX]`.
#[inline]
pub fn directional_bias(focus: Option<AttackFocus>, x: u32, y: u32) -> i64 {
    let Some(focus) = focus else {
        return 0;
    };
    let vx = i64::from(x) - i64::from(focus.origin_x);
    let vy = i64::from(y) - i64::from(focus.origin_y);
    let len_sq = vx * vx + vy * vy;
    let angle_bias = if len_sq == 0 {
        0
    } else {
        let dx = i64::from(focus.dir_x);
        let dy = i64::from(focus.dir_y);
        let dir_sq = dx * dx + dy * dy;
        if dir_sq == 0 {
            0
        } else {
            let dot = vx * dx + vy * dy;
            let cos_sq_milli = ((i128::from(dot) * i128::from(dot) * 1000)
                / (i128::from(len_sq) * i128::from(dir_sq))) as i64;
            let signed_cos_sq = if dot >= 0 {
                cos_sq_milli
            } else {
                -cos_sq_milli
            };
            ((1000 - signed_cos_sq) * DIRECTIONAL_ATTACK_WEIGHT) / 1000
        }
    };

    let ox = i64::from(focus.target_x) - i64::from(focus.origin_x);
    let oy = i64::from(focus.target_y) - i64::from(focus.origin_y);
    let origin_target_dist = isqrt_u128((ox * ox + oy * oy) as u128) as i64;
    let dist_floor = (origin_target_dist - DIRECTIONAL_FAR_FLOOR_OFFSET).max(0);

    let tx = i64::from(x) - i64::from(focus.target_x);
    let ty = i64::from(y) - i64::from(focus.target_y);
    let target_dist = isqrt_u128((tx * tx + ty * ty) as u128) as i64;
    let dist_bias =
        ((target_dist - dist_floor).max(0) * DIRECTIONAL_DIST_STEP).min(DIRECTIONAL_DIST_MAX);
    angle_bias + dist_bias
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct AttackExecution {
    pub id: u64,
    pub owner_id: u16,
    pub target_owner: u16,
    /// Tick when this attack first entered execution; merges keep the original tick.
    pub created_tick: u64,
    pub troops: f64,
    pub to_conquer: BinaryHeap<PrioritizedTile>,
    pub insert_seq_counter: u32,
    pub rng: WyRand,
    /// Player cancelled via HUD; next tick refunds remaining troops (with penalty vs players).
    pub retreating: bool,
    /// The troops came ashore from ships; the Landing hero ability discounts their losses.
    /// Cleared when landed troops merge with troops that did not land.
    #[serde(default)]
    pub landed: bool,
    /// Optional directional focus from the player's tapped map tile.
    #[serde(default)]
    pub focus: Option<AttackFocus>,
}

impl AttackExecution {
    /// Adds troops to this attack. Only all-landed troops keep the landing discount, so
    /// troops that did not come ashore clear it.
    pub fn absorb_troops(&mut self, troops: f64, landed: bool) {
        self.troops += troops;
        self.landed &= landed;
    }

    /// Where the attack's badge and HUD focus sit: the frontier tile the target still holds that
    /// is nearest the mean of the tiles the attack takes next. Each queued tile pulls the mean in
    /// proportion to how soon its turn comes (`ANCHOR_PRIORITY_BAND` points of priority from the
    /// head of the queue down to none), so the badge leads a directional push toward its tap and
    /// drifts back to the middle as the push widens, the way the conquest itself moves. The snap
    /// keeps it on the target, since the mean itself can fall outside it (a ring, a lake, a pocket
    /// of the attacker's land). Ties go to the lowest `(y, x)`. Two passes over the heap's backing
    /// slice, no allocation; the map is read only for tiles that would replace the current best.
    pub fn front_anchor(&self, map: &crate::map::GameMap) -> Option<(f32, f32)> {
        let head = self.to_conquer.peek()?.priority;
        let (mut sum_x, mut sum_y, mut weight) = (0i64, 0i64, 0i64);
        for tile in self.to_conquer.iter() {
            let w = (ANCHOR_PRIORITY_BAND - (tile.priority - head)).max(0);
            sum_x += i64::from(tile.x) * w;
            sum_y += i64::from(tile.y) * w;
            weight += w;
        }
        let mean_x = sum_x as f64 / weight as f64;
        let mean_y = sum_y as f64 / weight as f64;
        let target = self.target_owner;
        let mut best: Option<(f64, u32, u32)> = None;
        for tile in self.to_conquer.iter() {
            let dx = f64::from(tile.x) - mean_x;
            let dy = f64::from(tile.y) - mean_y;
            let dist_sq = dx * dx + dy * dy;
            let closer = match best {
                None => true,
                Some((best_sq, best_y, best_x)) => {
                    dist_sq < best_sq || (dist_sq == best_sq && (tile.y, tile.x) < (best_y, best_x))
                }
            };
            if closer && map.owner_id(tile.x, tile.y) == target {
                best = Some((dist_sq, tile.y, tile.x));
            }
        }
        best.map(|(_, y, x)| (x as f32, y as f32))
    }

    pub fn calc_priority(&mut self, num_owned_by_me: u32, terrain: TerrainType, tick: u64) -> i64 {
        let mag_x2 = match terrain {
            TerrainType::Land => 2,
            TerrainType::Highland => 3,
            TerrainType::Mountain => 4,
            TerrainType::Water | TerrainType::Lake => 3,
        };
        let r = self.rng.next_int(0, 7) as i64;
        // Formula scaled by 4 to maintain quartiles in integer space
        (r + 10) * (4 - (num_owned_by_me as i64 * 2) + mag_x2) + (tick as i64 * 4)
    }
}

#[inline]
pub fn fractional_extra_tiles_milli(max_tiles_f64: f64, roll_milli: u32) -> u32 {
    let frac = max_tiles_f64.fract().clamp(0.0, 0.999_999_999_999);
    let threshold_milli = (frac * 1000.0).floor() as u32; // 0..=999
    if threshold_milli > 0 && roll_milli < threshold_milli {
        1
    } else {
        0
    }
}

impl SowEngine {}

pub fn refund_fleet_troops_to_player(game: &mut GameState, owner_id: u16, troops: f64) -> f64 {
    if let Some(p) = game.player_mut(owner_id) {
        let before = p.troops;
        p.credit_troops_capped(troops, p.max_troops);
        (p.troops - before).max(0.0)
    } else {
        0.0
    }
}

pub(crate) fn push_troops_returned(
    game: &mut GameState,
    owner_id: u16,
    tile: (u32, u32),
    returned: f64,
    lost: f64,
    mitigated: bool,
) {
    let returned = if returned.is_finite() { returned.max(0.0) } else { 0.0 };
    let lost = if lost.is_finite() { lost.max(0.0) } else { 0.0 };
    if returned < 1.0 && lost < 1.0 {
        return;
    }
    game.events.push(crate::game::GameEvent::TroopsReturned {
        owner_id,
        tile_x: tile.0,
        tile_y: tile.1,
        returned,
        lost,
        mitigated,
    });
}

#[cfg(test)]
mod troop_return_tests {
    use super::refund_fleet_troops_to_player;
    use crate::game::GameState;
    use crate::game_config::GameConfig;
    use crate::player::Player;

    #[test]
    fn troop_refunds_count_only_the_amount_that_fits_and_spending_keeps_the_total() {
        let config = GameConfig::default();
        let mut state = GameState::new(1, 2, 2, config.clone());
        let mut player = Player::new_human(1, "Player".into(), [1.0; 3], &config);
        player.troops = 900.0;
        player.max_troops = 1_000.0;
        state.register_player(player);
        let received_before = state.player(1).unwrap().troops_received;

        refund_fleet_troops_to_player(&mut state, 1, 250.0);
        assert_eq!(state.player(1).unwrap().troops, 1_000.0);
        assert_eq!(
            state.player(1).unwrap().troops_received,
            received_before + 100.0
        );

        state.player_mut(1).unwrap().troops -= 500.0;
        assert_eq!(
            state.player(1).unwrap().troops_received,
            received_before + 100.0
        );
    }
}
