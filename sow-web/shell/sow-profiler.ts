export type JsMetricName =
  | "state_json_parse"
  | "state_menu_shell"
  | "state_hud_handle"
  | "hud_era_view"
  | "hud_dom_core"
  | "hud_request_toasts"
  | "hud_notifications"
  | "hud_combat_ops"
  | "hud_leaderboard"
  | "hud_dev_tools"
  | "hover_card"
  | "diagnostics";

interface JsMetricSummary {
  samples: number;
  p50_ms: number;
  p95_ms: number;
  max_ms: number;
}

interface ProfilerTimelineSample {
  t_sec: number;
  timestamp: string;
  data: Record<string, unknown>;
}

const JS_METRIC_NAMES: JsMetricName[] = [
  "state_json_parse",
  "state_menu_shell",
  "state_hud_handle",
  "hud_era_view",
  "hud_dom_core",
  "hud_request_toasts",
  "hud_notifications",
  "hud_combat_ops",
  "hud_leaderboard",
  "hud_dev_tools",
  "hover_card",
  "diagnostics",
];

const RING_CAP = 120;
const RECORD_INTERVAL_MS = 3000;
const MAX_RECORD_SAMPLES = 600;

class JsMetricRing {
  private samples = new Float64Array(RING_CAP);
  private len = 0;
  private cursor = 0;

  push(ms: number): void {
    this.samples[this.cursor] = ms;
    this.cursor = (this.cursor + 1) % RING_CAP;
    if (this.len < RING_CAP) this.len++;
  }

  clear(): void {
    this.len = 0;
    this.cursor = 0;
  }

  summary(): JsMetricSummary {
    if (this.len === 0) {
      return { samples: 0, p50_ms: 0, p95_ms: 0, max_ms: 0 };
    }
    const arr = Array.from(this.samples.subarray(0, this.len)).sort(
      (a, b) => a - b,
    );
    const at = (q: number) =>
      arr[Math.max(0, Math.min(arr.length - 1, Math.ceil(arr.length * q) - 1))];
    const r = (v: number) => Math.round(v * 100) / 100;
    return {
      samples: this.len,
      p50_ms: r(at(0.5)),
      p95_ms: r(at(0.95)),
      max_ms: r(arr[arr.length - 1]),
    };
  }
}

const jsRings: Record<JsMetricName, JsMetricRing> = {
  state_json_parse: new JsMetricRing(),
  state_menu_shell: new JsMetricRing(),
  state_hud_handle: new JsMetricRing(),
  hud_era_view: new JsMetricRing(),
  hud_dom_core: new JsMetricRing(),
  hud_request_toasts: new JsMetricRing(),
  hud_notifications: new JsMetricRing(),
  hud_combat_ops: new JsMetricRing(),
  hud_leaderboard: new JsMetricRing(),
  hud_dev_tools: new JsMetricRing(),
  hover_card: new JsMetricRing(),
  diagnostics: new JsMetricRing(),
};

const rafGapRing = new JsMetricRing();

let active = false;
let recording = false;
let collapsed = false;
let startedAtMs = 0;
let lastRafTs = 0;
let rafId = 0;
let refreshTimer = 0;
let slowSampleTimer = 0;
let recordTimer = 0;
let longTaskObserver: PerformanceObserver | null = null;
let longTaskCount = 0;
let longTaskMaxMs = 0;
let cachedDomNodes = 0;
let cachedHeapUsedMb: number | null = null;
let cachedHeapLimitMb: number | null = null;
let hudNotifCount = 0;
let hudToastCount = 0;
let timeline: ProfilerTimelineSample[] = [];

let rootEl: HTMLElement | null = null;
let bodyEl: HTMLElement | null = null;
let statusEl: HTMLElement | null = null;
let recBtnEl: HTMLButtonElement | null = null;
let minBtnEl: HTMLButtonElement | null = null;
let styleInjected = false;

export function profilerActive(): boolean {
  return active;
}

export function recordJsMetric(name: JsMetricName, ms: number): void {
  if (!active || !Number.isFinite(ms)) return;
  jsRings[name].push(ms < 0 ? 0 : ms);
}

