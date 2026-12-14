use crate::engine::SowEngine;

/// Minimum clear radius (tiles) around a new bot; nations sit farther apart.
const NATION_SPAWN_SPACING: i32 = 24;
const TRIBE_SPAWN_SPACING: i32 = 15;

fn roll_ghost_skin_style(iq: u32, rng: &mut wyrand::WyRand) -> u8 {
    use crate::rng::NextIntExt;

    let (min_chance, max_chance) = match iq {
        60..=99 => (5, 10),
        100..=129 => (10, 15),
        130..=159 => (15, 25),
        _ => (25, 35),
    };
    let chance = rng.next_int(min_chance, max_chance + 1);
    if rng.next_int(0, 100) >= chance {
        return 0;
    }
    rng.next_int(1, 26) as u8
}

fn sample_map_roster(
    preset: Option<&crate::map_file::MapRosterPreset>,
    role: crate::map_file::MapRosterRole,
    map: &crate::map::GameMap,
    count: usize,
    rng: &mut wyrand::WyRand,
) -> Vec<crate::map_file::MapRosterEntry> {
    let Some(preset) = preset else {
        return Vec::new();
    };
    let mut candidates: Vec<usize> = preset
        .entries
        .iter()
        .enumerate()
        .filter_map(|(index, entry)| {
            if !map.is_valid_coord(entry.x as i32, entry.y as i32) {
                return None;
            }
            let tile = map.ref_id(entry.x, entry.y);
            (entry.role == role
                && crate::geo_entities::by_id(&entry.entity_id).is_some()
                && map.terrain[tile].is_land()
                && map.owner_id(entry.x, entry.y) == 0)
                .then_some(index)
        })
        .collect();
    let mut selected = Vec::with_capacity(count.min(candidates.len()));
    for _ in 0..count.min(candidates.len()) {
        let index = (rng.rand() as usize) % candidates.len();
        selected.push(preset.entries[candidates.swap_remove(index)].clone());
    }
    selected
}

pub struct HumanSpawn {
    pub player_id: u16,
    pub name: String,
    pub color: [f32; 3],
    pub team: Option<crate::protocol::Team>,
    pub leader: crate::player::Leader,
    pub skin_style: u8,
    pub is_ai_controlled: bool,
}

impl SowEngine {
    /// Random-match bots. Positions are spread over all land first (nations
    /// farther apart than tribes); each position then takes the free catalog
    /// character of that role whose home is closest. Map rosters keep their
    /// curated character and tile. Humans' heroes are skipped while any other
    /// character is free, and two bots never share a character.
    pub fn spawn_ai(&mut self, nation_count: u32, tribe_count: u32) {
        use crate::geo_entities::Role;
        use wyrand::WyRand;

        let mut rng = WyRand::new(self.state.seed);
        let mut roster_rng = WyRand::new(self.state.seed ^ 0x534f_5752_4f53_5445);
        let active_roster = self
            .state
            .config
            .map_roster_preset
            .as_deref()
            .and_then(|id| self.state.map_rosters.iter().find(|preset| preset.id == id))
            .cloned();
        if self.state.config.map_roster_preset.is_some() && active_roster.is_none() {
            log::error!(
                "spawn_ai: selected map roster {:?} is missing from map '{}'",
                self.state.config.map_roster_preset,
                self.state.config.map_name
            );
        }
        let mut used: std::collections::HashSet<&'static str> = self
            .state
            .players
            .iter()
            .filter(|player| {
                player.player_type == crate::player::PlayerType::Nation
                    && player.leader.is_enabled()
            })
            .map(|player| player.leader.id())
            .collect();

        for (role, count, spacing) in [
            (Role::Nation, nation_count, NATION_SPAWN_SPACING),
            (Role::Tribe, tribe_count, TRIBE_SPAWN_SPACING),
        ] {
            let roster_role = match role {
                Role::Nation => crate::map_file::MapRosterRole::Nation,
                _ => crate::map_file::MapRosterRole::Tribe,
            };
            let roster = sample_map_roster(
                active_roster.as_ref(),
                roster_role,
                &self.state.map,
                count as usize,
                &mut roster_rng,
            );
            let mut spawned = 0u32;
            for entry in &roster {
                let Some(character) = crate::geo_entities::by_id(&entry.entity_id) else {
                    continue;
                };
                if self.spawn_catalog_bot(character, (entry.x, entry.y)) {
                    used.insert(character.id.as_str());
                    spawned += 1;
                }
            }
            while spawned < count {
                let Some(position) = self.find_spaced_spawn(&mut rng, spacing) else {
                    log::error!("spawn_ai: no free land left for {role:?} bots");
                    break;
                };
                if role == Role::Nation {
                    let leader = self.closest_free_bot_hero(position, &used, &mut rng);
                    let Some(leader) = leader else {
                        log::error!("spawn_ai: catalog has no enabled hero left");
                        break;
                    };
                    if !self.spawn_bot_hero(leader, position) {
                        break;
                    }
                    used.insert(leader.id());
                } else {
                    let Some(character) =
                        self.closest_free_character(role, position, &used, &mut rng)
                    else {
                        log::error!("spawn_ai: catalog has no free {role:?} character left");
                        break;
                    };
                    if !self.spawn_catalog_bot(character, position) {
                        break;
                    }
                    used.insert(character.id.as_str());
                }
                spawned += 1;
            }
            log::debug!(
                "spawn_ai: {spawned}/{count} {role:?} bots on '{}'",
                self.state.config.map_name
            );
        }
    }

    fn closest_by_geo<T: Copy>(
        &self,
        candidates: &[T],
        (x, y): (u32, u32),
        rng: &mut wyrand::WyRand,
        entity_of: impl Fn(&T) -> &'static crate::geo_entities::GeoEntity,
    ) -> Option<T> {
        if candidates.is_empty() {
            return None;
        }
        let Some((lat, lon)) = self
            .state
            .geo_bounds
            .map(|bounds| bounds.unproject(x, y, self.state.map.width, self.state.map.height))
        else {
            return Some(candidates[(rng.rand() as usize) % candidates.len()]);
        };
        let distance = |item: &T| {
            let character = entity_of(item);
            let (Some(clat), Some(clon)) = (character.lat, character.lon) else {
                return f64::MAX;
            };
            let dlat = clat as f64 - lat;
            let dlon = (clon as f64 - lon).abs();
            let dlon = dlon.min(360.0 - dlon);
            dlat * dlat + dlon * dlon
        };
        candidates
            .iter()
            .copied()
            .min_by(|a, b| distance(a).total_cmp(&distance(b)))
    }

