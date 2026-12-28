// Canonical icon registry and shared HTML renderers used by both the in-game
// HUD and the public /buildings/ Codex. No DOM dependencies so SSR & browser share one source.

export const HUD_ICONS: Record<string, string> = {
  troops: "gameplay/icons/battle_icon_cutout.webp",
  gold: "gameplay/currency/gold.webp",
  surrender: "gameplay/icons/surrender_flag.webp",
};

// Cell order of the badge strip packed from assets/art/icons (assets/generated/badges-atlas.json).
export const STATUS_CELLS: string[] = [
  "request",
  "allied",
  "traitor",
  "rank-1",
  "rank-2",
  "rank-3",
  "you",
  "disconnected",
  "upgrade-sparkle",
  "wilderness",
  "troops",
  "death",
  "radiation",
  "arrow-up",
  "gold",
  "boat",
  "clock",
  "shield",
  "range",
  "speed",
  "lod-city",
  "lod-tower",
  "lod-trading-post",
  "lod-port",
  "lod-military-camp",
  "lod-sam",
  "lod-silo",
];

export const BUILDING_GLYPHS: Record<string, string> = {
  city: "city",
  farm: "farm",
  factory: "factory",
  tradingpost: "trading_post",
  port: "anchor",
  tower: "defense",
  militarycamp: "military_camp",
  sam: "sam-missile",
};

export const RING_GLYPH_OPEN =
  '<svg class="sow-hud__action-icon" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">';

const COUNCIL_EMBLEM_SVG =
  RING_GLYPH_OPEN +
  '<path fill-opacity=".68" d="M5.6 5.2C3.7 6.8 3 9.1 3.7 11.2c1.4-1.1 2.1-2.9 1.9-4.9V5.2ZM2.9 10.2c-1 2.2-.6 4.7 1.2 6.3 1-1.6 1-3.6 0-5.2l-1.2-1.1ZM4.2 15.8c.8 2.2 2.8 3.9 5.3 4.4-.1-1.8-1.2-3.4-2.9-4.1l-2.4-.3ZM18.4 5.2c1.9 1.6 2.6 3.9 1.9 6-1.4-1.1-2.1-2.9-1.9-4.9V5.2ZM21.1 10.2c1 2.2.6 4.7-1.2 6.3-1-1.6-1-3.6 0-5.2l1.2-1.1ZM19.8 15.8c-.8 2.2-2.8 3.9-5.3 4.4.1-1.8 1.2-3.4 2.9-4.1l2.4-.3Z"/>' +
  '<circle cx="12" cy="4" r="1.2"/>' +
  '<path fill-rule="evenodd" d="M7.6 14.4L6.9 8.6l2.8 2.1L12 6l2.3 4.7 2.8-2.1-.7 5.8H7.6Zm4.4-4.1-.9 1.2.9 1.2.9-1.2-.9-1.2Z"/>' +
  '<path d="M7.7 15.6h8.6v1.8a.7.7 0 0 1-.7.7H8.4a.7.7 0 0 1-.7-.7v-1.8ZM10 19.6h4L12 22l-2-2.4Z"/>' +
  "</svg>";