export function recordHudCounts(notifs: number, toasts: number): void {
  if (!active) return;
  hudNotifCount = notifs;
  hudToastCount = toasts;
}

function sampleBrowserState(): void {
  if (typeof document !== "undefined") {
    cachedDomNodes = document.getElementsByTagName("*").length;
  }
  const perfAny = performance as Performance & {
    memory?: { usedJSHeapSize: number; jsHeapSizeLimit: number };
  };
  if (perfAny && perfAny.memory) {
    cachedHeapUsedMb =
      Math.round((perfAny.memory.usedJSHeapSize / (1024 * 1024)) * 10) / 10;
    cachedHeapLimitMb =
      Math.round((perfAny.memory.jsHeapSizeLimit / (1024 * 1024)) * 10) / 10;
  }
}

function startRafProbe(): void {
  if (rafId || typeof window.requestAnimationFrame !== "function") return;
  lastRafTs = 0;
  const tick = (ts: number) => {
    if (!active) {
      rafId = 0;
      return;
    }
    if (lastRafTs > 0) {
      rafGapRing.push(ts - lastRafTs);
    }
    lastRafTs = ts;
    rafId = window.requestAnimationFrame(tick);
  };
  rafId = window.requestAnimationFrame(tick);
}

function stopRafProbe(): void {
  if (rafId && typeof window.cancelAnimationFrame === "function") {
    window.cancelAnimationFrame(rafId);
  }
  rafId = 0;
  lastRafTs = 0;
}

function startLongTaskObserver(): void {
  if (longTaskObserver || typeof PerformanceObserver === "undefined") return;
  try {
    longTaskObserver = new PerformanceObserver((list) => {
      for (const entry of list.getEntries()) {
        longTaskCount++;
        if (entry.duration > longTaskMaxMs) {
          longTaskMaxMs = Math.round(entry.duration * 100) / 100;
        }
      }
    });
    longTaskObserver.observe({ entryTypes: ["longtask"] });
  } catch {
    longTaskObserver = null;
  }
}

function stopLongTaskObserver(): void {
  if (longTaskObserver) {
    try {
      longTaskObserver.disconnect();
    } catch {
      /* ignore */
    }
    longTaskObserver = null;
  }
}

function parseRustReport(): Record<string, unknown> | null {
  if (typeof window.SOW_perf_report !== "function") return null;
  try {
    const raw = window.SOW_perf_report();
    return raw ? (JSON.parse(raw) as Record<string, unknown>) : null;
  } catch {
    return null;
  }
}

function buildSnapshot(includeTimeline: boolean): Record<string, unknown> {
  sampleBrowserState();
  const rust = parseRustReport();
  const tsMetrics: Record<string, JsMetricSummary> = {};
  for (const name of JS_METRIC_NAMES) {
    tsMetrics[name] = jsRings[name].summary();
  }
  const rafGap = rafGapRing.summary();
  const rafFps =
    rafGap.p50_ms > 0 ? Math.round((1000 / rafGap.p50_ms) * 10) / 10 : 0;
  const out: Record<string, unknown> = {
    meta: {
      timestamp: new Date().toISOString(),
      elapsed_sec:
        startedAtMs > 0
          ? Math.round(((performance.now() - startedAtMs) / 1000) * 10) / 10
          : 0,
      url: typeof location !== "undefined" ? location.href : "",
      viewport:
        typeof window !== "undefined"
          ? `${window.innerWidth}x${window.innerHeight}`
          : "",
      dpr: typeof window !== "undefined" ? window.devicePixelRatio : 1,
      userAgent: typeof navigator !== "undefined" ? navigator.userAgent : "",
    },
    rust,
    ts_hud: tsMetrics,
    browser: {
      raf_fps_p50: rafFps,
      raf_gap_ms: rafGap,
      long_tasks_count: longTaskCount,
      long_tasks_max_ms: longTaskMaxMs,
      dom_nodes: cachedDomNodes,
      js_heap_used_mb: cachedHeapUsedMb,
      js_heap_limit_mb: cachedHeapLimitMb,
      hud_active_notifs: hudNotifCount,
      hud_active_toasts: hudToastCount,
    },
  };
  if (includeTimeline) {
    out.recording = recording;
    out.timeline = timeline;
  }
  return out;
}

