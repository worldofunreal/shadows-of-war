# SAM • lanzamiento, misil e intercepción por capas

Especificación de la mejora. El efecto ya existe y se conserva; aquí se le suman capas con el mismo motor de partículas que `docs/nuke-vfx.md`, `docs/attack-vfx.md` y `docs/defense-vfx.md`: instancias de `BlastRenderer`, reloj absoluto, partículas analíticas con vida sesgada `min + rango·b²`, pools por calidad y `BlastGlobals::detail`.

## Intención y lectura

Una intercepción es la defensa más dramática del juego: un misil sale de la batería, sube en busca de la nuke y la revienta en el aire. Se tienen que leer tres pistas, cada una con su propio golpe:

1. **Tobera:** fogonazo y rebufo de humo en la batería. Se ve quién disparó.
2. **Misil:** estela que nace en la tobera, con el arranque grueso y luego una línea fina que persigue a la bomba.
3. **Estallido:** la carga de la bomba revienta sin reacción nuclear. Bola de fuego, humo, onda, chispas y restos de la ojiva que caen ardiendo. Una Hidrógeno revienta más grande que una Atómica, y una ojiva MIRV más chica.

Nunca debe parecer una nuke: sin hongo, sin cráter y sin destello blanco que tape el mapa. Es fuego en el aire y metal que cae.

Todo es solo feedback visual: no cambia reglas, simulación ni red. Respeta la niebla, `vfx_blasts`, el movimiento reducido y la calidad gráfica.

## Mecánica que se ve (fuentes de verdad)

| Dato | Origen | Uso |
| --- | --- | --- |
| Baterías | `ensure_sam_tiles_cache` (`sow-core/src/execution/sam.rs`): `SAM` nivel 1–3, `Tower` desde `STRATEGIC_LEVEL` y `City` desde ese nivel con Hold the Line | Origen del lanzamiento |
| Tier | `BuildingKind::strategic_tier(level)` en torres y ciudades, o el nivel del `SAM`: 1, 2 o 3. Coincide con Atomic, Modern y Future | Estilo del misil y de su llama |
| Alcance | `sam_range(tier)` = 32 / 40 / 50 × `sam_range_multiplier` | Sin efecto visual propio |
| Disparo | `execute_sam` crea un `ProjectileKind::SAMMissile` con `src_tile` (batería), `target_fleet_id` (la nuke) y `steps_per_tick = 4` | Nace la tobera |
| Salva | `sam_salvo_size(level)` y las cargas (`nuclear_charges`): una batería dispara varios misiles en el mismo tick | Fogonazos escalonados |
| Apuntado | `MoverScene::aim_sam` calcula `SamAim { from, to, air }` con la misma aritmética que `execute_sam`. El misil sube de la altura del suelo a la de la nuke (`sam_board_point`) | Trayectoria y punto de encuentro |
| Intercepción | `frame/mod.rs`: si una nuke del tick anterior desaparece sin impacto, se toma `intercept_world(nuke_id)` y se llama `spawn_sam_airburst`. Ahí se conoce `prev.kind = Nuke { level }` | Arranque del estallido y tipo de bomba |
| Sonido | `SfxPlayer::play_sam_intercept` → `AudioCue::SamIntercept` (29), hoy siempre con subtype 0. No hay sonido de lanzamiento | Golpe |

## Lo que hay hoy