    /// Closest free character of `role` to a map tile, by home coordinates.
    /// Maps without real geography pick at random. Basic f64 ops only (lockstep-safe).
    pub(crate) fn closest_free_character(
        &self,
        role: crate::geo_entities::Role,
        position: (u32, u32),
        used: &std::collections::HashSet<&'static str>,
        rng: &mut wyrand::WyRand,
    ) -> Option<&'static crate::geo_entities::GeoEntity> {
        let free: Vec<_> = crate::geo_entities::bots(role)
            .filter(|character| !used.contains(character.id.as_str()))
            .collect();
        self.closest_by_geo(&free, position, rng, |character| *character)
    }

    /// Closest unused playable Hero (`Leader::all()`) to a map tile for Bot Hero spawns.
    /// Avoids duplicating human/ghost heroes first; wraps around only when requested
    /// count + existing players exceeds the hero catalog.
    fn closest_free_bot_hero(
        &self,
        position: (u32, u32),
        used: &std::collections::HashSet<&'static str>,
        rng: &mut wyrand::WyRand,
    ) -> Option<crate::player::Leader> {
        let unused: Vec<_> = crate::player::Leader::all()
            .filter(|leader| {
                !used.contains(leader.id())
                    && !self.state.players.iter().any(|player| {
                        player.player_type == crate::player::PlayerType::Human
                            && player.leader == *leader
                    })
            })
            .collect();
        if !unused.is_empty() {
            return self.closest_by_geo(&unused, position, rng, |leader| leader.character());
        }
        let all: Vec<_> = crate::player::Leader::all().collect();
        self.closest_by_geo(&all, position, rng, |leader| leader.character())
    }

    /// Assign the player's chosen Hero Draft leader to a prewarmed tutorial match
    /// before the player spawns (tick 0, paused). Swaps any AI bot that happened
    /// to spawn with the same leader so there is never a duplicate hero on the map.
    pub fn assign_intro_draft_leader(
        &mut self,
        player_id: u16,
        leader: crate::player::Leader,
    ) {
        self.state.config.player_leader = leader;
        let colliding_bot_id = self
            .state
            .players
            .iter()
            .find(|player| player.id != player_id && player.leader == leader)
            .map(|player| player.id);

        if let Some(bot_id) = colliding_bot_id {
            let used: std::collections::HashSet<&'static str> = self
                .state
                .players
                .iter()
                .map(|player| player.leader.id())
                .chain(std::iter::once(leader.id()))
                .collect();
            if let Some(replacement) = crate::player::Leader::all_known()
                .find(|candidate| candidate.is_enabled() && !used.contains(candidate.id()))
                && let Some(bot) = self.state.players.iter_mut().find(|player| player.id == bot_id)
            {
                bot.leader = replacement;
                bot.name = replacement.display_name().to_string();
                bot.realm = Some(replacement.character().entity.clone());
            }
        }

        if let Some(human) = self.state.players.iter_mut().find(|player| player.id == player_id) {
            human.leader = leader;
            human.name = leader.display_name().to_string();
        }
    }

    fn spawn_bot_hero(&mut self, leader: crate::player::Leader, position: (u32, u32)) -> bool {
        self.spawn_ai_entity(
            leader.display_name().to_string(),
            leader.character(),
            Some(leader),
            true,
            position,
        )
    }

    fn spawn_catalog_bot(
        &mut self,
        character: &'static crate::geo_entities::GeoEntity,
        position: (u32, u32),
    ) -> bool {
        let hero_leader = character.hero.as_ref().and_then(|_| {
            crate::player::Leader::all_known().find(|leader| leader.id() == character.id)
        });
        let is_nation =
            character.role == crate::geo_entities::Role::Nation || hero_leader.is_some();
        self.spawn_ai_entity(
            character.name.clone(),
            character,
            hero_leader,
            is_nation,
            position,
        )
    }

    fn spawn_ai_entity(
        &mut self,
        name: String,
        character: &'static crate::geo_entities::GeoEntity,
        leader_override: Option<crate::player::Leader>,
        is_nation: bool,
        (x, y): (u32, u32),
    ) -> bool {
        use crate::player::Player;
        let Some(bot_id) = self.state.next_free_player_id() else {
            log::error!("spawn_ai: player ID space exhausted");
            return false;
        };
        let Some((sx, sy)) = self.nearest_free_land(x, y) else {
            return false;
        };
        let config = self.state.config.clone();
        let color = if is_nation {
            let Some(color) = crate::player::next_nation_palette_color(&self.state.players) else {
                log::error!("spawn_ai: Nation color palette is exhausted");
                return false;
            };
            color
        } else {
            [0.5; 3]
        };
        let mut player = if is_nation {
            let mut player = Player::new_nation(bot_id, name, color, &config);
            let mut iq_rng = wyrand::WyRand::new(
                self.state
                    .seed
                    .wrapping_add(bot_id as u64)
                    .wrapping_add(0x1A710),
            );
            player.iq = crate::intent::nation::profile::roll_ai_iq(&config, &mut iq_rng);
            if let Some(leader) = leader_override {
                player.leader = leader;
            }
            // Bot Heroes form the opposing team in co-op.
            if crate::game_config::is_coop_game_mode(&config.game_mode) {
                player.team = Some(crate::protocol::Team::BLUE);
            }
            player
        } else {
            Player::new_bot(bot_id, name, color, &config)
        };
        player.realm = Some(character.entity.clone());
        self.state.spawn_player(player, sx, sy);
        // Playable Hero spritesheets resolve automatically via `Player::leader`;
        // legacy non-hero bots still use `campaign_avatars`.
        if leader_override.is_none()
            && let Some(avatar) = &character.avatar
        {
            self.campaign_avatars.insert(bot_id, avatar.clone());
        }
        true
    }

    pub fn spawn_human(&mut self, spawn: HumanSpawn) {
        let HumanSpawn {
            player_id,
            name,
            color,
            team,
            leader,
            skin_style,
            is_ai_controlled,
        } = spawn;
        use crate::player::Player;
        use wyrand::WyRand;

        // Use a different seed offset for human to avoid clashing exactly with bots
        let mut rng = WyRand::new(self.state.seed.wrapping_add(player_id as u64));
        let config = self.state.config.clone();
        let color = config.campaign_player_color.unwrap_or(color);

        // Ghost (is_ai_controlled) Humans draw their IQ like nations do. Deterministic per
        // (seed, player_id) → lockstep-safe across clients.
        let ghost_iq: Option<u32> = is_ai_controlled.then(|| {
            let mut iq_rng = WyRand::new(
                self.state
                    .seed
                    .wrapping_add(player_id as u64)
                    .wrapping_add(0xA11CE),
            );
            crate::intent::nation::profile::roll_ghost_iq(&config, &mut iq_rng)
        });
        let ghost_skin_style = match (ghost_iq, skin_style) {
            (Some(iq), 0) => {
                let mut skin_rng = WyRand::new(
                    self.state
                        .seed
                        .wrapping_add(player_id as u64)
                        .wrapping_add(0x534B_494E),
                );
                roll_ghost_skin_style(iq, &mut skin_rng)
            }
            (_, style) => style,
        };

        // Campaign: place the human at a fixed homeland tile (auto-spawn, no picker).
        if let Some((tx, ty)) = config.player_spawn {
            if let Some((sx, sy)) = self.nearest_free_land(tx, ty) {
                let mut player = Player::new_human(player_id, name, color, &config);
                player.team = team;
                player.leader = leader;
                player.skin_style = ghost_skin_style;
                player.is_ai_controlled = is_ai_controlled;
                if let Some(iq) = ghost_iq {
                    player.iq = iq;
                }
                if config.tutorial && !is_ai_controlled {
                    let streak_mult = match config.campaign_streak_tier {
                        1 => 1.15,
                        2 => 1.25,
                        tier if tier >= 3 => 1.35,
                        _ => 1.0,
                    };
                    let revive_mult = if config.campaign_revive_boost {
                        1.50
                    } else {
                        1.0
                    };
                    player.troops = (player.troops * streak_mult * revive_mult).round();
                    player.troops_received = player.troops.max(0.0);
                    let bonus_gold = match config.campaign_streak_tier {
                        1 => 100.0,
                        2 => 150.0,
                        tier if tier >= 3 => 250.0,
                        _ => 0.0,
                    } + if config.campaign_revive_boost {
                        150.0
                    } else {
                        0.0
                    };
                    player.gold += bonus_gold;
                }
                self.state.spawn_player(player, sx, sy);
                if config.tutorial && config.campaign_council_enabled && !is_ai_controlled {
                    self.eras.players.insert(
                        player_id,
                        crate::era::PlayerEraCards::for_campaign_practice(),
                    );
                }
                if config.tutorial && !is_ai_controlled && config.campaign_streak_tier >= 2 {
                    use crate::game::BuildingKind;
                    let mut prebuilt = vec![(BuildingKind::City, 1)];
                    if config.campaign_streak_tier >= 3 {
                        prebuilt.push((BuildingKind::Tower, 1));
                    }
                    self.place_prebuilt_structures(player_id, sx, sy, &prebuilt);
                    if config.campaign_streak_tier >= 3 {
                        self.state
                            .announce_leader_ability(player_id, Some((sx, sy)));
                    }
                }
                log::debug!("spawn_human: scripted at ({},{})", sx, sy);
                return;
            }
            log::warn!("spawn_human: no land near scripted spawn ({},{})", tx, ty);
        }

        if !config.random_spawn {
            let mut player = Player::new_human(player_id, name, color, &config);
            player.team = team;
            player.leader = leader;
            player.skin_style = ghost_skin_style;
            player.is_ai_controlled = is_ai_controlled;
            if let Some(iq) = ghost_iq {
                player.iq = iq;
            }
            self.state.register_player(player);
            if config.tutorial && config.campaign_council_enabled && !is_ai_controlled {
                self.eras.players.insert(
                    player_id,
                    crate::era::PlayerEraCards::for_deploy_ffa_practice(),
                );
            }
            return;
        }

        let spawn_point = self
            .filler_spawn_point(&mut rng, team.as_ref(), is_ai_controlled)
            .or_else(|| match team.as_ref() {
                Some(t) => self.team_member_spawn(&mut rng, t),
                None => self.find_valid_spawn(&mut rng),
            });

        if let Some((sx, sy)) = spawn_point {
            let mut player = Player::new_human(player_id, name, color, &config);
            player.team = team;
            player.leader = leader;
            player.skin_style = ghost_skin_style;
            player.is_ai_controlled = is_ai_controlled;
            if let Some(iq) = ghost_iq {
                player.iq = iq;
            }
            self.state.spawn_player(player, sx, sy);
        } else {
            log::warn!("Failed to spawn Human {} - no room!", player_id);
        }
    }

    pub(crate) fn find_valid_spawn(&self, rng: &mut wyrand::WyRand) -> Option<(u32, u32)> {
        self.find_spaced_spawn(rng, TRIBE_SPAWN_SPACING)
    }

    /// Random land tile with no owner within `spacing` tiles; the radius
    /// shrinks (2/3, 1/3, 0) as attempts run out so crowded maps still fill.
    pub(crate) fn find_spaced_spawn(
        &self,
        rng: &mut wyrand::WyRand,
        spacing: i32,
    ) -> Option<(u32, u32)> {
        use crate::rng::NextIntExt;
        let mut tries = 0;

        while tries < 1000 {
            let sx = rng.next_int(0, self.state.map.width as i32) as u32;
            let sy = rng.next_int(0, self.state.map.height as i32) as u32;

            if self.state.map.terrain[self.state.map.ref_id(sx, sy)].is_water() {
                tries += 1;
                continue;
            }

            let dist: i32 = if tries < 300 {
                spacing
            } else if tries < 600 {
                spacing * 2 / 3
            } else if tries < 900 {
                spacing / 3
            } else {
                0
            };

            let mut valid = true;

            for dy in -dist..=dist {
                for dx in -dist..=dist {
                    let nx = sx as i32 + dx;
                    let ny = sy as i32 + dy;
                    if self.state.map.is_valid_coord(nx, ny)
                        && self.state.map.owner_id(nx as u32, ny as u32) != 0
                    {
                        valid = false;
                        break;
                    }
                }
                if !valid {
                    break;
                }
            }
            if valid {
                return Some((sx, sy));
            }
            tries += 1;
        }

        // Absolute fallback: scan the map for any land tile (preferably unowned)
        let mut first_land = None;
        for y in 0..self.state.map.height {
            for x in 0..self.state.map.width {
                if self.state.map.terrain[self.state.map.ref_id(x, y)].is_land() {
                    if self.state.map.owner_id(x, y) == 0 {
                        return Some((x, y));
                    }
                    if first_land.is_none() {
                        first_land = Some((x, y));
                    }
                }
            }
        }
        if let Some(pos) = first_land {
            return Some(pos);
        }

        // Extreme fallback: scan the map for any unowned tile
        for y in 0..self.state.map.height {
            for x in 0..self.state.map.width {
                if self.state.map.owner_id(x, y) == 0 {
                    return Some((x, y));
                }
            }
        }

        None
    }

    /// Gives each configured campaign role to the real opponent whose home is nearest the
    /// human's, so a tutorial can teach diplomacy and combat wherever the player deployed.
    pub(crate) fn bind_campaign_factions(&mut self) {
        let roles = self.state.config.campaign_bound_factions.clone();
        let Some((hx, hy)) = self
            .state
            .players
            .iter()
            .find(|player| {
                player.player_type == crate::player::PlayerType::Human && !player.is_ai_controlled
            })
            .and_then(|player| player.home)
        else {
            return;
        };
        for role in roles {
            let Some(id) = self
                .state
                .players
                .iter()
                .filter(|player| {
                    player.alive
                        && player.has_spawned
                        && player.player_type != crate::player::PlayerType::Human
                        && role.player_type.is_none_or(|kind| player.player_type == kind)
                        && !self.campaign_faction_ids.contains_key(&player.id)
                })
                .filter_map(|player| {
                    let (x, y) = player.home?;
                    let (dx, dy) = (i64::from(x) - i64::from(hx), i64::from(y) - i64::from(hy));
                    Some((dx * dx + dy * dy, player.id))
                })
                .min()
                .map(|(_, id)| id)
            else {
                log::warn!("bind_campaign_factions: no opponent for '{}'", role.faction_id);
                continue;
            };
            self.campaign_faction_ids.insert(id, role.faction_id.clone());
            if let Some((tiles, troops)) = self
                .state
                .player(id)
                .map(|player| (player.tile_count, player.troops))
            {
                self.campaign_starting_tile_counts.insert(id, tiles);
                self.campaign_starting_troops.insert(id, troops);
            }
            self.campaign_relations.insert(id, role.relation);
            if let Some(team) = role.team
                && let Some(player) = self.state.player_mut(id)
            {
                player.team = Some(team);
            }
            if let Some(can_attack) = role.can_attack_player {
                self.campaign_can_attack_player.insert(id, can_attack);
            }
            if let Some(can_request) = role.can_request_alliance {
                self.campaign_can_request_alliance.insert(id, can_request);
            }
            if role.accepts_alliance_requests {
                self.campaign_accepts_alliance_requests_ids.insert(id);
            }
            if let Some(gold) = role.gold_loot_override.filter(|gold| *gold <= 1_000_000) {
                self.campaign_gold_loot_override.insert(id, gold);
            }
        }
    }

    pub fn spawn_scripted(&mut self) {
        use crate::player::Player;
        let spawns = self.state.config.scripted_spawns.clone();
        if spawns.is_empty() {
            return;
        }
        let config = self.state.config.clone();
        let human_id = self
            .state
            .players
            .iter()
            .find(|player| player.player_type == crate::player::PlayerType::Human)
            .map(|player| player.id);
        let mut placed = 0;
        for s in &spawns {
            let Some(bot_id) = self.state.next_free_player_id() else {
                log::error!("spawn_scripted: player ID space exhausted");
                break;
            };
            let Some((sx, sy)) = self.nearest_free_land(s.x, s.y) else {
                log::warn!(
                    "spawn_scripted: no land near '{}' ({},{})",
                    s.name,
                    s.x,
                    s.y
                );
                continue;
            };
            let mut player = match s.player_type {
                Some(crate::player::PlayerType::Nation) => {
                    let mut nation = Player::new_nation(bot_id, s.name.clone(), s.color, &config);
                    if crate::game_config::is_coop_game_mode(&config.game_mode) && s.team.is_none()
                    {
                        nation.team = Some(crate::protocol::Team::BLUE);
                    }
                    nation
                }
                Some(crate::player::PlayerType::Human) => {
                    let mut human = Player::new_human(bot_id, s.name.clone(), s.color, &config);
                    human.is_ai_controlled = true;
                    human
                }
                Some(crate::player::PlayerType::Bot) | None => {
                    Player::new_bot(bot_id, s.name.clone(), s.color, &config)
                }
            };
            if s.team.is_some() {
                player.team = s.team;
            }
            player.leader = s.leader;
            if let Some(t) = s.troops {
                player.troops = t;
                player.troops_received = t.max(0.0);
            }
            if let Some(iq) = s.iq {
                player.iq = iq;
            }
            self.state.spawn_player(player, sx, sy);
            if let Some(avatar) = &s.campaign_avatar {
                self.campaign_avatars.insert(bot_id, avatar.clone());
            }
            if let Some(interval) = s.campaign_support_interval_seconds {
                self.campaign_support_intervals.insert(bot_id, interval);
            }
            if let Some(gold) = s.campaign_gold_loot_bonus.filter(|gold| *gold <= 1_000_000) {
                self.campaign_gold_loot_bonus.insert(bot_id, gold);
            }
            if let Some(gold) = s
                .campaign_gold_loot_override
                .filter(|gold| *gold <= 1_000_000)
            {
                self.campaign_gold_loot_override.insert(bot_id, gold);
            }
            if let Some(troops) = s
                .campaign_troop_loot_bonus
                .filter(|troops| *troops <= 1_000_000)
            {
                self.campaign_troop_loot_bonus.insert(bot_id, troops);
            }
            if !s.prebuilt_buildings.is_empty() {
                self.place_prebuilt_structures(bot_id, sx, sy, &s.prebuilt_buildings);
            }
            if let Some(group) = &s.campaign_alliance_group {
                self.campaign_alliance_groups.insert(bot_id, group.clone());
            }
            if let Some(faction_id) = &s.campaign_faction_id {
                self.campaign_faction_ids.insert(bot_id, faction_id.clone());
            }
            if let Some(can_request) = s.campaign_can_request_alliance {
                self.campaign_can_request_alliance
                    .insert(bot_id, can_request);
            }
            if let Some(can_attack_player) = s.campaign_can_attack_player {
                self.campaign_can_attack_player
                    .insert(bot_id, can_attack_player);
            }
            if s.campaign_assault_force {
                self.campaign_assault_force_ids.insert(bot_id);
            }
            if s.campaign_hold_structures_until_contact {
                self.campaign_structure_hold_ids.insert(bot_id);
            }
            if s.campaign_accepts_alliance_requests {
                self.campaign_accepts_alliance_requests_ids.insert(bot_id);
            }
            if let Some(relation) = s.campaign_relation {
                self.campaign_relations.insert(bot_id, relation);
                if relation == crate::protocol::CampaignRelation::Allied
                    && let Some(human_id) = human_id
                {
                    if let Some(human) = self.state.player_mut(human_id) {
                        human.alliances.push(bot_id);
                    }
                    if let Some(ally) = self.state.player_mut(bot_id) {
                        ally.alliances.push(human_id);
                    }
                }
            }
            placed += 1;
            log::debug!(
                "spawn_scripted: [{}] '{}' team={:?} at ({},{})",
                bot_id,
                s.name,
                s.team,
                sx,
                sy
            );
        }
        log::info!("spawn_scripted: placed {}/{}", placed, spawns.len());
    }

    /// OF teamSpawnArea parity (GameImpl.ts:960): each team owns one zone of
    /// the map and every member spawns inside it. Zones are cut once per match.
    pub fn team_spawn_area(&self, team: &crate::protocol::Team) -> (u32, u32, u32, u32) {
        let map = &self.state.map;
        self.team_zone_cache
            .get_or_init(|| {
                Self::team_zones(
                    map.width,
                    map.height,
                    self.state.config.team_count,
                    |x, y| map.terrain[map.ref_id(x, y)].is_land(),
                )
            })
            .get(team.index())
            .copied()
            .unwrap_or((0, 0, 0, 0))
    }

    /// Whether `(x, y)` lies inside an `(x, y, width, height)` area.
    fn in_area((ax, ay, aw, ah): (u32, u32, u32, u32), x: u32, y: u32) -> bool {
        x >= ax && x < ax + aw && y >= ay && y < ay + ah
    }

    /// The zone `pid`'s team deploys into. `None` when matches do not zone
    /// teams (one team, co-op) or the player has no team.
    pub fn player_spawn_zone(&self, pid: u16) -> Option<(u32, u32, u32, u32)> {
        let team = self.state.player(pid)?.team?;
        self.zones_teams().then(|| self.team_spawn_area(&team))
    }

    /// Where a human's spawn lands: the clicked tile when it is free land in the
    /// player's zone and clear of other homes, else the nearest such tile. Clicks
    /// outside the zone land in it. Matches without zones only need free land.
    pub(crate) fn human_spawn_spot(&self, pid: u16, x: u32, y: u32) -> Option<(u32, u32)> {
        let zone = self.player_spawn_zone(pid);
        let ok = |ux: u32, uy: u32| {
            // Own tiles count as free: the spawn clears them before placing.
            let owner = self.state.map.owner_id(ux, uy);
            zone.is_none_or(|area| Self::in_area(area, ux, uy))
                && (owner == 0 || owner == pid)
                && self.land_at(ux, uy)
                && (zone.is_none() || self.home_clear_except(Some(pid), ux, uy))
        };
        let reach = self.state.map.width.max(self.state.map.height);
        self.nearest_tile(x, y, reach, ok)
    }

    fn land_at(&self, x: u32, y: u32) -> bool {
        self.state.map.terrain[self.state.map.ref_id(x, y)].is_land()
    }

    /// Spawn zones `(x, y, width, height)` for `team_count` teams. A rectangle
    /// that holds n teams is cut across its longer side into parts for n / 2
    /// teams and the rest, at the line that splits its land in that ratio, so
    /// a team whose slice is mostly sea still gets its share of land. Two teams
    /// keep the original left and right halves.
    pub(crate) fn team_zones(
        width: u32,
        height: u32,
        team_count: u8,
        land: impl Fn(u32, u32) -> bool,
    ) -> Vec<(u32, u32, u32, u32)> {
        let team_count = team_count.clamp(1, crate::protocol::Team::MAX_TEAMS);
        if team_count == 2 {
            let half = width / 2;
            return vec![(0, 0, half, height), (half, 0, width - half, height)];
        }
        let mut zones = Vec::with_capacity(usize::from(team_count));
        Self::split_zone(
            (0, 0, width, height),
            usize::from(team_count),
            &land,
            &mut zones,
        );
        zones
    }

    fn split_zone<F: Fn(u32, u32) -> bool>(
        zone: (u32, u32, u32, u32),
        teams: usize,
        land: &F,
        out: &mut Vec<(u32, u32, u32, u32)>,
    ) {
        if teams <= 1 {
            out.push(zone);
            return;
        }
        let (x, y, w, h) = zone;
        let near = teams / 2;
        let len = if w >= h { w } else { h };
        // Land per line across the cut axis, one row-major pass.
        let mut lines = vec![0u64; len as usize];
        for yy in y..y + h {
            for xx in x..x + w {
                if land(xx, yy) {
                    lines[if w >= h { xx - x } else { yy - y } as usize] += 1;
                }
            }
        }
        let total: u64 = lines.iter().sum();
        let cut = if total == 0 {
            (u64::from(len) * near as u64 / teams as u64) as u32
        } else {
            let target = total * near as u64 / teams as u64;
            let (mut acc, mut cut) = (0, 0);
            while cut < len && acc < target {
                acc += lines[cut as usize];
                cut += 1;
            }
            cut
        }
        .clamp(1, len.saturating_sub(1).max(1));
        let (first, second) = if w >= h {
            ((x, y, cut, h), (x + cut, y, w - cut, h))
        } else {
            ((x, y, w, cut), (x, y + cut, w, h - cut))
        };
        Self::split_zone(first, near, land, out);
        Self::split_zone(second, teams - near, land, out);
    }

    /// Ticks between one ghost's deploy checks; each ghost has its own phase.
    pub(crate) const DEPLOY_CHECK_TICKS: u64 = 10;
    /// Ghosts hold still for the last ticks of the deploy window.
    const DEPLOY_SETTLE_TICKS: u64 = 20;
    /// A reactive ghost reacts to another player's home this close.
    const REACT_RADIUS: u64 = 40;

    /// Matches whose teams own zones: two or more teams, outside co-op.
    fn zones_teams(&self) -> bool {
        let config = &self.state.config;
        config.team_count >= 2 && !crate::game_config::is_coop_game_mode(&config.game_mode)
    }

    /// Where a team member lands: a random free spot anywhere in its team's
    /// zone, so the team spreads over its whole side. Then a ring near the
    /// team, or anywhere.
    pub(crate) fn team_member_spawn(
        &self,
        rng: &mut wyrand::WyRand,
        team: &crate::protocol::Team,
    ) -> Option<(u32, u32)> {
        self.find_spawn_in_area(rng, self.team_spawn_area(team))
            .or_else(|| {
                self.team_anchor(team)
                    .and_then(|(cx, cy)| self.find_valid_spawn_near(rng, cx, cy, 12, 36, None))
            })
            .or_else(|| self.find_valid_spawn(rng))
    }

    /// Deploy-phase ghosts are not all alike. Each match draws its mix in
    /// ranges (35–50% quiet, 25–35% reactive, the rest restless) and each ghost
    /// rolls its own temperament, so a small match can land anywhere around it.
    /// Quiet ghosts stay put. Reactive ones move off, after a random beat, when
    /// another player's home sits within `REACT_RADIUS`. Restless ones hop now
    /// and then, which can set reactive neighbours off. Hops go 20–80 tiles and
    /// stay in the ghost's zone. All from (seed, pid, tick): every client makes
    /// the same moves.
    pub(crate) fn ghost_deploy_moves(&mut self, now: u64, end_tick: u64) {
        use crate::rng::NextIntExt;
        use wyrand::WyRand;
        if self.state.config.ranked_1v1 || now + Self::DEPLOY_SETTLE_TICKS >= end_tick {
            return;
        }
        let seed = self.state.seed;
        let mut mix = WyRand::new(seed.wrapping_add(0xDE_9107));
        let quiet = mix.next_int(35, 51);
        let reactive = quiet + mix.next_int(25, 36);
        let due: Vec<(u16, (u32, u32))> = self
            .state
            .players
            .iter()
            .filter(|p| {
                p.is_ai_controlled
                    && p.tile_count > 0
                    && (now + u64::from(p.id)) % Self::DEPLOY_CHECK_TICKS == 0
            })
            .filter_map(|p| p.home.map(|home| (p.id, home)))
            .collect();
        for (pid, (hx, hy)) in due {
            // pid is spread by a large odd factor: with a plain `pid + now`, every
            // ghost's check tick gives the same sum and they would all roll alike.
            let ghost = seed.wrapping_add(u64::from(pid).wrapping_mul(0x9E37_79B9_7F4A_7C15));
            let roll = WyRand::new(ghost.wrapping_add(0x7E3B)).next_int(0, 100);
            let mut rng = WyRand::new(ghost.wrapping_add(now));
            let moves = if roll < quiet {
                false
            } else if roll < reactive {
                self.home_crowded(pid, hx, hy) && rng.chance(2)
            } else {
                rng.chance(3)
            };
            if !moves {
                continue;
            }
            let zone = self.player_spawn_zone(pid);
            if let Some((x, y)) = self.find_valid_spawn_near(&mut rng, hx, hy, 20, 80, zone) {
                self.state.clear_player_tiles(pid);
                self.state.place_spawn(pid, x, y);
            }
        }
    }

    /// Whether another player (human or ghost) has a home within
    /// `REACT_RADIUS` of `(x, y)`.
    fn home_crowded(&self, pid: u16, x: u32, y: u32) -> bool {
        self.state.players.iter().any(|p| {
            if p.id == pid || p.tile_count == 0 || !p.is_human() {
                return false;
            }
            let n = p.tile_count as u64;
            let (px, py) = (p.sum_x / n, p.sum_y / n);
            px.abs_diff(u64::from(x)).pow(2) + py.abs_diff(u64::from(y)).pow(2)
                <= Self::REACT_RADIUS.pow(2)
        })
    }

    /// Sample free land inside a team's area, keeping the member floor to
    /// every other home. If the floor can't be met the area still wins —
    /// floor is waived and any free land in the zone is taken. Zone cohesion
    /// outranks spacing; spacing never pushes a member out of its zone.
    pub(crate) fn find_spawn_in_area(
        &self,
        rng: &mut wyrand::WyRand,
        area: (u32, u32, u32, u32),
    ) -> Option<(u32, u32)> {
        use crate::rng::NextIntExt;
        let (ax, ay, aw, ah) = area;
        let sample = |rng: &mut wyrand::WyRand| -> Option<(u32, u32)> {
            if aw == 0 || ah == 0 {
                return None;
            }
            let nx = ax + rng.next_int(0, aw as i32) as u32;
            let ny = ay + rng.next_int(0, ah as i32) as u32;
            let ux = nx.min(ax + aw - 1);
            let uy = ny.min(ay + ah - 1);
            if self.state.map.owner_id(ux, uy) != 0
                || !self.state.map.terrain[self.state.map.ref_id(ux, uy)].is_land()
            {
                None
            } else {
                Some((ux, uy))
            }
        };
        for _ in 0..300 {
            if let Some((ux, uy)) = sample(rng)
                && self.home_clear(ux, uy)
            {
                return Some((ux, uy));
            }
        }
        for _ in 0..300 {
            if let Some(free) = sample(rng) {
                return Some(free);
            }
        }
        None
    }

    /// Closest tile to `(cx, cy)` that passes `ok`, searched in square rings out
    /// to `reach`. Integer distances in a fixed scan order, so every client picks
    /// the same tile (no trig rounding); on a tie the first tile scanned wins.
    fn nearest_tile(
        &self,
        cx: u32,
        cy: u32,
        reach: u32,
        ok: impl Fn(u32, u32) -> bool,
    ) -> Option<(u32, u32)> {
        let (w, h) = (
            i64::from(self.state.map.width),
            i64::from(self.state.map.height),
        );
        let (cx, cy) = (i64::from(cx), i64::from(cy));
        let mut best: Option<(i64, u32, u32)> = None;
        for r in 0..=i64::from(reach) {
            // Ring r is at least r tiles away, so nothing past it can beat `best`.
            if best.is_some_and(|(d2, ..)| d2 < r * r) {
                break;
            }
            for dy in -r..=r {
                // Top and bottom rows are whole; the rows between only touch the ends.
                let step = if dy.abs() == r { 1 } else { 2 * r };
                let mut dx = -r;
                while dx <= r {
                    let (nx, ny) = (cx + dx, cy + dy);
                    if (0..w).contains(&nx) && (0..h).contains(&ny) && ok(nx as u32, ny as u32) {
                        let d2 = dx * dx + dy * dy;
                        if best.is_none_or(|(b, ..)| d2 < b) {
                            best = Some((d2, nx as u32, ny as u32));
                        }
                    }
                    dx += step;
                }
            }
        }
        best.map(|(_, x, y)| (x, y))
    }

    /// Member floor: ≥14 tiles between any two homes ("cerca sí, encimados
    /// no", widened after the Aug 27 follow-up screenshot — first cut was an
    /// 8-tile floor and blobs still rendered stacked).
    pub(crate) fn home_clear(&self, ux: u32, uy: u32) -> bool {
        self.home_clear_except(None, ux, uy)
    }

    /// `home_clear`, ignoring the home of `except` (a player moving its spawn).
    pub(crate) fn home_clear_except(&self, except: Option<u16>, ux: u32, uy: u32) -> bool {
        const MEMBER_FLOOR_SQ: f64 = 196.0;
        self.state.players.iter().all(|p| {
            if p.tile_count == 0 || Some(p.id) == except {
                return true;
            }
            let hx = p.sum_x as f64 / p.tile_count as f64;
            let hy = p.sum_y as f64 / p.tile_count as f64;
            let (dx, dy) = (hx - ux as f64, hy - uy as f64);
            dx * dx + dy * dy >= MEMBER_FLOOR_SQ
        })
    }

    /// OpenFront teamSpawnArea fallback: same-team members cluster around
    /// their first spawned member instead of scattering across the map. With
    /// `area`, only land inside it counts, so a band beside a zone edge still
    /// finds in-zone land.
    pub(crate) fn find_valid_spawn_near(
        &self,
        rng: &mut wyrand::WyRand,
        cx: u32,
        cy: u32,
        min_d: i32,
        max_d: i32,
        area: Option<(u32, u32, u32, u32)>,
    ) -> Option<(u32, u32)> {
        use crate::rng::NextIntExt;
        let max_d = max_d.max(min_d + 1);
        for _ in 0..200 {
            // Integer offsets in the ring: no trig, so every client agrees.
            let (dx, dy) = (
                rng.next_int(-max_d, max_d + 1),
                rng.next_int(-max_d, max_d + 1),
            );
            if !(min_d * min_d..=max_d * max_d).contains(&(dx * dx + dy * dy)) {
                continue;
            }
            let (nx, ny) = (cx as i32 + dx, cy as i32 + dy);
            if !self.state.map.is_valid_coord(nx, ny) {
                continue;
            }
            let (ux, uy) = (nx as u32, ny as u32);
            if area.is_some_and(|a| !Self::in_area(a, ux, uy)) {
                continue;
            }
            if self.state.map.owner_id(ux, uy) != 0
                || !self.state.map.terrain[self.state.map.ref_id(ux, uy)].is_land()
            {
                continue;
            }
            if self.home_clear(ux, uy) {
                return Some((ux, uy));
            }
        }
        None
    }

    /// Centroid of a team's placed members (`humans_only`: just its real players).
    fn members_centroid(
        &self,
        team: &crate::protocol::Team,
        humans_only: bool,
    ) -> Option<(u32, u32)> {
        let mut sum = (0u64, 0u64, 0u64);
        for p in &self.state.players {
            if p.team.as_ref() == Some(team)
                && p.tile_count > 0
                && !(humans_only && p.is_ai_controlled)
            {
                sum.0 += p.sum_x;
                sum.1 += p.sum_y;
                sum.2 += p.tile_count as u64;
            }
        }
        if sum.2 == 0 {
            return None;
        }
        Some(((sum.0 / sum.2) as u32, (sum.1 / sum.2) as u32))
    }

    /// Centroid of an already-placed team (first member spawns randomly and
    /// becomes the anchor; everyone else rings around it).
    pub fn team_centroid(&self, team: &crate::protocol::Team) -> Option<(u32, u32)> {
        self.members_centroid(team, false)
    }

    /// Where a team gathers: its human players once one has spawned, so the
    /// ghosts play around the person they are with. Else the whole team, and
    /// before anyone is placed its pack center.
    pub fn team_anchor(&self, team: &crate::protocol::Team) -> Option<(u32, u32)> {
        self.members_centroid(team, true)
            .or_else(|| self.team_centroid(team))
            .or_else(|| self.team_pack(team))
    }

    /// Pack center of a zoned team: the land nearest its zone's center. Terrain
    /// only, so it holds still while the deploy fills in.
    pub fn team_pack(&self, team: &crate::protocol::Team) -> Option<(u32, u32)> {
        if !self.zones_teams() {
            return None;
        }
        let (x, y, w, h) = self.team_spawn_area(team);
        if w == 0 || h == 0 {
            return None;
        }
        self.nearest_tile(x + w / 2, y + h / 2, w.max(h), |ux, uy| {
            Self::in_area((x, y, w, h), ux, uy) && self.land_at(ux, uy)
        })
    }

    /// Matchmaking fillers each draw a temperament from their own seeded RNG:
    /// very near (2–8), near (8–16) or a bit far (16–36) from an anchor. The
    /// anchor is the team's anchor, else a placed human. Co-op spawns stay in the
    /// team's half. Ranked 1v1 and non-ghost humans return `None` (no change).
    pub(crate) fn filler_spawn_point(
        &self,
        rng: &mut wyrand::WyRand,
        team: Option<&crate::protocol::Team>,
        is_ai_controlled: bool,
    ) -> Option<(u32, u32)> {
        use crate::rng::NextIntExt;
        // Zoned teams spread over their zone (`team_member_spawn`).
        if !is_ai_controlled
            || self.state.config.ranked_1v1
            || (team.is_some() && self.zones_teams())
        {
            return None;
        }
        let anchor = team
            .and_then(|t| self.team_anchor(t))
            .or_else(|| self.placed_human_centroid(rng))?;
        let (min_d, max_d) = match rng.next_int(0, 100) {
            0..=34 => (2, 8),
            35..=69 => (8, 16),
            _ => (16, 36),
        };
        let area = team.map(|t| self.team_spawn_area(t));
        self.find_valid_spawn_near(rng, anchor.0, anchor.1, min_d, max_d, area)
    }

    /// Centroid of a random already-placed human's territory.
    fn placed_human_centroid(&self, rng: &mut wyrand::WyRand) -> Option<(u32, u32)> {
        use crate::rng::NextIntExt;
        let placed: Vec<&crate::player::Player> = self
            .state
            .players
            .iter()
            .filter(|p| !p.is_ai_controlled && p.tile_count > 0)
            .collect();
        if placed.is_empty() {
            return None;
        }
        let pick = placed[rng.next_int(0, placed.len() as i32) as usize];
        Some((
            (pick.sum_x / u64::from(pick.tile_count)) as u32,
            (pick.sum_y / u64::from(pick.tile_count)) as u32,
        ))
    }

    /// Seeds a local campaign lesson with completed buildings at the player's home.
    pub fn seed_campaign_buildings(
        &mut self,
        owner_id: u16,
        items: &[(crate::game::BuildingKind, u8)],
    ) {
        if self.state.config.tutorial
            && let Some((x, y)) = self.state.player(owner_id).and_then(|player| player.home)
        {
            self.place_prebuilt_structures(owner_id, x, y, items);
        }
    }

    pub(crate) fn place_prebuilt_structures(
        &mut self,
        owner_id: u16,
        cx: u32,
        cy: u32,
        items: &[(crate::game::BuildingKind, u8)],
    ) {
        use crate::building::Building;
        use crate::game::BuildingKind;
        let map_w = self.state.map.width;
        let map_h = self.state.map.height;
        if map_w == 0 || map_h == 0 || cx >= map_w || cy >= map_h {
            return;
        }
        let anchor_tile = cy * map_w + cx;
        for &(kind, raw_level) in items {
            if !kind.is_enabled() {
                continue;
            }
            if kind == BuildingKind::City
                && self
                    .buildings
                    .iter()
                    .any(|building| building.owner_id == owner_id && building.kind == kind)
            {
                continue;
            }
            self.refresh_building_grid();
            let Some(tile_idx) = crate::building::find_structure_site_near(
                &self.state.map,
                owner_id,
                anchor_tile,
                kind,
                &self.building_grid,
                &mut self.placement_scratch,
                false,
            ) else {
                continue;
            };
            let level = raw_level.clamp(1, kind.max_level());
            let id = self.state.next_building_id;
            self.state.next_building_id = self.state.next_building_id.wrapping_add(1).max(1);
            self.add_building(Building {
                id,
                owner_id,
                tile_idx,
                kind,
                level,
                under_construction: false,
                ticks_until_complete: 0,
                base_level: level,
            });
            if kind == BuildingKind::City
                && let Some(player) = self.state.player_mut(owner_id)
            {
                player.cities = player.cities.saturating_add(1);
            }
        }
    }

    pub(crate) fn nearest_free_land(&self, tx: u32, ty: u32) -> Option<(u32, u32)> {
        let map = &self.state.map;
        let free = |x: i32, y: i32| -> bool {
            map.is_valid_coord(x, y)
                && map.owner_id(x as u32, y as u32) == 0
                && map.terrain[map.ref_id(x as u32, y as u32)].is_land()
        };
        let (cx, cy) = (tx as i32, ty as i32);
        if free(cx, cy) {
            return Some((tx, ty));
        }
        for r in 1..=120i32 {
            for dx in -r..=r {
                for dy in -r..=r {
                    if dx.abs() != r && dy.abs() != r {
                        continue;
                    }
                    if free(cx + dx, cy + dy) {
                        return Some(((cx + dx) as u32, (cy + dy) as u32));
                    }
                }
            }
        }
        None
    }
}

