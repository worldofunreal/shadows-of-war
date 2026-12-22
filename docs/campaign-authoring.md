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
- A guided HUD action uses a `ui` trigger and `guide.kind: "ui"`. Add its selector to `UI_TARGETS` in `sow-web/shell/campaign/rules.ts`; the trigger action and guide target must match that key.
- `unlocks` grants campaign actions/buildings from that step onward. This lets a scenario give the Council a City unlock while the player focuses on the map or manual combat.
- `campaign_nuke_on_enter: {attacker_faction_id, covered}` fires one scripted Atom bomb from that faction at the player (`covered: true` at a City under the player's SAM, else at a decoy City away from the best one). A step that waits for it uses the `incoming_nuke_landed` trigger and `focus: "incoming_nuke"` so the camera follows the missile; guard it with a branch on `rival_alive` and `decoy_city_available`.
- A faction with `answers_requests: true` in the roster never answers the player's alliance or resource requests by itself. The step that waits for the answer carries `campaign_answer_request: {faction_id, kind: "alliance"|"resource", answer: "accept"|"reject", after_ms}`; the shell waits `after_ms` and sends one `answer_campaign_request`, and the engine applies the real intent as that faction. The delay lives in the step, never in Rust.
- `skip_when` (a condition like a branch `when`) ends an objective or guide the player can no longer do, by the same path as a target that vanished, and the step's `next` follows. Use it on any step that can become impossible, such as a hunt after its target is cut off from the player's border. `eliminated` accepts `targets` with a `value` of how many must fall, so a hunt follows whichever tribe touches the border instead of a pinned role.
- `deploy_ffa_expand` needs three tap orders on free land. It counts them from the step's start (`manual_expansions` in `sow-web/shell/campaign/runtime.ts`), and its hand moves along the frontier in the direction of the last tap. The camera does not chase the hand.

`deploy_ffa` is the only published episode; restore retired episodes from git history if needed. Use the pointing hand and a short action label for each new control, and use live objectives and emotes to leave time between major scenes.

Manual lessons keep the Council disabled and give credit for confirmed actions, such as an accepted attack or a completed resource transfer. A required faction objective can be retried if its target disappears before the action.

## Hero reactions

Tutorial map heroes (Ghost or Nation, never Tribes) answer the player with the normal game's emotes, only when `config.tutorial` is on. `ai_emote_tutorial_react` in `sow-core/src/intent/nation/emote_personality.rs` sends each beat once per player and hero, publicly (every viewer sees the bubble), with no dice roll: first border contact and an alliance request send Greet, the player's attack sends Threat, an attack that has taken a tenth of the hero's peak land sends Help (the sad face), and a sealed alliance sends Celebrate. `TutorialBeat` in `sow-core/src/engine/mod.rs` lists the beats; a new one needs a case there and a call at the event.

## Tutorial camera

The camera school starts after deployment. `deploy_ffa_camera_focus` sends the same action as Home, then waits for the camera to settle before showing `deploy_ffa_camera_intro`. The player then learns to zoom out, drag the map, zoom in, and press Home, in that order. The drag lesson is required and points toward a nearby rival as a reference; it does not fly the camera there. Other automatic moves frame a target the player must act on, such as a tile to expand to, a faction to talk to or ally with, a boat, or a nuclear target. `awayFromHome` in `sow-web/shell/main_menu.tutorial.ts` enforces this for dialogue and other automatic moves.

Moves that remain, each owned by `resolveTutorialCamera` unless noted:

| When | Destination | Shot |
|---|---|---|
| "Tap here to expand" (`deploy_ffa_expand`), hand point off the central 56% of the screen or zoomed out past Home's scale | the tile, at Home's scale (zoom 10) at least | Home's glide, once per step |
| After deployment (`deploy_ffa_camera_focus`) | the player's home, using the Home action | Once; the next dialogue waits until the camera reaches Home |
| Pan lesson (`deploy_ffa_pan`), after zooming out | player drags toward the marked neighbor | Required manual camera movement; no scripted camera shot |
| Other expansion steps, target tile off screen | the tile | 1.5 s, once per step |
| Marked attack on mobile, tile off screen | the legal attack tile, zoom no closer than the opening frame | 1 s, once per step and target |
| Step marks another faction (attack, alliance, menu) off screen | its territory | 1.5 s, once per step and target |
| Hand points off screen (not in camera, spawn, countdown, era or dominate steps) | the hand's point | 1.5 s, again only after the point moves about 24 tiles |
| Dialogue box or exchange spoken by an ally or rival off screen | that faction | 1.5 s, once per step and speaker |
| First contact with an ally | that ally | 1.5 s, once per contact |
| Alliance sealed (`deploy_ffa_ally_sealed`, `deploy_ffa_offer_sealed`) | that ally | Link, 2–2.8 s, once per alliance; the beat holds 3.5 s before the next lesson |
| Resource request decision (`deploy_ffa_resource_decision`) | the asking ally | Link, 2 s, once per step; the HUD opens the inbox for guide focus `requests` so the request card can be tapped |
| Navigation, while a transport is at sea | follows the boat (`sow-client/src/web_menu.rs`) | continuous until the player touches the map |
| Nuclear launch and watch | zooms out and frames the target city (`web_menu.rs`) | once per focus change |
| End of match | the player's land at zoom 10 (`sow-client/src/render/frame/ui.rs`) | `ENDGAME_REVEAL_DELAY_SECS` |

Every move waits 110 ms (`TUTORIAL_CAMERA_MOVE_DELAY_MS`) and is dropped if the player is touching the map, placing a building, has the radial menu or a transfer open, or the camera is already moving. Offline tutorial shots stretch with distance to `1.15 + 0.7 × screens` seconds, at most 2.8 s; shots marked `swift` skip that stretch and keep their sent duration (the home return sends 1 s). Six Sky's guide sprite and its hints never move the camera. Manual deployment keeps the camera where the player landed.

The camera sequence is: automatic Home after deployment, dialogue, zoom out, manual drag toward the marked neighbor, zoom in, and Home. The camera-only steps pause gameplay while the player practices. When another `deploy_ffa` target is off screen, the edge hand points with a `hover` gesture and the label "It's over there." instead of implying that the player should drag toward it.

## Settings, text, and validation

Campaign settings are checked in both `sow-web/shell/campaign/validation.ts` and `sow-client/src/loader/match_start.rs`; add new setting names and type checks in both places. `council_enabled` opts a campaign into Council automation without enabling era progression. `nuke_cost` can match offline practice to a live ruleset; pair it with enough `starting_gold`.

Campaign text keys are resolved through the locale files under `sow-i18n/strings/*/web.toml`. The campaign validator checks step shape, map bounds, faction references, guide targets, and text keys. Its implementation is split across `sow-web/shell/campaign/validation.ts`, `validation-steps.ts`, `validation-flow.ts`, and `validation-reactions.ts`.

For map-authored scenes, inspect the resulting mission in the running game after the data graph is validated: confirm that the player can complete each hand-led action in order and that automation does not skip the intended lesson.