export const HUD_GLYPHS: Record<string, string> = {
  eye: '<path d="M2 12s3.6-7 10-7 10 7 10 7-3.6 7-10 7-10-7-10-7Z"/><circle cx="12" cy="12" r="2.8"/>',
  plus:
    '<svg class="sow-hud__action-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">' +
    '<path stroke="none" d="M0 0h24v24H0z" fill="none"/>' +
    '<path d="M3 10a7 7 0 1 0 14 0a7 7 0 1 0 -14 0"/>' +
    '<path d="M7 10l6 0"/>' +
    '<path d="M10 7l0 6"/>' +
    '<path d="M21 21l-6 -6"/>' +
    "</svg>",
  minus:
    '<svg class="sow-hud__action-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">' +
    '<path stroke="none" d="M0 0h24v24H0z" fill="none"/>' +
    '<path d="M3 10a7 7 0 1 0 14 0a7 7 0 1 0 -14 0"/>' +
    '<path d="M7 10l6 0"/>' +
    '<path d="M21 21l-6 -6"/>' +
    "</svg>",
  home:
    '<svg class="sow-hud__action-icon" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">' +
    '<path stroke="none" d="M0 0h24v24H0z" fill="none"/>' +
    '<path d="M12.707 2.293l9 9c.63 .63 .184 1.707 -.707 1.707h-1v6a3 3 0 0 1 -3 3h-10a3 3 0 0 1 -3 -3v-6h-1c-.89 0 -1.337 -1.077 -.707 -1.707l9 -9a1 1 0 0 1 1.414 0m.793 8.707h-3a1.5 1.5 0 0 0 -1.5 1.5v3a1.5 1.5 0 0 0 1.5 1.5h3a1.5 1.5 0 0 0 1.5 -1.5v-3a1.5 1.5 0 0 0 -1.5 -1.5"/>' +
    "</svg>",
  zoom_in:
    '<svg class="sow-hud__action-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">' +
    '<path stroke="none" d="M0 0h24v24H0z" fill="none"/>' +
    '<path d="M3 10a7 7 0 1 0 14 0a7 7 0 1 0 -14 0"/>' +
    '<path d="M7 10l6 0"/>' +
    '<path d="M10 7l0 6"/>' +
    '<path d="M21 21l-6 -6"/>' +
    "</svg>",
  zoom_out:
    '<svg class="sow-hud__action-icon" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">' +
    '<path stroke="none" d="M0 0h24v24H0z" fill="none"/>' +
    '<path d="M3 10a7 7 0 1 0 14 0a7 7 0 1 0 -14 0"/>' +
    '<path d="M7 10l6 0"/>' +
    '<path d="M21 21l-6 -6"/>' +
    "</svg>",
  close: '<path d="M18 6 6 18M6 6l12 12"/>',
  inbox:
    '<svg class="sow-hud__action-icon" viewBox="0 0 36 39" fill="currentColor" aria-hidden="true">' +
    '<path d="M26.9474 14.6637C27.3732 15.5695 27.9073 16.266 28.5497 16.746C29.1885 17.226 29.7911 17.5183 30.3505 17.6266C30.9099 17.7348 31.4981 18.0416 32.1116 18.5468C32.7251 19.052 33.1906 19.7882 33.5118 20.7482C34.1 22.401 33.1112 24.5518 30.549 27.1935C27.9867 29.8351 24.6269 31.9282 20.4624 33.4764C16.0849 35.0246 12.126 35.6236 8.57499 35.2772C5.02753 34.9271 2.95969 33.9275 2.37146 32.2747C1.83735 30.8348 1.99614 29.3515 2.85143 27.8322C3.70671 26.3129 3.94489 24.8297 3.57319 23.3898C2.07914 18.2653 1.45121 14.2631 1.693 11.3833C1.93479 8.5035 3.43966 5.94125 6.21483 3.69658C6.90772 3.10835 7.29386 2.42989 7.37686 1.654C7.45626 0.881715 7.8424 0.358439 8.5389 0.091388C9.17766 -0.121531 9.79115 0.037256 10.3794 0.571359C10.9676 1.10546 11.7146 1.34364 12.6205 1.29312C16.1426 1.23899 18.7843 2.11953 20.5454 3.93476C22.3029 5.7536 24.4393 9.32631 26.9474 14.6637ZM19.5024 30.8348C21.8518 29.9795 23.9701 28.8463 25.8648 27.4317C27.7594 26.017 29.0946 24.8045 29.8669 23.7904C30.6392 22.7763 30.9748 22.1087 30.8666 21.7875C30.6536 21.1993 30.0004 20.759 28.907 20.4667C27.8135 20.1744 26.1571 20.1599 23.9449 20.427C21.7327 20.694 19.2354 21.3328 16.4602 22.3469C13.7392 23.3609 11.4295 24.523 9.53493 25.8294C7.64031 27.1357 6.38805 28.2581 5.77456 29.1928C5.16106 30.1274 4.93371 30.8348 5.09249 31.3147C5.20076 31.6359 5.86478 31.9282 7.09538 32.1953C8.32237 32.4623 10.1087 32.5165 12.4581 32.3541C14.8074 32.1917 17.1531 31.6864 19.5024 30.8348ZM17.0196 23.8698C17.2325 23.8156 17.514 23.7218 17.8604 23.5883C18.2069 23.4548 18.4342 23.3609 18.5425 23.3068L18.6219 23.3862C18.9972 24.4544 18.7698 25.5623 17.9398 26.7063C17.1134 27.8539 15.9261 28.6947 14.3779 29.2288C11.8157 30.1888 9.78754 30.0011 8.2935 28.6695C10.3758 26.8579 13.2845 25.2556 17.0196 23.8698Z"/>' +
    "</svg>",
  emote:
    '<path d="M20 11.5a7.5 7.5 0 0 1-8 7.5 8.7 8.7 0 0 1-3.5-.7L4 20l1.4-3.6A7 7 0 0 1 4 12c0-4.1 3.6-7.5 8-7.5s8 3.1 8 7Z"/><path d="M9 11h.01M15 11h.01M9 14.5s1 1.5 3 1.5 3-1.5 3-1.5"/>',
  rankings:
    '<svg class="sow-hud__action-icon" viewBox="0 0 48 41" fill="currentColor" aria-hidden="true">' +
    '<path d="M3.43115 14.2054L5.09646 35.0217H15.0883V14.2054H3.43115Z"/>' +
    '<path d="M15.6436 1.71558C16.4762 12.2625 18.1415 33.6895 18.1415 35.0217H31.464L33.1293 1.71558H15.6436Z"/>' +
    '<path d="M44.2317 20.034H33.4072V34.1891H42.5664L44.2317 20.034Z"/>' +
    "</svg>",
  leaderboard:
    '<svg class="sow-hud__action-icon" viewBox="0 0 48 41" fill="currentColor" aria-hidden="true">' +
    '<path d="M3.43115 14.2054L5.09646 35.0217H15.0883V14.2054H3.43115Z"/>' +
    '<path d="M15.6436 1.71558C16.4762 12.2625 18.1415 33.6895 18.1415 35.0217H31.464L33.1293 1.71558H15.6436Z"/>' +
    '<path d="M44.2317 20.034H33.4072V34.1891H42.5664L44.2317 20.034Z"/>' +
    "</svg>",
  cup:
    '<svg class="sow-hud__action-icon" viewBox="0 0 36 34" fill="currentColor" aria-hidden="true">' +
    '<path fill-rule="evenodd" clip-rule="evenodd" d="M28.8428 0H7.44094V2.48287L1.02324 2.48287C0.45812 2.48287 0 2.94099 0 3.50611V14.129C0 18.63 5.02309 22.3338 9.95271 22.7191C11.571 24.453 14.4175 25.7125 16.951 26.2496V29.2936C14.5283 30.0377 10.2008 31.786 9.95271 33.6909H26.5792C26.3287 31.786 21.5603 30.0353 19.1328 29.2936V26.2496C21.6759 25.7125 24.6501 24.453 26.2708 22.7191C31.198 22.3338 36 18.63 36 14.129V3.50611C36 2.94099 35.5419 2.48287 34.9768 2.48287H28.8428V0ZM2.28495 4.68973H7.26755V14.7214C7.26755 16.701 7.77809 18.5842 8.67636 20.2796C4.94844 19.0924 2.28495 16.0339 2.28495 12.4553V4.68973ZM21.8016 16.925L18.0825 14.8756L14.3593 16.925L15.0702 12.5902L12.0599 9.52209L16.2189 8.88873L18.0825 4.94889L19.942 8.88873L24.101 9.52209L21.0927 12.5902L21.8016 16.925ZM27.328 20.5999C28.2311 18.8274 28.7489 16.8672 28.7489 14.7937V4.75441H33.7435V12.4264C33.7435 16.1664 31.068 19.3597 27.328 20.5999Z"/>' +
    "</svg>",
  book: '<path d="M12 6.5C10 5 7 4.5 3.5 5v13.5c3.5-.5 6.5 0 8.5 1.5 2-1.5 5-2 8.5-1.5V5C17 4.500 14 5 12 6.500ZM12 6.500V20"/>',
  info: '<circle cx="12" cy="12" r="9"/><path d="M12 16.500V11M12 7.700v.01"/>',
  search: '<circle cx="11" cy="11" r="7"/><path d="m21 21-4.3-4.3"/>',
  options:
    '<svg class="sow-hud__action-icon" viewBox="70 135 860 775" fill="currentColor" aria-hidden="true">' +
    '<path d="M341,205c22.61-2.97,45.75-.43,68,4c5.93-17.06,20.41-35.48,30-51c30.77,6.9,63.06,23.94,88.06,42.94c9.99,7.59,18.86,16.75,28.94,24.06c-2.72,13.76-24.17,40.64-32,54c6.35,9.77,13.98,18.47,19.98,28.53C557.54,330.24,564.77,353.8,572,379c8.03,1.11,55.3,6.03,58.86,9.19c3.64,3.22,3.43,16.65,3.46,21.41c.21,39.07-5.77,74.39-18.32,111.4c-22.08-1.42-44.14-5.63-66-9c-8.44,21.72-26.54,52.27-48,63c1.83,11.12,25.68,53.57,23,60c-.82,1.97-11.84,8.03-14.18,9.49C478.2,664.88,439.36,684.31,400,684c-4.9-11.59-22-44.37-22-55c-23.77,.37-45.47-1.93-69-4c-9.82,17.51-19.87,35.3-31,52c-43.13-8.12-85.06-41.51-115-72c4-10.54,31.11-47.38,31-53c-.04-2.19-17.99-25.01-20.55-29.44C160.3,499.79,151.48,475.94,147,450c-8.18-1.7-58.86-8.15-61.62-10.63c-1.35-1.21-1.87-11.53-2.05-13.79C80.34,387.45,88.66,341.76,109,309c8.84,.39,57.25,10.02,61,7c3.88-3.13,8.56-14.9,11.67-19.63C191.1,282.04,202.55,268.7,216,258c-2.51-8.07-23.64-52.49-22-57c.65-1.79,8.44-6.25,10.43-7.63C231.08,174.97,284.22,147.01,317,148c4.84,11.37,24,47.28,24,57ZM271,323c-15.23,6.47-25.38,27.19-31.26,41.66c-54.92,135.4,112.99,242.21,215.25,137.59c15.77-16.14,26.19-37.45,30.8-59.43C507.44,339.5,400.97,255.7,305.16,298.4C298.57,301.33,271,316.01,271,323Z"/>' +
    '<path d="M549,715c-6.33-29.98-2.8-58.17,7-87c-11.93-9.74-24.22-19.09-36-29c8.75-30.05,40.88-63.94,67-80c8.2,6.7,24.51,23.56,33.74,26.75c.66,.22,43.57-18.73,56.26-20.75c.69-6.78,2.03-40.4,5.31-44.01c12.66-13.95,87.33,.43,103.69,9.01c-1.03,15.87-4,32.17-4,48c5.6,2.84,40.32,26.85,40.59,26.87c7.85,.64,34.03-16.81,42.41-20.87c20.65,19.28,52,60.93,52,90c-14.45,7.44-28.85,14.99-43,23c5.29,27.32,4.64,60.72-8,86c5.2,2.3,35.43,23.89,37,28c4.16,10.88-48.89,79.17-61.73,82.75c-3.33,.93-10.04-5.5-12.53-7.62c-5.73-4.87-19.87-19.01-26.47-20.86c-2.81-.78-10.77,4.98-13.47,6.54C775.83,839.27,760.29,847,745,847c-.36,6.01-3.06,46.71-6,49c-1.36,1.06-9.82,1.43-11.9,1.62c-30.36,2.78-64.84-2.67-92.1-16.62c1.76-15.65,3.69-31.31,5-47c-11.59-3.48-39.29-26.62-42-27c-6.81-.95-32.33,19.93-40.66,21.78c-11.7,2.61-42.65-64.85-45.99-76c-1.18-3.94-5.16-14.14-2.35-17.78c1.6-2.07,38.19-20,40-20Zm237-94c-11.04-14.65-26.67-23.97-44.02-29.4c-97.34-30.43-169.37,78.97-106.65,159.16c9.87,12.61,26.41,22.85,41.28,28.32C772.65,814.43,851.38,698.48,786,621Z"/>' +
    "</svg>",
  leave:
    '<path d="M13 4h6a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2h-6M11 16l4-4-4-4M15 12H3"/>',
  camera:
    '<circle cx="12" cy="12" r="7"/><circle cx="12" cy="12" r="2"/><path d="M12 2v3M12 19v3M2 12h3M19 12h3"/>',
  council: COUNCIL_EMBLEM_SVG,
  bot: COUNCIL_EMBLEM_SVG,
  council_economy:
    RING_GLYPH_OPEN +
    '<path fill-opacity=".62" d="M2.5 8.5 11 3.2l8.5 5.3v1.7h-17V8.5ZM4 11.4h2.4v7.6H4v-7.6Zm4.8 0h2.4v7.6H8.8v-7.6ZM2.5 20.2h9.2V22H2.5v-1.8Z"/>' +
    '<path fill-rule="evenodd" d="M17.2 11.3a5.2 5.2 0 1 0 0 10.4 5.2 5.2 0 0 0 0-10.4Zm0 2.1 2.2 3.1-2.2 3.1-2.2-3.1 2.2-3.1Z"/>' +
    "</svg>",
  council_attack:
    RING_GLYPH_OPEN +
    '<path fill-opacity=".65" fill-rule="evenodd" transform="rotate(-45 12 12)" d="M12 1l2.2 3.4v10.2h2.3l-.7 2H13v2.8l1.2 1.2L12 22.8l-2.2-2.2 1.2-1.2v-2.8H8.2l-.7-2h2.3V4.4L12 1Zm-.45 4.8v7.6h.9V5.8h-.9Z"/>' +
    '<path fill-rule="evenodd" transform="rotate(45 12 12)" d="M12 1l2.2 3.4v10.2h2.3l-.7 2H13v2.8l1.2 1.2L12 22.8l-2.2-2.2 1.2-1.2v-2.8H8.2l-.7-2h2.3V4.4L12 1Zm-.45 4.8v7.6h.9V5.8h-.9Z"/>' +
    "</svg>",
  council_rhythm:
    RING_GLYPH_OPEN +
    '<path fill-opacity=".38" d="M7 5.5h10v2.3c0 1.9-1.5 3.4-3.4 4.2 1.9.8 3.4 2.3 3.4 4.2v2.3H7v-2.3c0-1.9 1.5-3.4 3.4-4.2C8.5 11.2 7 9.7 7 7.8V5.5Z"/>' +
    '<path d="M5 2.4h14v2.3H5V2.4Zm0 16.9h14v2.3H5v-2.3ZM8.6 7.3h6.8c-.4 1.6-1.7 2.8-3.4 3.3-1.7-.5-3-1.7-3.4-3.3Zm2.8 4.2h1.2v2.8h-1.2v-2.8Zm-3 6.2c.7-1.6 2-2.7 3.6-3.1 1.6.4 2.9 1.5 3.6 3.1H8.4Z"/>' +
    "</svg>",
  council_military:
    RING_GLYPH_OPEN +
    '<path fill-opacity=".72" d="M9.5 2h5v1.8h-5V2Zm1.7 1.8h1.6v1.6h-1.6V3.8Zm6.5 1.7 1.6-1.6 1.3 1.3-1.6 1.6-1.3-1.3Z"/>' +
    '<path fill-opacity=".38" d="M12 13.5V7.8a5.7 5.7 0 0 1 5.7 5.7H12Z"/>' +
    '<path fill-rule="evenodd" d="M12 5.2a8.3 8.3 0 1 0 0 16.6 8.3 8.3 0 0 0 0-16.6Zm0 2.3a6 6 0 1 1 0 12 6 6 0 0 1 0-12Z"/>' +
    '<path d="M12 12a1.5 1.5 0 1 0 0 3 1.5 1.5 0 0 0 0-3Zm-.7-3.7L12 6.8l.7 1.5v4.2h-1.4V8.3Zm1.8 4.4 3.2-1.8.6 1.2-3.2 1.8-.6-1.2Z"/>' +
    "</svg>",
  council_defense:
    RING_GLYPH_OPEN +
    '<path d="M12 2.1 3.6 5.2v6.5c0 5.4 3.5 9.2 8.4 10.7v-4.4h-1.1v-5.4H7.7v-2.2h3.2V6.7H12V2.1Z"/>' +
    '<path fill-opacity=".66" d="M12 2.1l8.4 3.1v6.5c0 5.4-3.5 9.2-8.4 10.7v-4.4h1.1v-5.4h3.2v-2.2h-3.2V6.7H12V2.1Z"/>' +
    "</svg>",
  council_sea:
    RING_GLYPH_OPEN +
    '<path fill-opacity=".66" d="M13.2 4.8 18.8 12.6h-5.6V4.8ZM11.6 2.2l3.4 1.1-3.4 1.1V2.2ZM2.5 20.1c2.2 1.2 4.1 1.2 6.3 0 2.1-1.1 4.2-1.1 6.4 0 2.2 1.2 4.1 1.2 6.3 0v1.8c-2.2 1.1-4.1 1.1-6.3 0-2.2-1.1-4.3-1.1-6.4 0-2.2 1.1-4.1 1.1-6.3 0v-1.8Z"/>' +
    '<path d="M11.6 2.6C7.6 5.2 5.4 8.8 5.2 12.6h6.4V2.6ZM2.4 14h19.2l-2.6 4.1H5L2.4 14Z"/>' +
    "</svg>",
  council_nukes:
    RING_GLYPH_OPEN +
    '<path fill-opacity=".38" fill-rule="evenodd" d="M12 1.8a10.2 10.2 0 1 0 0 20.4 10.2 10.2 0 0 0 0-20.4Zm0 1.6a8.6 8.6 0 1 1 0 17.2 8.6 8.6 0 0 1 0-17.2Z"/>' +
    '<path d="M16.1 19.1a8.2 8.2 0 0 1-8.2 0l2.3-4a3.5 3.5 0 0 0 3.6 0l2.3 4ZM3.8 12a8.2 8.2 0 0 1 4.1-7.1l2.3 4A3.5 3.5 0 0 0 8.5 12H3.8Zm12.3-7.1A8.2 8.2 0 0 1 20.2 12h-4.7a3.5 3.5 0 0 0-1.7-3.1l2.3-4Z"/>' +
    '<circle cx="12" cy="12" r="2.2"/>' +
    "</svg>",
  mission_banner:
    RING_GLYPH_OPEN +
    '<path fill-opacity=".68" d="M3 3.4h18a1.1 1.1 0 1 1 0 2.2H3a1.1 1.1 0 1 1 0-2.2ZM5.5 6.8h13v2.2h-13V6.8Z"/>' +
    '<path fill-rule="evenodd" d="M5.5 6.8h13v10.5L12 22l-6.5-4.7V6.8ZM12 9.4l1.15 2.6 2.65 1.1-2.65 1.15L12 16.9l-1.15-2.65L8.2 13.1l2.65-1.1L12 9.4Z"/>' +
    "</svg>",
  mission_crown:
    RING_GLYPH_OPEN +
    '<circle fill-opacity=".75" cx="2.6" cy="6.2" r="1.3"/><circle fill-opacity=".75" cx="12" cy="3.1" r="1.45"/><circle fill-opacity=".75" cx="21.4" cy="6.2" r="1.3"/>' +
    '<path fill-rule="evenodd" d="M3.7 16.5 2.4 8l4.9 3.5L12 4.8l4.7 6.7 4.9-3.5-1.3 8.5H3.7Zm8.3-4.2-1.1 1.4 1.1 1.4 1.1-1.4-1.1-1.4Zm-4.6.6-.8 1 .8 1 .8-1-.8-1Zm9.2 0-.8 1 .8 1 .8-1-.8-1Z"/>' +
    '<path d="M4.2 18h15.6v2.2a1 1 0 0 1-1 1H5.2a1 1 0 0 1-1-1V18Z"/>' +
    "</svg>",
  mission_tower:
    RING_GLYPH_OPEN +
    '<path fill-opacity=".62" d="M2.5 10.6h3v9.6h-3v-9.6Zm0-2h1.3v2H2.5v-2Zm1.7 0h1.3v2H4.2v-2Zm14.3 2h3v9.6h-3v-9.6Zm0-2h1.3v2h-1.3v-2Zm1.7 0h1.3v2h-1.3v-2Z"/>' +
    '<path fill-rule="evenodd" d="M6.5 3.6h2.4v2.2h1.9V3.6h2.4v2.2h1.9V3.6h2.4v16.6h-11V3.6Zm3.5 16.6v-4a2 2 0 1 1 4 0v4h-4Zm1.3-11.4v3.4h1.4V8.8h-1.4Z"/>' +
    '<path d="M2 20h20v2H2v-2Z"/>' +
    "</svg>",
  mission_sword:
    RING_GLYPH_OPEN +
    '<path fill-opacity=".55" d="M3.2 10.8 8.2 8.2v2.4l-2.6 1.4 2.6 1.4v2.4l-5-2.6v-2.4Zm17.6 0-5-2.6v2.4l2.6 1.4-2.6 1.4v2.4l5-2.6v-2.4Z"/>' +
    '<path fill-rule="evenodd" d="M12 1.6 14.3 5v9.8h2.6l-.8 2H13v2.4l1.3 1.2-2.3 2-2.3-2 1.3-1.2v-2.4H7.9l-.8-2h2.6V5L12 1.6Zm-.45 4.6v7.4h.9V6.2h-.9Z"/>' +
    "</svg>",
  mission_team:
    RING_GLYPH_OPEN +
    '<path fill-opacity=".6" d="M5.6 6.2a2.6 2.6 0 1 0 0 5.2 2.6 2.6 0 0 0 0-5.2ZM1.8 18.8c0-2.7 1.8-4.7 4.4-5.1a5.4 5.4 0 0 0-1.6 3.8v1.3H1.8Zm16.6-12.6a2.6 2.6 0 1 0 0 5.2 2.6 2.6 0 0 0 0-5.2Zm3.8 12.6h-2.8v-1.3a5.4 5.4 0 0 0-1.6-3.8c2.6.4 4.4 2.4 4.4 5.1Z"/>' +
    '<path d="M12 4.6a3.4 3.4 0 1 0 0 6.8 3.4 3.4 0 0 0 0-6.8Zm-6 15.2v-1.6c0-3 2.7-5.2 6-5.2s6 2.2 6 5.2v1.6H6Z"/>' +
    "</svg>",
  mission_globe:
    RING_GLYPH_OPEN +
    '<path fill-opacity=".55" d="M3.2 17.8c-1.1-1.5 1.4-4.7 6-7.7 4.6-3 9.4-4.2 11.6-3.1 1.1 1.5-1.4 4.7-6 7.7-4.6 3-9.4 4.2-11.6 3.1Zm1.8-.9c1.9.4 5.6-.7 9.2-3 3.6-2.3 5.7-4.8 5.2-6-.2-.2-.5-.3-.9-.3-2 .1-5.4 1.2-8.7 3.3-3.6 2.3-5.7 4.8-5.2 6 .1.1.2 0 .4 0Z"/>' +
    '<path fill-rule="evenodd" d="M12 3.2a8.8 8.8 0 1 0 0 17.6 8.8 8.8 0 0 0 0-17.6Zm-6.8 7.9a7 7 0 0 1 4.1-5.5c-.9 1.5-1.5 3.4-1.6 5.5H5.2Zm4.1 7.3a7 7 0 0 1-4.1-5.5h2.5c.1 2.1.7 4 1.6 5.5Zm2.7.5c-1.1-.8-2-3.1-2.2-6h4.4c-.2 2.9-1.1 5.2-2.2 6Zm-2.2-7.8c.2-2.9 1.1-5.2 2.2-6 1.1.8 2 3.1 2.2 6H9.8Zm4.9 7.3c.9-1.5 1.5-3.4 1.6-5.5h2.5a7 7 0 0 1-4.1 5.5Zm1.6-7.3c-.1-2.1-.7-4-1.6-5.5a7 7 0 0 1 4.1 5.5h-2.5Z"/>' +
    "</svg>",
  mission_rotation:
    RING_GLYPH_OPEN +
    '<path d="M12 3.2a8.8 8.8 0 0 1 7.8 4.8l1.6-.9-.7 4.7-4.5-1.7 1.6-.9A6.4 6.4 0 0 0 6.8 8.4L4.7 7.1A8.8 8.8 0 0 1 12 3.2Z"/>' +
    '<path fill-opacity=".65" d="M12 20.8a8.8 8.8 0 0 1-7.8-4.8l-1.6.9.7-4.7 4.5 1.7-1.6.9a6.4 6.4 0 0 0 11 .8l2.1 1.3a8.8 8.8 0 0 1-7.3 3.9Z"/>' +
    '<path d="M12 8.7 13 11l2.3 1-2.3 1-1 2.3-1-2.3-2.3-1 2.3-1 1-2.3Z"/>' +
    "</svg>",
  mission_crosshair:
    RING_GLYPH_OPEN +
    '<path fill-opacity=".58" fill-rule="evenodd" d="M12 4.4a7.6 7.6 0 1 0 0 15.2 7.6 7.6 0 0 0 0-15.2Zm0 2.1a5.5 5.5 0 1 1 0 11 5.5 5.5 0 0 1 0-11Z"/>' +
    '<path d="M11.1 1.8h1.8v4.6L12 7.8l-.9-1.4V1.8Zm0 15.8.9-1.4.9 1.4v4.6h-1.8v-4.6ZM1.8 11.1h4.6L7.8 12l-1.4.9H1.8v-1.8Zm15.8 0h4.6v1.8h-4.6L16.2 12l1.4-.9ZM12 9.9 14.1 12 12 14.1 9.9 12 12 9.9Z"/>' +
    "</svg>",
  mission_video:
    RING_GLYPH_OPEN +
    '<path fill-rule="evenodd" d="M2 6.8A2.3 2.3 0 0 1 4.3 4.5h9a2.3 2.3 0 0 1 2.3 2.3v10.4a2.3 2.3 0 0 1-2.3 2.3h-9A2.3 2.3 0 0 1 2 17.2V6.8Zm5 2.4 5.2 2.8L7 14.8V9.2Z"/>' +
    '<path fill-opacity=".72" d="m16.6 9.6 4.5-2.6a.65.65 0 0 1 .95.56v8.88a.65.65 0 0 1-.95.56l-4.5-2.6V9.6Z"/>' +
    "</svg>",
  mission_swap:
    RING_GLYPH_OPEN +
    '<path d="M4 6.7h11.6L13.1 4.2l1.7-1.7L20.5 8l-5.7 5.5-1.7-1.7 2.5-2.5H4V6.7Z"/>' +
    '<path fill-opacity=".68" d="M20 17.3H8.4l2.5 2.5-1.7 1.7L3.5 16l5.7-5.5 1.7 1.7-2.5 2.5H20v2.6Z"/>' +
    "</svg>",
  mission_arrow:
    RING_GLYPH_OPEN +
    '<path d="M4 10.7h11.2l-3.7-3.7 1.7-1.7L20 12l-6.8 6.7-1.7-1.7 3.7-3.7H4v-2.6Z"/>' +
    "</svg>",
  mission_lock:
    RING_GLYPH_OPEN +
    '<path fill-opacity=".72" d="M7.5 10V7.2a4.5 4.5 0 1 1 9 0V10h-2.3V7.2a2.2 2.2 0 1 0-4.4 0V10H7.5Z"/>' +
    '<path fill-rule="evenodd" d="M4.6 10h14.8a1.8 1.8 0 0 1 1.8 1.8v8a2 2 0 0 1-2 2H4.8a2 2 0 0 1-2-2v-8A1.8 1.8 0 0 1 4.6 10Zm7.4 3.4a1.7 1.7 0 0 0-.9 3.1v2.2h1.8v-2.2a1.7 1.7 0 0 0-.9-3.1Z"/>' +
    "</svg>",
  mission_clock:
    RING_GLYPH_OPEN +
    '<path fill-rule="evenodd" d="M12 2.4a9.6 9.6 0 1 0 0 19.2 9.6 9.6 0 0 0 0-19.2Zm0 2.3a7.3 7.3 0 1 1 0 14.6 7.3 7.3 0 0 1 0-14.6Z"/>' +
    '<path d="M11 6.7h2v4.9l3.3 2.1-1.1 1.7L11 12.7v-6Z"/>' +
    "</svg>",
  hero_chronicle:
    RING_GLYPH_OPEN +
    '<path fill-rule="evenodd" d="M2.5 5.2A1.8 1.8 0 0 1 4.3 3.5c2.7 0 5.3.7 7.1 2v14.8c-1.8-1.2-4.4-1.8-7.1-1.8a1.8 1.8 0 0 1-1.8-1.8V5.2Zm2.4 2.5v1.5h4.2V7.7H4.9Zm0 3.2v1.5h4.2v-1.5H4.9Zm0 3.2v1.5h3.1v-1.5H4.9Z"/>' +
    '<path fill-opacity=".68" fill-rule="evenodd" d="M21.5 5.2a1.8 1.8 0 0 0-1.8-1.7c-2.7 0-5.3.7-7.1 2v14.8c1.8-1.2 4.4-1.8 7.1-1.8a1.8 1.8 0 0 0 1.8-1.8V5.2Zm-6.6 2.5v1.5h4.2V7.7h-4.2Zm0 3.2v1.5h4.2v-1.5h-4.2Zm0 3.2v1.5h3.1v-1.5h-3.1Z"/>' +
    "</svg>",
  hero_star:
    RING_GLYPH_OPEN +
    '<path d="M12 2.2 9.15 8.15 2.6 9.03l4.78 4.56-1.18 6.51L12 16.95V2.2Z"/>' +
    '<path fill-opacity=".7" d="M12 2.2l2.85 5.95 6.55.88-4.78 4.56 1.18 6.51L12 16.95V2.2Z"/>' +
    "</svg>",
  hero_check:
    RING_GLYPH_OPEN +
    '<path d="M9.4 16.2 4.9 11.7l-1.9 1.9 6.4 6.4L21 8.4l-1.9-1.9-9.7 9.7Z"/>' +
    "</svg>",
  hero_xp:
    RING_GLYPH_OPEN +
    '<path d="M12 2.4 14.3 5 12 7.6 9.7 5 12 2.4Zm0 6 8.2 5.4-1.6 2.3L12 11.7l-6.6 4.4-1.6-2.3L12 8.4Z"/>' +
    '<path fill-opacity=".64" d="m12 14.2 8.2 5.4-1.6 2.2L12 17.5l-6.6 4.3-1.6-2.2 8.2-5.4Z"/>' +
    "</svg>",
  skin_preview:
    RING_GLYPH_OPEN +
    '<path d="M1.6 12C4.2 7.2 7.8 4.8 12 4.8s7.8 2.4 10.4 7.2h-5.6a4.8 4.8 0 0 0-9.6 0H1.6Z"/>' +
    '<path fill-opacity=".62" d="M1.6 12c2.6 4.8 6.2 7.2 10.4 7.2s7.8-2.4 10.4-7.2h-5.6a4.8 4.8 0 0 1-9.6 0H1.6Z"/>' +
    '<circle cx="12" cy="12" r="2.5"/>' +
    "</svg>",
  profile_overview:
    RING_GLYPH_OPEN +
    '<path fill-opacity=".56" d="M14.9 2.4h4.9a1.8 1.8 0 0 1 1.8 1.8v3a1.8 1.8 0 0 1-1.8 1.8h-4.9a1.8 1.8 0 0 1-1.8-1.8v-3a1.8 1.8 0 0 1 1.8-1.8ZM4.2 15h4.9a1.8 1.8 0 0 1 1.8 1.8v3a1.8 1.8 0 0 1-1.8 1.8H4.2a1.8 1.8 0 0 1-1.8-1.8v-3A1.8 1.8 0 0 1 4.2 15Z"/>' +
    '<path fill-rule="evenodd" d="M4.2 2.4h4.9a1.8 1.8 0 0 1 1.8 1.8V11a1.8 1.8 0 0 1-1.8 1.8H4.2A1.8 1.8 0 0 1 2.4 11V4.2a1.8 1.8 0 0 1 1.8-1.8Zm2.45 2.5L4.7 7.6l1.95 2.7L8.6 7.6 6.65 4.9ZM14.9 11.2h4.9a1.8 1.8 0 0 1 1.8 1.8v6.8a1.8 1.8 0 0 1-1.8 1.8h-4.9a1.8 1.8 0 0 1-1.8-1.8V13a1.8 1.8 0 0 1 1.8-1.8Zm.1 4.2v2h4.7v-2H15Z"/>' +
    "</svg>",
  profile_commanders:
    RING_GLYPH_OPEN +
    '<circle fill-opacity=".68" cx="2.8" cy="6.6" r="1.35"/><circle fill-opacity=".68" cx="12" cy="3.2" r="1.55"/><circle fill-opacity=".68" cx="21.2" cy="6.6" r="1.35"/>' +
    '<path fill-rule="evenodd" d="M3.8 16.4 2.4 8.2l5 3.4L12 5l4.6 6.6 5-3.4-1.4 8.2H3.8Zm8.2-6-1.5 2.2 1.5 2.2 1.5-2.2L12 10.4Z"/>' +
    '<path fill-opacity=".72" d="M4.1 18h15.8v2.2a1.1 1.1 0 0 1-1.1 1.1H5.2a1.1 1.1 0 0 1-1.1-1.1V18Z"/>' +
    "</svg>",
  profile_history:
    RING_GLYPH_OPEN +
    '<path fill-opacity=".58" d="M2.8 2.8 3.5 6.1 13.7 16l-1.1 1.4 1.4.8 1.3-1.3 3 2.6-.1 1.1 2.7.5-.5-2.7-1.1.1-2.6-3 1.3-1.3-.8-1.4-1.4 1.1L6.1 3.5 2.8 2.8Z"/>' +
    '<path d="M21.2 2.8 20.5 6.1 10.3 16l1.1 1.4-1.4.8-1.3-1.3-3 2.6.1 1.1-2.7.5.5-2.7 1.1.1 2.6-3-1.3-1.3.8-1.4 1.4 1.1L17.9 3.5l3.3-.7Z"/>' +
    "</svg>",
  profile_achievements:
    RING_GLYPH_OPEN +
    '<path fill-opacity=".58" d="M6.4 5H3.6a1.4 1.4 0 0 0-1.4 1.4v1.8c0 2.7 1.9 4.8 4.6 5.2l.4-2.1c-1.4-.3-2.4-1.4-2.4-3V7.2h1.6V5Zm11.2 0h2.8a1.4 1.4 0 0 1 1.4 1.4v1.8c0 2.7-1.9 4.8-4.6 5.2l-.4-2.1c1.4-.3 2.4-1.4 2.4-3V7.2h-1.6V5ZM6.6 19.2h10.8a1.2 1.2 0 0 1 1.2 1.2v1.2H5.4v-1.2a1.2 1.2 0 0 1 1.2-1.2Z"/>' +
    '<path fill-rule="evenodd" d="M6.2 2.8h11.6v6.5c0 3.1-2 5.6-4.7 6.3v1.6h2.1v1.4H8.8v-1.4h2.1v-1.6c-2.7-.7-4.7-3.2-4.7-6.3V2.8Zm5.8 2.4-.8 1.9-2.1.2 1.7 1.3-.6 2L12 9.5l1.8 1.1-.6-2 1.7-1.3-2.1-.2-.8-1.9Z"/>' +
    "</svg>",
  profile_leaderboards:
    RING_GLYPH_OPEN +
    '<path fill-opacity=".58" d="M3.6 11.6h3a1.2 1.2 0 0 1 1.2 1.2v8.6H2.4v-8.6a1.2 1.2 0 0 1 1.2-1.2Zm13.8 2.8h3a1.2 1.2 0 0 1 1.2 1.2v5.8h-5.4v-5.8a1.2 1.2 0 0 1 1.2-1.2Z"/>' +
    '<path fill-rule="evenodd" d="M10.3 8.6h3.4a1.3 1.3 0 0 1 1.3 1.3v11.5H9V9.9a1.3 1.3 0 0 1 1.3-1.3Zm1.7 3-1.3 2 1.3 2 1.3-2-1.3-2Z"/>' +
    '<path d="m12 2.1.9 1.7 1.7.9-1.7.9-.9 1.7-.9-1.7-1.7-.9 1.7-.9.9-1.7Z"/>' +
    "</svg>",
  profile_search:
    RING_GLYPH_OPEN +
    '<circle fill-opacity=".26" cx="10.3" cy="10.3" r="4.9"/>' +
    '<path fill-rule="evenodd" d="M10.3 2.8a7.5 7.5 0 1 0 0 15 7.5 7.5 0 0 0 0-15Zm0 2.7a4.8 4.8 0 1 1 0 9.6 4.8 4.8 0 0 1 0-9.6Z"/>' +
    '<path d="m15.4 13.6 5.8 5.8a1.25 1.25 0 0 1-1.8 1.8l-5.8-5.8 1.8-1.8Z"/>' +
    "</svg>",
  tools:
    '<path d="M15 5a4.5 4.5 0 0 0-6 6.2L3.5 16.7a1.8 1.8 0 0 0 2.5 2.5L11.5 13.7A4.5 4.5 0 0 0 17.7 8L15 10.7l-2-2L15.7 6A4.5 4.5 0 0 0 15 5Z"/>',
  retreat:
    RING_GLYPH_OPEN +
    '<path d="M9 3 2 10l7 7v-5h5a4 4 0 0 1 0 8h-3v3h3a7 7 0 0 0 0-14H9Z"/>' +
    "</svg>",
  spawn: '<path d="M5 21V4m1 1h12l-3 4 3 4H6"/>',
  attack:
    '<path d="m5 4 14 16M19 4 5 20M3 6l3-3 3 3M15 18l3 3 3-3M3 18l3 3 3-3M15 6l3-3 3 3"/>',
  fleet:
    '<path d="M3 15h18l-3 5H7l-4-5ZM6 12l6-9 6 9M12 3v12M2 21c2 1 3 1 5 0s3-1 5 0 3 1 5 0 3-1 5 0"/>',
  transfer: '<path d="M4 7h15l-3-3M20 17H5l3 3M19 7l-3 3M5 17l3-3"/>',
  // Filled send glyph: Wikimedia Commons "Send icon.svg" (CC0 1.0, by Lycopene579), recolored to currentColor.
  send:
    '<svg class="sow-hud__action-icon" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">' +
    '<path fill-rule="evenodd" d="M16.6915026,12.4744748 L3.50612381,13.2599618 C3.19218622,13.2599618 3.03521743,13.4170592 3.03521743,13.5741566 L1.15159189,20.0151496 C0.8376543,20.8006365 0.99,21.89 1.77946707,22.52 C2.41,22.99 3.50612381,23.1 4.13399899,22.8429026 L21.714504,14.0454487 C22.6563168,13.5741566 23.1272231,12.6315722 22.9702544,11.6889879 C22.8132856,11.0605983 22.3423792,10.4322088 21.714504,10.118014 L4.13399899,1.16346272 C3.34915502,0.9 2.40734225,1.00636533 1.77946707,1.4776575 C0.994623095,2.10604706 0.8376543,3.0486314 1.15159189,3.99121575 L3.03521743,10.4322088 C3.03521743,10.5893061 3.34915502,10.7464035 3.50612381,10.7464035 L16.6915026,11.5318905 C16.6915026,11.5318905 17.1624089,11.5318905 17.1624089,12.0031827 C17.1624089,12.4744748 16.6915026,12.4744748 16.6915026,12.4744748 Z"/>' +
    "</svg>",
  // Question bubble for requests, drawn as a line glyph like the other actions.
  request:
    '<path d="M5 3h14a3 3 0 0 1 3 3v8a3 3 0 0 1-3 3h-7l-4.5 4v-4H5a3 3 0 0 1-3-3V6a3 3 0 0 1 3-3z"/>' +
    '<path d="M10 7.8a2 2 0 1 1 3 1.7c-.6.3-1 .7-1 1.4v.4M12 13.9h.01"/>',
  city: '<path d="M3 21h18M5 21V10l7-6 7 6v11M9 21v-6h6v6"/>',
  farm: '<path d="M3 20h18M4 20v-8l4-5 4 5v8M4 13h8M15 20V8a2 2 0 0 1 4 0v12M14 14h6"/>',
  factory: '<path d="M3 21h18M4 21v-9l5 3v-3l5 3V8h2V4h3v17M7 18h2M12 18h2"/>',
  nuke: '<path d="M12 22V9M9 12l3-3 3 3M12 9l5-5M17 4h4M17 4V1M7 21h10M9 18h6"/>',
  upgrade:
    '<path d="m12 3 2.2 5.2L20 10l-4.4 3.5L17 19l-5-3-5 3 1.4-5.5L4 10l5.8-1.8L12 3Z"/>',
  anchor:
    '<path d="M12 3v12M8 7a4 4 0 1 0 8 0M4 13a8 8 0 0 0 16 0M2 13h4M18 13h4"/>',
  trading_post:
    '<path d="M3 21V9l6 3V8l6 4V5h6v16H3ZM17 8h1M17 11h1M7 17h2M12 17h2M17 17h1"/>',
  military_camp:
    '<path d="M12 21V8M12 12c-4-1-6-3-6-6 4 0 6 2 6 6ZM12 15c4-1 6-3 6-6-4 0-6 2-6 6Z"/>',
  defense: '<path d="M12 22s8-4 8-11V5l-8-3-8 3v6c0 7 8 11 8 11Z"/>',
  range:
    '<circle cx="12" cy="12" r="8"/><circle cx="12" cy="12" r="2"/><path d="M12 2v3M22 12h-3M12 22v-3M2 12h3"/>',
  speed: '<path d="m13 2-3 8h7l-6 12 1-9H5l8-11Z"/>',
  discount:
    '<circle cx="7" cy="7" r="2"/><circle cx="17" cy="17" r="2"/><path d="m19 5-14 14"/>',
  clock: '<circle cx="12" cy="12" r="9"/><path d="M12 7v5l3 2"/>',
  construction:
    '<path d="M14.5 6.5a5 5 0 0 0-6.7 6.7L3 18l3 3 4.8-4.8a5 5 0 0 0 6.7-6.7L14 13l-3-3 3.5-3.5Z"/>',
  lock: '<rect x="5" y="10" width="14" height="11" rx="2"/><path d="M8 10V7a4 4 0 1 1 8 0v3"/>',
  dice: '<rect x="4" y="4" width="16" height="16" rx="3"/><path d="M9 9h.01M15 9h.01M12 12h.01M9 15h.01M15 15h.01"/>',
  globe:
    '<circle cx="12" cy="12" r="9"/><path d="M3 12h18M12 3a14 14 0 0 1 0 18M12 3a14 14 0 0 0 0 18"/>',
  solo: '<circle cx="12" cy="8" r="4"/><path d="M4 21a8 8 0 0 1 16 0"/>',
  // Filled silhouettes for the command ring.
  ring_attack:
    RING_GLYPH_OPEN +
    '<path fill-opacity=".72" transform="rotate(-45 12 12)" d="M12 1.5l2.5 4v3h-5v-3L12 1.5ZM8 15.5h8V18h-2.5v2h.5v2h-4v-2h.5v-2H8Z"/>' +
    '<path transform="rotate(45 12 12)" d="M12 1.5l2.5 4v8H16V16h-2.5v4h.5v2h-4v-2h.5v-4H8v-2.5h1.5v-8L12 1.5Z"/>' +
    "</svg>",
  ring_fleet:
    RING_GLYPH_OPEN +
    '<path d="M12 2.5v10H4L12 2.5ZM2 14h20l-4 4.5H6L2 14Z"/>' +
    '<path fill-opacity=".72" d="m14 5.5 5.5 7H14Z"/>' +
    '<path d="M4 21c2.7 1.3 5.3-1.3 8 0s5.3-1.3 8 0" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"/>' +
    "</svg>",
  ring_nuke:
    RING_GLYPH_OPEN +
    '<path d="M16.75 20.23a9.5 9.5 0 0 1-9.5 0L10 15.46a4 4 0 0 0 4 0l2.75 4.77ZM2.5 12a9.5 9.5 0 0 1 4.75-8.23L10 8.54A4 4 0 0 0 8 12H2.5ZM16.75 3.77A9.5 9.5 0 0 1 21.5 12H16a4 4 0 0 0-2-3.46l2.75-4.77Z"/>' +
    '<circle cx="12" cy="12" r="2.4"/>' +
    "</svg>",
  ring_alliance:
    RING_GLYPH_OPEN +
    '<path fill-opacity=".72" d="m1.75 9.75 3.5-5L8 6.75 4.5 12l-2.75-2.25Zm20.5 0-3.5-5L16 6.75 19.5 12l2.75-2.25Z"/>' +
    '<path d="M8.8 7.65h2.1l-1.5 1.5a2.05 2.05 0 0 0 2.9 2.9l1.3-1.3 4.25 4.15-3.05 3.1a2 2 0 0 1-2.8 0L6 12.6l2.8-4.95Z"/>' +
    '<path d="m10.45 10.1 2.2-2.25a1.6 1.6 0 0 1 1.4-.45l1.35.25 3.1 4.75-1.1.95-3.8-3.7-2.05 1.55a.8.8 0 0 1-1.1-1.1Z"/>' +
    "</svg>",
  ring_pending:
    RING_GLYPH_OPEN +
    '<path fill-rule="evenodd" d="M12 2.5a9.5 9.5 0 1 0 0 19 9.5 9.5 0 0 0 0-19ZM11 6h2v5.4l3.6 2.5-1.2 1.7L11 12.5V6Z"/>' +
    "</svg>",
  ring_send:
    RING_GLYPH_OPEN +
    '<path d="m12 2.5 6 6h-4.5v7h-3v-7H6l6-6Z"/>' +
    '<path fill-opacity=".72" d="M3 15h2.5v4h13v-4H21v6.5H3Z"/>' +
    "</svg>",
  ring_request:
    RING_GLYPH_OPEN +
    '<path d="M10.5 2.5h3v7H18l-6 6-6-6h4.5v-7Z"/>' +
    '<path fill-opacity=".72" d="M3 15h2.5v4h13v-4H21v6.5H3Z"/>' +
    "</svg>",
  ring_spawn:
    RING_GLYPH_OPEN +
    '<path d="M5 3h2.5v1h13L17 8.5l3.5 4.5h-13v6H12v2H3v-2h2V3Z"/>' +
    "</svg>",
  ring_build:
    RING_GLYPH_OPEN +
    '<path transform="rotate(35 12 12)" d="M4 5h11l4 3v3h-5l-2-2h-1v11a1.5 1.5 0 0 1-3 0V9H4V5Z"/>' +
    "</svg>",
  ring_upgrade:
    RING_GLYPH_OPEN +
    '<path d="m12 3 8 6v3.5l-8-6-8 6V9l8-6Zm0 9 8 6v3.5l-8-6-8 6V18l8-6Z"/>' +
    "</svg>",
  ring_emote:
    RING_GLYPH_OPEN +
    '<path fill-rule="evenodd" d="M8 3.5h8a6 6 0 0 1 6 6v3a6 6 0 0 1-6 6h-5l-5 3v-3.35a6 6 0 0 1-4-5.65v-3a6 6 0 0 1 6-6ZM8.5 8.25a1.25 1.25 0 1 0 0 2.5 1.25 1.25 0 0 0 0-2.5Zm7 0a1.25 1.25 0 1 0 0 2.5 1.25 1.25 0 0 0 0-2.5Zm-8 4.25h9a4.75 4.75 0 0 1-9 0Z"/>' +
    "</svg>",
};

