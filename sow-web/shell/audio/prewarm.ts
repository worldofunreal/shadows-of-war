/**
 * Shared idle-time prewarm scheduler for heavy procedural audio banks.
 * Spreads cold DSP rendering across <= 4 ms idle slices after first user gesture
 * so gameplay taps never hit 80-400 ms synchronous stalls.
 */
import { prewarmDeploySteps } from "./deploy_orchestra.ts";
import { primeAttackFire } from "./fire_fx.ts";
import { prewarmNukeSteps } from "./nuke_fx.ts";
import { prewarmWaterSteps } from "./water_fx.ts";
import { prewarmWildernessSteps } from "./wilderness_fx.ts";

const startedContexts = new WeakSet<AudioContext>();
const queue: Generator<void, void, void>[] = [];
let paused = false;
let scheduled = false;

function nowMs(): number {
    return typeof performance !== "undefined" ? performance.now() : Date.now();
}

function* primeFireStep(): Generator<void, void, void> {
    primeAttackFire();
    yield;
}

function schedulePump(): void {
    if (paused || scheduled || queue.length === 0) return;
    scheduled = true;
    if (typeof requestIdleCallback === "function") {
        requestIdleCallback(pump, { timeout: 120 });
    } else {
        setTimeout(pump, 16);
    }
}

function pump(deadline?: IdleDeadline): void {
    scheduled = false;
    if (paused || queue.length === 0) return;
    const start = nowMs();
    while (queue.length > 0) {
        const current = queue[0];
        const res = current.next();
        if (res.done) {
            queue.shift();
        }
        if (queue.length === 0) return;
        if (nowMs() - start >= 4) break;
        if (deadline && deadline.timeRemaining() <= 4) break;
    }
    schedulePump();
}

/** Starts stepped idle prewarming once per `AudioContext`. */
export function startAudioPrewarm(ctx: AudioContext, isMobile: boolean): void {
    if (startedContexts.has(ctx)) return;
    startedContexts.add(ctx);
    queue.push(
        prewarmDeploySteps(ctx, isMobile),
        prewarmWildernessSteps(ctx, isMobile),
        primeFireStep(),
        prewarmWaterSteps(ctx, isMobile),
        prewarmNukeSteps(ctx, isMobile),
    );
    schedulePump();
}

/** Pauses or resumes background audio prewarming (e.g. on tab visibility changes). */
export function setPrewarmPaused(nextPaused: boolean): void {
    paused = nextPaused;
    if (!paused) {
        schedulePump();
    }
}