| Pista | Dónde | Efecto |
| --- | --- | --- |
| Lanzamiento | `NukeFx::launch` (kinds 45–47) y `MoverScene` (sacudida) | Fogonazo, rebufo, chispas y sacudida de la batería (fase 3) |
| Misil | `movers.rs`, sprite `SamMissile` (0.6), estela `plume_at` con `sam_trail_style` por tier, y chispas de escape en `NukeFx::exhaust` (fase 4) | Brillo parpadeante en la tobera, estela gruesa al arrancar que se afina, color y ancho por tier, y chispas hacia atrás |
| Estela gastada | `push_sam_wake`, `SAM_WAKE_SECS` = 1.6 s | El humo se mece y se adelgaza; en tier 3 un rayo cian re-golpea a 24 Hz entre el encuentro y la batería durante 0.3 s |
| Estallido | `shade_sam_airburst` (kind 2), 0.9 s, radio por bomba (8 / 13 / 5 tiles), mínimo 34 px en pantalla | Humo oscuro, anillo de choque, esquirlas en celdas, destello del color del tier con brillo de cuatro puntas, y arcos eléctricos en tier 3 |
| Sonido | `SamLaunch` (71) y `SamIntercept` con la bomba en el subtype | Lanzamiento por tier con un grano por misil de la salva, e intercepción distinta por bomba (fase 5) |

### Puntos corregidos y pendientes

1. **Todas las bombas revientan igual (corregido, fase 1).** Antes el estallido medía 6.5 tiles para todas las bombas. Ahora `spawn_sam_airburst(world, height, tile, NukeBomb, tier, now)` recibe la bomba (`NukeBomb::from_level`) y el tier (`sam_battery_tier`, buscando la batería por `SamAim::battery`). El radio es 8 / 13 / 5 tiles (Atómica, Hidrógeno, MIRV).
2. **Altura del estallido (corregido, fase 1).** `project_tabletop` mandaba todo efecto al suelo, así que con el tablero inclinado el estallido salía en la tierra bajo el encuentro. `MoverScene::intercept_point` devuelve ahora la altura del encuentro (`SamAim::air`). `BlastInstanceGpu::lift` lleva la diferencia con el suelo y `project_tabletop` proyecta con `ground + lift`.
3. **Sin lanzamiento (corregido, fases 3 y 5).** Antes no había fogonazo, rebufo, sacudida ni sonido en la batería. Ahora salen por cada misil, escalonados en la salva, con un solo sonido por salva.

## Motor

Las partículas viven en `NukeFx` (`blasts/nuke.rs`, `docs/nuke-vfx.md`), con un sub-pool propio (`SAM_POOL = [48, 120, 220]`), para que una lluvia de intercepciones no se coma el hongo de la nuke que sí cayó. Tres entradas:

- `BlastScene::sam_launch(SamLaunch, now)` (construido; el tier viaja en `SamLaunch`). `MoverScene::on_snapshot` registra cada `SAMMissile` nuevo una sola vez, solo si es visible y sigue junto a su batería (`path_cursor ≤ 2·steps_per_tick`), con su índice dentro de la salva. `frame/mod.rs` los recoge con `take_sam_launches` justo después y busca el tier con `sam_battery_tier`.
- `BlastScene::sam_exhaust(missile_world, dir, tier, age, now)`. Se llama cada frame desde el pack de movers para cada `SamMissile` vivo y visible, con tope por frame.
- `BlastScene::spawn_sam_airburst(world, height, tile, NukeBomb, tier, now)` (construido): crea el núcleo y llama a `NukeFx::intercept`, que suelta las capas de la bomba.

El estallido de un solo quad (kind 2) se conserva como **núcleo** y se escala por bomba. Las partículas (construidas: 48–50) se dibujan **debajo** del núcleo, en este orden: humo, fuego y restos. El destello y el anillo quedan encima. Las capas de cada bomba (conteo, retraso, vida y velocidad) están en `layers()` de `blasts/nuke.rs`; los números de las tablas de abajo son esos. El movimiento está en `sam_offset` y el aspecto en `shade_sam` (`blast.wgsl`), que reusan `fire_puff`, `attack_smoke` y `over_light`.

### Instancia

Mismo `BlastInstanceGpu`, de 44 bytes con `lift`: la altura sobre el suelo para la proyección del tablero. Todas las capas en el aire (estallido, restos y chispas que siguen al misil) la llenan con la altura de vuelo; las del suelo la dejan en 0.

