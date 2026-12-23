# Ciudades arrasadas • edificios que caen por nuke o demolición

Especificación de la mejora. El efecto ya existe y se conserva; aquí se le suman capas con el mismo motor que `docs/nuke-vfx.md`, `docs/attack-vfx.md` y `docs/defense-vfx.md`. La explosión en sí está en `docs/nuke-vfx.md`. Esta ficha cubre lo que le pasa a cada edificio cuando el frente lo alcanza.

## Intención y lectura

Una ciudad borrada por una nuke tiene que **caer**, no apagarse. Se sacude mientras la onda se acerca, recibe el destello, se rompe en la dirección de la onda, se desploma en polvo y deja una ruina humeante que se enfría. El material de los trozos sale de la Era del edificio: una aldea nivel 1 suelta madera y paja, y una metrópoli nivel 8 suelta hormigón, vidrio y acero.

La misma ficha sirve, más corta, para la demolición sin nuke (bajada de nivel por City Denial o captura).

## Mecánica que se ve (fuentes de verdad)

| Dato | Origen | Uso |
| --- | --- | --- |
| Edificios destruidos | `detonate_nuke` borra todo edificio dentro del radio interior (`sow-core/src/execution/nukes.rs`) | Quién cae |
| Llegada de la onda | `register_dying_buildings` + `match_nuke_wave_hit` + `building_wave_hit_time`: cada edificio guarda `trigger_at` y `blast_dir` (del epicentro hacia fuera) | Cuándo y hacia dónde cae |
| Ciudad con anexos | Si cae una `City`, los demás edificios de su casilla no se duplican (`vanished_cities`) | Una sola caída por ciudad |
| Tamaño | `building_demolition_tier_and_radius(kind, level)`: Ciudad y Silo tier 2, radio 6.8 + 0.85·nivel hasta 10.5 | Escala de cada capa |
| Era | `Era::from_index(level − 1)` del edificio, igual que la defensa | Material de los trozos |
| Demolición sin nuke | `spawn_building_demolition` cuando baja `active_level` (`snapshot_fx.rs`) | Ficha corta |
| Sonido | `SfxPlayer::play_building_demolished(count)` → `AudioCue::BuildingDemolished` (25). Ya se agacha bajo un `NukeImpact` reciente | Derrumbe |

## Lo que hay hoy

| Fase | Dónde | Efecto |
| --- | --- | --- |
| Antes de la onda | `overlays.rs`, `DyingBuildingPhase::PreWave` | El sprite tiembla cada vez más y se calienta de tono. Silos y campos estratégicos muestran el icono de radiación |
| Golpe (0–0.18 del colapso) | `overlays.rs`, `Collapsing` | Squash-stretch aplastado a lo largo de `blast_dir` y abultado a lo ancho (fase 1) |
| Colapso (620 ms) | `overlays.rs`, `push_building_sprite_burn` (`scorch`) | Hundimiento mientras un borde de brasa consume el sprite desde el lado que da a la explosión, y trozos UV del propio sprite. Va en el mismo sprite, sin instancias |
| Barcos | `register_dying_ships` → `pack_dying_ships` | Transportes, comerciales y warships tiemblan, vuelcan y se hunden cuando llega la onda |
| Carretas de comercio | `register_nuked_carts` | La que queda dentro de la onda y pierde su viaje estalla sobre el camino cuando llega el frente |
| Trozos y polvo | `advance_dying_buildings` y `spawn_building_demolition` → `NukeFx::collapse` (kinds 42 y 43, fase 2) | Material por Era en cono y nube baja |
| Fuego y humo | `NukeFx::collapse` → kinds 18, 19 y 20 del ataque (fase 3) | Focos que se apagan en 2.5 s y columnas finas a favor del viento; solo en caídas por nuke |
| Quemadura | `dying_buildings_for_render` → `burn`, `push_building_sprite_burn` (fase 4) | El sprite pasa a silueta blanca 0.15 s tras la detonación (`face_dilate` en `shade_building_sprite`) |
| Ruina | `NukeFx::pack_ruins` → kind 44 en el pase de suelo, después del cráter (fase 4) | Mancha de hollín con montones del material y brasas, 6–8 s |
| Explosión | `advance_dying_buildings` → `BuildingPop` (kind 3) | Polvo, cresta, bola de fuego y destello de 0.72 s con las piezas del núcleo de la nuke (`docs/nuke-vfx.md` § Núcleo), solo en tier 0–1 |
| Presupuesto | `destruction_vfx_budget` | 16 / 36 / 72 por calidad |

El anillo rojo y la cruz amarilla que había en el impacto eran lenguaje de interfaz ("objetivo destruido"): se leían como marcas, no como destrucción, y tapaban el edificio que cae. Se quitaron en la fase 1.

## Motor