export interface BuildingAtlasManifest {
  atlas?: string;
  cell_size: number;
  atlas_width: number;
  atlas_height: number;
  sprites: Record<string, Record<string, { x: number; y: number }>>;
}

export type AssetResolver = (relativePath: string) => string;

// Same base as main_menu.core asset(): relative ("./assets") in portal bundles.
const defaultAssetResolver: AssetResolver = (relativePath) => {
  const base =
    typeof window !== "undefined" && window.SOW_ASSETS_URL
      ? String(window.SOW_ASSETS_URL).replace(/\/$/, "")
      : "/assets";
  const url = base + "/" + relativePath.replace(/^\/+/, "");
  return typeof window !== "undefined" && window.SOW_assetUrl
    ? window.SOW_assetUrl(url)
    : url;
};

export function escapeAttr(value: unknown): string {
  return String(value ?? "").replace(/[&<>"']/g, (character) => {
    return (
      { "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[
        character
      ] || character
    );
  });
}

export function renderHudIcon(
  name: string,
  cls = "sow-hud__action-icon",
  resolveAsset: AssetResolver = defaultAssetResolver,
): string {
  const glyph = HUD_GLYPHS[BUILDING_GLYPHS[name] || name];
  if (glyph) {
    if (glyph.startsWith("<svg")) {
      return glyph.replace('class="sow-hud__action-icon"', 'class="' + cls + '"');
    }
    return (
      '<svg class="' +
      cls +
      '" viewBox="0 0 24 24" fill="none" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><g class="sow-hud__glyph-ink">' +
      glyph +
      '</g><g class="sow-hud__glyph-face">' +
      glyph +
      "</g></svg>"
    );
  }
  if (!HUD_ICONS[name]) return "";
  return (
    '<img class="' +
    cls +
    '" src="' +
    escapeAttr(resolveAsset(HUD_ICONS[name])) +
    '" alt="" aria-hidden="true">'
  );
}