- **Núcleo (kind 2, construido):** `outer_radius` = radio de la bomba y `expand_dur = bomba·4 + tier`. `shade_sam_airburst` saca la bomba con `floor(code / 4)` y el tier con el resto. El tier da el color del destello y del anillo (naranja, blanco o cian), y los arcos eléctricos solo salen en tier 3. La Hidrógeno deja un humo 30 % más denso y un destello más largo.
- **Partículas (45–51):** bomba y tier viajan en `outer_radius = bomba·4 + tier − 1 + 0.99·intensidad`. El shader decodifica la bomba con `floor(x / 4)` y el tier con `floor(x) % 4`.

| kind | Capa | Pase |
| --- | --- | --- |
| 45 | Fogonazo de tobera | Aire |
| 46 | Rebufo de humo en la batería | Suelo |
| 47 | Chispa de escape | Aire |
| 48 | Bola de fuego del estallido | Aire |
| 49 | Resto de ojiva que cae ardiendo | Aire |
| 50 | Humo del estallido | Aire |
| 51 | Anillo de vapor (solo Hidrógeno) | Aire |

Ocupados hasta 44 (`docs/nuke-vfx.md` y `docs/city-wipe-vfx.md`). Esta ficha usa 45–51 y el siguiente libre queda en 52.

## Estilo por tier

| Tier | Era | Misil | Llama y humo | Toque propio |
| --- | --- | --- | --- | --- |
| 1 | Atomic | Cohete grueso | Llama naranja larga, humo blanco espeso | Rebufo grande de polvo |
| 2 | Modern | Misil fino | Llama blanca corta, humo gris claro fino | Espiral leve de corrección en la estela |
| 3 | Future | Interceptor cinético | Escape cian sin humo y chispas azules | Es el único con arcos eléctricos en el estallido y rayo cian en la estela |

## Pistas y tiempos

Conteos por calidad baja / media / alta.

### 1. Tobera (lanzamiento)

`t = 0` es la primera instantánea donde aparece el `SAMMissile`. En una salva, cada misil se escalona `0.07·índice` s (`SALVO_STAGGER`). Las capas miden R = 2 tiles alrededor de la batería, nunca menos de 16 px en pantalla, y respetan la niebla de la batería. Construido: `NukeFx::launch` en `blasts/nuke.rs`; movimiento en `sam_offset` y aspecto en `sam_nozzle` y `shade_sam`.

| # | Capa | t | Vida | Conteo | Movimiento y aspecto |
| --- | --- | --- | --- | --- | --- |
| 1 | Fogonazo (45) | 0 | 0.12–0.2 s | 1 | Destello en cono hacia la dirección de vuelo, de blanco caliente al color de la llama del tier, con un anillo corto en el suelo |
| 2 | Rebufo (46) | 0–0.1 | 0.6–1.6 s, b² | 3 / 6 / 10 | Puffs que salen **hacia atrás y a los lados** a ras de suelo a 0.8–2 tiles/s y se frenan. `attack_smoke` en blanco (tier 1), gris (tier 2) o nada (tier 3) |
| 3 | Chispas de arranque (47) | 0–0.08 | 0.15–0.45 s, b² | 2 / 5 / 8 | `fleck_path` hacia atrás, del color de la llama |
| 4 | Sacudida de la batería | 0 | 0.15 s | — | El sprite de la batería baja 1 px y vuelve (`SAM_RECOIL_SECS` en `movers.rs`). Sin cámara. Solo en baterías SAM y torres SAM, que son las que dibuja la escena de movers |

### 2. Misil (vuelo)

