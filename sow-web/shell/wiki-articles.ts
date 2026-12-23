/**
 * Wiki articles: structure only. Every text is a key in the `[wiki]` section of
 * sow-i18n/strings/<language>/web.toml, so the website and the game read the same words in the
 * player's language. `wikiContent(translate)` resolves the keys.
 *
 * Marks translators keep exactly as written:
 * - `{ships.warship.price}` is a number from the engine table (`GameCodex`). A sentence or row
 *   whose number is missing is left out of the page.
 * - `[[ships#warships|warships]]` links to an article, page or anchor. The target stays as written;
 *   only the label is translated.
 * - `**bold**`, and `[^nukes]` for a reference listed in the article's `sources`.
 */
export const WIKI_ARTICLE_IDS = ["conquest", "ships", "bombs"] as const;
export type WikiArticleId = (typeof WIKI_ARTICLE_IDS)[number];

/** Pages outside the wiki that articles link to. */
export const WIKI_PAGE_IDS = ["buildings", "ages", "leaders", "maps"] as const;
export type WikiPageId = (typeof WIKI_PAGE_IDS)[number];

export interface WikiSprite {
  /** `gameplay/units/*.webp` name. */
  unit?: string;
  /** Glyph from `sow-icons.ts`. */
  glyph?: string;
  label: string;
}

export interface WikiTable {
  caption: string;
  head: string[];
  /** One row of cells, or one row per item of a codex list, whose fields are `{.field}`. */
  rows: string[][] | { each: string; cells: string[] };
}

export type WikiBlock =
  | { p: string }
  | { list: string[] }
  | { note: string }
  | { table: WikiTable }
  | { figure: "blast"; labels: [string, string, string]; caption: string };

export interface WikiSection {
  id: string;
  title: string;
  sprite?: Omit<WikiSprite, "label">;
  blocks: WikiBlock[];
}

export interface WikiArticle {
  title: string;
  /** Search result title and description. */
  seoTitle: string;
  description: string;
  /** One line for the hub and the links at the end of other articles. */
  summary: string;
  sprites: WikiSprite[];
  facts: { label: string; value: string }[];
  lead: string[];
  sections: WikiSection[];
  /** `Card::key` values. Their names and texts come from the game's own catalog. */
  policies: string[];
  related: (WikiArticleId | WikiPageId)[];
  sources: { id: string; label: string; path: string }[];
}

export interface WikiContent {
  ui: {
    name: string;
    contents: string;
    policies: string;
    policiesIntro: string;
    seeAlso: string;
    references: string;
    referencesIntro: string;
    browse: string;
  };
  hub: {
    title: string;
    seoTitle: string;
    description: string;
    lead: string;
    groups: { title: string; entries: (WikiArticleId | WikiPageId)[] }[];
  };
  pages: Record<WikiPageId, { title: string; summary: string; glyph: string }>;
  articles: Record<WikiArticleId, WikiArticle>;
}

