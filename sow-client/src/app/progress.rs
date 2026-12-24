use super::state::SowApp;

impl SowApp {
    // A first-run skip and a win commit the same draft and queue the same
    // one-time campaign receipt. Replay rewards are only requested on a win.
    pub(crate) fn record_campaign_completion(&mut self, campaign: crate::campaign::CampaignId) {
        if campaign.is_intro_tutorial() {
            self.progress.mark_tutorial_completed();
        }
        // The draft is a match choice. Only a first completion awards the starter.
        let drafted = self.sim.config.player_leader;
        if !campaign.is_completed(&self.progress)
            && campaign.episode_id() == sow_data::campaign::INTRO_EPISODE_ID
            && sow_data::campaign::INTRO_HERO_DRAFT_POOL.contains(&drafted.id())
        {
            let id = sow_data::commerce::leader_id(drafted).to_string();
            self.progress.intro_draft_leader = Some(id.clone());
            self.progress.owned_leaders.insert(id);
            self.progress.preferred_leader = Some(drafted);
            self.progress.prefer_random_leader = false;
            // The completion endpoint commits ownership and preference together.
            self.progress.leader_selection_pending = false;
            self.ui
                .app
                .main_menu_state
                .set_selected_leader(drafted, true);
        }
        self.progress.complete_episode(campaign.episode_id());
        self.progress.record_campaign_streak_win();
        self.save_local_progress();
    }

    pub(crate) fn reset_progress_session(&mut self) {
        self.progress_match_recorded = false;
        self.progress_session_defeats = crate::player_progress::SessionDefeats::default();
        self.portal_match_started_at = None;
        self.portal_join_started_at = None;
        self.portal_match_mode = "other";
    }

    pub(crate) fn maybe_record_match_progress(
        &mut self,
        snap: &sow_core::protocol::SimSnapshot,
        winner: Option<u16>,
        winning_team: Option<sow_core::protocol::Team>,
        my_team: Option<sow_core::protocol::Team>,
    ) {
        if self.progress_match_recorded {
            return;
        }
        let my_id = self.sim.my_player_id.unwrap_or(0);
        if my_id == 0 {
            return;
        }

        let Some(me) = snap.players.iter().find(|p| p.id == my_id) else {
            return;
        };
        let eliminated = !me.alive && me.has_spawned;
        let Some(winner_id) = winner.or_else(|| eliminated.then_some(0)) else {
            return;
        };
        self.progress_match_recorded = true;
        let won = if let Some(team) = winning_team {
            my_team == Some(team)
        } else {
            winner_id == my_id
        };
        let outcome = if won {
            "win"
        } else if self.sim.config.is_ffa_placement_mode() {
            "placement"
        } else {
            "loss"
        };
        let duration_bucket = crate::store_portals::duration_bucket(self.portal_match_started_at);
        crate::store_portals::gameplay_stop_match_ended();
        crate::store_portals::track_product_event_with(
            "match_ended_client",
            &serde_json::json!({
                "mode": self.portal_match_mode,
                "outcome": outcome,
                "duration_bucket": duration_bucket,
            }),
        );
        let defeats = self.progress_session_defeats;
        let (kills, deaths, assists) = (me.kills, me.deaths, me.assists);
        // The relay/database own online results.
        if self.progress_account_id.is_some() && !self.net.is_offline {
            self.prepare_match_result(snap.tick.saturating_sub(1));
            log::info!(
                "Server-owned result detected (winner={winner_id}); preparing rewards while the endgame panel remains open"
            );
            return;
        }

        self.progress.record_match_with_kda_for_leader(
            won,
            defeats,
            kills,
            deaths,
            assists,
            self.sim.config.player_leader,
        );
        self.save_local_progress();
        log::info!(
            "Recorded local match progress: won={won}, defeats={defeats:?}, level={}",
            self.progress.level
        );
    }
}
