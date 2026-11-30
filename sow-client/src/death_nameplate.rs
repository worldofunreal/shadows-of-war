use sow_core::player::AvatarIdentity;
use sow_core::protocol::PlayerSnapshot;
use sow_render::text::NameplateStatusSprite;
use web_time::Instant;

pub const DEATH_NAMEPLATE_DURATION: f32 = 1.5;
pub const GOLD_REWARD_DELAY: f32 = 0.5;
pub const GOLD_REWARD_DURATION: f32 = 2.4;
pub const STREAK_AFTER_GOLD_DELAY: f32 = 0.40;
pub const STREAK_NO_GOLD_DELAY: f32 = 0.42;
pub const STREAK_CALLOUT_DELAY_WITH_GOLD: f32 = GOLD_REWARD_DELAY + STREAK_AFTER_GOLD_DELAY;

#[inline]
pub const fn streak_callout_delay(has_gold_reward: bool) -> f32 {
    if has_gold_reward {
        STREAK_CALLOUT_DELAY_WITH_GOLD
    } else {
        STREAK_NO_GOLD_DELAY
    }
}

#[derive(Clone, Debug)]
pub struct DeathNameplateReward {
    pub amount: String,
    pub is_assist: bool,
}

pub(crate) fn local_gold_reward(
    my_id: u16,
    conqueror_id: u16,
    gold_bounty: u32,
    assists: &[(u16, u32)],
) -> Option<(u32, bool)> {
    if my_id == 0 {
        return None;
    }
    if conqueror_id == my_id && gold_bounty > 0 {
        return Some((gold_bounty, false));
    }
    assists
        .iter()
        .find(|(assist_id, gold)| *assist_id == my_id && *gold > 0)
        .map(|(_, gold)| (*gold, true))
}

pub(crate) fn elimination_visible_to_viewer(
    players: &[sow_core::protocol::PlayerSnapshot],
    my_id: u16,
    victim_id: u16,
    killer_id: u16,
    has_local_reward: bool,
) -> bool {
    has_local_reward
        || (my_id != 0
            && (sow_core::emote::is_recipient(players, victim_id, my_id)
                || sow_core::emote::is_recipient(players, killer_id, my_id)))
}

#[derive(Clone, Debug)]
pub struct DeathNameplateAnimation {
    pub world: [f32; 2],
    pub curve_direction: f32,
    pub start_time: Instant,
    pub icon: NameplateStatusSprite,
    pub involves_local_player: bool,
    pub name: String,
    pub color: [f32; 4],
    pub avatar: AvatarIdentity,
    pub casualties: Option<String>,
    pub reward: Option<DeathNameplateReward>,
    pub prepared_name: sow_render::text::PreparedText,
    pub prepared_casualties: Option<sow_render::text::PreparedText>,
    pub prepared_reward: Option<sow_render::text::PreparedText>,
    pub text_style_key: Option<u32>,
}

impl DeathNameplateAnimation {
    pub(crate) fn new(
        player_id: u16,
        player: Option<&PlayerSnapshot>,
        world: [f32; 2],
        icon: NameplateStatusSprite,
        involves_local_player: bool,
        start_time: Instant,
    ) -> Self {
        Self {
            world,
            curve_direction: if player_id % 2 == 0 { 1.0 } else { -1.0 },
            start_time,
            icon,
            involves_local_player,
            name: player
                .map(|p| sow_core::player::display_name(p.id, &p.name, p.player_type))
                .unwrap_or_else(|| format!("Player {player_id}")),
            color: player
                .map(crate::render::world::nameplates::player_color)
                .unwrap_or([0.85, 0.85, 0.85, 1.0]),
            avatar: player
                .map(sow_core::player::avatar_identity)
                .unwrap_or(AvatarIdentity::Fallback),
            casualties: None,
            reward: None,
            prepared_name: sow_render::text::PreparedText::default(),
            prepared_casualties: None,
            prepared_reward: None,
            text_style_key: None,
        }
    }

    pub(crate) fn duration(&self) -> f32 {
        if self.reward.is_some() || self.casualties.is_some() {
            GOLD_REWARD_DELAY + GOLD_REWARD_DURATION
        } else {
            DEATH_NAMEPLATE_DURATION
        }
    }
}

pub fn death_animation(elapsed: f32) -> Option<(f32, f32, f32)> {
    if !elapsed.is_finite() || elapsed < 0.0 || elapsed >= DEATH_NAMEPLATE_DURATION {
        return None;
    }
    let t = (elapsed / DEATH_NAMEPLATE_DURATION).min(1.0);
    let eased = t * t * (3.0 - 2.0 * t);
    let alpha = if elapsed < 0.03 {
        elapsed / 0.03
    } else if elapsed > DEATH_NAMEPLATE_DURATION - 0.1 {
        ((DEATH_NAMEPLATE_DURATION - elapsed) / 0.1).clamp(0.0, 1.0)
    } else {
        1.0
    };
    Some((t, eased, alpha))
}

pub fn gold_reward_elapsed(elapsed: f32) -> Option<f32> {
    let reward_elapsed = elapsed - GOLD_REWARD_DELAY;
    if !reward_elapsed.is_finite() || reward_elapsed < 0.0 || reward_elapsed >= GOLD_REWARD_DURATION
    {
        return None;
    }
    Some(reward_elapsed)
}

pub fn death_icon(by_nuke: bool) -> NameplateStatusSprite {
    if by_nuke {
        NameplateStatusSprite::Radiation
    } else {
        NameplateStatusSprite::Death
    }
}
