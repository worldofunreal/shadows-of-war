/**
 * Haptics for key moments only.
 *
 * Haptics ride on the same cue stream as audio: Rust already decides *when* a cue is admitted
 * (per-event gaps, `playing_allowed`, one `UnderAttack` per entry into an attack), and the browser
 * shell plays UI cues through `AudioEngine.playUi`. This module only maps an admitted cue to a
 * vibration pattern, so there is no second event path to keep in sync.
 *
 * Deliberately NOT mapped: `LandCombat`, `AttackStalled`, `CascadeStep`, `LandExpand`, naval shots
 * and other per-tick combat cues. A battle is continuous, so only discrete moments buzz.
 *
 * Support: `navigator.vibrate` exists on Android browsers/TWA; iOS Safari and desktops lack it and
 * every call is a silent no-op there. A portal can supply its own vibrator
 * (`window.SOW_portalVibrate`, same contract as `navigator.vibrate`): Jest's SDK also ticks on
 * iPhone, during taps only. Haptics ignore the audio mute, they are not sound.
 */

import { ATTACK_FIRE_GAP_SEC, ATTACK_FIRE_WINDOW_SEC } from "./fire_fx.ts";
import {
    AudioCue,
    AUDIO_EVENT_STRIDE,
    type AudioCueId,
    CombatAudioSubtype,
    NukeAudioLevel,
    UiHeroBrowseSubtype,
} from "./types.ts";

type Pattern = number | readonly number[];

interface HapticSpec {
    pattern: Pattern | null;
    /** Key moments (result, being attacked, claim, hero, radial) interrupt a running tick pattern. */
    critical?: boolean;
}

const clamp01 = (v: number): number => (Number.isFinite(v) ? Math.min(1, Math.max(0, v)) : 0.5);
const lerp = (a: number, b: number, t: number): number => Math.round(a + (b - a) * t);

/** Gap kept after a pattern ends before a non-critical one may start (avoids buzz storms). */
const SETTLE_MS = 24;

let lastFireMs = -Infinity;

/** Follows the sound: a lone order beats twice with the double hit, feeding the flame beats once. */
function attackFirePattern(kind: number, intensity: number): Pattern {
    const now = performance.now();
    const feeding = now - lastFireMs < ATTACK_FIRE_WINDOW_SEC * 1000;
    lastFireMs = now;
    const first = lerp(12, 20, intensity) + (kind === CombatAudioSubtype.Human ? 6 : 0);
    return feeding ? first : [first, Math.round(ATTACK_FIRE_GAP_SEC * 1000) - first, Math.round(first * 1.3)];
}

