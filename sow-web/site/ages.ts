import { eraName } from "../shell/building-lines.ts";

// Ages page: one painted scene per age (assets/shell/eras/<age>.webp) and a find-the-landmark
// game. Each landmark's box is [left, top, right, bottom] in percent of the scene.

type Box = [number, number, number, number];
type Landmark = { en: string; es: string; box: Box };
type Age = { key: string; index: number; landmarks: Landmark[] };

const AGES: Age[] = [
  {
    key: "ancient",
    index: 0,
    landmarks: [
      { en: "Great Pyramid of Giza", es: "Gran Pirámide de Giza", box: [10, 5, 27, 21] },
      { en: "Great Sphinx", es: "Esfinge", box: [21, 18, 32, 28] },
      { en: "Stonehenge", es: "Stonehenge", box: [34, 24, 51, 33] },
      { en: "Ziggurat of Ur", es: "Zigurat de Ur", box: [66, 8, 83, 22] },
      { en: "Karnak Temple", es: "Templo de Karnak", box: [39, 25, 78, 56] },
      { en: "Göbekli Tepe", es: "Göbekli Tepe", box: [3, 26, 29, 45] },
      { en: "Olmec Head", es: "Cabeza Olmeca", box: [3, 47, 20, 77] },
      { en: "Great Bath of Mohenjo-daro", es: "Gran Baño de Mohenjo-Daro", box: [20, 55, 60, 78] },
      { en: "Palace of Knossos", es: "Palacio de Knossos", box: [68, 44, 98, 70] },
      { en: "Ishtar Gate", es: "Puerta de Ishtar", box: [76, 22, 100, 44] },
    ],
  },
  {
    key: "classical",
    index: 1,
    landmarks: [
      { en: "Parthenon", es: "Partenón", box: [14, 27, 31, 42] },
      { en: "Colosseum", es: "Coliseo", box: [59, 12, 72, 22] },
      { en: "Pantheon", es: "Panteón", box: [36, 19, 52, 38] },
      { en: "Lighthouse of Alexandria", es: "Faro de Alejandría", box: [86, 4, 97, 21] },
      { en: "Terracotta Army", es: "Ejército de Terracota", box: [0, 45, 36, 65] },
      { en: "Petra", es: "Petra", box: [0, 1, 19, 24] },
      { en: "Great Wall", es: "Gran Muralla", box: [15, 5, 55, 20] },
      { en: "Temple of Artemis", es: "Templo de Artemisa", box: [65, 26, 86, 48] },
      { en: "Mausoleum at Halicarnassus", es: "Mausoleo de Halicarnaso", box: [39, 39, 62, 67] },
      { en: "El Castillo, Chichén Itzá", es: "El Castillo, Chichén Itzá", box: [71, 14, 80, 23] },
      { en: "Theatre of Epidaurus", es: "Teatro de Epidauro", box: [60, 61, 96, 90] },
      { en: "Trajan's Column", es: "Columna de Trajano", box: [8, 29, 15, 90] },
    ],
  },
  {
    key: "medieval",
    index: 2,
    landmarks: [
      { en: "Notre-Dame", es: "Notre-Dame", box: [21, 22, 32, 41] },
      { en: "Angkor Wat", es: "Angkor Wat", box: [41, 7, 59, 22] },
      { en: "Hagia Sophia", es: "Santa Sofía", box: [45, 36, 68, 62] },
      { en: "Alhambra", es: "Alhambra", box: [47, 19, 80, 38] },
      { en: "Kinkaku-ji", es: "Kinkaku-ji", box: [72, 43, 82, 57] },
      { en: "Machu Picchu", es: "Machu Picchu", box: [80, 6, 100, 33] },
      { en: "Great Zimbabwe", es: "Gran Zimbabwe", box: [3, 54, 16, 67] },
      { en: "Chartres Cathedral", es: "Catedral de Chartres", box: [11, 26, 23, 54] },
      { en: "Borobudur", es: "Borobudur", box: [75, 50, 97, 74] },
      { en: "Djinguereber Mosque, Timbuktu", es: "Mezquita Djinguereber, Tombuctú", box: [82, 30, 96, 47] },
      { en: "Krak des Chevaliers", es: "Krak des Chevaliers", box: [21, 42, 47, 70] },
      { en: "Westminster Abbey", es: "Abadía de Westminster", box: [1, 14, 13, 39] },
    ],
  },
  { key: "renaissance", index: 3, landmarks: [] },
  {
    key: "industrial",
    index: 4,
    landmarks: [
      { en: "Eiffel Tower", es: "Torre Eiffel", box: [8, 1, 13, 15] },
      { en: "Statue of Liberty", es: "Estatua de la Libertad", box: [88, 24, 99, 48] },
      { en: "Big Ben", es: "Big Ben", box: [32, 2, 54, 26] },
      { en: "Brooklyn Bridge", es: "Puente de Brooklyn", box: [75, 10, 100, 21] },
      { en: "Crystal Palace", es: "Crystal Palace", box: [40, 26, 63, 40] },
      { en: "Clifton Suspension Bridge", es: "Puente Colgante de Clifton", box: [0, 20, 42, 40] },
      { en: "Neuschwanstein", es: "Neuschwanstein", box: [64, 2, 82, 30] },
      { en: "Suez Canal", es: "Canal de Suez", box: [67, 72, 100, 98] },
      { en: "Golden Spike", es: "Golden Spike", box: [3, 72, 45, 98] },
      { en: "Meiji factory", es: "Fábrica Meiji", box: [57, 44, 96, 74] },
      { en: "St Pancras", es: "St Pancras", box: [0, 33, 35, 82] },
      { en: "Vienna State Opera", es: "Ópera de Viena", box: [39, 36, 70, 60] },
    ],
  },
  {
    key: "atomic",
    index: 5,
    landmarks: [
      { en: "United Nations, New York", es: "ONU, Nueva York", box: [17, 29, 29, 66] },
      { en: "Sydney Opera House", es: "Ópera de Sídney", box: [75, 28, 92, 40] },
      { en: "Cathedral of Brasília", es: "Catedral de Brasilia", box: [28, 35, 51, 62] },
      { en: "Hoover Dam", es: "Presa Hoover", box: [44, 26, 62, 50] },
      { en: "Golden Gate Bridge", es: "Golden Gate", box: [0, 17, 30, 34] },
      { en: "Sputnik", es: "Sputnik", box: [41, 4, 48, 15] },
      { en: "Empire State Building", es: "Empire State", box: [3, 9, 15, 78] },
      { en: "Space Needle", es: "Space Needle", box: [74, 17, 80, 60] },
      { en: "National Congress, Brasília", es: "Congreso de Brasilia", box: [52, 52, 90, 73] },
      { en: "Tokyo Tower", es: "Torre de Tokio", box: [86, 8, 99, 73] },
      { en: "Berlin TV Tower", es: "Torre de TV de Berlín", box: [82, 3, 88, 61] },
    ],
  },
  {
    key: "modern",
    index: 6,
    landmarks: [
      { en: "Burj Khalifa", es: "Burj Khalifa", box: [21, 12, 26, 45] },
      { en: "Shanghai Tower", es: "Shanghai Tower", box: [43, 2, 48, 50] },
      { en: "Tokyo Skytree", es: "Tokyo Skytree", box: [87, 8, 93, 50] },
      { en: "Guggenheim Bilbao", es: "Guggenheim Bilbao", box: [0, 46, 30, 70] },
      { en: "Millau Viaduct", es: "Viaducto de Millau", box: [22, 34, 64, 58] },
      { en: "Marina Bay Sands", es: "Marina Bay Sands", box: [75, 39, 96, 57] },
      { en: "One World Trade Center", es: "One World Trade", box: [6, 2, 12, 48] },
      { en: "Louvre Pyramid", es: "Pirámide del Louvre", box: [35, 55, 52, 71] },
      { en: "Petronas Towers", es: "Torres Petronas", box: [51, 8, 61, 55] },
      { en: "Sagrada Família", es: "Sagrada Familia", box: [62, 17, 76, 59] },
      { en: "Beijing National Stadium", es: "Nido de Pájaro, Pekín", box: [71, 55, 99, 71] },
    ],
  },
  {
    key: "future",
    index: 7,
    landmarks: [
      { en: "Space Elevator", es: "Elevador Espacial", box: [34, 0, 41, 34] },
      { en: "Orbital Ring", es: "Anillo Orbital", box: [3, 0, 95, 13] },
      { en: "Lunar Dome", es: "Domo Lunar", box: [14, 37, 30, 51] },
      { en: "Martian Dome", es: "Domo Marciano", box: [27, 46, 52, 62] },
      { en: "Arcology", es: "Arcología", box: [40, 18, 64, 52] },
      { en: "Floating City", es: "Ciudad Flotante", box: [1, 58, 30, 76] },
      { en: "Fusion Plant", es: "Planta de Fusión", box: [62, 44, 85, 68] },
      { en: "Vertical Forest Tower", es: "Torre Bosque Vertical", box: [62, 9, 68, 56] },
      { en: "Underwater Dome City", es: "Ciudad Domo Submarina", box: [74, 77, 96, 100] },
      { en: "Solar Pyramid", es: "Pirámide Solar", box: [81, 37, 99, 58] },
      { en: "Anti-gravity Habitat Ring", es: "Anillo de Habitación Antigravedad", box: [69, 23, 91, 42] },
      { en: "Crystal Geodesic Dome", es: "Domo Geodésico de Cristal", box: [82, 59, 98, 77] },
    ],
  },
];