| # | Capa | Cuándo | Vida | Emisión | Movimiento y aspecto |
| --- | --- | --- | --- | --- | --- |
| 1 | Sprite y estela | todo el vuelo | — | (existente) | Se conserva `plume_at`, con color y ancho por tier (`sam_trail_style`: naranja ×1.25, blanco ×0.8, cian ×0.9 sin humo). La estela del tier 2 lleva la espiral de corrección (`sam_spiral`) |
| 2 | Brillo de tobera | todo el vuelo | — | 1 | Un segmento de rayo corto en la cola del sprite, del color del tier, que parpadea con fase propia por misil |
| 3 | Arranque | primeros 0.25 s (`SAM_BOOST_SECS`) | — | — | La estela sale ×1.8 de ancha y +40 % de opaca, luego se afina. Los misiles que ya volaban al entrar en vista salen finos |
| 4 | Chispas de escape (47) | todo el vuelo | 0.12–0.35 s, b² | 0 / 20 / 40 por s | Se sueltan en la cola con velocidad hacia atrás y se apagan. Tope de 4 / 6 / 8 por frame entre todos los misiles |
| 5 | Estela gastada | al morir | 1.6 s | (existente) | Se conserva el humo que se mece. El rayo cian queda solo en tier 3 |

### 3. Estallido (intercepción)

`t = 0` es la intercepción. `R` es el radio del núcleo por bomba: **Atómica 8**, **Hidrógeno 13** y **ojiva MIRV 5** tiles, con el mínimo de 34 px en pantalla que ya existe.

#### Atómica

| # | Capa | t | Vida | Conteo | Movimiento y aspecto |
| --- | --- | --- | --- | --- | --- |
| 1 | Núcleo (2) | 0 | 0.9 s | 1 (existente) | Destello, anillo de choque y esquirlas, a radio R. El destello toma el color del tier: naranja, blanco o cian. Los arcos eléctricos solo en tier 3 |
| 2 | Bola de fuego (48) | 0–0.06 | 0.35–1.0 s, b² | 4 / 8 / 12 | `fire_puff` erosionado que nace dentro de 0.35R, se expande a 1.5–3 tiles/s, sube un poco y se enfría a humo marrón |
| 3 | Humo (50) | 0.15–0.4 | 1.2–2.6 s, b² | 3 / 6 / 10 | Nube oscura que crece hasta 0.9R y se deja llevar por el viento, `attack_smoke` |
| 4 | Restos de ojiva (49) | 0.02–0.1 | 0.8–1.8 s, b² | 3 / 6 / 10 | Trozos incandescentes que salen a 2–6 tiles/s y **caen** hacia el suelo con gravedad (`fleck_path` con caída larga). Cada uno deja una estela fina de humo y se apaga al tocar el suelo |
| 5 | Chispas (47) | 0–0.05 | 0.15–0.5 s, b² | 4 / 10 / 18 | Lluvia de chispas en todas direcciones |
| 6 | Cámara | 0 | 0.2 s | 1 | 1.2–2.4 px según proximidad (la misma caída que la nuke). Construido como sacudida propia de `NukeFx` (`kick`), sumada en `camera_shake_offset` como las de defensa |

Duración visible ≈ 2.2 s, contra 0.9 s hoy.

#### Hidrógeno

Todo lo de la Atómica a radio 13, más:

| # | Capa | t | Vida | Conteo | Diferencia |
| --- | --- | --- | --- | --- | --- |
| 1 | Doble estallido | 0 y 0.1 | — | 2 núcleos | La primera carga revienta a 0.65R y 0.1 s después la segunda, a R. La bomba se desarma en dos tiempos. Un núcleo con `start_time` futuro no se dibuja hasta su hora |
| 2 | Bola de fuego (48) | 0–0.12 | 0.5–1.4 s | 6 / 12 / 18 | Más grande y más lenta |
| 3 | Anillo de vapor (51) | 0.05 | 0.5–0.9 s | 1 | Anillo blanco de condensación que sale a 1.3R y se disuelve. Firma de la Hidrógeno, igual que en su detonación |
| 4 | Restos de ojiva (49) | 0.02–0.15 | 1.0–2.4 s | 5 / 9 / 14 | Más pesados, caen más lejos y queman más |
| 5 | Humo (50) | 0.2–0.5 | 1.6–3.2 s | 4 / 8 / 12 | Más alto |
| 6 | Cámara | 0 | 0.28 s | 1 | 1.8–3.2 px |

Duración visible ≈ 3 s.

#### Ojiva MIRV

