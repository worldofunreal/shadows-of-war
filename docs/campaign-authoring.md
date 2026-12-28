# Campaign and tutorial authoring

Each campaign episode has a roster and a trigger file.

- `assets/campaign/<episode>.json` defines the map, player spawn/color, factions, starting troops, relations, and leaders.
- `assets/campaign/<episode>.triggers.json` defines the opening scene, localized text keys, settings, and presentation cues. In scripted episodes, `entry` selects the first step and `next` links steps.

## Map and roster

Reuse a campaign map ID when its terrain fits the scene. Keep every player and faction spawn inside the dimensions registered for that episode in `sow-web/shell/campaign/validation.ts`. Set relations and colors in the roster; `alliance_group` links scripted allies to one another. A new faction in the roster changes the match setup without changing the underlying map binary.

Map source and presentation are separate from the roster. `assets/maps/SOURCES.toml` records source-map import and terrain-art recipes. `assets/maps/_sources/thumbnail_frames.json` controls campaign thumbnail framing.

## World FFA

`deploy_ffa` uses the explicit graph (`"flow": "graph"` in `assets/campaign/deploy_ffa.triggers.json`) with `next`, `branch` nodes, and top-level `interrupts` (`runtime.ts`). `sow-web/shell/campaign/ffa-objectives.ts` is legacy and unused when `flow === "graph"`. The opening scene grants access to the mechanics so the player and Council can act early.

While the deployment clock runs, the `map_canvas` guide keeps pointing at free land (`deploy_spots` in `sow-client/src/web_menu.rs`), so the player can still relocate. The server re-spawns on each tap until the clock ends.

Each sealed alliance gets its beat at once (`deploy_ffa_ally_sealed` for a request, `deploy_ffa_offer_sealed` for an offer): the camera travels to that ally and the beat holds 3.5 s before the next lesson. The hold rule for `_sealed` cues and the skip of the sealing step's hold are in `sow-web/shell/campaign/ffa-objectives.ts`.

The client provides separate ready and busy buildings. Use the same building ID for the hand, open panel and level counter. A missing sea route defers navigation until the map changes. Wait for the HUD to acknowledge the requested focus before interpreting an absent anchor. Only the human's accepted orders count as manual practice. A victory can end the lesson at any time.

## Guided steps

Use a graph of small actions rather than long dialogue. Put only major story beats in `scene` steps; use `objective` or `guide` steps for actions the player performs.

