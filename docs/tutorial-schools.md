# Tutorial schools: systems and plans

Status: working plan. Handling rules live in the `sow-campaign-flow` skill; this file holds the audit and the per-school plans. When a school ships, fold its surviving facts into `campaign-authoring.md` and remove its section here (one source of truth).

## 0. What a school is

A school is a group of related tutorial lessons. In the adaptive FFA planner, `objectives` selects and celebrates school progress. `deploy_ffa` currently uses `flow: "graph"`, where `entry`, `next`, `routes` and `branch` determine reachability. Its `objectives` list does not create or celebrate schools, and a step's `objective` field does not connect it to another node. Every lesson can still use the shared camera, hand, Six Sky sprite hint and cuadro de diálogo. The upgrade school below is the first school written under that presentation rule.

For current camera behavior use the [workflow and school matrix](tutorial-guide-workflow.md). When moving steps, keep the intended subject and trigger together. A coastal city needs a fresh projection before deciding its site is lost. Navigation rechecks the opponent after each landing. For upgrades, preserve the chosen building ID across Era interruptions and use a legal frontier action during construction.

## 0b. Inconsistencies found (audit of `deploy_ffa.triggers.json`)

Measured by script over the graph and the English copy. The `emojis` entry remains in the legacy `objectives` array but has no active graph steps. Its greeting/help/threat guides were disconnected from the graph and lacked the school tag, so later graph cleanup removed them as unreachable. The owner had already selected these three lessons. See the [emoji school audit](tutorial-guide-workflow.md#emoji-school-audit-and-deterministic-behavior) for the deterministic simulation design. Exact response odds and which AI tiers react still need a balance decision.

1. **About 50 sprite hints are longer than four words** (the owner's rule: three, four at most). Examples: `city_to_nuclear`, `betrayal_attack_offering`, `rankings_close`.
2. **School tags are loose**: 14 steps have no `objective`, `automator` (4) and `dominate` (2) are not in `objectives`, and `victory` is listed but unused.
3. **Host side**: the guide rule is `auto` (she stands away from the target), but 10 guide steps and 8 objective steps use `left` or `right`.
4. **Hand labels**: 52 tap steps rely on the generic hand text ("Tap here") instead of their own action label. Decide which steps must name their action.
5. Free conquest uses a visible frontier action. A missing marker is intentional here.
6. The shared director now owns framing and recovery. See [authoring](campaign-authoring.md#tutorial-camera) and the [workflow](tutorial-guide-workflow.md).
7. **Dead CSS keyframe reference**: `main_menu.hud.css:8251` references `animation: sow-building-card-in`, which is not defined.
8. Alliance acceptance and request now guide their controls. The preceding introduction or map interaction owns the camera.

Every claim below is marked **confirmed** (read in code) or **to verify** (needs a check before it is built on).

## 1. Goal

Upgrade school: turn the long upgrade waits of `deploy_ffa` into lessons. The player learns how to raise districts and cities, which upgrade to pick for gold or troops, and how Towers become SAMs, while the clock runs and without new waiting UI.

Non-goals: a new planner, a new waiting widget (the old status text was deleted on purpose), new tests or checks (`sow-dist` and the test suites are deletion-only), anything that freezes or locks the flow.

## 2. What the waits are today

Tutorial durations (confirmed from `sow-core/src/building/core.rs` and `intent/buildings.rs`: upgrade ticks halved, 100 ms per tick). Not yet measured in the running game.

| Wait | Seconds |
|---|---|
| Foundations: Tower 2.5, Trading Post and Factory 1.7, Port and Camp 1.5, Farm 1.2, City 1.0 | 1–2.5 |
| City 1→2, 2→3 | 5, 6.6 |
| Camp 6→7, 7→8 | 10.6, 12 |
| Factory 1→2 (`+1`) | 4 |
| Camp 1→3 (Max, stops at the unlocked level) | 9.3 |
| Camp 3→6 (Max) | 24 |
| City 3→4, 4→5, 5→6 (one order each) | 8.3, 10, 11.6 |
| City 6→7, 7→8 | ~13, ~17 |

The long waits run unpaused and tell the player to keep conquering. Short waits stay as they are.

## 3. Systems we reuse (the canonical owners)

| Need | Owner | Facts |
|---|---|---|
| Order of lessons, ifs, fallbacks | `assets/campaign/deploy_ffa.triggers.json`, `sow-web/shell/campaign/runtime.ts`, `./sow m` | `next`, `routes`, `branch` (`then`/`else`), top-level `interrupts` that return to the interrupted step. The graph is authoritative; `ffa-objectives.ts` `choose()` is legacy and dead for `flow: "graph"`. **confirmed** |
| "Did the player upgrade?" | triggers `structure_upgrade`, `structure_level`, `city_upgrade` | `structure_upgrade` counts `StructureUpgraded` events, one per level start, for any kind. `structure_level` is the highest level of any single building of that kind. **confirmed** |
| Hold the clock while acting | `paused_action` (`UpgradeUntilStarted`, `BuildUntilStarted`, …) in `sow-client/src/app/state.rs` | Pauses stop building timers too. `_ready` wait steps use `pause_game: false`. **confirmed** |
| Spotlight | `dim_outside`, radial-gradient iris in `sow-web/shell/sow-focus-panel.ts` | Dark panel focus is intentional; pausing with it is not a bug. **confirmed** |
| Hand | `guide {kind, target, gesture}`; UI targets in `UI_TARGETS` (`sow-web/shell/campaign/rules.ts`) | A UI step needs its selector in `UI_TARGETS`; trigger action and guide target must match that key. **confirmed** |
| Plain action label | `_desktop_action` / `_mobile_action` copy keys, picked by `zoomMode() === "pinch"` | The label names the next action; it is not narration. **confirmed** |
| Camera | `camera` on a step, `resolveTutorialCamera` in `main_menu.tutorial.ts` | Rules and numbers in `campaign-authoring.md`. **confirmed** |
| Six Sky | `host` sprite, hint (≤ 4 words), cuadro de diálogo for scenes | Sprite hint does not pause; cuadro de diálogo does. **confirmed** (owner terms) |
| Hero reactions | `TutorialBeat` in `sow-core/src/engine/mod.rs` | A new beat needs a case there and a call at the event. **confirmed** |
| Gold cover | `grant_gold_on_enter`, dynamic loan | See section 5. |
| Troop cover | `refill_troops_on_enter` | Fills the local reserve to its current capacity when an authored step begins. |
| Copy | `sow-i18n/strings/<locale>/web.toml` | All 15 languages, in local speech, never literal. **confirmed** (owner, 2026-12-27) |

## 4. Game rules the lessons depend on

- **City, Camp and Tower unlock one level per quest.** The intro opens them at Lv 1 (the other kinds stay at 8) and each upgrade step carries its own `unlocks` for the level it asks for (`city_to_nuclear` opens City 6, the Hydrogen steps Camp 7, and so on; `upgrade_all_intro` opens 7 and `dominate_intro` 8). The Max button, Upgrade All and MAX ALL all stop at the unlocked level (`campaign_allows_building`), so an order never overshoots the quest. Unlocks only rise, and a step that is skipped by a branch is not a problem because each quest step opens what it needs itself. **confirmed**
- **The final goal is the `value` of `deploy_ffa_dominate`** (12% of the map). Progress shows as a share of that goal (6% of the map reads 50.00%), on the hand, with the same look during upgrade waits and in the final step. In the final step Six Sky's line never waits for a target: with nothing to attack on screen the hand points the way and the camera stays put. Copy never names the map percent. It counts all land from the start of the match and never resets, but only this step ends the tutorial, so a lesson is never cut short. **confirmed** (owner, 2026-12-27)
- **A sunk boat brings the warship lesson forward, once.** When an enemy ship sinks the player's boat (`boat_sunk`), `deploy_ffa_boat_sunk` says so and the existing Port and warship lesson runs, with the Port near the shore the boat left and the warship sent to where it sank; then `deploy_ffa_cross_again` retries the crossing. A second sinking, no coast for a Port, or losing the warship moves on to City level 4. The warship lesson that follows the crossing is skipped if the detour already taught it.
- **The sea lessons run together at City level 3**: way to the sea, boat, coastal City if no City reaches the sea, Port, warship, then City level 4. Without a sea shore (`has_shore`; a lake does not count), `deploy_ffa_sea_reach` (focus `sea`) sends the hand along the easiest land way to the sea, through free land, then tribes, then heroes. If allies or water close every way (`sea_blocked`), the sea lessons are skipped. `coast_city_building` is only a new City being founded by the sea, never an upgrade elsewhere. **confirmed** (owner, 2026-12-27)
- **A building never passes the level of the City that covers it** (`building_upgrade_level_cap`). Upgrade All raises Cities first, then the cheapest step of the lowest level, and may need several presses. **confirmed** (`sow-core/src/intent/upgrade_all.rs`)
- **One order can queue several levels**: `upgrade_targets` holds the target and the engine starts the next step each time one completes, so the player does not need to be present. **confirmed**
- **Tower at Lv 6 is a SAM; Camp at Lv 6 is a silo** (`BuildingKind::STRATEGIC_LEVEL`). No separate SAM building. **confirmed**
- **Farm houses troops; Camp has a secondary gold income.** The rest of the gold-versus-troops table (Trading Post, Factory, Tower) is **to verify** against `sow-core/src/building/core.rs` before any copy states it.

## 5. Gold: how Six Sky covers each step

Two mechanisms exist, both **confirmed**:

1. **Fixed grant** — `grant_gold_on_enter` on a step. Once per step (`runtime.rewardedCues`).
2. **Dynamic loan** — `tutorialGoldSpec` in `main_menu.tutorial.ts` sends `grant_campaign_gold`. It covers one nuke, one building placement, or one upgrade (`upgrade_kind`, optional `target_level`: the level of a `structure_level` trigger, or the level a `structure_upgrade` step unlocks, so the card shows `+1` beside Max). The engine raises gold to the quote plus 15% when the player is short, and the HUD shows one of four rotating Six Sky lines (`campaign_gold_loan_0..3`). The loan arrives before the card does: the select step (`building_selected`, hand on the building) lends what the upgrade step right after it will ask, so the card never opens short. When an upgrade card is open, the client sends its displayed price on entry and rechecks it after 1.5 s; the server covers the larger of that price and its own quote.

**Pause and the panel.** The loan changes the player's gold, not the snapshot tick. A paused game never advances the tick, and the HUD and cost caches are keyed by it, so a loan made under pause must drop them or the panel keeps the old gold and the Upgrade or Build button stays "short". `App::invalidate_paused_hud_state` (`sow-client/src/sim/turn.rs`) does that; the loan and every paused action call it. Any new campaign command that changes gold, troops or requests while paused must call it too. UI state a paused step waits on (fleet selection, Move targeting) belongs in the HUD change key (`HudScalarKey` in `web_menu.rs`); without it the paused Move lesson never saw its first click.

Gap: the dynamic loan does not cover **Upgrade All / MAX ALL** (a plan over many buildings, not one quote). Plan: for those lessons use `grant_gold_on_enter`, sized from the cost the card displays, and keep the loan for single upgrades. **Decision needed from the owner** if he wants the loan voice (the four lines) on plan purchases too; that would be a new loan kind.

Rule for every school step that spends gold: name which mechanism covers it in the step, and never rely on gold the player might not have.

## 5a. Troops: refill the reserve before an authored conquest

`refill_troops_on_enter: true` sends one offline tutorial command when that step becomes active. It raises the player's reserve to the current `max_troops` capacity, leaves an already-full or over-cap reserve alone, updates the paused HUD immediately, and does not alter armies already marching. Put it on steps that explicitly send the player to attack or conquer, including the 25% map objective; do not place it on a step that only scripts an enemy attack. **confirmed**

## 6. The lessons

Names say the mechanic, never a hero or a city. Pause rules: guided action steps pause; wait steps do not.

| # | Lesson | Steps (by mechanic) | Trigger | Hand target | Wait handling |
|---|---|---|---|---|---|
| A | Raise one district | `district_upgrade_intro` (cuadro de diálogo) → `district_upgrade_tap` | `structure_upgrade`, scope step | row upgrade button (new `UI_TARGETS` key, selector `[data-district-row-id] [data-upgrade-building-max]`, **to verify** markup) | `district_upgrade_ready` waits for the level, unpaused, keep conquering |
| B | Upgrade All in Range | `upgrade_all_intro` → `upgrade_all_tap` | `structure_upgrade`, scope step | `[data-upgrade-city-all-max]` | One press starts many upgrades; do **not** wait for all (see below) |
| C | MAX ALL | `max_all_tap` | `structure_upgrade`, scope step | `[data-upgrade-all-max-global]` | Same as B |
| D | Gold or troops | one scene after B | none | none | No wait |
| E | Tower to SAM | `sam_upgrade_tap` on a Tower to Lv 6 | `structure_level` Tower = 6 | card Max button | Long step runs unpaused while the player conquers |
| F | Nuke against SAM | `deploy_ffa_incoming_decoy`, `deploy_ffa_incoming_sam` | `incoming_nuke_landed` | none | Scripted strike; see below |

**Waiting for many upgrades.** `structure_level` is the highest level of a single building, and no metric counts "all". So a school step completes when the first building reaches the target; the others keep climbing on their own through `upgrade_targets`. We do not add an "all" metric; the lesson makes no promise about the rest.

**Max buttons.** The hand already picks the Max button when the trigger is `structure_level`, and the Plus-one button otherwise (`tutorial-guides.ts`). A lesson that wants Max uses a `structure_level` trigger; a lesson that wants "start something" uses `structure_upgrade`. Do not mix them in one step: changing a trigger type changes which button the hand shows and which levels the loan covers.

**The nuclear school goes tier by tier.** A Camp never passes the City that covers it, so each tier raises the City first and the Camp second, and one nuke follows each tier: City Lv 6 → Camp Lv 6 → Atom Bomb → warning and Tower to Lv 6 (SAM) → City Lv 7 → Camp Lv 7 → Hydrogen Bomb → Upgrade All and the Automator for buildings and troops (Economy and Conquest both on Balanced) → City Lv 8 → Camp Lv 8 → MIRV → Automator nukes (only the nuke switch; Conquest is set once, in the first visit). Lessons B and E are those steps (`deploy_ffa_upgrade_all_*`, `deploy_ffa_tower_to_sam`). The Rankings lesson still focuses second place on the map; the Atom, Hydrogen and MIRV lessons target the living enemy hero with the most territory among those bordering the player, then aims at the densest City cluster that fits inside the Atom radius. If no enemy hero borders the player, it falls back to the nearest enemy hero. Any launch of the lesson's bomb counts, wherever it lands; with no bomb selected the hand returns to its button. The intro already films that hero (`focus: "strike_neighbor"`, `camera.to: "nuke_target"`), so choosing the bomb moves nothing. On touch the aim starts on the target and the hand first teaches hold and drag, and keeps its words while the finger moves. Lifting the finger sets `nuke_aimed`; only then does a tap launch.

**Scripted strikes (lesson F).** Bots do not nuke the player by their own rules (IQ ≥ 100, own Lv 6 Camp, a legal target, and they avoid SAM-covered Cities), so the episode fires the missile itself: `campaign_nuke_on_enter: {attacker_faction_id, covered}` on a step sends `activate_campaign_nuke`, and `launch_campaign_nuke` (`sow-core/src/intent/nukes.rs`) puts one Atom bomb in the air from that faction's home, with no gold, silo or bot rule. After the first nuke `deploy_ffa_incoming_decoy` hits a City that is not the best one and is clear of its blast, so the player loses little; the camera rides the missile (`focus: "incoming_nuke"`) and 2 s after it lands the warning dialog explains the SAM. After Tower Lv 6, `deploy_ffa_incoming_sam` aims at the City under the SAM and the player sees it shot down. Both steps end on `incoming_nuke_landed` (`incoming_nukes_resolved` counts nukes fired by others that have landed or been intercepted, so the step cannot end before the missile exists). Branches skip a strike when the rival is dead or there is no decoy City (`decoy_city_available`), so the lesson never stalls.

**Districts while the City rises (Lv 3 to 6).** Each City level is its own order, so its Era policy opens when that level finishes; one Max order for several levels opens no policy until the last one, because the engine skips a City under construction. The lesson starts the order (`city_era4`, `city_era5`, `city_era6`, paused, `city_upgrade`) and goes straight to the districts: Factory, its `+1` and the Camp during Lv 4; Trading Post and Camp Max during Lv 5. Lv 6 has no district, so its wait is the conquest hand. A district the player already has skips its building steps and goes to its upgrade. After them `br_city_era4_done`, `br_city_era5_done` and `br_city_lv6` ask whether the City finished: if not, `city_era4_ready`, `city_era5_ready` or `city_to_nuclear` send the player to conquer until it does. A City that is upgrading still takes districts at its finished level (`tutorial_district_sites`, `tutorial_port_sites`).

**Conquer while it cooks.** Every `structure_level` wait works the same way, with no extra graph nodes. Once the order runs, the orchestrator closes the building card (`close_map_context_menu`, once per step) and the guide falls to the conquest hand: it points at what touches the border and, when that is off screen, the camera goes to it once per enemy, unless the player already moved the map; after that the hand points the way from the edge of the screen. The line comes from the shared pool `tutorial.campaign_conquer_wait_<start|half|almost>_0..2`: the phase follows the construction bar (40% and 75%, `almost` only on the last level asked) and each wait takes the next variant; the hint stays visible even when the hand flips between on-screen and off-screen. Chasing a rival by sea is not part of it: boats stay in the navigation school.

## 7. Writing and presentation standards

- **Names**: by mechanic and lesson; grep for an existing key before adding one.
- **Sprite hint**: three words, four at most, imperative. Explanation goes in the cuadro de diálogo.
- **Hand label**: the next action in plain words, with Click on desktop and Tap on touch (`_desktop_action` and `_mobile_action`).
- **Six Sky voice**: direct and educational, with subtle humor only. No slop, no filler, no invented jargon. The gold-loan lines are the model of her voice.
- **Dialog versus sprite**: say "cuadro de diálogo" (pauses) or "Six Sky sprite" (no pause) in every proposal, never a bare "dialogue".
- **Wording**: new copy is proposed to the owner in options first and applied only after he picks. Never invent wording he did not give.
- **Languages**: English and Spanish only; other locales stay on the old text.
- **Emotes**: reactions use the existing `TutorialBeat` path; a new beat is added only if a lesson needs one.

## 8. Open decisions and unknowns

1. **Loan voice on Upgrade All / MAX ALL**: fixed grant (existing) or a new loan kind. Recommendation: fixed grant.
2. **Gold-versus-troops table** (lesson D): verify each building's role in code before writing copy.
3. **District row selector** for lesson A: confirm the final markup in `main_menu.hud.ts` before adding the `UI_TARGETS` key.
4. **Measured wait times** in the running game; the table in section 2 is computed.

## 9. Build order

Each step is small, reuses an owner above, and ends with `cd sow-web && bunx tsc -p tsconfig.json --noEmit` and the campaign validator. The owner does visual acceptance in the running game.

1. Add the `UI_TARGETS` keys for A–C (data only, `rules.ts`).
2. Lesson A in the graph, with copy options approved first.
3. Lessons B and C; fixed gold grants sized from the card's displayed cost.
4. Lesson D scene (after the table is verified).
5. Lesson E (Tower to Lv 6).
6. Fold this file into `campaign-authoring.md` and delete it.

### Aid and betrayal

The Inbox decision requires Send or Ignore. Ignore turns the requester against the player. Send keeps the requester friendly and provokes the other ally if still allied. The threat shot introduces the traitor, then the hand follows that faction until elimination. Betraying an ally is declared first (radial Betray, border or not): the camera then shows the player’s traitor badge at home, and only after that the hand opens the way to the border and counts the attacks. Tower and Farm precede the player’s own request to the remaining ally. Skip that lesson if neither ally remains.