function pushTimelineSample(): void {
  if (!active) return;
  const snap = buildSnapshot(false);
  const tSec =
    startedAtMs > 0
      ? Math.round(((performance.now() - startedAtMs) / 1000) * 10) / 10
      : 0;
  timeline.push({
    t_sec: tSec,
    timestamp: new Date().toISOString(),
    data: snap,
  });
  const cap = recording ? MAX_RECORD_SAMPLES : 60;
  if (timeline.length > cap) {
    timeline.splice(0, timeline.length - cap);
  }
}

function startTimers(): void {
  if (!refreshTimer) {
    refreshTimer = window.setInterval(renderOverlay, 500);
  }
  if (!slowSampleTimer) {
    sampleBrowserState();
    slowSampleTimer = window.setInterval(sampleBrowserState, 2000);
  }
  if (!recordTimer) {
    recordTimer = window.setInterval(pushTimelineSample, RECORD_INTERVAL_MS);
  }
}

function stopTimers(): void {
  if (refreshTimer) {
    window.clearInterval(refreshTimer);
    refreshTimer = 0;
  }
  if (slowSampleTimer) {
    window.clearInterval(slowSampleTimer);
    slowSampleTimer = 0;
  }
  if (recordTimer) {
    window.clearInterval(recordTimer);
    recordTimer = 0;
  }
}

function injectStyles(): void {
  if (styleInjected || typeof document === "undefined") return;
  styleInjected = true;
  const style = document.createElement("style");
  style.id = "sow-profiler-style";
  style.textContent = `
#sow-prof-overlay{position:fixed;top:8px;left:8px;z-index:2147483640;width:430px;max-width:calc(100vw - 16px);max-height:calc(100vh - 16px);background:rgba(10,13,18,.92);color:#e6edf3;border:1px solid rgba(255,255,255,.16);border-radius:8px;font:11px/1.35 ui-monospace,SFMono-Regular,Menlo,Consolas,monospace;box-shadow:0 10px 30px rgba(0,0,0,.55);pointer-events:auto;display:flex;flex-direction:column;backdrop-filter:blur(6px)}
#sow-prof-overlay.is-collapsed{width:auto;min-width:250px}
#sow-prof-overlay.is-collapsed .sow-prof-body{display:none}
.sow-prof-hdr{display:flex;align-items:center;gap:6px;padding:6px 8px;background:rgba(255,255,255,.06);border-bottom:1px solid rgba(255,255,255,.1);cursor:move;user-select:none}
.sow-prof-title{font-weight:700;font-size:11px;letter-spacing:.03em;color:#f0f6fc}
.sow-prof-badge{padding:1px 5px;border-radius:4px;font-size:10px;font-weight:700;background:#1f6feb;color:#fff}
.sow-prof-badge.is-rec{background:#da3633}
.sow-prof-actions{margin-left:auto;display:flex;gap:4px}
.sow-prof-btn{background:rgba(255,255,255,.09);color:#e6edf3;border:1px solid rgba(255,255,255,.16);border-radius:4px;padding:2px 6px;font:inherit;font-size:10px;cursor:pointer}
.sow-prof-btn:hover{background:rgba(255,255,255,.18)}
.sow-prof-btn.is-active{background:#da3633;border-color:#f85149;color:#fff}
.sow-prof-body{overflow-y:auto;padding:6px 8px;display:flex;flex-direction:column;gap:7px}
.sow-prof-sec{border:1px solid rgba(255,255,255,.09);border-radius:6px;padding:5px 7px;background:rgba(255,255,255,.02)}
.sow-prof-sec h4{margin:0 0 4px;font-size:10px;text-transform:uppercase;letter-spacing:.06em;color:#8b949e;display:flex;justify-content:space-between}
.sow-prof-grid{display:grid;grid-template-columns:1fr 1fr;gap:2px 10px}
.sow-prof-row{display:flex;justify-content:space-between;align-items:center;gap:4px;white-space:nowrap}
.sow-prof-lbl{color:#9da7b3;overflow:hidden;text-overflow:ellipsis}
.sow-prof-val{font-variant-numeric:tabular-nums;font-weight:600}
.sow-prof-ok{color:#3fb950}
.sow-prof-warn{color:#d29922}
.sow-prof-hot{color:#f85149}
.sow-prof-meta{color:#8b949e;font-size:10px;margin-top:3px;word-break:break-word}
.sow-prof-spikes{font-size:10px;color:#c9d1d9;display:flex;flex-direction:column;gap:2px}
`;
  document.head.appendChild(style);
}

