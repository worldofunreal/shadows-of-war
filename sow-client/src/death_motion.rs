//! Motion of the PRE: the last moment of a nameplate, before the dove row. The small map plate
//! rises, swells until the victim is readable, holds for an instant and leaves in one of four ways.
//! Pure math: no allocation, and the simulation never waits for it.

/// How dramatic the plate is: heroes, empires and campaign factions vs. everyday tribes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeathTier {
    Tribe,
    Hero,
}

/// The local viewer's part in the elimination. Only `Kill` earns the avatar shader charge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeathVerdict {
    Kill,
    Assist,
    Witness,
}

/// One piece of the plate. `lift` is in logical pixels, up is positive.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ElementMotion {
    pub scale: [f32; 2],
    pub alpha: f32,
    pub lift: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PreMotion {
    pub avatar: ElementMotion,
    pub name: ElementMotion,
    /// 0 = at the map plate, 1 = at the reading position.
    pub rise: f32,
    /// Sideways tremble while a hero holds, in logical pixels.
    pub shake_x: f32,
    /// 0..1 shader charge on the avatar (own kills only).
    pub charge: f32,
}

struct Profile {
    rise: f32,
    exit_start: f32,
    end: f32,
    name_delay: f32,
    swell: f32,
    shake_px: f32,
    /// How many of the exits this tier uses.
    exits: u32,
    charge: f32,
}

const HERO: Profile = Profile {
    rise: 0.16,
    exit_start: 0.34,
    end: 0.50,
    name_delay: 0.04,
    swell: 0.14,
    shake_px: 1.4,
    exits: 4,
    charge: 1.0,
};
const TRIBE: Profile = Profile {
    rise: 0.10,
    exit_start: 0.18,
    end: 0.28,
    name_delay: 0.02,
    swell: 0.05,
    shake_px: 0.0,
    exits: 2,
    charge: 0.7,
};

const fn profile(tier: DeathTier) -> &'static Profile {
    match tier {
        DeathTier::Hero => &HERO,
        DeathTier::Tribe => &TRIBE,
    }
}

/// Seconds from the death to the climax, where the dove row, burst, sound and haptics start.
pub const fn pre_secs(tier: DeathTier) -> f32 {
    profile(tier).end
}

#[inline]
fn smooth(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[inline]
fn ease_out_back(t: f32) -> f32 {
    let u = t.clamp(0.0, 1.0) - 1.0;
    1.0 + 2.45 * u * u * u + 1.45 * u * u
}

/// `x` runs 0..1 over the exit. Every variant ends invisible.
fn exit_motion(x: f32, variant: u32) -> ElementMotion {
    let (scale, alpha, lift) = match variant {
        // Implode: one last breath, then sucked into its own center.
        0 => {
            let breath = 1.0 + 0.12 * smooth(0.0, 0.3, x);
            let pull = ((x - 0.3) / 0.7).max(0.0);
            ([breath * (1.0 - pull * pull); 2], 1.0, 0.0)
        }
        // Flatten: squashed against the ground.
        1 => ([1.0 + 0.45 * x, 1.0 - x * x], 1.0, -8.0 * x * x),
        // Burst: bigger and gone.
        2 => ([1.0 + 0.40 * x; 2], 1.0 - x * x, 0.0),
        // Ascend: pulled thin towards the sky.
        _ => ([1.0 - 0.55 * x, 1.0 + 0.45 * x], 1.0 - x * x, 22.0 * x * x),
    };
    ElementMotion { scale, alpha, lift }
}

fn element(elapsed: f32, delay: f32, from: f32, profile: &Profile, seed: u32) -> ElementMotion {
    let t = (elapsed - delay).max(0.0);
    let grown = from + (1.0 - from) * ease_out_back(t / profile.rise);
    let size = grown * (1.0 + profile.swell * smooth(profile.rise, profile.exit_start, t));
    // A delayed piece leaves later and faster, so the whole plate is gone at `end`.
    let exit_len = profile.end - profile.exit_start - delay;
    let x = ((t - profile.exit_start) / exit_len).clamp(0.0, 1.0);
    let mut motion = exit_motion(x, seed % profile.exits);
    motion.scale = motion.scale.map(|axis| axis * size);
    motion
}

/// `from` is the size of the map plate relative to the reading size.
pub fn pre_motion(
    elapsed: f32,
    tier: DeathTier,
    verdict: DeathVerdict,
    from: f32,
    seed: u32,
) -> PreMotion {
    let profile = profile(tier);
    let elapsed = if elapsed.is_finite() {
        elapsed.clamp(0.0, profile.end)
    } else {
        profile.end
    };
    let from = from.clamp(0.1, 2.5);
    let avatar = element(elapsed, 0.0, from, profile, seed);
    let mut name = element(elapsed, profile.name_delay, from, profile, seed);
    name.alpha *= smooth(profile.name_delay, profile.name_delay + 0.05, elapsed);
    let tension = smooth(profile.rise, profile.exit_start, elapsed);
    let settle = 1.0 - (elapsed / profile.rise).min(1.0);
    PreMotion {
        avatar,
        name,
        rise: 1.0 - settle * settle * settle,
        shake_x: profile.shake_px * tension * (elapsed * 105.0).sin(),
        charge: if verdict == DeathVerdict::Kill {
            profile.charge * tension
        } else {
            0.0
        },
    }
}

/// What is left of the charge on the dove row's avatar, `elapsed` seconds after the climax.
pub fn charge_afterglow(elapsed: f32, tier: DeathTier, verdict: DeathVerdict) -> f32 {
    if verdict == DeathVerdict::Kill {
        profile(tier).charge * 0.8 * (-4.5 * elapsed.max(0.0)).exp()
    } else {
        0.0
    }
}