Las partículas viven en el mismo `NukeFx` del módulo `blasts/nuke.rs` (`docs/nuke-vfx.md`), con su propio sub-pool (`RUIN_POOL = [64, 160, 320]`) para que una ciudad grande no le quite el hongo a la explosión. `advance_dying_buildings` sigue siendo el reloj: en `trigger_at` llama a `self.nuke.collapse(Collapse { world, radius, era, tier, blast_dir, owner, tile }, now)` (construido). La demolición sin nuke llama a lo mismo con `blast_dir: None`.

Kinds nuevos: 42 trozo de material, 43 polvo de derrumbe y 44 ruina en el suelo (pool propio `RUBBLE_POOL = [16, 32, 64]`, dibujada por `pack_ruins` en el pase de suelo justo después de los cráteres para quedar encima del chamuscado). Se reutilizan los del ataque (`docs/attack-vfx.md`): 18 llama, 19 chispa y 20 humo, con su mismo formato (`inner_radius` = ángulo, `outer_radius` = calor). Fuego y humo se dibujan a 0.6 y 0.45 del radio del edificio. El único cambio es que la chispa con calor 9 (`COLD_SPARK_HEAT`) se pinta cian, para Future. La Era viaja en `outer_radius = era + 0.99·tier/2`, como en la defensa (`def_era`, `def_strength`). La paleta de material es propia (`city_material` y `city_dust` en `blast.wgsl`): la de la defensa es de luces, no de materiales. R es el radio de demolición del edificio; la huella (`ruin_footprint`: media huella × 0.9 × escala de nivel, como el sprite) fija dónde caen los focos y el tamaño de la ruina.

## Capas y tiempos

`t = 0` es `trigger_at`, el instante en que el frente alcanza el edificio. Conteos por calidad baja / media / alta para una Ciudad (tier 2). Tier 1 usa ×0.6 y tier 0 ×0.35, redondeado y con mínimo 1.

| # | Capa | t | Vida | Conteo | Movimiento y aspecto |
| --- | --- | --- | --- | --- | --- |
| 1 | Temblor | antes de 0 | — | (existente) | Se conserva. Suma polvo que cae del techo: 0 / 2 / 4 motas de 43 en el último 30 % de la espera |
| 2 | Quemadura del destello | detonación | 0.15 s | — | Todo edificio que la nuke va a derribar está dentro del destello: su sprite pasa a silueta blanca y vuelve en 0.15 s (`FLASH_BURN_SECS`). Va en el mismo sprite, sin instancias. No en demoliciones ni con movimiento reducido |
| 3 | Golpe | 0 | 0.18 s | (existente) | Squash-stretch del sprite **inclinado según `blast_dir`**: se aplasta del lado del epicentro |
| 4 | Trozos de material (42) | 0–0.08 | 0.5–1.4 s, b² | 6 / 12 / 20 | Salen con `fleck_path` en un cono de ±50° alrededor de `blast_dir`, a 2–7 tiles/s, giran y caen. Forma y color por Era (tabla de abajo) |
| 5 | Polvo de derrumbe (43) | 0.1–0.4 | 0.8–2.2 s, b² | 3 / 6 / 10 | Nube baja que nace en la base, se ensancha y se deja llevar 0.6 tiles/s en `blast_dir`. Gris del material, con `attack_smoke` |
| 6 | Hundimiento | 0.18–0.62 | (existente) | — | Se conserva |
| 7 | Focos de fuego (18) | 0.3–0.6 | 0.6–1.8 s, b² | 1 / 2 / 4 | Llamas del ataque en la huella (hasta 0.8 de media huella del centro). Cada foco suelta 2 / 3 / 4 llamas en 2.5 s, más al principio (retraso `2.5·c²`), y se enfrían de calor 1.25 a 0.65. Future no arde: suelta chispas cian (19) |
| 8 | Humo de la ruina (20) | 0.5–3.0 | 1.0–2.8 s, b² | 0 / 4 / 7 | Columnas finas que suben de los focos y se inclinan a favor de `blast_dir`. Sin humo en Future |
| 9 | Ruina (44) | 0.4 | 6–8 s | 1 | Mancha de hollín en el suelo, 1.35 × la huella, con montones del material de la Era amontonados hacia `blast_dir` y brasas que se apagan en 2 s (cian en Future, ninguna en calidad baja). Aparece en 0.25 s y se desvanece en el último 30 %, junto con el cráter |
| 10 | Explosión | 0 | 0.72 s | 1 | `BuildingPop` en tier 0–1, rehecho con las piezas del núcleo (`docs/nuke-vfx.md` § Núcleo). En tier 2 lo reemplazan las capas 4 y 5 |

Duración visible ≈ 3.5 s, más la ruina.

### Material por Era

| Era | Trozo (42) | Polvo (43) |
| --- | --- | --- |
| Ancient | Tablas y paja, marrón y ocre, que caen en arco largo | Marrón claro |
| Classical | Tejas rojas y trozos de mármol blanco | Ocre |
| Medieval | Piedra gris en bloques, pesada y de arco corto | Gris cálido |
| Renaissance | Ladrillo y vigas de madera | Arcilla |
| Industrial | Ladrillo con chispas de hierro | Gris con hollín |
| Atomic | Hormigón y varillas | Gris medio |
| Modern | Vidrio que destella (aditivo) y paneles | Gris claro |
| Future | Paneles cian que se apagan, con chispas | Casi nulo, brillo cian |