function makeDraggable(panel: HTMLElement, handle: HTMLElement): void {
  let dragging = false;
  let startX = 0;
  let startY = 0;
  let origLeft = 8;
  let origTop = 8;
  handle.addEventListener("pointerdown", (e) => {
    if ((e.target as HTMLElement).closest("button")) return;
    dragging = true;
    const rect = panel.getBoundingClientRect();
    origLeft = rect.left;
    origTop = rect.top;
    startX = e.clientX;
    startY = e.clientY;
    handle.setPointerCapture(e.pointerId);
  });
  handle.addEventListener("pointermove", (e) => {
    if (!dragging) return;
    const left = Math.max(
      0,
      Math.min(window.innerWidth - 120, origLeft + (e.clientX - startX)),
    );
    const top = Math.max(
      0,
      Math.min(window.innerHeight - 40, origTop + (e.clientY - startY)),
    );
    panel.style.left = `${left}px`;
    panel.style.top = `${top}px`;
  });
  handle.addEventListener("pointerup", () => {
    dragging = false;
  });
}

function ensureOverlay(): void {
  if (rootEl || typeof document === "undefined") return;
  injectStyles();
  const panel = document.createElement("aside");
  panel.id = "sow-prof-overlay";
  panel.innerHTML = `
    <div class="sow-prof-hdr">
      <span class="sow-prof-title">SOW PROFILER</span>
      <span class="sow-prof-badge" data-prof-status>LIVE</span>
      <div class="sow-prof-actions">
        <button type="button" class="sow-prof-btn" data-prof-act="rec">Rec</button>
        <button type="button" class="sow-prof-btn" data-prof-act="reset">Reset</button>
        <button type="button" class="sow-prof-btn" data-prof-act="copy">Copy</button>
        <button type="button" class="sow-prof-btn" data-prof-act="save">JSON</button>
        <button type="button" class="sow-prof-btn" data-prof-act="min">_</button>
        <button type="button" class="sow-prof-btn" data-prof-act="close">×</button>
      </div>
    </div>
    <div class="sow-prof-body" data-prof-body></div>
  `;
  document.body.appendChild(panel);
  rootEl = panel;
  bodyEl = panel.querySelector("[data-prof-body]");
  statusEl = panel.querySelector("[data-prof-status]");
  recBtnEl = panel.querySelector('[data-prof-act="rec"]');
  minBtnEl = panel.querySelector('[data-prof-act="min"]');

  const hdr = panel.querySelector<HTMLElement>(".sow-prof-hdr");
  if (hdr) makeDraggable(panel, hdr);

  panel.addEventListener("click", (e) => {
    const btn = (e.target as HTMLElement).closest<HTMLButtonElement>(
      "[data-prof-act]",
    );
    if (!btn) return;
    const act = btn.dataset.profAct;
    if (act === "rec") {
      if (recording) stopRecording();
      else startRecording();
    } else if (act === "reset") {
      reset();
    } else if (act === "copy") {
      void copyReport(btn);
    } else if (act === "save") {
      downloadReport();
    } else if (act === "min") {
      collapsed = !collapsed;
      panel.classList.toggle("is-collapsed", collapsed);
      if (minBtnEl) minBtnEl.textContent = collapsed ? "+" : "_";
    } else if (act === "close") {
      close();
    }
  });
}

function esc(v: unknown): string {
  return String(v ?? "")
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;");
}

function clsForMs(ms: number): string {
  if (ms >= 12) return "sow-prof-hot";
  if (ms >= 4) return "sow-prof-warn";
  return "sow-prof-ok";
}