const SPEC: Partial<Record<AudioCueId, (subtype: number, intensity: number) => HapticSpec>> = {
    // Any tap on menu/HUD surfaces (`pointerdown`), the lightest tick.
    [AudioCue.UiPress]: () => ({ pattern: 6 }),

    // The player sends an attack: one tap into Wilderness, the fire's double beat against rivals.
    [AudioCue.AttackOrder]: (subtype, intensity) => ({
        pattern: (subtype & 0x03) === CombatAudioSubtype.Wilderness
            ? lerp(10, 20, intensity)
            : attackFirePattern(subtype & 0x03, intensity),
    }),
    // Someone attacks the player: sharp double pulse, scaled by severity.
    [AudioCue.UnderAttack]: (_s, intensity) => {
        const pulse = lerp(28, 52, intensity);
        return { pattern: [pulse, 55, pulse], critical: true };
    },
    [AudioCue.CounterAttack]: () => ({ pattern: [18, 40, 18], critical: true }),
    [AudioCue.PlayerEliminated]: () => ({ pattern: [24, 40, 46] }),

    // Radial menu opening: its own short rising double tick.
    [AudioCue.UiRadialOpen]: () => ({ pattern: [8, 34, 16], critical: true }),

    // Hero change / roster browse.
    [AudioCue.UiHeroEquip]: () => ({ pattern: [16, 30, 26], critical: true }),
    [AudioCue.UiHeroBrowse]: (subtype) => ({
        pattern: subtype === UiHeroBrowseSubtype.Locked ? [8, 40, 8] : 7,
    }),

    // Rewards claimed and purchases.
    [AudioCue.UiCelebrationFanfare]: () => ({ pattern: [22, 40, 30], critical: true }),
    [AudioCue.UiCelebrationFly]: () => ({ pattern: 10 }),
    [AudioCue.UiCelebrationImpact]: () => ({ pattern: [34, 50, 60], critical: true }),
    [AudioCue.UiPurchaseSuccess]: () => ({ pattern: [18, 36, 30], critical: true }),

    // Match outcome.
    [AudioCue.Victory]: () => ({ pattern: [40, 60, 40, 60, 140], critical: true }),
    [AudioCue.Defeat]: () => ({ pattern: [220, 90, 90], critical: true }),

    // Heavy physical arrivals & nuclear detonations (distinct per bomb class).
    [AudioCue.DeployTroops]: () => ({ pattern: [22, 32, 38], critical: true }),
    [AudioCue.TransportLaunch]: () => ({ pattern: 14 }),
    [AudioCue.TransportLanded]: () => ({ pattern: [16, 26, 24] }),
    [AudioCue.NukeImpact]: (subtype) => {
        if (subtype === NukeAudioLevel.Hydrogen) {
            return { pattern: [50, 50, 95, 55, 110], critical: true };
        }
        if (subtype === NukeAudioLevel.MirvWarhead) {
            return { pattern: 24, critical: true };
        }
        return { pattern: [38, 45, 70], critical: true };
    },
};

let busyUntil = 0;
let enabled = true;

type Vibrate = (pattern: number | number[]) => boolean;

declare global {
    interface Window {
        SOW_portalVibrate?: Vibrate;
    }
}

function vibrator(): Vibrate | null {
    const portal = typeof window !== "undefined" ? window.SOW_portalVibrate : undefined;
    if (typeof portal === "function") return portal;
    if (typeof navigator !== "undefined" && typeof navigator.vibrate === "function")
        return (pattern) => navigator.vibrate(pattern);
    return null;
}

/** Player setting (`SettingsState.haptics`), mirrored through `AudioSettingsSnapshot.haptics`. */
export function setHapticsEnabled(value: boolean): void {
    enabled = value;
    const vibrate = vibrator();
    if (!value && vibrate) {
        try {
            vibrate(0);
        } catch {
            /* haptics are best-effort */
        }
    }
}

/** True when this browser can vibrate (Android); the settings row is hidden elsewhere. */
export function hapticsSupported(): boolean {
    return vibrator() !== null;
}

function patternMs(pattern: Pattern): number {
    return typeof pattern === "number" ? pattern : pattern.reduce((sum, ms) => sum + ms, 0);
}

/** Vibrates for an admitted cue, if it is one of the key moments and the device supports it. */
export function playHaptic(cue: AudioCueId, subtype = 0, intensity = 0.5): void {
    const spec = SPEC[cue];
    const vibrate = vibrator();
    if (!enabled || !spec || !vibrate) return;
    if (typeof document !== "undefined" && document.hidden) return;
    const { pattern, critical } = spec(subtype, clamp01(intensity));
    if (pattern === null) return;
    const now = typeof performance !== "undefined" ? performance.now() : Date.now();
    if (!critical && now < busyUntil) return;
    try {
        if (vibrate(pattern as number | number[])) {
            busyUntil = now + patternMs(pattern) + SETTLE_MS;
        }
    } catch {
        /* haptics are best-effort */
    }
}

/** Haptics for a Rust → JS cue batch (`[cueId, subtype, pan, gain, intensity, seed]` per cue). */
export function playHapticBatch(batch: Float32Array): void {
    for (let i = 0; i + AUDIO_EVENT_STRIDE <= batch.length; i += AUDIO_EVENT_STRIDE) {
        playHaptic(Math.round(batch[i]) as AudioCueId, batch[i + 1], batch[i + 4]);
    }
}