### Demolición sin nuke

Bajada de nivel o captura: solo las capas 3, 4 (mitad), 5 (mitad) y la explosión existente. Sin focos, sin humo y sin ruina: el edificio sigue ahí con un nivel menos.

## Texto

Ningún texto mientras la ciudad cae. **Construido:** la placa de eliminación por nuke (`DeathNameplateAnimation` con icono de radiación, con su botín) espera a que el sombrero del último hongo deje de crecer: 2.4 s en la Atómica, 3.2 s en la Hidrógeno y 2.9 s desde la primera ojiva en una salva MIRV, el mismo retraso que la ovación nuclear (`BlastScene::nuke_callout`). Ese momento siempre cae después del hundimiento de los edificios que derribó (onda ≤ 1.05 s + 0.62 s).

- `spawn_nuke_detonation` guarda la espera en `BlastScene::nuke_text_hold`, y la alarga con cada detonación nueva (en una salva MIRV gana la hora de su nube compartida).
- Al final de `process_tick_events`, `UiState::hold_nuke_deaths` mueve a esa hora las placas de radiación creadas en el tick, sea cual sea el orden de los eventos. `render_death_nameplate` no dibuja una placa cuyo `start_time` aún no llega.
- El sonido de eliminación no espera.
- Las eliminaciones sin nuke y la ovación de captura no cambian: no hay derrumbe que tapar. Su PRE y la fila de la paloma están en `docs/death-vfx.md`.

## Sonido

`BuildingDemolished` ya agrupa por tick y se agacha bajo la nuke. **Construido**, sin cue nuevo: `play_building_demolished(now, count, era, city, spatial)` pone en el subtype el tamaño (bits 0–1), el material de la Era del edificio más alto (bits 2–3) y si cayó una Ciudad (bit 4). `renderBuildingDemolished` (`sow-web/shell/audio/building_fx.ts`) suma al golpe de siempre:

| Material | Eras | Capa |
| --- | --- | --- |
| Madera | Ancient | Cuatro chasquidos secos y un golpe hueco |
| Piedra | Classical, Medieval, Renaissance | Arrastre grave y dos bloques que caen |
| Metal | Industrial, Atomic, Future | Crujido de viga y dos golpes metálicos inarmónicos |
| Vidrio | Modern | Estallido brillante y tintineos que caen después |

Una Ciudad añade un retumbo grave y largo (+0.4 s). Solo suena por los edificios propios, como antes.

## Calidad y movimiento

- **Baja:** sin polvo de techo, un foco de fuego por ciudad, sin humo de ruina, ruina sin brasas y `detail = 0`. `destruction_vfx_budget` sigue mandando sobre los sprites.
- **Movimiento reducido:** sin temblor, quemadura, trozos, fuego ni humo; la ruina sí queda (no se mueve).
- **Niebla y pantalla:** como hoy, no se emite lo que no se ve.
- **Miles a la vez:** caben 2048 barcos y 1024 edificios cayendo, un sprite cada uno. Con la lista llena, lo que está fuera de pantalla se descarta antes que lo visible (`make_room`). Las caídas a menos de 18 px (mínimo 4 tiles) y 0.15 s comparten un solo estallido (`pop_allowed`), y los estallidos nunca pasan de la mitad del pool, para no quitarle sitio a la detonación.
- **Muchas ciudades a la vez (Hidrógeno o MIRV):** solo arden los primeros 4 / 8 / 12 edificios que alcanza la onda en 1.5 s (`FIRE_BUILDINGS`), que son los más cercanos al epicentro. El resto cae solo con trozos y polvo.

## Construcción por fases

1. **Hecho.** Sin anillo ni cruz; el golpe se aplasta a lo largo de `blast_dir` (el sprite no rota, así que el aplastamiento se reparte por eje según la dirección).
2. **Hecho.** Trozos de material y polvo de derrumbe por Era (42 y 43), en cono de ±50° sobre `blast_dir`. Ciudad y Silo dejan de usar `BuildingPop`. La demolición sin nuke lleva la mitad, en todas direcciones. Con movimiento reducido no salen.
3. **Hecho.** Focos de fuego y humo reutilizando el ataque (18, 19 y 20), solo en caídas por nuke y en los primeros edificios de cada onda. Future suelta chispas cian en vez de fuego.
4. **Hecho.** Ruina en el suelo (44) sobre el cráter y quemadura blanca del destello en el sprite, solo en caídas por nuke.
5. **Hecho.** La placa de eliminación por nuke espera al hongo; crujido por material y derrumbe grave de Ciudad en `BuildingDemolished`.

## Revisión visual

El dueño acepta en juego. Puntos que mirar: la ciudad cae hacia fuera del epicentro, el material se reconoce por Era, una Hidrógeno sobre varias ciudades no satura en calidad baja, y ninguna placa tapa el derrumbe.