function metricCell(
  label: string,
  entry: { p50_ms?: number; p95_ms?: number; max_ms?: number } | undefined,
): string {
  const p50 = Number(entry?.p50_ms || 0);
  const p95 = Number(entry?.p95_ms || 0);
  const max = Number(entry?.max_ms || 0);
  return `<div class="sow-prof-row"><span class="sow-prof-lbl">${esc(label)}</span><span class="sow-prof-val ${clsForMs(p95)}">${p50.toFixed(1)}/${p95.toFixed(1)}/${max.toFixed(1)}</span></div>`;
}

function renderOverlay(): void {
  if (!active || !bodyEl || collapsed) return;
  const snap = buildSnapshot(false);
  const rust = (snap.rust || {}) as Record<string, any>;
  const frame = (rust.frame || {}) as Record<string, any>;
  const sim = (rust.sim || {}) as Record<string, any>;
  const ai = (sim.ai || {}) as Record<string, any>;
  const counts = (rust.counts || {}) as Record<string, any>;
  const bridge = (rust.bridge || {}) as Record<string, any>;
  const gpu = (rust.gpu || {}) as Record<string, any>;
  const gLatest = (gpu.latest || {}) as Record<string, any>;
  const gMax = (gpu.max || {}) as Record<string, any>;
  const spikes = (rust.spikes || {}) as Record<string, any>;
  const ts = (snap.ts_hud || {}) as Record<string, JsMetricSummary>;
  const browser = (snap.browser || {}) as Record<string, any>;

  if (statusEl) {
    statusEl.textContent = recording ? `REC ${timeline.length}` : "LIVE";
    statusEl.classList.toggle("is-rec", recording);
  }
  if (recBtnEl) {
    recBtnEl.textContent = recording ? "Stop" : "Rec";
    recBtnEl.classList.toggle("is-active", recording);
  }

  const tpf = sim.ticks_per_frame || {};
  const payloadBytes = bridge.payload_bytes || {};
  const frameSpikes = Array.isArray(spikes.frames) ? spikes.frames.slice(0, 3) : [];
  const tickSpikes = Array.isArray(spikes.ticks) ? spikes.ticks.slice(0, 3) : [];

  bodyEl.innerHTML = `
    <div class="sow-prof-sec">
      <h4><span>1. Frame & Blade GPU (p50/p95/max ms)</span><span>rAF ${esc(browser.raf_fps_p50)} fps</span></h4>
      <div class="sow-prof-grid">
        ${metricCell("render_frame", frame.render_frame)}
        ${metricCell("gpu_wait", frame.gpu_wait)}
        ${metricCell("world_render", frame.world_render)}
        ${metricCell("ui_render", frame.ui_render)}
        ${metricCell("map_update", frame.map_update)}
        ${metricCell("map_draw", frame.map_draw)}
        ${metricCell("movers", frame.movers_render)}
        ${metricCell("blasts", frame.blasts_render)}
        ${metricCell("buildings", frame.buildings_render)}
        ${metricCell("nameplates", frame.nameplate_render)}
        ${metricCell("feedback", frame.feedback_render)}
        ${metricCell("emotes", frame.emote_bubbles_render)}
        ${metricCell("text_draw", frame.text_draw)}
        ${metricCell("gpu_submit", frame.gpu_submit)}
      </div>
      <div class="sow-prof-meta">GPU: text=${esc(gLatest.text_instances)} (max ${esc(gMax.text_instances)}) | blds=${esc(gLatest.building_rendered)} | movers=${esc(gLatest.mover_sprites)}/${esc(gLatest.mover_trails)}t | blasts=${esc(gLatest.blast_ground)}+${esc(gLatest.blast_air)} | chunks(o/c)=${esc(gLatest.map_owner_chunks)}/${esc(gLatest.map_clock_chunks)} | full=${esc(gpu.map_full_uploads_in_window)} | passes=${esc(gLatest.draw_passes)} | zoom=${esc(gLatest.camera_zoom)}</div>
    </div>
    <div class="sow-prof-sec">
      <h4><span>2. Sim & AI (Rust)</span><span>tick ${esc(counts.tick ?? "-")} | ${esc(tpf.p50 ?? 0)}/${esc(tpf.max ?? 0)} t/f (catchup ${esc(tpf.catchup_frames ?? 0)})</span></h4>
      <div class="sow-prof-grid">
        ${metricCell("update_sim", frame.update_sim)}
        ${metricCell("tick_total", sim.total)}
        ${metricCell("ai_think", sim.ai_think)}
        ${metricCell("combat", sim.combat)}
        ${metricCell("fleets", sim.fleets)}
        ${metricCell("snapshot", sim.snapshot)}
        ${metricCell("sim_analytics", frame.sim_analytics)}
        ${metricCell("events_fx", frame.sim_events_fx)}
        ${metricCell("ai.schedule", ai.schedule)}
        ${metricCell("ai.emotes", ai.emotes)}
        ${metricCell("ai.cache", ai.cache_refresh)}
        ${metricCell("ai.apply", ai.apply_intents)}
        ${metricCell("council_bld", ai.council_build)}
        ${metricCell("council_cmb", ai.council_combat)}
        ${metricCell("bot_bld", ai.bot_build)}
        ${metricCell("bot_cmb", ai.bot_combat)}
        ${metricCell("bot_dip", ai.bot_diplomacy)}
        ${metricCell("bot_flt", ai.bot_fleets)}
      </div>
      <div class="sow-prof-meta">Entities: alive=${esc(counts.alive_players ?? "-")} blds=${esc(counts.buildings ?? "-")} atks=${esc(counts.attacks ?? "-")} ships=${esc((counts.trade_ships ?? 0) + (counts.warships ?? 0) + (counts.transports ?? 0))} emotes=${esc(counts.active_emotes ?? 0)} dirty=${esc(counts.dirty_tile_updates ?? 0)} | Slots(C/G/N/T)=${esc(ai.slots_council?.latest ?? 0)}/${esc(ai.slots_ghost?.latest ?? 0)}/${esc(ai.slots_nation?.latest ?? 0)}/${esc(ai.slots_tribe?.latest ?? 0)}</div>
    </div>
    <div class="sow-prof-sec">
      <h4><span>3. Bridge & TypeScript HUD</span><span>${esc(bridge.publish_hz ?? 0)} pub/s | ${esc(bridge.kb_per_sec ?? 0)} KB/s</span></h4>
      <div class="sow-prof-grid">
        ${metricCell("menu_rust", frame.menu_rust_build)}
        ${metricCell("menu_js_call", frame.menu_js_call)}
        ${metricCell("json_parse", ts.state_json_parse)}
        ${metricCell("menu_shell", ts.state_menu_shell)}
        ${metricCell("hud_handle", ts.state_hud_handle)}
        ${metricCell("hud_dom", ts.hud_dom_core)}
        ${metricCell("hud_era", ts.hud_era_view)}
        ${metricCell("hud_notifs", ts.hud_notifications)}
        ${metricCell("hud_toasts", ts.hud_request_toasts)}
        ${metricCell("hud_ops", ts.hud_combat_ops)}
        ${metricCell("hud_board", ts.hud_leaderboard)}
        ${metricCell("hover_card", ts.hover_card)}
      </div>
      <div class="sow-prof-meta">Payload p95/max=${esc(Math.round((payloadBytes.p95 || 0) / 1024))}K/${esc(Math.round((payloadBytes.max || 0) / 1024))}K | DOM=${esc(browser.dom_nodes)} | LongTask=${esc(browser.long_tasks_count)} (max ${esc(browser.long_tasks_max_ms)}ms) | Heap=${esc(browser.js_heap_used_mb ?? "n/a")}MB | Notifs=${esc(browser.hud_active_notifs)} Toasts=${esc(browser.hud_active_toasts)}</div>
    </div>
    <div class="sow-prof-sec">
      <h4><span>4. Worst Spikes</span><span>timeline ${timeline.length} pts</span></h4>
      <div class="sow-prof-spikes">
        ${
          frameSpikes.length === 0 && tickSpikes.length === 0
            ? '<span class="sow-prof-lbl">Waiting for samples...</span>'
            : frameSpikes
                .map(
                  (f: any) =>
                    `<div>F t=${esc(f.tick)} <b class="${clsForMs(f.frame_ms)}">${esc(f.frame_ms)}ms</b> (sim=${esc(f.update_sim_ms)} wr=${esc(f.world_render_ms)} ui=${esc(f.ui_render_ms)} wait=${esc(f.gpu_wait_ms)} pub=${esc(f.menu_publish_ms)} tpf=${esc(f.ticks_processed)} dt=${esc(f.dirty_tiles)})</div>`,
                )
                .join("") +
              tickSpikes
                .map(
                  (t: any) =>
                    `<div>T t=${esc(t.tick)} <b class="${clsForMs(t.total_ms)}">${esc(t.total_ms)}ms</b> (ai=${esc(t.ai_think_ms)} cb=${esc(t.council_build_ms)} bb=${esc(t.bot_build_ms)} bc=${esc(t.bot_combat_ms)} cmb=${esc(t.combat_ms)} snp=${esc(t.snapshot_ms)} sl=${esc(t.slots)} b=${esc(t.buildings)})</div>`,
                )
                .join("")
        }
      </div>
    </div>
  `;
}

