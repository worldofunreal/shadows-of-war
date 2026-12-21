# Tutorial schools: systems and plans

Status: working plan. Handling rules live in the `sow-campaign-flow` skill; this file holds the audit and the per-school plans. When a school ships, fold its surviving facts into `campaign-authoring.md` and remove its section here (one source of truth).

## 0. What a school is

A school is one lesson group of `deploy_ffa`: an entry of `objectives` in the trigger file, which the runtime counts and celebrates (`onSchoolComplete` → `celebrateSchool`). Steps join a school through their `objective` field. Every school uses the same three presentation channels (camera on the subject, hand with its label, Six Sky sprite hint) and the same cuadro de diálogo for explanation, as the skill defines. The upgrade school below is the first school written under that rule.

## 0b. Inconsistencies found (audit of `deploy_ffa.triggers.json`)

Measured by script over the graph and the English copy. The ten unreachable steps (older betrayal order, emote help/threat, one tribe hunt) were deleted with their unique copy. Fixing any of these changes player-facing text or structure, so each needs the owner's pick first.

1. **About 50 sprite hints are longer than four words** (the owner's rule: three, four at most). Examples: `inbox_open`, `city_to_nuclear`, `betrayal_attack_offering`, `rankings_close`.
2. **School tags are loose**: 14 steps have no `objective`, `automator` (4) and `dominate` (2) are not in `objectives`, and `victory` is listed but unused.
3. **Host side**: the guide rule is `auto` (she stands away from the target), but 10 guide steps and 8 objective steps use `left` or `right`.
4. **Hand labels**: 52 tap steps rely on the generic hand text ("Tap here") instead of their own action label. Decide which steps must name their action.
5. **`dominate` points at `assault` with no marker and no camera**, unlike every other faction-targeting step.
6. **Camera scheduler in `main_menu.tutorial.ts` still uses separate competing blocks** (`dialogueActive`, `currentStepCue`, `passedStepCue`, `preciseAttack`, `expansionAction`, `marker:`, `guideAutoFocus`) with separate keys and early `return`s (radial-menu races were mitigated, but unifying into one per-step scheduler remains open).
7. **Dead CSS keyframe reference**: `main_menu.hud.css:8251` references `animation: sow-building-card-in`, which is not defined.
8. **Leftover `[tap-debug]` logs** remain in `sow-client/src/sim/turn.rs`, `sow-client/src/input/intents.rs`, `sow-client/src/input/map_click.rs`, and `sow-web/shell/campaign/runtime.ts`.
9. **UI-guided steps with `camera` shots** (`deploy_ffa_ask_transfer`, `deploy_ffa_offer_accept`, `deploy_ffa_ally_request`, `deploy_ffa_resource_decision`) are now flagged as advisory warnings by `validateFlow()`; radial-menu targets already skip the shot when `targetMapMenuOpen` is true.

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
| Camp 1→6 (one Max order) | 33 |
| City 3→8 (one Max order) | 58 |

Only the last two are long. Both steps already run unpaused and `city_to_nuclear` already tells the player to keep conquering. Short waits stay as they are.

## 3. Systems we reuse (the canonical owners)

| Need | Owner | Facts |
|---|---|---|
| Order of lessons, ifs, fallbacks | `assets/campaign/deploy_ffa.triggers.json`, `sow-web/shell/campaign/runtime.ts`, `./sow m` | `next`, `routes`, `branch` (`then`/`else`), top-level `interrupts` that return to the interrupted step. The graph is authoritative; `ffa-objectives.ts` `choose()` is legacy and dead for `flow: "graph"`. **confirmed** |
| "Did the player upgrade?" | triggers `structure_upgrade`, `structure_level`, `city_upgrade` | `structure_upgrade` counts `StructureUpgraded` events, one per level start, for any kind. `structure_level` is the highest level of any single building of that kind. **confirmed** |
| Hold the clock while acting | `paused_action` (`UpgradeUntilStarted`, `BuildUntilStarted`, …) in `sow-client/src/app/state.rs` | Pauses stop building timers too. `_ready` wait steps use `pause_game: false`. **confirmed** |
| Spotlight | `dim_outside`, `focusPanel`, round cutouts in `sow-web/shell/sow-campaign-view.ts` | Dark panel focus is intentional; pausing with it is not a bug. **confirmed** |
| Hand | `guide {kind, target, gesture}`; UI targets in `UI_TARGETS` (`sow-web/shell/campaign/rules.ts`) | A UI step needs its selector in `UI_TARGETS`; trigger action and guide target must match that key. **confirmed** |
| Plain action label | `_desktop_action` / `_mobile_action` copy keys, picked by `zoomMode() === "pinch"` | The label names the next action; it is not narration. **confirmed** |
| Camera | `camera` on a step, `resolveTutorialCamera` in `main_menu.tutorial.ts` | Rules and numbers in `campaign-authoring.md`. **confirmed** |
| Six Sky | `host` sprite, hint (≤ 4 words), cuadro de diálogo for scenes | Sprite hint does not pause; cuadro de diálogo does. **confirmed** (owner terms) |
| Hero reactions | `TutorialBeat` in `sow-core/src/engine/mod.rs` | A new beat needs a case there and a call at the event. **confirmed** |
| Gold cover | `grant_gold_on_enter`, dynamic loan | See section 5. |
| Copy | `sow-i18n/strings/{en,es}/web.toml` | Other locales only when the owner says so. **confirmed** |

## 4. Game rules the lessons depend on

- **Every building level is unlocked from the intro** (`deploy_ffa_intro.unlocks`: all kinds to 8). The player can already press Upgrade All or MAX ALL at any time; gold is the only brake. **confirmed**
- **A building never passes the level of the City that covers it** (`building_upgrade_level_cap`). Upgrade All raises Cities first, then the cheapest step of the lowest level, and may need several presses. **confirmed** (`sow-core/src/intent/upgrade_all.rs`)
- **One order can queue several levels**: `upgrade_targets` holds the target and the engine starts the next step each time one completes, so the player does not need to be present. **confirmed**
- **Tower at Lv 6 is a SAM; Camp at Lv 6 is a silo** (`BuildingKind::STRATEGIC_LEVEL`). No separate SAM building. **confirmed**
- **Farm houses troops; Camp has a secondary gold income.** The rest of the gold-versus-troops table (Trading Post, Factory, Tower) is **to verify** against `sow-core/src/building/core.rs` before any copy states it.

## 5. Gold: how Six Sky covers each step

Two mechanisms exist, both **confirmed**:

1. **Fixed grant** — `grant_gold_on_enter` on a step. Once per step (`runtime.rewardedCues`).
2. **Dynamic loan** — `tutorialGoldSpec` in `main_menu.tutorial.ts` sends `grant_campaign_gold`. It covers one nuke, one building placement, or one upgrade (`upgrade_kind`, optional `target_level`). The engine raises gold to the quote plus 15% when the player is short, and the HUD shows one of four rotating Six Sky lines (`campaign_gold_loan_0..3`). When an upgrade card is open, the client sends its displayed price on entry and rechecks it after 1.5 s; the server covers the larger of that price and its own quote.

**Pause and the panel.** The loan changes the player's gold, not the snapshot tick. A paused game never advances the tick, and the HUD and cost caches are keyed by it, so a loan made under pause must drop them or the panel keeps the old gold and the Upgrade or Build button stays "short". `App::invalidate_paused_hud_state` (`sow-client/src/sim/turn.rs`) does that; the loan and every paused action call it. Any new campaign command that changes gold, troops or requests while paused must call it too.

Gap: the dynamic loan does not cover **Upgrade All / MAX ALL** (a plan over many buildings, not one quote). Plan: for those lessons use `grant_gold_on_enter`, sized from the cost the card displays, and keep the loan for single upgrades. **Decision needed from the owner** if he wants the loan voice (the four lines) on plan purchases too; that would be a new loan kind.

Rule for every school step that spends gold: name which mechanism covers it in the step, and never rely on gold the player might not have.

## 6. The lessons

Names say the mechanic, never a hero or a city. Pause rules: guided action steps pause; wait steps do not.

| # | Lesson | Steps (by mechanic) | Trigger | Hand target | Wait handling |
|---|---|---|---|---|---|
| A | Raise one district | `district_upgrade_intro` (cuadro de diálogo) → `district_upgrade_tap` | `structure_upgrade`, scope step | row upgrade button (new `UI_TARGETS` key, selector `[data-district-row-id] [data-upgrade-building-max]`, **to verify** markup) | `district_upgrade_ready` waits for the level, unpaused, keep conquering |
| B | Upgrade All in Range | `upgrade_all_intro` → `upgrade_all_tap` | `structure_upgrade`, scope step | `[data-upgrade-city-all-max]` | One press starts many upgrades; do **not** wait for all (see below) |
| C | MAX ALL | `max_all_tap` | `structure_upgrade`, scope step | `[data-upgrade-all-max-global]` | Same as B |
| D | Gold or troops | one scene after B | none | none | No wait |
| E | Tower to SAM | `sam_upgrade_tap` on a Tower to Lv 6 | `structure_level` Tower = 6 | card Max button | Long step runs unpaused while the player conquers |
| F | Nuke against SAM (optional) | needs a new campaign command | see section 8 | — | — |

**Waiting for many upgrades.** `structure_level` is the highest level of a single building, and no metric counts "all". So a school step completes when the first building reaches the target; the others keep climbing on their own through `upgrade_targets`. We do not add an "all" metric; the lesson makes no promise about the rest.

**Max buttons.** The hand already picks the Max button when the trigger is `structure_level`, and the Plus-one button otherwise (`tutorial-guides.ts`). A lesson that wants Max uses a `structure_level` trigger; a lesson that wants "start something" uses `structure_upgrade`. Do not mix them in one step: changing a trigger type changes which button the hand shows and which levels the loan covers.

**Placement of the long waits.** The City 3→8 and Camp 1→6 steps stay as they are. Lessons A–E use the existing 5–13 s waits as their action time.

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
3. **Nuke against SAM (lesson F)**: bots launch nukes only with IQ ≥ 100 (the episode sets `bot_iq: 60`), a Lv 6 Camp of their own, a legal target (the rival has `can_attack_player: false`), and they avoid SAM-covered targets by design. The engine has no hook to force a launch. Option: one small campaign command, modeled on `ActivateCampaignAssault`, that fires one missile from the rival at the player's covered City. Needs owner approval as new design.
4. **District row selector** for lesson A: confirm the final markup in `main_menu.hud.ts` before adding the `UI_TARGETS` key.
5. **Measured wait times** in the running game; the table in section 2 is computed.

## 9. Build order

Each step is small, reuses an owner above, and ends with `cd sow-web && bunx tsc -p tsconfig.json --noEmit` and the campaign validator. The owner does visual acceptance in the running game.

1. Add the `UI_TARGETS` keys for A–C (data only, `rules.ts`).
2. Lesson A in the graph, with copy options approved first.
3. Lessons B and C; fixed gold grants sized from the card's displayed cost.
4. Lesson D scene (after the table is verified).
5. Lesson E (Tower to Lv 6).
6. Decide lesson F; if approved, the campaign command and the data step.
7. Fold this file into `campaign-authoring.md` and delete it.
