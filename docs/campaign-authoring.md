# Campaign and tutorial authoring

Each campaign episode has a roster and a trigger file.

- `assets/campaign/<episode>.json` defines the map, player spawn/color, factions, starting troops, relations, and leaders.
- `assets/campaign/<episode>.triggers.json` defines the opening scene, localized text keys, settings, and presentation cues. In scripted episodes, `entry` selects the first step and `next` links steps.

## Map and roster

Reuse a campaign map ID when its terrain fits the scene. Keep every player and faction spawn inside the dimensions registered for that episode in `sow-web/shell/campaign/validation.ts`. Set relations and colors in the roster; `alliance_group` links scripted allies to one another. A new faction in the roster changes the match setup without changing the underlying map binary.

Map source and presentation are separate from the roster. `assets/maps/SOURCES.toml` records source-map import and terrain-art recipes. `assets/maps/_sources/thumbnail_frames.json` controls campaign thumbnail framing. The campaign terrain renderer lives in `scripts/campaign-terrain/`; only rebake it when the scene needs a terrain-art change.

## World FFA

`deploy_ffa` lists ten objectives. Its steps are reusable cues without `next` links. The selector in `sow-web/shell/campaign/ffa-objectives.ts` evaluates the current HUD, manual orders and confirmed lessons on each update. The opening scene grants access to the mechanics so the player and Council can act early.

The client provides separate ready and busy buildings. Use the same building ID for the hand, open panel and level counter. A missing sea route defers navigation until the map changes. Wait for the HUD to acknowledge the requested focus before interpreting an absent anchor. Only the human's accepted orders count as manual practice. A victory can end the lesson at any time.

## Guided steps

Use a graph of small actions rather than long dialogue. Put only major story beats in `scene` steps; use `objective` or `guide` steps for actions the player performs.

- A map interaction pairs a `trigger`, a `guide`, and a `marker`. For example, zoom steps use `zoom_out_complete` with `gesture: "zoom_out"`; faction inspection uses `hover` with the same faction in `trigger.target` and `marker.target`.
- Set `pause_game: true` when the player needs time to read or act. Add `camera_only: true` for zoom, pan, and hover lessons that should not advance the battle.
- A guided HUD action uses a `ui` trigger and `guide.kind: "ui"`. Add its selector to `UI_TARGETS` in `sow-web/shell/campaign/rules.ts`; the trigger action and guide target must match that key.
- `unlocks` grants campaign actions/buildings from that step onward. This lets a scenario give the Council a City unlock while the player focuses on the map or manual combat.

`assets/campaign/boudica.triggers.json` is the reference for camera lessons. The main Lady Six Sky route goes from the clearing through Petén, Tikal, modern practice, and the Council. The other historical episodes are available from the campaign menu. Use the pointing hand and a short action label for each new control, and use live objectives and emotes to leave time between major scenes.

Manual lessons keep the Council disabled and give credit for confirmed actions, such as an accepted attack or a completed resource transfer. A required faction objective can be retried if its target disappears before the action. The last episode starts with both Council policies off, waits for the selected policy to take effect, and observes a City completed by the Council while the player gives the attack order.

## Settings, text, and validation

Campaign settings are checked in both `sow-web/shell/campaign/validation.ts` and `sow-client/src/loader/match_start.rs`; add new setting names and type checks in both places. `council_enabled` opts a campaign into Council automation without enabling era progression. `nuke_cost` can match offline practice to a live ruleset; pair it with enough `starting_gold`. Modern practice mirrors the live 10,000 Atom Bomb price.

Campaign text keys are resolved through the locale files under `sow-i18n/strings/*/web.toml`. The campaign validator checks step shape, map bounds, faction references, guide targets, and text keys. Its implementation is split across `sow-web/shell/campaign/validation.ts`, `validation-steps.ts`, `validation-flow.ts`, and `validation-reactions.ts`.

For map-authored scenes, inspect the resulting mission in the running game after the data graph is validated: confirm that the player can complete each hand-led action in order and that automation does not skip the intended lesson.