export function open(): void {
  if (typeof window === "undefined") return;
  active = true;
  if (startedAtMs === 0) startedAtMs = performance.now();
  window.SOW_perf_capture?.(true);
  ensureOverlay();
  if (rootEl) rootEl.hidden = false;
  startRafProbe();
  startLongTaskObserver();
  startTimers();
  renderOverlay();
}

export function close(): void {
  active = false;
  recording = false;
  stopTimers();
  stopRafProbe();
  stopLongTaskObserver();
  if (rootEl) rootEl.hidden = true;
}

export function toggle(): boolean {
  if (active) close();
  else open();
  return active;
}

export function startRecording(): void {
  if (!active) open();
  recording = true;
  pushTimelineSample();
  renderOverlay();
}

export function stopRecording(): void {
  recording = false;
  renderOverlay();
}

export function reset(): void {
  window.SOW_perf_reset?.();
  for (const name of JS_METRIC_NAMES) jsRings[name].clear();
  rafGapRing.clear();
  longTaskCount = 0;
  longTaskMaxMs = 0;
  timeline = [];
  startedAtMs = performance.now();
  renderOverlay();
}

async function copyReport(btn?: HTMLButtonElement): Promise<string> {
  const json = JSON.stringify(buildSnapshot(true), null, 2);
  try {
    await navigator.clipboard.writeText(json);
    if (btn) {
      const prev = btn.textContent;
      btn.textContent = "Copied!";
      window.setTimeout(() => {
        btn.textContent = prev;
      }, 1200);
    }
  } catch {
    /* clipboard blocked; still return JSON */
  }
  return json;
}

