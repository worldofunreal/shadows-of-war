use crate::commerce::owns_leader;
use crate::leaders::Leader;

/// First campaign match launched for new players after the hero draft.
pub const INTRO_EPISODE_ID: &str = "deploy_ffa";

/// Common heroes offered in the intro's match-only opening draft.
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
    /// Legacy server-owned `"tutorial"` receipt exit flow (`boudica` only).
    pub server_owned_tutorial: bool,
}

impl CampaignEpisode {
    pub fn advisor(&self) -> Leader {
        Leader::of(self.advisor_id)
    }

    pub fn has_local_peten_map(&self) -> bool {
        matches!(
            self.id,
            "six_sky_maya_03"
                | "six_sky_maya_04"
                | "six_sky_maya_05"
                | "six_sky_maya_06"
                | "six_sky_maya_07"
                | "six_sky_tikal"
        )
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
    /// Candidate Common heroes offered as a 1-of-N free reward upon completion.
    pub hero_choice_pool: &'static [&'static str],
}

pub const ADVANCED_TACTICS_HERO_CHOICES: &[&str] = &["joan_of_arc", "lakshmibai", "alexander"];

pub const CAMPAIGN_EPISODES: &[CampaignEpisode] = &[
    CampaignEpisode {
        id: "boudica",
        series_id: "boudica",
        prerequisite: None,
        unlock_leader_id: None,
        advisor_id: "boudica",
        featured_hero_slug: None,
        featured_hero_name: None,
        map_id: "eastanglia",
        map_width: 1600,
        map_height: 900,
        title: "Rise of the Iceni",
        subtitle: "Tutorial · Boudica",
        title_key: "lobbies.campaign_boudica_title",
        subtitle_key: "lobbies.campaign_boudica_subtitle",
        marks_intro_completed: true,
        server_owned_tutorial: true,
    },
    CampaignEpisode {
        id: "six_sky_maya_01",
        series_id: "lady_six_sky",
        prerequisite: None,
        unlock_leader_id: None,
        advisor_id: "lady_six_sky",
        featured_hero_slug: Some("kinichil_kab"),
        featured_hero_name: Some("K’inichil Kab"),
        map_id: "peten_clearing",
        map_width: 176,
        map_height: 100,
        title: "Moonlit Arrival",
        subtitle: "Naranjo, Petén · 682–693 CE",
        title_key: "lobbies.campaign_six_sky_maya_01_title",
        subtitle_key: "lobbies.campaign_six_sky_maya_01_subtitle",
        marks_intro_completed: true,
        server_owned_tutorial: false,
    },
    CampaignEpisode {
        id: "six_sky_peten",
        series_id: "lady_six_sky",
        prerequisite: Some("six_sky_maya_01"),
        unlock_leader_id: None,
        advisor_id: "lady_six_sky",
        featured_hero_slug: Some("kahk_tiliw_child_693"),
        featured_hero_name: Some("K’ahk’ Tiliw Chan Chaak · 693"),
        map_id: "peten_relief",
        map_width: 1600,
        map_height: 900,
        title: "A Crown for a Child",
        subtitle: "Naranjo · 688–693 CE",
        title_key: "lobbies.campaign_six_sky_maya_02_title",
        subtitle_key: "lobbies.campaign_six_sky_maya_02_subtitle",
        marks_intro_completed: false,
        server_owned_tutorial: false,
    },
    CampaignEpisode {
        id: "six_sky_tikal",
        series_id: "lady_six_sky",
        prerequisite: Some("six_sky_peten"),
        unlock_leader_id: None,
        advisor_id: "lady_six_sky",
        featured_hero_slug: Some("yikin_chan_kawiil"),
        featured_hero_name: Some("Yik’in Chan K’awiil"),
        map_id: "peten_tikal",
        map_width: 224,
        map_height: 156,
        title: "Tikal: The Last Stand",
        subtitle: "Alternate history · 744 CE",
        title_key: "lobbies.campaign_six_sky_maya_08_title",
        subtitle_key: "lobbies.campaign_six_sky_maya_08_subtitle",
        marks_intro_completed: false,
        server_owned_tutorial: false,
    },
    CampaignEpisode {
        id: "six_sky_modern",
        series_id: "lady_six_sky",
        prerequisite: Some("six_sky_tikal"),
        unlock_leader_id: None,
        advisor_id: "lady_six_sky",
        featured_hero_slug: Some("six_sky"),
        featured_hero_name: Some("Lady Six Sky"),
        map_id: "peten_relief",
        map_width: 1600,
        map_height: 900,
        title: "Across the Water",
        subtitle: "Modern practice · Fleet & air defense",
        title_key: "lobbies.campaign_six_sky_modern_title",
        subtitle_key: "lobbies.campaign_six_sky_modern_subtitle",
        marks_intro_completed: false,
        server_owned_tutorial: false,
    },
    CampaignEpisode {
        id: "six_sky_council",
        series_id: "lady_six_sky",
        prerequisite: Some("six_sky_modern"),
        unlock_leader_id: None,
        advisor_id: "lady_six_sky",
        featured_hero_slug: Some("six_sky"),
        featured_hero_name: Some("Lady Six Sky"),
        map_id: "peten_clearing",
        map_width: 176,
        map_height: 100,
        title: "Give the Council an Order",
        subtitle: "Epilogue · Automation",
        title_key: "lobbies.campaign_six_sky_council_title",
        subtitle_key: "lobbies.campaign_six_sky_council_subtitle",
        marks_intro_completed: false,
        server_owned_tutorial: false,
    },
    CampaignEpisode {
        id: "six_sky_maya_03",
        series_id: "lady_six_sky",
        prerequisite: Some("six_sky_peten"),
        unlock_leader_id: None,
        advisor_id: "lady_six_sky",
        featured_hero_slug: Some("siyaj_kawiil"),
        featured_hero_name: Some("Siyaj K’awiil"),
        map_id: "peten_yellow_rabbit",
        map_width: 224,
        map_height: 156,
        title: "Yellow Rabbit, Two Headlines",
        subtitle: "Naranjo · 695 CE",
        title_key: "lobbies.campaign_six_sky_maya_03_title",
        subtitle_key: "lobbies.campaign_six_sky_maya_03_subtitle",
        marks_intro_completed: false,
        server_owned_tutorial: false,
    },
    CampaignEpisode {
        id: "six_sky_maya_04",
        series_id: "lady_six_sky",
        prerequisite: Some("six_sky_maya_03"),
        unlock_leader_id: None,
        advisor_id: "lady_six_sky",
        featured_hero_slug: Some("six_sky"),
        featured_hero_name: Some("Lady Six Sky"),
        map_id: "peten_komkom",
        map_width: 224,
        map_height: 156,
        title: "Komkom Keeps Receipts",
        subtitle: "Naranjo · 696 CE",
        title_key: "lobbies.campaign_six_sky_maya_04_title",
        subtitle_key: "lobbies.campaign_six_sky_maya_04_subtitle",
        marks_intro_completed: false,
        server_owned_tutorial: false,
    },
    CampaignEpisode {
        id: "six_sky_maya_05",
        series_id: "lady_six_sky",
        prerequisite: Some("six_sky_maya_04"),
        unlock_leader_id: None,
        advisor_id: "lady_six_sky",
        featured_hero_slug: Some("six_sky"),
        featured_hero_name: Some("Lady Six Sky"),
        map_id: "peten_bahlam_jol",
        map_width: 224,
        map_height: 156,
        title: "Bahlam Jol Makes a Point",
        subtitle: "Naranjo · 697 CE",
        title_key: "lobbies.campaign_six_sky_maya_05_title",
        subtitle_key: "lobbies.campaign_six_sky_maya_05_subtitle",
        marks_intro_completed: false,
        server_owned_tutorial: false,
    },
    CampaignEpisode {
        id: "six_sky_maya_06",
        series_id: "lady_six_sky",
        prerequisite: Some("six_sky_maya_05"),
        unlock_leader_id: None,
        advisor_id: "lady_six_sky",
        featured_hero_slug: Some("itzamnaaj_bahlam"),
        featured_hero_name: Some("Itzamnaaj Bahlam"),
        map_id: "peten_ucanal",
        map_width: 224,
        map_height: 156,
        title: "Stela 24 Has a Version",
        subtitle: "Ucanal · 698–702 CE",
        title_key: "lobbies.campaign_six_sky_maya_06_title",
        subtitle_key: "lobbies.campaign_six_sky_maya_06_subtitle",
        marks_intro_completed: false,
        server_owned_tutorial: false,
    },
    CampaignEpisode {
        id: "six_sky_maya_07",
        series_id: "lady_six_sky",
        prerequisite: Some("six_sky_maya_06"),
        unlock_leader_id: None,
        advisor_id: "lady_six_sky",
        featured_hero_slug: Some("kahk_tiliw"),
        featured_hero_name: Some("K’ahk’ Tiliw Chan Chaak"),
        map_id: "peten_dos_pilas",
        map_width: 224,
        map_height: 156,
        title: "The Stones Go Quiet",
        subtitle: "Naranjo · 714–726 CE",
        title_key: "lobbies.campaign_six_sky_maya_07_title",
        subtitle_key: "lobbies.campaign_six_sky_maya_07_subtitle",
        marks_intro_completed: false,
        server_owned_tutorial: false,
    },
    CampaignEpisode {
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
        server_owned_tutorial: false,
    },
    CampaignEpisode {
        id: "deploy_tvt",
        series_id: "deployment_practice",
        prerequisite: Some("deploy_ffa"),
        unlock_leader_id: None,
        advisor_id: "lady_six_sky",
        featured_hero_slug: Some("lady_six_sky"),
        featured_hero_name: Some("Lady Six Sky"),
        map_id: "world",
        map_width: 1600,
        map_height: 800,
        title: "Stand with Your Team",
        subtitle: "Match Practice · Teams 2v2",
        title_key: "lobbies.campaign_deploy_tvt_title",
        subtitle_key: "lobbies.campaign_deploy_tvt_subtitle",
        marks_intro_completed: false,
        server_owned_tutorial: false,
    },
];