#[cfg(test)]
mod team_deploy_tests {
    use super::*;
    use crate::protocol::Team;

    fn overlaps(a: (u32, u32, u32, u32), b: (u32, u32, u32, u32)) -> bool {
        a.0 < b.0 + b.2 && b.0 < a.0 + a.2 && a.1 < b.1 + b.3 && b.1 < a.1 + a.3
    }

    #[test]
    fn two_teams_keep_the_original_halves() {
        assert_eq!(
            SowEngine::team_zones(100, 50, 2, |_, _| true),
            vec![(0, 0, 50, 50), (50, 0, 50, 50)]
        );
    }

    #[test]
    fn every_team_count_tiles_the_map_without_overlap() {
        let (w, h) = (300, 200);
        for count in 2..=Team::MAX_TEAMS {
            let zones = SowEngine::team_zones(w, h, count, |x, y| (x * 7 + y * 3) % 5 != 0);
            assert_eq!(zones.len(), usize::from(count), "{count} teams");
            let area: u64 = zones
                .iter()
                .map(|&(_, _, zw, zh)| u64::from(zw) * u64::from(zh))
                .sum();
            assert_eq!(area, u64::from(w) * u64::from(h), "{count} teams");
            for (i, &zone) in zones.iter().enumerate() {
                assert!(zone.2 > 0 && zone.3 > 0, "{count} teams: empty {zone:?}");
                assert!(zone.0 + zone.2 <= w && zone.1 + zone.3 <= h);
                assert!(zones[i + 1..].iter().all(|&other| !overlaps(zone, other)));
            }
        }
    }
}