function downloadReport(): void {
  const json = JSON.stringify(buildSnapshot(true), null, 2);
  const blob = new Blob([json], { type: "application/json" });
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = `sow-perf-${Date.now()}.json`;
  document.body.appendChild(a);
  a.click();
  a.remove();
  URL.revokeObjectURL(url);
}

if (typeof window !== "undefined") {
  window.SOW_profiler = {
    open,
    close,
    toggle,
    isActive: profilerActive,
    startRecording,
    stopRecording,
    reset,
    snapshot: () => buildSnapshot(true),
    copyReport: () => copyReport(),
    downloadReport,
  };

  window.addEventListener("keydown", (e) => {
    if (!e.shiftKey || e.key !== "F3") return;
    const t = e.target as HTMLElement | null;
    if (
      t &&
      (t.tagName === "INPUT" ||
        t.tagName === "TEXTAREA" ||
        t.tagName === "SELECT" ||
        t.isContentEditable)
    ) {
      return;
    }
    e.preventDefault();
    toggle();
  });

  const search = typeof location !== "undefined" ? location.search : "";
  if (search.includes("perf=1")) {
    const bootOpen = () => open();
    if (document.readyState === "loading") {
      document.addEventListener("DOMContentLoaded", bootOpen, { once: true });
    } else {
      bootOpen();
    }
  }
}