pub const CAMPAIGN_SERIES: &[CampaignSeries] = &[
    CampaignSeries {
        id: "lady_six_sky",
        episodes: &[
            "six_sky_maya_01",
            "six_sky_peten",
            "six_sky_tikal",
            "six_sky_modern",
            "six_sky_council",
        ],
        reward_leader_id: Some("lady_six_sky"),
        reward_skin_id: None,
        hero_choice_pool: &[],
    },
    CampaignSeries {
        id: "deployment_practice",
        episodes: &["deploy_ffa", "deploy_tvt"],
        reward_leader_id: None,
        reward_skin_id: None,
        hero_choice_pool: &[],
    },
];

// Episodes are playable only when listed here.
pub const PUBLISHED_EPISODES: &[&str] = &["deploy_ffa"];

fn legacy_tactics_completed(completed: &std::collections::BTreeSet<String>) -> bool {
    (1..=8).all(|index| completed.contains(&format!("six_sky_maya_{index:02}")))
}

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
        episode.prerequisite.is_none_or(|required| {
            completed_episodes.contains(required)
                || (id == "six_sky_maya_03" && completed_episodes.contains("six_sky_maya_02"))
        }) && episode
            .unlock_leader_id
            .is_none_or(|leader| owns_leader(owned_leaders, Leader::of(leader)))
    })
}

