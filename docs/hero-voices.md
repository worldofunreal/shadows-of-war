# Hero Voices Plan (ElevenLabs v4 + Lazy Opus)

Single source of truth for hero voice barks in *Shadows of War*. This document records the validated design before building the generator pipeline and runtime loader.

## 1. Scope & Cost (Enabled Heroes Only)

Catalog source: `assets/geo_entities.json` (`hero.enabled` defaults to `true`; skip `enabled: false`).

- **Enabled heroes:** **122** (of 136 total heroes; 14 disabled heroes are excluded).
  - Skipped disabled IDs: `kinichil_kab`, `siyaj_kawiil`, `yuknoom_yichaak_kahk`, `itzamnaaj_bahlam`, `itzamnaaj_kawiil`, `yuknoom_took_kawiil`, `yikin_chan_kawiil`, `matoaka`, `thusnelda_cherusci`, `sor_juana_ines_de_la_cruz`, `erendira`, `tarenorerer`, `nafanua`, `fredegunda`.
- **Clips per hero:** **17** (matches `EMOTE_CYCLE_SIZE = 6` and `EMOTE_VARIANT_COUNT = 3` in `sow-core/src/emote.rs`, plus hero select & death):
  - `select` (1) — played when picking/confirming the hero in Main Menu Hero Selection and the campaign mulligan; a warm, charismatic line inviting the player to lead with that hero
  - `greet_0..2` (3)
  - `threat_0..2` (3)
  - `celebrate_0..2` (3)
  - `help_0..2` (3)
  - `annoyed_0..2` (3 shared escalating lines beyond the first 3, StarCraft unit-bark style)
  - `death` (1)
- **Model:** `eleven_v4` with inline acting tags (`[shouting fiercely]`, `[chuckles softly]`, `[laughs triumphantly]`, `[groans]`, `[heavy sigh]`, `[gasps]`, `[deathrattle]`, `[weak whisper]`).
  - Typical settings: `stability: 0.25–0.38`, `similarity_boost: 0.78`, `style: 0.85`, `use_speaker_boost: true`.
  - Use **character/game voices** (Voice Design / Voice Library), not flat narrator premades.
- **Format:** Opus mono `24 kbps`, normalized with `ffmpeg loudnorm` to `-16 LUFS` so no hero screams louder than another.
  - Observed real clip size in scratch tests: `3.7–14.8 KB` (avg ~`7.8 KB`).

| Scope | Clips (17/hero) | Est. chars (~45/line) | `eleven_v4` API (\$0.08/1k chars) | Est. Opus size |
|---|---:|---:|---:|---:|
| **1 hero** | 17 | ~765 | **~\$0.06** | ~133 KB |
| **10 archetypes** (fallback) | 170 | ~7,650 | **~\$0.61** | ~1.33 MB |
| **Top 15 flagship heroes** | 255 | ~11,475 | **~\$0.92** | ~2.0 MB |
| **All 122 enabled heroes** | 2,074 | ~93,330 | **~\$7.47** | ~16.2 MB |

One-time generation cost (not per player/match). Even with occasional `--reroll` takes, all 122 enabled heroes fit comfortably in 1 month of ElevenLabs Creator (\$22 / 121k credits).

## 2. Language & Dead Languages

- **Bubble text stays localized** across all 15 UI locales (`sow-i18n/strings/`).
- **Audio uses 1 native language per hero** (same approach as *Age of Empires* / *Tekken* — never 15× audio copies).
- **Dead / ancient / low-resource languages** (Maya, Nahuatl, Latin, Ancient Greek, Egyptian, Akkadian, IsiZulu, Old Celtic): keep lines as short **2–4 word iconic phonetic war cries** rather than long prose. Validated with `eleven_v4` in prototype tests.

## 3. Streaming / Lazy-Load & Memory Strategy

Zero weight on initial load, WASM bundle, or Jest package.

Because each `.opus` clip is `~6–12 KB` (1–2 s), **lazy-load per clip (not chunked HTTP streaming)** is faster, simpler, and fully compatible with iOS Safari / WebAudio:

1. **Boot / initial load (and Jest):** `0 KB` downloaded. Nothing blocks loading or enters the WASM bundle.
2. **Hero selection (Main Menu / mulligan):**
   - Fetch tiny `manifest.json` (~10 KB) in the background (non-blocking).
   - When the player picks/clicks a hero, prioritize `select.opus` (~8 KB) so the invitation line plays right away, then preload that hero's remaining 16 clips (~125 KB) in the background (finishing during the 15 s deployment).
   - If the player browses multiple heroes in Hero Selection, only each clicked hero's `select.opus` (~8 KB) is fetched on demand (cached afterward).
3. **In-match lazy on-demand for others:** the first time an eligible rival/ally speaks to you, fetch **only that clip** (~`6–12 KB`), cache with HTTP cache headers (immutable hashed URLs) + optional Cache API.
   - Never block or emit awkward silence while loading: fall back immediately to the existing procedural `playEmote` in `sow-web/shell/audio/world_fx.ts`.
4. **Mute respect:** when audio is muted, download `0` bytes.
5. **Bounded RAM cache (LRU):** decode and retain `AudioBuffer`s for at most `12–16` recent heroes (~`8–12 MB` uncompressed PCM), evicting the oldest to protect mobile memory.
6. **Hosting:** serve `.opus` from **R2 / CDN** when scaling past a handful of heroes (~16 MB total) so git and Jest builds stay lean. (For an initial archetype + flagship slice, `assets/audio/voices/` is acceptable.)

