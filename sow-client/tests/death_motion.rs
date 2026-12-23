#[path = "../src/death_motion.rs"]
mod death_motion;

use death_motion::*;

const TIERS: [DeathTier; 2] = [DeathTier::Tribe, DeathTier::Hero];

#[test]
fn plate_starts_at_map_size_becomes_readable_then_leaves() {
    for tier in TIERS {
        for seed in 0..4 {
            let at = |t: f32| pre_motion(t, tier, DeathVerdict::Kill, 0.3, seed);
            assert!((at(0.0).avatar.scale[0] - 0.3).abs() < 0.001);
            let peak = at(pre_secs(tier) * 0.6);
            assert!(peak.avatar.scale[0] >= 1.0 && peak.avatar.alpha == 1.0);
            assert!(peak.name.alpha == 1.0);
            let end = at(pre_secs(tier));
            for piece in [end.avatar, end.name] {
                assert!(piece.alpha * piece.scale[0] * piece.scale[1] < 0.01);
            }
        }
    }
}

#[test]
fn only_own_kills_charge_the_shader() {
    for tier in TIERS {
        let peak = pre_secs(tier) * 0.7;
        assert!(pre_motion(peak, tier, DeathVerdict::Kill, 0.3, 0).charge > 0.4);
        for verdict in [DeathVerdict::Assist, DeathVerdict::Witness] {
            assert_eq!(pre_motion(peak, tier, verdict, 0.3, 0).charge, 0.0);
            assert_eq!(charge_afterglow(0.0, tier, verdict), 0.0);
        }
    }
}

#[test]
fn hero_swells_more_and_longer_than_tribe() {
    let size = |tier| {
        pre_motion(pre_secs(tier) * 0.65, tier, DeathVerdict::Witness, 0.3, 0)
            .avatar
            .scale[0]
    };
    assert!(size(DeathTier::Hero) > size(DeathTier::Tribe));
    assert!(pre_secs(DeathTier::Hero) > pre_secs(DeathTier::Tribe));
}