export function renderStatusIcon(
  kind: string,
  cls = "sow-hud__action-icon",
  resolveAsset: AssetResolver = defaultAssetResolver,
  badgeAtlasUrl?: string,
): string {
  const resolvedUrl = badgeAtlasUrl ?? resolveAsset("gameplay/icons/nameplate_status_atlas.webp");
  const cell = kind === "alliance-pending" ? "request" : kind;
  const idx = Math.max(0, STATUS_CELLS.indexOf(cell));
  const pos = (idx * 100) / Math.max(1, STATUS_CELLS.length - 1);
  const style =
    "background-image:url(&quot;" +
    escapeAttr(resolvedUrl) +
    "&quot;);" +
    "background-size:" +
    STATUS_CELLS.length * 100 +
    "% 100%;" +
    "background-position:" +
    pos +
    "% 0;";
  return (
    '<span class="' +
    cls +
    ' sow-hud__status-icon" style="' +
    style +
    '" aria-hidden="true"></span>'
  );
}


export function renderUnitIcon(
  name: string,
  cls = "sow-hud__building-icon",
  resolveAsset: AssetResolver = defaultAssetResolver,
): string {
  return (
    '<span class="' +
    cls +
    ' is-pixel-art" style="background-image:url(&quot;' +
    escapeAttr(resolveAsset("gameplay/units/" + name + ".webp")) +
    '&quot;);background-size:contain;background-repeat:no-repeat;background-position:center;" aria-hidden="true"></span>'
  );
}

