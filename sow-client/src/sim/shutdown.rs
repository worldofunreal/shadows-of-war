use crate::app::SowApp;

impl SowApp {
    pub(crate) fn handle_sim_shutdown(&mut self) {
        self.sim.engine = None;
        #[cfg(target_arch = "wasm32")]
        {
            self.sim.match_analytics = None;
        }
        self.sim.current_snapshot = None;
        self.ui.railway_render_state.reset();
        self.sim.latest_local_spawn = None;
        self.ui.mover_scene = crate::render::world::movers::MoverScene::new();
        self.ui.reset_combat_feedback();
        self.ui.upgrade_feedback.clear();
        self.ui.transport_target_markers.clear();
        self.ui.transport_target_seen.clear();
        self.ui.transport_target_snapshot_tick = None;
    }
}