- In `speakers`, `avatar: "player"` uses the local player's selected hero portrait in dialogue boxes; the authored speaker name and text remain unchanged.
- A map interaction pairs a `trigger`, a `guide`, and a `marker`. For example, zoom steps use `zoom_out_complete` with `gesture: "zoom_out"`; faction inspection uses `hover` with the same faction in `trigger.target` and `marker.target`.
- Set `pause_game: true` when the player needs time to read or act. Add `camera_only: true` for the zoom and Home lessons the player performs; they should not advance the battle.
- Six Sky's sprite (`host.side`): use `"auto"` on guide steps so she stands away from the target, and `"left"` or `"right"` only on dialogue steps. A side change between steps slides her across the screen.
- A guided HUD action uses a `ui` trigger and `guide.kind: "ui"`. Add its selector to `UI_TARGETS` in `sow-web/shell/campaign/rules.ts`; the trigger action and guide target must match that key. A step that waits for a panel to close uses its state (`rankings_closed`, `council_closed`), never the X: Escape, another panel or an Era offer also close it.
- `unlocks` grants campaign actions/buildings from that step onward. This lets a scenario give the Council a City unlock while the player focuses on the map or manual combat.
- `campaign_nuke_on_enter: {attacker_faction_id, covered}` fires one scripted Atom bomb from that faction at the player (`covered: true` at a City under the player's SAM, else at a decoy City away from the best one). A step that waits for it uses the `incoming_nuke_landed` trigger and `focus: "incoming_nuke"` so the camera follows the missile; guard it with a branch on `rival_alive` and `decoy_city_available`.
- A faction with `answers_requests: true` in the roster never answers the player's alliance or resource requests by itself. The step that waits for the answer carries `campaign_answer_request: {faction_id, kind: "alliance"|"resource", answer: "accept"|"reject", after_ms}`; the shell waits `after_ms` and sends one `answer_campaign_request`, and the engine applies the real intent as that faction. The delay lives in the step, never in Rust.
- `skip_when` (a condition like a branch `when`) ends an objective or guide the player can no longer do, by the same path as a target that vanished, and follows `unavailable_next` when present, otherwise `next`. Use it on any step that can become impossible, such as a hunt after its target is cut off from the player's border. `eliminated` accepts `targets` with a `value` of how many must fall, so a hunt follows whichever tribe touches the border instead of a pinned role.
- The `tribes_eaten` trigger counts every tribe the player finishes off, scripted or not; the tribe lessons run it to 5 with a progress bar and end early when no tribe touches the border (fact `tribe_bordering`). The border hand holds one victim: only the player's own attack moves it (only to another tribe inside those lessons), or that victim leaving the border. The crossing (named target) and the finale (the view chooses) hold nothing.
- `deploy_ffa_expand` needs three tap orders on free land. It counts them from the step's start (`manual_expansions` in `sow-web/shell/campaign/runtime.ts`), and its hand moves along the frontier in the direction of the last tap. The camera does not chase the hand.

`deploy_ffa` is the only published episode; restore retired episodes from git history if needed. Use the pointing hand and a short action label for each new control, and use live objectives and emotes to leave time between major scenes.

Manual lessons keep the Council disabled and give credit for confirmed actions, such as an accepted attack or a completed resource transfer. A required faction objective can be retried if its target disappears before the action.

A completed step moves on at once. Only a step with its own `hold_after_complete_ms` waits, for when there is something to watch, such as the buildings rising after Upgrade All.

## Hero reactions

Tutorial map heroes (Ghost or Nation, never Tribes) answer the player with the normal game's emotes, only when `config.tutorial` is on. `ai_emote_tutorial_react` in `sow-core/src/intent/nation/emote_personality.rs` sends each beat once per player and hero, publicly (every viewer sees the bubble), with no dice roll: first border contact and an alliance request send Greet, the player's attack sends Threat, an attack that has taken a tenth of the hero's peak land sends Help (the sad face), and a sealed alliance sends Celebrate. `TutorialBeat` in `sow-core/src/engine/mod.rs` lists the beats; a new one needs a case there and a call at the event.

## Tutorial camera

After deployment the director invokes Home. The dialogue introduces zoom out, drag, zoom in and Home, in that order. Each manual gesture belongs to the player. Keep the map gesture at screen center even if the player moved away from home.

Author the action with `guide.kind`, `guide.target`, the trigger and an optional faction marker. The inspector and game use `guidePolicy` in `campaign/rules.ts`. Leave the policy automatic unless the mechanic needs an exception. The runtime can refine it when the actual control appears.

| Policy | Ownership |
|---|---|
| manual | Deployment and camera practice. No scripted correction during the gesture. |
| frame | Acquire a specific map action. A building ID takes precedence over its owner's marker. |
| track | Retain a moving subject in the central 72% of the view. Native transport and incoming missile tracking take precedence. |
| frontier | Prefer a legal visible action on the frontier. Free conquest may have no target in view. |
| ui | Guide the live button, panel or radial menu. Re-resolve it when the DOM changes. |
| cinematic | Use a narrative shot for a scene or choice. A resumed action can recover without replaying the scene. |

Use `guide.teach_placement` for the placement demonstration and `guide.radial` for the Fleet menu route. For a subject that can disappear, author a branch before the action and a live `skip_when` condition. Use `unavailable_next` if the alternate destination differs from the normal next step. Validate the graph and inspect warnings when reordering.

`resolveTutorialCamera` in `main_menu.tutorial.ts` coordinates input, dialogue, native tracking and the current anchor. `campaign/guide-camera.ts` keys frames by session, step, subject and interaction state. The scheduler rechecks the anchor after 110 ms. Initial arrival aims for the central 56% with room for the HUD. A projection must remain usable for 150 ms after motion. Buildings use the renderer's district threshold and zoom cap. Land attacks and expansion, including conquest during upgrades, cap zoom by Era and territory share. A wider view stays wide. Visible targets and manual conquest keep the current center. Ships (focus `fleet`, `fleet_move`, `navigation`) are framed natively by `follow_tutorial_mover` in `render/frame/ui.rs`, so their anchors are movers and the guide sends no camera moves for them: the camera chases a damped copy of the interpolated ship (never its tile) with a look-ahead along its heading, rests while that point stays in a small dead zone, and eases back with a short shot when the ship leaves the frame. The first shot of each of those lessons pulls the zoom out by 15% of the player's own zoom, never past 8.5 and never in. The first expansion gets an initial frame before frontier guidance takes over.

Use `guideFocus` to derive the native projections from the action and trigger. Explicit `focus` takes precedence. `guideZoom` selects the readable scale. Inspect both after moving an action between schools. Match the live building, actor, tile or mover ID in the anchor and completion condition. An occupied site or replaced landing opponent requires a fresh destination. An unanswered alliance request keeps its recipient framed without a tap. Dialogue with a subject waits for its initial framing. Once a panel owns the action, resolve its enabled control again before showing the hand.

For a scrollable panel (Automator, building sheet, dock), return the live action element as `control`. If the hand points at a smaller action inside a card, set `scrollTarget` to that element. The tutorial, post-match menu and Settings tour share `revealGuidedControl` in `campaign/guide-scroll.ts`. It checks each scrollable ancestor from the inside out. It brings clipped actions into view and the guide measures the hand and spotlight again after movement. This also works when the action changes within a step. During a swipe the hand indicates the direction of a hidden control at the panel edge. Once scrolling stops, the active guide reveals the control again if needed.

A lost subject suppresses the action and spotlight. After 250 ms of loss the directional hover can appear. User input takes precedence and correction waits 650 ms after release. Link recoveries use a one-second swift shot. A new subject gets fresh framing. Handle blocked controls through the existing panel handoff. Keep the hand, FocusPanel and Six Sky on the same action.

The building the hand asks to tap glows on the map: a gold halo and rim on its own silhouette, drawn over its neighbours, with a band of light crossing it every 2.2 s. The round cutout can hold a City and its districts, so the glow says which one. It is automatic: the anchor's `buildingId` (from `building_id` in the native building anchors) goes to the client as `set_tutorial_building_glow`, and `render_buildings` draws it (`push_building_glow`, `shade_building_glow`). It goes out while the step waits, during dialogue, and once that building's card is open. Zoomed out to plain markers it becomes a gold ring. Reduced motion keeps a steady glow.

## Settings, text, and validation

Campaign settings are checked in both `sow-web/shell/campaign/validation.ts` and `sow-client/src/loader/match_start.rs`; add new setting names and type checks in both places. `council_enabled` opts a campaign into Council automation without enabling era progression. `nuke_cost` can match offline practice to a live ruleset; pair it with enough `starting_gold`.

Campaign text keys are resolved through the locale files under `sow-i18n/strings/*/web.toml`. The campaign validator checks step shape, map bounds, faction references, guide targets, and text keys. Its implementation is split across `sow-web/shell/campaign/validation.ts`, `validation-steps.ts`, `validation-flow.ts`, and `validation-reactions.ts`.

For map-authored scenes, inspect the resulting mission in the running game after the data graph is validated: confirm that the player can complete each hand-led action in order and that automation does not skip the intended lesson.