export function renderBuildingAtlasSprite(
  kind: string,
  level: number,
  atlas: BuildingAtlasManifest | null | undefined,
  atlasUrl: string,
  cls: string,
): string {
  if (atlas && atlas.cell_size > 0 && atlas.atlas_width > atlas.cell_size && atlas.atlas_height > atlas.cell_size) {
    const clamped = Math.max(1, Math.trunc(level || 1));
    let sprite: { x: number; y: number } | undefined;
    if (kind === "Farm") {
      sprite = atlas.sprites["Farm"]?.[String(clamped)]
        ?? atlas.sprites["TradingPost"]?.[String(clamped)]
        ?? atlas.sprites["City"]?.["1"];
    } else if (kind === "Tower" && clamped >= 5) {
      sprite = atlas.sprites["Tower"]?.[String(clamped)]
        ?? atlas.sprites["SAM"]?.[String(clamped - 4)]
        ?? atlas.sprites["Tower"]?.["4"];
    } else {
      const group = atlas.sprites[kind];
      sprite = group?.[String(clamped)] ?? (group ? group[String(Object.keys(group).length)] : undefined);
    }
    if (sprite) {
      const bgW = ((atlas.atlas_width * 100) / atlas.cell_size).toFixed(4);
      const bgH = ((atlas.atlas_height * 100) / atlas.cell_size).toFixed(4);
      const posX = ((sprite.x * 100) / (atlas.atlas_width - atlas.cell_size)).toFixed(4);
      const posY = ((sprite.y * 100) / (atlas.atlas_height - atlas.cell_size)).toFixed(4);
      const style =
        "background-image:url(&quot;" +
        escapeAttr(atlasUrl) +
        "&quot;);" +
        "background-size:" +
        bgW +
        "% " +
        bgH +
        "%;" +
        "background-position:" +
        posX +
        "% " +
        posY +
        "%;";
      return '<span class="' + cls + ' is-pixel-art" style="' + style + '" aria-hidden="true"></span>';
    }
  }
  return renderHudIcon(kind.toLowerCase(), cls);
}