const STRUCTURE: WikiContent = {
  ui: {
    name: "wiki.ui_name",
    contents: "wiki.ui_contents",
    policies: "wiki.ui_policies",
    policiesIntro: "wiki.ui_policies_intro",
    seeAlso: "wiki.ui_see_also",
    references: "wiki.ui_references",
    referencesIntro: "wiki.ui_references_intro",
    browse: "wiki.ui_browse",
  },
  hub: {
    title: "wiki.hub_title",
    seoTitle: "wiki.hub_seo_title",
    description: "wiki.hub_description",
    lead: "wiki.hub_lead",
    groups: [
      {
        title: "wiki.hub_group_war",
        entries: ["conquest", "ships", "bombs"],
      },
      {
        title: "wiki.hub_group_empire",
        entries: ["buildings", "ages"],
      },
      {
        title: "wiki.hub_group_world",
        entries: ["leaders", "maps"],
      },
    ],
  },
  pages: {
    buildings: {
      title: "wiki.page_buildings_title",
      summary: "wiki.page_buildings_summary",
      glyph: "city",
    },
    ages: {
      title: "wiki.page_ages_title",
      summary: "wiki.page_ages_summary",
      glyph: "clock",
    },
    leaders: {
      title: "wiki.page_leaders_title",
      summary: "wiki.page_leaders_summary",
      glyph: "cup",
    },
    maps: {
      title: "wiki.page_maps_title",
      summary: "wiki.page_maps_summary",
      glyph: "globe",
    },
  },
  articles: {
    conquest: {
      title: "wiki.conquest_title",
      seoTitle: "wiki.conquest_seo_title",
      description: "wiki.conquest_description",
      summary: "wiki.conquest_summary",
      sprites: [
        {
          glyph: "ring_attack",
          label: "wiki.conquest_sprite_0",
        },
      ],
      facts: [
        {
          label: "wiki.conquest_fact_0_label",
          value: "wiki.conquest_fact_0_value",
        },
        {
          label: "wiki.conquest_fact_1_label",
          value: "wiki.conquest_fact_1_value",
        },
        {
          label: "wiki.conquest_fact_2_label",
          value: "wiki.conquest_fact_2_value",
        },
        {
          label: "wiki.conquest_fact_3_label",
          value: "wiki.conquest_fact_3_value",
        },
        {
          label: "wiki.conquest_fact_4_label",
          value: "wiki.conquest_fact_4_value",
        },
        {
          label: "wiki.conquest_fact_5_label",
          value: "wiki.conquest_fact_5_value",
        },
      ],
      lead: ["wiki.conquest_lead_0", "wiki.conquest_lead_1"],
      sections: [
        {
          id: "attack",
          title: "wiki.conquest_attack_title",
          blocks: [
            {
              p: "wiki.conquest_attack_p0",
            },
            {
              p: "wiki.conquest_attack_p1",
            },
          ],
        },
        {
          id: "speed",
          title: "wiki.conquest_speed_title",
          sprite: {
            glyph: "speed",
          },
          blocks: [
            {
              p: "wiki.conquest_speed_p0",
            },
            {
              list: [
                "wiki.conquest_speed_list1_0",
                "wiki.conquest_speed_list1_1",
                "wiki.conquest_speed_list1_2",
                "wiki.conquest_speed_list1_3",
              ],
            },
            {
              table: {
                caption: "wiki.conquest_speed_table2_caption",
                head: ["wiki.conquest_speed_table2_head0", "wiki.conquest_speed_table2_head1"],
                rows: {
                  each: "conquest.caps",
                  cells: ["{.troops}", "×{.relative}"],
                },
              },
            },
            {
              list: ["wiki.conquest_speed_list3_0", "wiki.conquest_speed_list3_1", "wiki.conquest_speed_list3_2"],
            },
          ],
        },
        {
          id: "terrain",
          title: "wiki.conquest_terrain_title",
          blocks: [
            {
              table: {
                caption: "wiki.conquest_terrain_table0_caption",
                head: [
                  "wiki.conquest_terrain_table0_head0",
                  "wiki.conquest_terrain_table0_head1",
                  "wiki.conquest_terrain_table0_head2",
                ],
                rows: [
                  [
                    "wiki.conquest_terrain_table0_r0c0",
                    "wiki.conquest_terrain_table0_r0c1",
                    "wiki.conquest_terrain_table0_r0c2",
                  ],
                  [
                    "wiki.conquest_terrain_table0_r1c0",
                    "+{conquest.terrain.hillsSlower}%",
                    "×{conquest.terrain.hillsLoss}",
                  ],
                  [
                    "wiki.conquest_terrain_table0_r2c0",
                    "+{conquest.terrain.mountainsSlower}%",
                    "×{conquest.terrain.mountainsLoss}",
                  ],
                ],
              },
            },
            {
              p: "wiki.conquest_terrain_p1",
            },
          ],
        },
        {
          id: "losses",
          title: "wiki.conquest_losses_title",
          sprite: {
            glyph: "troops",
          },
          blocks: [
            {
              p: "wiki.conquest_losses_p0",
            },
            {
              table: {
                caption: "wiki.conquest_losses_table1_caption",
                head: [
                  "wiki.conquest_losses_table1_head0",
                  "wiki.conquest_losses_table1_head1",
                  "wiki.conquest_losses_table1_head2",
                  "wiki.conquest_losses_table1_head3",
                ],
                rows: {
                  each: "conquest.losses",
                  cells: ["{.density}", "{.weak}", "{.even}", "{.strong}"],
                },
              },
            },
            {
              list: ["wiki.conquest_losses_list2_0", "wiki.conquest_losses_list2_1", "wiki.conquest_losses_list2_2"],
            },
          ],
        },
        {
          id: "retreat",
          title: "wiki.conquest_retreat_title",
          blocks: [
            {
              p: "wiki.conquest_retreat_p0",
            },
          ],
        },
        {
          id: "elimination",
          title: "wiki.conquest_elimination_title",
          blocks: [
            {
              list: [
                "wiki.conquest_elimination_list0_0",
                "wiki.conquest_elimination_list0_1",
                "wiki.conquest_elimination_list0_2",
              ],
            },
          ],
        },
      ],
      policies: [
        "terra_nullius",
        "good_fences",
        "divine_right",
        "tactical_withdrawal",
        "perimeter_doctrine",
        "mechanized_advance",
        "impenetrable_terrain",
        "shock_and_awe",
      ],
      related: ["ships", "bombs", "buildings", "maps"],
      sources: [
        {
          id: "combat",
          label: "wiki.conquest_source_combat",
          path: "sow-core/src/execution/combat_tiles.rs",
        },
        {
          id: "retreat",
          label: "wiki.conquest_source_retreat",
          path: "sow-core/src/execution/mod.rs",
        },
      ],
    },
    ships: {
      title: "wiki.ships_title",
      seoTitle: "wiki.ships_seo_title",
      description: "wiki.ships_description",
      summary: "wiki.ships_summary",
      sprites: [
        {
          unit: "warship",
          label: "wiki.ships_sprite_0",
        },
        {
          unit: "transport-ship",
          label: "wiki.ships_sprite_1",
        },
        {
          unit: "trade-ship",
          label: "wiki.ships_sprite_2",
        },
      ],
      facts: [
        {
          label: "wiki.ships_fact_0_label",
          value: "wiki.ships_fact_0_value",
        },
        {
          label: "wiki.ships_fact_1_label",
          value: "{ships.warship.health}",
        },
        {
          label: "wiki.ships_fact_2_label",
          value: "{ships.warship.damage}",
        },
        {
          label: "wiki.ships_fact_3_label",
          value: "wiki.ships_fact_3_value",
        },
        {
          label: "wiki.ships_fact_4_label",
          value: "wiki.ships_fact_4_value",
        },
        {
          label: "wiki.ships_fact_5_label",
          value: "wiki.ships_fact_5_value",
        },
      ],
      lead: ["wiki.ships_lead_0"],
      sections: [
        {
          id: "fleet",
          title: "wiki.ships_fleet_title",
          sprite: {
            glyph: "anchor",
          },
          blocks: [
            {
              p: "wiki.ships_fleet_p0",
            },
            {
              table: {
                caption: "wiki.ships_fleet_table1_caption",
                head: [
                  "wiki.ships_fleet_table1_head0",
                  "wiki.ships_fleet_table1_head1",
                  "wiki.ships_fleet_table1_head2",
                  "wiki.ships_fleet_table1_head3",
                ],
                rows: {
                  each: "ships.ports",
                  cells: ["{.level}", "+{.slots}", "{.trade}", "{.repair}"],
                },
              },
            },
            {
              list: ["wiki.ships_fleet_list2_0", "wiki.ships_fleet_list2_1"],
            },
          ],
        },
        {
          id: "transports",
          title: "wiki.ships_transports_title",
          sprite: {
            unit: "transport-ship",
          },
          blocks: [
            {
              p: "wiki.ships_transports_p0",
            },
            {
              p: "wiki.ships_transports_p1",
            },
            {
              list: ["wiki.ships_transports_list2_0", "wiki.ships_transports_list2_1"],
            },
          ],
        },
        {
          id: "warships",
          title: "wiki.ships_warships_title",
          sprite: {
            unit: "warship",
          },
          blocks: [
            {
              p: "wiki.ships_warships_p0",
            },
            {
              table: {
                caption: "wiki.ships_warships_table1_caption",
                head: ["wiki.ships_warships_table1_head0", "wiki.ships_warships_table1_head1"],
                rows: {
                  each: "ships.warship.prices",
                  cells: ["{.owned}", "{.price}"],
                },
              },
            },
            {
              p: "wiki.ships_warships_p2",
            },
            {
              p: "wiki.ships_warships_p3",
            },
            {
              table: {
                caption: "wiki.ships_warships_table4_caption",
                head: [
                  "wiki.ships_warships_table4_head0",
                  "wiki.ships_warships_table4_head1",
                  "wiki.ships_warships_table4_head2",
                ],
                rows: {
                  each: "ships.warship.levels",
                  cells: ["{.level}", "{.range}", "{.speed}"],
                },
              },
            },
          ],
        },
        {
          id: "orders",
          title: "wiki.ships_orders_title",
          blocks: [
            {
              list: [
                "wiki.ships_orders_list0_0",
                "wiki.ships_orders_list0_1",
                "wiki.ships_orders_list0_2",
                "wiki.ships_orders_list0_3",
              ],
            },
            {
              table: {
                caption: "wiki.ships_orders_table1_caption",
                head: ["wiki.ships_orders_table1_head0", "wiki.ships_orders_table1_head1"],
                rows: [
                  ["wiki.ships_orders_table1_r0c0", "{ships.transport.bounty}"],
                  ["wiki.ships_orders_table1_r1c0", "{ships.trade.bounty}"],
                  ["wiki.ships_orders_table1_r2c0", "{ships.warship.bounty}"],
                ],
              },
            },
          ],
        },
        {
          id: "trade",
          title: "wiki.ships_trade_title",
          sprite: {
            unit: "trade-ship",
          },
          blocks: [
            {
              p: "wiki.ships_trade_p0",
            },
            {
              p: "wiki.ships_trade_p1",
            },
          ],
        },
        {
          id: "bombs",
          title: "wiki.ships_bombs_title",
          blocks: [
            {
              p: "wiki.ships_bombs_p0",
            },
          ],
        },
      ],
      policies: ["maritime_economy"],
      related: ["conquest", "bombs", "buildings"],
      sources: [
        {
          id: "fleets",
          label: "wiki.ships_source_fleets",
          path: "sow-core/src/execution/combat_fleets.rs",
        },
        {
          id: "ports",
          label: "wiki.ships_source_ports",
          path: "sow-core/src/building/cost.rs",
        },
        {
          id: "trade",
          label: "wiki.ships_source_trade",
          path: "sow-core/src/building/construction.rs",
        },
      ],
    },
    bombs: {
      title: "wiki.bombs_title",
      seoTitle: "wiki.bombs_seo_title",
      description: "wiki.bombs_description",
      summary: "wiki.bombs_summary",
      sprites: [
        {
          unit: "atom-bomb",
          label: "wiki.bombs_sprite_0",
        },
        {
          unit: "hydrogen-bomb",
          label: "wiki.bombs_sprite_1",
        },
        {
          unit: "mirv",
          label: "wiki.bombs_sprite_2",
        },
      ],
      facts: [
        {
          label: "wiki.bombs_fact_0_label",
          value: "wiki.bombs_fact_0_value",
        },
        {
          label: "wiki.bombs_fact_1_label",
          value: "wiki.bombs_fact_1_value",
        },
        {
          label: "wiki.bombs_fact_2_label",
          value: "wiki.bombs_fact_2_value",
        },
        {
          label: "wiki.bombs_fact_3_label",
          value: "wiki.bombs_fact_3_value",
        },
        {
          label: "wiki.bombs_fact_4_label",
          value: "wiki.bombs_fact_4_value",
        },
        {
          label: "wiki.bombs_fact_5_label",
          value: "wiki.bombs_fact_5_value",
        },
        {
          label: "wiki.bombs_fact_6_label",
          value: "wiki.bombs_fact_6_value",
        },
      ],
      lead: ["wiki.bombs_lead_0", "wiki.bombs_lead_1"],
      sections: [
        {
          id: "launch",
          title: "wiki.bombs_launch_title",
          sprite: {
            glyph: "ring_nuke",
          },
          blocks: [
            {
              p: "wiki.bombs_launch_p0",
            },
            {
              table: {
                caption: "wiki.bombs_launch_table1_caption",
                head: [
                  "wiki.bombs_launch_table1_head0",
                  "wiki.bombs_launch_table1_head1",
                  "wiki.bombs_launch_table1_head2",
                  "wiki.bombs_launch_table1_head3",
                ],
                rows: [
                  [
                    "wiki.bombs_launch_table1_r0c0",
                    "{bombs.atom.campLevel}",
                    "{bombs.atom.price}",
                    "{bombs.atom.maxPrice}",
                  ],
                  [
                    "wiki.bombs_launch_table1_r1c0",
                    "{bombs.hydrogen.campLevel}",
                    "{bombs.hydrogen.price}",
                    "{bombs.hydrogen.maxPrice}",
                  ],
                  [
                    "wiki.bombs_launch_table1_r2c0",
                    "{bombs.mirv.campLevel}",
                    "{bombs.mirv.price}",
                    "{bombs.mirv.maxPrice}",
                  ],
                ],
              },
            },
            {
              table: {
                caption: "wiki.bombs_launch_table2_caption",
                head: ["wiki.bombs_launch_table2_head0", "wiki.bombs_launch_table2_head1"],
                rows: {
                  each: "bombs.charges",
                  cells: ["{.level}", "{.charges}"],
                },
              },
            },
            {
              list: ["wiki.bombs_launch_list3_0", "wiki.bombs_launch_list3_1", "wiki.bombs_launch_list3_2"],
            },
            {
              table: {
                caption: "wiki.bombs_launch_table4_caption",
                head: [
                  "wiki.bombs_launch_table4_head0",
                  "wiki.bombs_launch_table4_head1",
                  "wiki.bombs_launch_table4_head2",
                  "wiki.bombs_launch_table4_head3",
                ],
                rows: [
                  [
                    "wiki.bombs_launch_table4_r0c0",
                    "{bombs.atom.prices.0}",
                    "{bombs.hydrogen.prices.0}",
                    "{bombs.mirv.prices.0}",
                  ],
                  [
                    "wiki.bombs_launch_table4_r1c0",
                    "{bombs.atom.prices.1}",
                    "{bombs.hydrogen.prices.1}",
                    "{bombs.mirv.prices.1}",
                  ],
                  [
                    "wiki.bombs_launch_table4_r2c0",
                    "{bombs.atom.prices.2}",
                    "{bombs.hydrogen.prices.2}",
                    "{bombs.mirv.prices.2}",
                  ],
                  [
                    "wiki.bombs_launch_table4_r3c0",
                    "{bombs.atom.prices.4}",
                    "{bombs.hydrogen.prices.4}",
                    "{bombs.mirv.prices.4}",
                  ],
                  [
                    "wiki.bombs_launch_table4_r4c0",
                    "{bombs.atom.prices.8}",
                    "{bombs.hydrogen.prices.8}",
                    "{bombs.mirv.prices.8}",
                  ],
                ],
              },
            },
          ],
        },
        {
          id: "blast",
          title: "wiki.bombs_blast_title",
          sprite: {
            glyph: "nuke",
          },
          blocks: [
            {
              figure: "blast",
              labels: ["wiki.bombs_blast_fig0_label0", "wiki.bombs_blast_fig0_label1", "wiki.bombs_blast_fig0_label2"],
              caption: "wiki.bombs_blast_fig0_caption",
            },
            {
              table: {
                caption: "wiki.bombs_blast_table1_caption",
                head: [
                  "wiki.bombs_blast_table1_head0",
                  "wiki.bombs_blast_table1_head1",
                  "wiki.bombs_blast_table1_head2",
                  "wiki.bombs_blast_table1_head3",
                  "wiki.bombs_blast_table1_head4",
                ],
                rows: [
                  [
                    "wiki.bombs_blast_table1_r0c0",
                    "{bombs.atom.inner}",
                    "{bombs.atom.cleared}",
                    "{bombs.atom.outer}",
                    "{bombs.atom.troops}",
                  ],
                  [
                    "wiki.bombs_blast_table1_r1c0",
                    "{bombs.hydrogen.inner}",
                    "{bombs.hydrogen.cleared}",
                    "{bombs.hydrogen.outer}",
                    "{bombs.hydrogen.troops}",
                  ],
                  [
                    "wiki.bombs_blast_table1_r2c0",
                    "{bombs.mirv.inner}",
                    "{bombs.mirv.cleared}",
                    "{bombs.mirv.outer}",
                    "{bombs.mirv.troops}",
                  ],
                ],
              },
            },
            {
              list: [
                "wiki.bombs_blast_list2_0",
                "wiki.bombs_blast_list2_1",
                "wiki.bombs_blast_list2_2",
                "wiki.bombs_blast_list2_3",
              ],
            },
          ],
        },
        {
          id: "mirv",
          title: "wiki.bombs_mirv_title",
          sprite: {
            unit: "mirv",
          },
          blocks: [
            {
              p: "wiki.bombs_mirv_p0",
            },
            {
              p: "wiki.bombs_mirv_p1",
            },
          ],
        },
        {
          id: "sam",
          title: "wiki.bombs_sam_title",
          sprite: {
            unit: "sam-missile",
          },
          blocks: [
            {
              p: "wiki.bombs_sam_p0",
            },
            {
              table: {
                caption: "wiki.bombs_sam_table1_caption",
                head: ["wiki.bombs_sam_table1_head0", "wiki.bombs_sam_table1_head1", "wiki.bombs_sam_table1_head2"],
                rows: {
                  each: "sam.tiers",
                  cells: ["{.level}", "{.range}", "{.charges}"],
                },
              },
            },
            {
              list: [
                "wiki.bombs_sam_list2_0",
                "wiki.bombs_sam_list2_1",
                "wiki.bombs_sam_list2_2",
                "wiki.bombs_sam_list2_3",
              ],
            },
          ],
        },
      ],
      policies: ["hold_the_line", "coal_and_steel", "peaceful_atom", "mission_accomplished", "overpressure", "end_of_history"],
      related: ["conquest", "ships", "buildings"],
      sources: [
        {
          id: "nukes",
          label: "wiki.bombs_source_nukes",
          path: "sow-core/src/execution/nukes.rs",
        },
        {
          id: "launch",
          label: "wiki.bombs_source_launch",
          path: "sow-core/src/intent/nukes.rs",
        },
        {
          id: "sam",
          label: "wiki.bombs_source_sam",
          path: "sow-core/src/execution/sam.rs",
        },
      ],
    },
  },
};

/** Replaces every text key with its translation. Ids, icons and codex paths pass through. */
function resolve<T>(node: T, translate: (key: string) => string): T {
  if (typeof node === "string") return (node.startsWith("wiki.") ? translate(node) : node) as T;
  if (Array.isArray(node)) return node.map((item) => resolve(item, translate)) as T;
  if (node && typeof node === "object") {
    return Object.fromEntries(
      Object.entries(node).map(([name, value]) => [name, resolve(value, translate)]),
    ) as T;
  }
  return node;
}

/** The wiki in the player's language, with `translate` (the game's `SOW_t` or the site's catalog). */
export function wikiContent(translate: (key: string) => string): WikiContent {
  return resolve(STRUCTURE, translate);
}