Una sola capa de cada, a radio 5: núcleo, bola de fuego (2 / 3 / 5), humo (1 / 2 / 3) y restos (1 / 2 / 3). Sin cámara. Hasta 28 ojivas pueden morir en un SAM denso. Más de 6 intercepciones en 0.5 s comparten el humo y los restos de una sola.

## Texto

Ningún texto sobre la intercepción. Si un día se agrega una ovación de defensa antiaérea, sigue la regla de `docs/nuke-vfx.md` § Texto: espera a que el humo se asiente y sale encima.

## Sonido

| Momento | Dónde | Sonido |
| --- | --- | --- |
| Lanzamiento | `SamLaunch` (71), `SfxState::play_sam_launch` y `renderSamLaunch` | Chasquido de ignición y silbido que sube. Tier 1 rugido grave, tier 2 silbido seco y tier 3 zumbido eléctrico. Un solo sonido por salva, con un grano por misil (hasta 3) cada 0.07 s. Subtype: `tier − 1 \| (granos − 1) << 2` |
| Intercepción | `SamIntercept`, subtype `NukeBomb::sound` | Atómica golpe y crujido (el de antes), Hidrógeno doble golpe con cola de viento y MIRV chasquido corto |
| Restos | — | Sin sonido: el humo que cae no suena |

## Calidad y movimiento

- **Baja:** sin chispas de escape en vuelo, la mitad del rebufo y de los restos, y `detail = 0` (fbm de una octava y sin domain warp). El núcleo ya baja a `fast_lod` con semilla ≥ 1.5.
- **Media y alta:** los conteos de las tablas.
- **Movimiento reducido:** sin rebufo, chispas, caída de restos, sacudida ni cámara. La tobera es un destello quieto. El estallido es el núcleo más el humo quieto: sin bola de fuego ni restos, y el humo crece en su sitio sin subir ni derivar (velocidad 0).
- **Fuera de pantalla o en niebla:** no se emite. La tobera respeta la visibilidad de la batería y el estallido la del punto de encuentro.
- **Tope:** el sub-pool del SAM nunca quita partículas a la detonación de la nuke ni a las ciudades que caen.

## Construcción por fases

1. **Hecho.** Bomba y tier en `spawn_sam_airburst`, núcleo escalado y teñido por tier, y estallido a la altura del encuentro (`lift`).
2. **Hecho.** Bola de fuego, humo y restos que caen (48–50), con sub-pool propio y humo y restos compartidos en salvas MIRV. Quedan para fases siguientes las chispas del estallido (47) y el golpe de cámara.
3. **Hecho.** Tobera: fogonazo, rebufo y chispas de arranque (45–47), escalonados por salva, y sacudida de la batería.
4. **Hecho.** Misil: brillo de tobera, arranque ancho, chispas de escape (`NukeFx::exhaust`, ya filtradas por niebla porque solo los misiles visibles tienen slot) y estilo por tier en la estela; el rayo cian de la estela gastada solo en tier 3. La espiral de corrección del tier 2 también: la estela se remuestrea a pasos de 0.8 sprites (8–48 puntos) y oscila a los lados de la línea de tiro con una onda fija en el mundo, una cada 5 largos de sprite y 0.3 de amplitud. Se amortigua 70 % al acercarse al blanco y se apaga en los 2.5 sprites detrás de la cabeza, para no despegarse del misil.
5. **Hecho.** Firma de la Hidrógeno (doble estallido y anillo de vapor 51), chispas del estallido (47, ninguna en MIRV), golpe de cámara (sin cámara en MIRV ni con movimiento reducido) y sonido de lanzamiento e intercepción. El MIRV compartido ya venía de la fase 2.

## Revisión visual

El dueño acepta en juego. Puntos que mirar: se ve de qué batería sale cada misil, el estallido queda donde se juntan misil y bomba, una Hidrógeno interceptada se distingue de una Atómica, ninguna intercepción se confunde con una nuke que cayó, y una salva MIRV contra varias baterías no satura en calidad baja.
