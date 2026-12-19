use crate::commerce::owns_leader;
use crate::leaders::Leader;

/// First campaign match launched for new players after the hero draft.
pub const INTRO_EPISODE_ID: &str = "deploy_ffa";

/// Common heroes offered in the opening draft and granted on first completion.
/// Keep four women and four men so each three-hero offer can balance genders.
pub const INTRO_HERO_DRAFT_POOL: &[&str] = &[
    "vlad_iii",
    "tenamaxtli",
    "napoleon",
    "alexander",
    "joan_of_arc",
    "lady_six_sky",
    "boudica",
    "empress_gi",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CampaignEpisode {
    pub id: &'static str,
    pub series_id: &'static str,
    pub prerequisite: Option<&'static str>,
    /// Catalog id of a hero whose ownership (bought or earned) opens this episode.
    pub unlock_leader_id: Option<&'static str>,
    /// Catalog id of the hero who narrates the episode.
    pub advisor_id: &'static str,
    /// Optional art slug and display name featured on the campaign episode card.
    /// This is presentation metadata; it does not add a selectable hero.
    pub featured_hero_slug: Option<&'static str>,
    pub featured_hero_name: Option<&'static str>,
    pub map_id: &'static str,
    pub map_width: u32,
    pub map_height: u32,
    pub title: &'static str,
    pub subtitle: &'static str,
    pub title_key: &'static str,
    pub subtitle_key: &'static str,
    /// Completing this episode also marks onboarding intro tutorial complete.
    pub marks_intro_completed: bool,
}

impl CampaignEpisode {
    pub fn advisor(&self) -> Leader {
        Leader::of(self.advisor_id)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CampaignSeries {
    pub id: &'static str,
    pub episodes: &'static [&'static str],
    /// Catalog id of the hero unlocked by finishing the series, if fixed.
    pub reward_leader_id: Option<&'static str>,
    /// Exclusive cosmetic skin id unlocked by finishing the series.
    pub reward_skin_id: Option<&'static str>,
}

pub const CAMPAIGN_EPISODES: &[CampaignEpisode] = &[CampaignEpisode {
    id: "deploy_ffa",
    series_id: "deployment_practice",
    prerequisite: None,
    unlock_leader_id: None,
    advisor_id: "lady_six_sky",
    featured_hero_slug: Some("lady_six_sky"),
    featured_hero_name: Some("Lady Six Sky"),
    map_id: "world",
    map_width: 1600,
    map_height: 800,
    title: "Choose Your Ground",
    subtitle: "Match Practice · Free-for-All",
    title_key: "lobbies.campaign_deploy_ffa_title",
    subtitle_key: "lobbies.campaign_deploy_ffa_subtitle",
    marks_intro_completed: true,
}];

pub const CAMPAIGN_SERIES: &[CampaignSeries] = &[CampaignSeries {
    id: "deployment_practice",
    episodes: &["deploy_ffa"],
    reward_leader_id: None,
    reward_skin_id: None,
}];

// Episodes are playable only when listed here.
pub const PUBLISHED_EPISODES: &[&str] = &["deploy_ffa"];

pub fn episode(id: &str) -> Option<&'static CampaignEpisode> {
    CAMPAIGN_EPISODES.iter().find(|episode| episode.id == id)
}

pub fn episode_is_published(id: &str) -> bool {
    PUBLISHED_EPISODES.contains(&id)
}

/// Order and hero-ownership gates for an episode. Publishing is checked separately.
pub fn access_granted(
    id: &str,
    completed_episodes: &std::collections::BTreeSet<String>,
    owned_leaders: &std::collections::BTreeSet<String>,
) -> bool {
    episode(id).is_some_and(|episode| {
        episode
            .prerequisite
            .is_none_or(|required| completed_episodes.contains(required))
            && episode
                .unlock_leader_id
                .is_none_or(|leader| owns_leader(owned_leaders, Leader::of(leader)))
    })
}

/// Completion gate for the onboarding campaign and the Daily / Weekly Ops it unlocks.
pub fn tactics_completed(completed_episodes: &std::collections::BTreeSet<String>) -> bool {
    // Players who finished the retired Six Sky saga keep the Ops they already unlocked.
    const LEGACY_SAGA: [&str; 5] =
        ["six_sky_maya_01", "six_sky_peten", "six_sky_tikal", "six_sky_modern", "six_sky_council"];
    completed_episodes.contains(INTRO_EPISODE_ID)
        || LEGACY_SAGA.iter().all(|id| completed_episodes.contains(*id))
        || (1..=8).all(|index| completed_episodes.contains(&format!("six_sky_maya_{index:02}")))
}

pub fn earned_skin_for_episode(
    episode_id: &str,
    completed_episodes: &std::collections::BTreeSet<String>,
) -> Option<&'static str> {
    CAMPAIGN_SERIES.iter().find_map(|series| {
        (series.episodes.contains(&episode_id)
            && series
                .episodes
                .iter()
                .all(|id| completed_episodes.contains(*id)))
        .then_some(series.reward_skin_id)
        .flatten()
    })
}

pub fn earned_leader_for_episode(
    episode_id: &str,
    completed_episodes: &std::collections::BTreeSet<String>,
) -> Option<Leader> {
    CAMPAIGN_SERIES
        .iter()
        .filter_map(|series| {
            (series.episodes.contains(&episode_id)
                && series
                    .episodes
                    .iter()
                    .all(|id| completed_episodes.contains(*id)))
            .then_some(series.reward_leader_id)
            .flatten()
        })
        .next()
        .map(Leader::of)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn intro_episode_is_the_only_published_campaign() {
        assert_eq!(INTRO_EPISODE_ID, "deploy_ffa");
        assert!(episode_is_published("deploy_ffa"));
        let empty = std::collections::BTreeSet::new();
        assert_eq!(episode("unknown"), None);
        assert!(!episode_is_published("unknown"));
        assert!(access_granted("deploy_ffa", &empty, &empty));
        assert!(!access_granted("unknown", &empty, &empty));
        assert!(!tactics_completed(&empty));
        let intro_only: std::collections::BTreeSet<String> =
            [INTRO_EPISODE_ID.to_string()].into_iter().collect();
        assert!(tactics_completed(&intro_only));
    }

    #[test]
    fn campaign_heroes_exist_in_the_catalog() {
        for episode in CAMPAIGN_EPISODES {
            assert_eq!(episode.advisor().id(), episode.advisor_id);
        }
        for series in CAMPAIGN_SERIES {
            if let Some(leader_id) = series.reward_leader_id {
                assert_eq!(Leader::of(leader_id).id(), leader_id);
            }
        }
    }

    #[test]
    fn intro_hero_draft_pool_has_four_men_and_four_women() {
        let mut seen = std::collections::BTreeSet::new();
        let mut men = 0usize;
        let mut women = 0usize;
        for &id in INTRO_HERO_DRAFT_POOL {
            assert!(seen.insert(id), "duplicate hero in draft pool: {id}");
            let leader = crate::leaders::Leader::of(id);
            assert_eq!(leader.id(), id, "unknown hero id in draft pool: {id}");
            assert!(leader.is_enabled(), "disabled hero in draft pool: {id}");
            match leader.character().gender {
                Some(crate::geo_entities::Gender::Male) => men += 1,
                Some(crate::geo_entities::Gender::Female) => women += 1,
                other => panic!("unexpected gender {other:?} for {id}"),
            }
        }
        assert_eq!((men, women), (4, 4));
    }
}