pub fn series_completed_count(
    series_id: &str,
    completed_episodes: &std::collections::BTreeSet<String>,
) -> u32 {
    CAMPAIGN_SERIES
        .iter()
        .find(|series| series.id == series_id)
        .map(|series| {
            if series.id == "lady_six_sky" && legacy_tactics_completed(completed_episodes) {
                return series.episodes.len() as u32;
            }
            series
                .episodes
                .iter()
                .filter(|id| completed_episodes.contains(**id))
                .count() as u32
        })
        .unwrap_or(0)
}

/// Completion gate for the onboarding campaign and the Daily / Weekly Ops it unlocks.
pub fn tactics_completed(completed_episodes: &std::collections::BTreeSet<String>) -> bool {
    completed_episodes.contains(INTRO_EPISODE_ID)
        || legacy_tactics_completed(completed_episodes)
        || CAMPAIGN_SERIES
            .iter()
            .find(|series| series.id == "lady_six_sky")
            .is_some_and(|series| {
                series
                    .episodes
                    .iter()
                    .all(|id| completed_episodes.contains(*id))
            })
}

pub fn advanced_tactics_completed(completed_episodes: &std::collections::BTreeSet<String>) -> bool {
    CAMPAIGN_SERIES
        .iter()
        .find(|series| series.id == "advanced_tactics")
        .is_some_and(|series| {
            series
                .episodes
                .iter()
                .all(|id| completed_episodes.contains(*id))
        })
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

pub fn earned_leader(completed_episodes: &std::collections::BTreeSet<String>) -> Option<Leader> {
    if legacy_tactics_completed(completed_episodes) {
        return Some(Leader::of("lady_six_sky"));
    }
    CAMPAIGN_SERIES
        .iter()
        .filter_map(|series| {
            series
                .episodes
                .iter()
                .all(|id| completed_episodes.contains(*id))
                .then_some(series.reward_leader_id)
                .flatten()
        })
        .next()
        .map(Leader::of)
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
    fn six_sky_campaign_requires_manual_play_before_the_council() {
        assert_eq!(INTRO_EPISODE_ID, "deploy_ffa");
        assert!(episode_is_published("deploy_ffa"));
        for id in [
            "boudica",
            "six_sky_maya_01",
            "six_sky_peten",
            "six_sky_tikal",
            "six_sky_modern",
            "six_sky_council",
            "deploy_tvt",
        ] {
            assert!(!episode_is_published(id), "{id} should be unpublished");
        }
        let route = CAMPAIGN_SERIES[0].episodes;
        let empty = std::collections::BTreeSet::new();
        assert_eq!(episode("unknown"), None);
        assert!(access_granted("deploy_ffa", &empty, &empty));
        assert!(!access_granted("unknown", &empty, &empty));
        for (index, &id) in route.iter().enumerate() {
            let completed = route[..index].iter().map(|id| id.to_string()).collect();
            assert!(access_granted(id, &completed, &empty));
            assert!(!tactics_completed(&completed));
            assert_eq!(earned_leader(&completed), None);
            if index > 0 {
                assert!(!access_granted(id, &empty, &empty));
            }
        }
        let intro_only: std::collections::BTreeSet<String> =
            [INTRO_EPISODE_ID.to_string()].into_iter().collect();
        assert!(tactics_completed(&intro_only));

        let completed = route.iter().map(|id| id.to_string()).collect();
        assert!(tactics_completed(&completed));
        assert_eq!(earned_leader(&completed), Some(Leader::of("lady_six_sky")));

        let legacy = (1..=8)
            .map(|index| format!("six_sky_maya_{index:02}"))
            .collect();
        assert!(tactics_completed(&legacy));
        assert_eq!(earned_leader(&legacy), Some(Leader::of("lady_six_sky")));
        assert!(!access_granted("six_sky_council", &legacy, &empty));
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
            for choice_id in series.hero_choice_pool {
                assert_eq!(Leader::of(choice_id).id(), *choice_id);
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
