//! The invented island of the shop's PREVIEW: made on the spot, so it downloads nothing.

/// Tiles per side.
pub const SIDE: u32 = 256;
/// Where the player's land is centered, in tiles.
const HOME: [f32; 2] = [88.0, 124.0];
/// Where the preview opens: the realm's coast and border.
pub const LOOK_AT: [f32; 2] = [66.0, 114.0];

/// Bits of a terrain byte; the low five hold the height.
const LAND: u8 = 0x80;
const SHORE: u8 = 0x40;
const OCEAN: u8 = 0x20;

fn lattice(x: i32, y: i32, seed: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77) ^ seed;
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
    (h ^ (h >> 15)) as f32 / u32::MAX as f32
}

fn noise(x: f32, y: f32, seed: u32) -> f32 {
    let (x0, y0) = (x.floor(), y.floor());
    let ease = |t: f32| t * t * (3.0 - 2.0 * t);
    let (tx, ty) = (ease(x - x0), ease(y - y0));
    let at = |dx: i32, dy: i32| lattice(x0 as i32 + dx, y0 as i32 + dy, seed);
    let top = at(0, 0) + (at(1, 0) - at(0, 0)) * tx;
    let bottom = at(0, 1) + (at(1, 1) - at(0, 1)) * tx;
    top + (bottom - top) * ty
}

/// Four octaves around zero, about -0.5 to 0.5; the largest shapes span `scale` tiles.
fn rough(x: f32, y: f32, scale: f32, seed: u32) -> f32 {
    let (mut sum, mut gain, mut frequency) = (0.0, 0.53, 1.0 / scale);
    for octave in 0..4 {
        sum += gain * (noise(x * frequency, y * frequency, seed + octave) - 0.5);
        gain *= 0.5;
        frequency *= 2.0;
    }
    sum
}

fn distance(x: f32, y: f32, [cx, cy]: [f32; 2]) -> f32 {
    (x - cx).hypot(y - cy)
}

fn is_land(x: i32, y: i32) -> bool {
    let (x, y) = (x as f32, y as f32);
    distance(x, y, [128.0, 128.0]) < 84.0 + 88.0 * rough(x, y, 46.0, 11)
}

/// The island in the terrain bytes of a map file.
pub fn terrain() -> Vec<u8> {
    (0..SIDE as i32)
        .flat_map(|y| (0..SIDE as i32).map(move |x| (x, y)))
        .map(|(x, y)| {
            let land = is_land(x, y);
            let shore = [(1, 0), (-1, 0), (0, 1), (0, -1)]
                .iter()
                .any(|(dx, dy)| is_land(x + dx, y + dy) != land);
            let kind = if land { LAND } else { OCEAN };
            let height = if land {
                let ridge = rough(x as f32, y as f32, 38.0, 71).max(0.0);
                (2.0 + 74.0 * ridge).min(26.0)
            } else {
                4.0
            };
            kind | if shore { SHORE } else { 0 } | height as u8
        })
        .collect()
}

/// Tiles the player holds: a realm with free land around it, so its border shows.
pub fn realm(terrain: &[u8]) -> impl Iterator<Item = u32> + '_ {
    (0..SIDE * SIDE).filter(move |&tile| {
        let (x, y) = ((tile % SIDE) as f32, (tile / SIDE) as f32);
        terrain[tile as usize] & LAND != 0
            && distance(x, y, HOME) < 52.0 + 40.0 * rough(x, y, 30.0, 137)
    })
}