## 4. Spam, Polyphony & Privacy Model

Visual bubbles remain **public** for all entities. **Voice playback is selective:**

- **Audience gate (only play voice if at least one holds):**
  1. Speaker is the local player's hero (attack clicks, `Help`, `Celebrate`, `annoyed`).
  2. `active.directed_to === my_player_id` (rival threatening/attacking you, ally greeting/celebrating/asking you).
  3. Direct user interaction or active campaign step with that entity.
- **Voice polyphony = `1`:** heroes never talk over each other. A higher-priority cue (local player > `directed_to === me` > interaction) applies a `60 ms` fade-out to the active clip and takes over.
- **Cooldowns:**
  - Local player `AttackOrdered` → `Threat`: `0.9 s`, rotates 3 variants and escalates to `annoyed_0..2` inside a `6 s` burst window (already implemented in `sow-core/src/emote.rs`).
  - Local player `TerritoryLost` → `Help`: `6.0 s`.
  - Local player `AllianceFormed` → `Celebrate`: `1.0 s`.
  - Same rival/NPC voice: `8–12 s`.
  - Background third-party chatter: muted by default.

## 5. Reproducible Per-Hero Pipeline

To add any new hero later without re-paying existing clips:

1. **`scripts/voices/heroes.json`** (single source of truth):
   - Per enabled `hero_id`: `voice_id`, `lang`, `fallback_archetype`, `voice_settings`, and the 17 lines (`select`, `greet[3]`, `threat[3]`, `celebrate[3]`, `help[3]`, `annoyed[3]`, `death`).
2. **`scripts/voices/lock.json`** (incremental cache):
   - Stores `sha1(voice_id, model_id, text, voice_settings)` for each generated clip. Re-running only hits ElevenLabs for new or edited lines.
3. **`scripts/voices/generate.py`**:
   - Reads `ELEVENLABS_API_KEY` from environment only (never committed or logged).
   - Calls `POST /v1/text-to-speech/{voice_id}` with `model_id: "eleven_v4"`.
   - Normalizes loudness via `ffmpeg loudnorm` (`-16 LUFS`) and encodes Opus mono `24 kbps`.
   - Outputs `<hero_id>/<emote>_<idx>.opus`, `manifest.json`, and a local `preview.html`.
   - Supports `--hero <id>` and `--reroll <hero>:<emote>:<idx>` to redo a single take.
4. **Runtime module (`sow-web/shell/audio/voices.ts`)**:
   - Resolves `hero_id` → manifest (or `fallback_archetype`), enforces the audience gate + polyphony `1` + LRU cache, and falls back to `playEmote` on cache miss/error.

## 6. ElevenLabs API Permissions & Security

- Never store or paste API keys in git or chat; export `ELEVENLABS_API_KEY` locally. Rotate any key previously shared in chat.
- Permissions verified on the test key:
  - `text_to_speech`: enabled (`eleven_v4` + inline tags work).
  - `voice_generation` (Voice Design), `sound_generation` (isolated SFX API for clean deathrattles/grunts if needed), `voices_read`, `user_read`: disabled on that key — enable on a new key if designing custom voices or generating isolated SFX.

## 7. Current Status

- **Done in repo:**
  - Centralized human auto-emote rules (`AutoEmoteEvent`, `AUTO_EMOTE_RULES`, `express_auto_rule`, `AttackOrdered` → `Threat` on click/tap, `TerritoryLost` → `Help`, `AllianceFormed` → `Celebrate`, rotating 3 variants + 3 annoyed) in `sow-core/src/emote.rs`, `sow-core/src/intent/apply.rs`, and `sow-core/src/engine/tick.rs`.
  - Voice manifest (`scripts/voices/heroes.json`: 10 archetypes + 5 flagship heroes, 17 clips each).
  - Incremental generator CLI (`scripts/voices/generate.py`: `eleven_v4`, SHA-1 `lock.json`, `ffmpeg loudnorm -16 LUFS`, Opus mono 24 kbps, `--dry-run`, `--hero`, `--archetypes`, `--reroll`, skips disabled heroes).
  - Lazy-loaded runtime player (`sow-web/shell/audio/voices.ts`, wired to shared `audioEngine.getVoiceBus()` & `isMuted()`).
  - Reusable agent skill: `.agents/skills/sow-hero-voices/SKILL.md`.
- **Validated in scratch prototypes (not in repo):**
  - Pure WebAudio DSP/borucas rejected due to low quality.
  - `eleven_v4` acting tags + dead languages verified at `3.7–14.8 KB` per Opus 24 kbps clip.
- **Next steps (when ready to spend credits):**
  1. Confirm hosting target (R2/CDN via `--out-dir` vs `assets/audio/voices/`).
  2. Replace `REPLACE_WITH_VOICE_ID` entries in `scripts/voices/heroes.json` with character/game `voice_id`s (and rotate the key shared in chat).
  3. Run `scripts/voices/generate.py --dry-run`, then generate archetypes + flagship heroes and wire `heroVoices.playSelect` / `heroVoices.playEmote` into Hero Selection and match emotes.
