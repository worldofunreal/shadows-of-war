# Tutorial guide workflow — deploy_ffa

Resume here after compaction. Work in the current checkout. Preserve concurrent changes. The live graph is assets/campaign/deploy_ffa.triggers.json. See docs/tutorial-schools.md and ../.agents/skills/sow-campaign-flow/SKILL.md. User authorized implementation, no release. Compare each item against the diff. Checked items denote code or static audit, never device acceptance.

The 42 items below have been covered by implementation, graph review and in-memory simulations. Device acceptance stays open. Review the working tree together with concurrent commit `5dcf7031` and include the new `sow-web/shell/campaign/guide-camera.ts` when packaging changes. No deployment requested.

## Resume and compare

1. Trace `next`, branch outcomes and interrupt returns from the live graph. Check the editor inspector against `guidePolicy` in `sow-web/shell/campaign/rules.ts`.
2. Compare the projected subject in `sow-client/src/web_menu.rs` with `tutorial-guides.ts`, `guide-camera.ts`, `main_menu.tutorial.ts` and `sow-campaign-view.ts`. The actable subject, control and progress trigger must agree. See [camera authoring](campaign-authoring.md#tutorial-camera).
3. Run the existing campaign validator on the triggers and roster. Review advisory warnings without imposing an episode order. This snapshot has 229 steps and 105 guides (74 world, 31 UI), zero errors and zero warnings. A branch that can retry a lost ship has an exit. Each reachable child is still checked for an ending.
4. Compilation checks cover the wasm client, web and editor. They cannot establish gesture feel, real HUD clearance or end-to-end progression.

## Verification record

- Ran the real anchor resolver with simulated map, controls and player state after renaming all 105 guided nodes. Results were 68 map anchors, 30 controls, three gestures, three movers and one waiting recipient. All retained their policy and native focus. This exposed and fixed a pending alliance request that lost its recipient.
- Exercised the director with synthetic time and HUD projections. The Tower hand waited for a readable, stable projection, recovered twice, and respected interrupted motion. Changing a Farm site before dispatch dropped the stale destination. Also exercised narrow and wide projections, panel handoffs, manual input, and a synthetic radial emote action.
- Exercised the campaign machine with simulated observations. Era preserved expansion progress. A different Tower failed selection. The coastal wait survived an empty observation and a ready site led to Port. A second crossing changed opponents. Attacks on another faction gave zero betrayal credit. A match end left the active guide.
- An in-memory edit trapping Warship movement in a self-loop still produced validation errors. No test fixtures were written to the campaign. These checks use simulated observations and do not cover device rendering, native input timing or a complete played match.

## School coverage and device acceptance

The counts describe guides by authored objective before runtime handoffs. They are not a fixed specification.

| School | Static finding | In-game check still needed |
|---|---|---|
| Deployment | Three untagged opening guides, two manual and one UI | Spawn, countdown, automatic Home and dialogue |
| Camera | Four manual guides | Zoom out, drag, zoom in, Home. Try iPhone pinch and rotation |
| Expansion | Two frontier guides | Keep visible frontier usable after repeated panning |
| Combat | One UI guide | Adjust ratio without moving the map |
| Tribes | Six guides | The hand keeps one tribe until it dies or the player attacks another; 5 eaten or no tribe on the border ends it |
| Diplomacy | Twenty guides | Alliance, refusal and aid paths. Verify valid controls and the actual traitor |
| Emojis | Legacy `objectives` metadata remains, but graph mode has zero active emote steps. The greeting UI selector is also missing from `UI_TARGETS` | Reconnect greeting, help and threat through graph edges. Restore the greeting selector. Check the addressed hero's response and the help request |
| Development | Twenty guides | Cancel a glide, resume from Era, replace an occupied site, close a panel |
| Navigation | Four guides | First landing eliminates target, second uses Fleet on a different shore |
| Naval | Eight guides | City completion refreshes Port eligibility. Losing the site takes the availability branch. Lose a Warship and retry |
| Nuclear | Twenty-eight guides | Tower before SAM, wrong building, repeated loss of frame, missile tracking |
| Victory | One manual guide tagged `dominate`: the player owns the camera, because every guide shot drops map taps and kept building cards from opening | Free conquest, opening building cards after zooming or panning home, and early match end |

Seven additional UI guides use `automator`. Preserve panels and check handoff on close. For a new or reordered step, compare inferred policy and subject, interrupt the first move, pan away twice and rotate. Watch for a premature cutout, a lingering previous subject or a tap instruction over a HUD control. Do not mark device acceptance from compilation.

## Emoji school audit and deterministic behavior

The `emojis` entry is legacy adaptive-planner metadata. In graph mode it does not create, connect, count or celebrate lessons. Current `deploy_ffa.triggers.json` has no `objective: "emojis"` steps and no emote-triggered guide. History confirms the three radial guides were appended without a reachable incoming edge or school tag. `156d05c5` removed greeting and `8fcd90f2` removed help and threat as unreachable. The agreed teaching scope is greeting, asking for help and threatening. Do not treat the stale “needs owner pick” note as blocking that scope.

The existing radial already sends a deterministic `ExpressEmote` intent. The help emote also invokes `trigger_help_call`. Greeting and threat currently affect presentation only. The AI personality system may answer a fresh emote visually for an eligible neighboring or allied hero, but its source explicitly says emotes have no relation or balance effects. The radial command passes `kind` and `pinned`; it drops the tile recipient before reaching the simulation. That leaves no specific target for targeted attitude changes.

Recommended design, pending a gameplay balance choice:

1. Keep the three lessons as ordinary connected graph steps, tagged `emojis` for editor/focus metadata. Reuse the radial controls and manual emote progress. Restore `emote_greet` in `UI_TARGETS`, which is missing today. Preserve Help's existing group request behavior.
2. For targeted Greeting or Threat, resolve the selected map owner into the intent and validate that player in the deterministic core. A neutral tile has no diplomatic recipient.
3. Record a compact, expiring signal for that sender and recipient in simulation state, using integer ticks and fixed values. Do not infer gameplay from the temporary sprite bubble.
4. Consume the signal only when that target's existing AI decision runs. A greeting can adjust alliance willingness. A threat can make an aggressive bot more likely to retaliate or a cautious/overmatched bot more open to an alliance. Choose the profile rules and odds explicitly. Seed any chance from match seed, actor, sender, tick and signal kind.
5. Avoid scanning every tribe for every radial action. One accepted input updates one target; its existing AI turn reads the signal. Keep broad Help fan-out on its existing capped request path.

Current custom interpersonal emote reactions cover Ghost/Nation heroes, while Tribe AI has a separate combat path. If intimidation should change Tribe attacks too, add that influence to their existing target scoring only after deciding its balance. The current audit made no gameplay changes and did not choose the response odds or bot personality split.

## Nuclear framing, impact and skip audit

The camera-safety, skip and impact-shot items below remain an audit and proposed order. The current target decision is reflected in the campaign graph and runtime: the Rankings lesson still visits second place, while the Atom, Hydrogen and MIRV steps select the largest living border rival and its most useful City cluster.

### Findings

- The Rankings lesson still uses the deterministic second-place selection (territory, troops, player ID), choosing rank one if the local player is rank two. The Atom, Hydrogen and MIRV lessons select the living enemy hero with the largest territory among direct border neighbors; ties prefer the rival closer to the player's home, then troops and player ID. If no living enemy hero touches the border, it falls back to the nearest one. Its hand targets a representative City from the densest cluster that fits in the Atom radius. Isolated Cities are ranked by level. Without Cities, the guide uses an owned tile. Scripted roles do not limit the choice of heroes. Any launch of the lesson's bomb counts, and with no bomb selected the hand returns to its button.
- For Atom aiming, the guide director adjusts zoom using the projected distance to the map edges and the rival’s nameplate. When both cannot fit, the City has priority and Six Sky also names the rival. Native camera clamping still exists at map edges. When an anchor is a native mover, `main_menu.tutorial.ts` avoids dispatching guide camera moves, while `follow_tutorial_mover` follows the missile's exact interpolated position, zoomed to at least 2.2 zoom floors (`NUKE_FOLLOW_ZOOM`) so map-edge clamping leaves room to move. That path has no HUD-safe offset or edge fallback. A missile at the map edge can therefore remain behind HUD even while the guide correctly withholds its hand/action cue.
- Six Sky's three approved preemptive-strike lines rotate every 12 seconds during the Atom missile's `nuke_landed` wait. The graph authors them through the shared `wait_hint_keys` field, so future guided waits can use the same behavior without adding another step-specific branch.
- The story view contains a dormant `data-story-guide-skip` button. The episode mount does not provide `guideSkipLabel` or a skip callback, and the view only shows it for a dimmed FocusPanel. Its click path is dismissal/continue; `continueScene` calls ordinary `advance`, which rejects an incomplete objective or guide. The runtime's `allowUnavailable` option only applies to a non-required step whose target is unavailable. There is no authored per-step skip route or distinct skip event.
- `CancelTutorialCameraMove` clears the current target and camera shot, but `follow_tutorial_mover` can reacquire the mover next frame. A camera skip needs persistent state tied to the current step/subject, not only this cancel command.
- Nukes already trigger a proximity-based global shake: about 2.8–6.2 CSS px for 0.30 seconds, or 0.45 seconds for Hydrogen. Reduced-motion suppresses it. This does not add the requested tutorial impact zoom-in, pull-back or held cinematic framing.

### Separate behaviors to implement

1. **Safe missile and impact framing.** Use one framing policy for native mover follow and regular guide moves. It should account for HUD safe areas, map-edge clamping and screen ratio; zoom out or offset the target when centering is impossible. Validate the rendered projection before showing the hand or action prompt. Keep the same missile/impact subject through the launch-to-landing transition.
2. **`SKIP` camera follow.** Stop this camera track and leave the simulation and lesson trigger running. Keep the player's camera input in control for the rest of that beat. Do not let native follow reacquire after the click.
3. **`SKIP THIS` lesson beat.** Add a separate graph-aware action for leaving the current camera lesson. Record it as skipped, not completed. Give steps with downstream dependencies an authored skip destination; never fake a nuke launch, impact or other game action to advance the tutorial. Make the control available on camera lessons even without a dimmed FocusPanel.
4. **Impact shot.** On the nuke landing beat, add a short camera-only sequence: tighten on the detonation, brief impact shake, then pull back to a readable safe view. Respect reduced-motion and manual input. Keep this separate from the existing global blast shake so normal matches do not inherit a tutorial camera shot.

### Order

1. Fix safe framing for the launch, moving missile and landed City, including edge-of-map and HUD-overlap cases.
2. Add and verify camera-only `SKIP`, including persistence through the next native-follow frame.
3. Add `SKIP THIS` routes and analytics for camera lessons, then check dependent graph steps and normal completion metrics.
4. Add the impact zoom/shake/pull-back beat and verify that it yields cleanly to player input.
5. Review desktop and iPhone layouts, all four map edges, narrow and wide viewports, reduced-motion, both skip actions, and the ordinary no-skip path.

## Findings and intended corrections
- [x] 1. Era resume suppresses recovery → suppress only cinematic replay.
- [x] 2. Send mistaken for arrival → verify projection.
- [x] 3. Canceled moves → reacquire on release.
- [x] 4. Premature hand → gate on readiness.
- [x] 5. Clamped edge spotlight → hide until actionable.
- [x] 6. Hover with drag text → direction only.
- [x] 7. Six Sky → synchronize action hint.
- [x] 8. Placement canceled by scheduler → shared input predicate.
- [x] 9. Inherited follow → scope to subject.
- [x] 10. Competing focus keys → one guide state.
- [x] 11. Viewport edges → safe arrival and retention zones.
- [x] 12. Step ID switches → mechanical defaults.
- [x] 13. Tower falling back to City → exact kind.
- [x] 14. Lost narrative cues → retain valid pending shot.
- [x] 15. Movers → share framing and respect native tracking.
- [x] 16. Stale authoring guidance → revise docs.
- [x] 17. Resolve subject identity from live data.
- [x] 18. Separate action, subject and presentation.
- [x] 19. Common lifecycle from acquisition to recovery.
- [x] 20. Initial framing before instructions.
- [x] 21. Repeat recovery after every departure.
- [x] 22. Safe areas for HUD and aspect ratio.
- [x] 23. Readable zoom by subject.
- [x] 24. Yield to manual input and panels.
- [x] 25. Distinguish pending, moving, settled, interrupted and invalidated.
- [x] 26. Hand follows physical action.
- [x] 27. FocusPanel follows valid targets only.
- [x] 28. Contextual Six Sky.
- [x] 29. Remove drag instruction outside manual lessons.
- [x] 30. Coordinate narrative subjects with shots.
- [x] 31. Infer manual, frame, track, frontier, ui, cinematic.
- [x] 32. Map mechanic families to defaults.
- [x] 33. Resume interrupted objective without losing progress.
- [x] 34. Revalidate disappeared targets and alternatives.
- [x] 35. Release tracking between unrelated steps.
- [x] 36. Handle blocking panels and handoff to UI.
- [x] 37. Remove camera dependence on individual lesson names.
- [x] 38. Expose policy and subject in campaign editor.
- [x] 39. Advisory authoring diagnostics.
- [x] 40. Update skill and authoring references.
- [x] 41. Audit all twelve schools.
- [x] 42. Review degradation scenarios: pan/zoom, canceled motion, interrupts, target loss, alliances, occupied sites, panels, early completion, rotation, reorder and new steps.