(() => {
  const host = document.querySelector<HTMLElement>("[data-ages-game]");
  if (!host) return;
  const win = window as unknown as {
    SOW_t?: (key: string, values?: Record<string, unknown>) => string;
    SOW_SITE_LOCALE?: string;
    SOW_I18N_READY?: Promise<unknown>;
    SOWTooltip?: { init?: () => void };
  };
  const locale = () => String(win.SOW_SITE_LOCALE || document.documentElement.lang || "en").toLowerCase();
  const t = (key: string, values: Record<string, unknown> = {}) => {
    const text = win.SOW_t ? win.SOW_t(key, values) : key;
    return text === key ? key.replace(/^site\./, "") : text;
  };
  // Landmark names ship in English and Spanish; other languages read the English name.
  const nameOf = (landmark: Landmark) => (locale().startsWith("es") ? landmark.es : landmark.en);
  const esc = (text: string) =>
    text.replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c]!);
  const bestKey = (age: string) => "sow_ages_best_" + age;
  const readBest = (age: string) => {
    try {
      return Number(localStorage.getItem(bestKey(age))) || 0;
    } catch {
      return 0;
    }
  };

  let age = AGES[0];
  let order: number[] = [];
  let found = new Set<number>();
  let misses = 0;
  let started = 0;
  let finishedMs = 0;

  function shuffle(n: number): number[] {
    const list = Array.from({ length: n }, (_, i) => i);
    for (let i = n - 1; i > 0; i--) {
      const j = Math.floor(Math.random() * (i + 1));
      [list[i], list[j]] = [list[j], list[i]];
    }
    return list;
  }

  function start(next: Age): void {
    age = next;
    order = shuffle(age.landmarks.length);
    found = new Set();
    misses = 0;
    started = performance.now();
    finishedMs = 0;
    render();
  }

  const target = () => order.find((i) => !found.has(i));
  const seconds = (ms: number) => (ms / 1000).toFixed(1);

  function render(): void {
    const tabs = AGES.map(
      (a) =>
        '<button type="button" class="ages-tab" data-age="' +
        a.key +
        '" aria-pressed="' +
        String(a === age) +
        '"' +
        (a.landmarks.length ? "" : " disabled") +
        ">" +
        esc(eraName(a.index, locale())) +
        (a.landmarks.length ? "" : " · " + esc(t("site.ages_soon"))) +
        "</button>",
    ).join("");
    const next = target();
    const done = next === undefined;
    const best = readBest(age.key);
    const status = done
      ? esc(t("site.ages_complete", { seconds: seconds(finishedMs), misses })) +
        (best ? " · " + esc(t("site.ages_best", { seconds: seconds(best) })) : "")
      : esc(t("site.ages_find")) + " <strong>" + esc(nameOf(age.landmarks[next])) + "</strong>";
    const marks = age.landmarks
      .map((landmark, i) =>
        found.has(i)
          ? '<span class="ages-mark" style="left:' +
            landmark.box[0] +
            "%;top:" +
            landmark.box[1] +
            "%;width:" +
            (landmark.box[2] - landmark.box[0]) +
            "%;height:" +
            (landmark.box[3] - landmark.box[1]) +
            '%"><span>' +
            esc(nameOf(landmark)) +
            "</span></span>"
          : "",
      )
      .join("");
    host.innerHTML =
      '<div class="ages-tabs" role="toolbar">' +
      tabs +
      "</div>" +
      '<div class="ages-bar"><p class="ages-status" aria-live="polite">' +
      status +
      '</p><span class="ages-score">' +
      found.size +
      " / " +
      age.landmarks.length +
      "</span>" +
      (done
        ? '<button type="button" class="ages-action" data-ages-again>' + esc(t("site.ages_again")) + "</button>"
        : '<button type="button" class="ages-action" data-ages-hint>' + esc(t("site.ages_hint")) + "</button>") +
      "</div>" +
      '<div class="ages-scene" data-ages-scene><img src="/assets/shell/eras/' +
      age.key +
      '.webp" alt="' +
      esc(eraName(age.index, locale())) +
      '" width="2048" height="1152" draggable="false">' +
      marks +
      "</div>";
  }

  function ping(scene: HTMLElement, x: number, y: number, hit: boolean): void {
    const dot = document.createElement("span");
    dot.className = "ages-ping" + (hit ? " is-hit" : "");
    dot.style.left = x + "%";
    dot.style.top = y + "%";
    scene.appendChild(dot);
    window.setTimeout(() => dot.remove(), 700);
  }

  host.addEventListener("click", (event) => {
    const el = event.target as HTMLElement;
    const tab = el.closest<HTMLButtonElement>("[data-age]");
    if (tab) {
      const next = AGES.find((a) => a.key === tab.dataset.age);
      if (next && next.landmarks.length) start(next);
      return;
    }
    if (el.closest("[data-ages-again]")) return start(age);
    if (el.closest("[data-ages-hint]")) {
      const next = target();
      const scene = host.querySelector<HTMLElement>("[data-ages-scene]");
      if (next === undefined || !scene) return;
      misses += 1;
      const [l, tp, r, b] = age.landmarks[next].box;
      ping(scene, (l + r) / 2, (tp + b) / 2, false);
      return;
    }
    const scene = el.closest<HTMLElement>("[data-ages-scene]");
    const next = target();
    if (!scene || next === undefined) return;
    const rect = scene.getBoundingClientRect();
    const x = ((event.clientX - rect.left) / rect.width) * 100;
    const y = ((event.clientY - rect.top) / rect.height) * 100;
    const [l, tp, r, b] = age.landmarks[next].box;
    const hit = x >= l && x <= r && y >= tp && y <= b;
    if (!hit) {
      misses += 1;
      ping(scene, x, y, false);
      return;
    }
    found.add(next);
    if (target() === undefined) {
      finishedMs = performance.now() - started;
      const best = readBest(age.key);
      if (!best || finishedMs < best) {
        try {
          localStorage.setItem(bestKey(age.key), String(Math.round(finishedMs)));
        } catch {}
      }
    }
    render();
    const fresh = host.querySelector<HTMLElement>("[data-ages-scene]");
    if (fresh) ping(fresh, x, y, true);
  });

  win.SOWTooltip?.init?.();
  start(AGES[0]);
  window.addEventListener("sow:locale-change", render);
  win.SOW_I18N_READY?.then(render).catch(() => {});
})();
