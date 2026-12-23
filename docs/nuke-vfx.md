# Nukes • Bomba Atómica y Bomba de Hidrógeno por capas

Especificación de la mejora. El efecto ya existe y se conserva; aquí se le suman capas con el mismo motor de partículas que `docs/attack-vfx.md` y `docs/defense-vfx.md`: instancias de `BlastRenderer`, reloj absoluto, partículas analíticas con vida sesgada `min + rango·b²`, pools por calidad y `BlastGlobals::detail`. Las ciudades que caen tienen su propia ficha, `docs/city-wipe-vfx.md`, y la intercepción en el aire la suya, `docs/sam-vfx.md`.

## Intención y lectura

Una nuke es el momento más grande de la partida. Quien la lanza tiene que poder **verla entera**: destello, bola de fuego, onda, hongo y ceniza, sin texto encima. La Bomba de Hidrógeno no es una Atómica más grande: tiene un destello doble, la nube de Wilson, un hongo con collar y lluvia de ceniza. Se reconoce aunque el zoom no deje ver el radio.

Todo es solo feedback visual: no cambia reglas, simulación ni red. Respeta la niebla, `vfx_blasts`, el movimiento reducido y la calidad gráfica.

## Mecánica que se ve (fuentes de verdad)

| Dato | Origen | Uso |
| --- | --- | --- |
| Tipo de bomba | `ProjectileKind::Nuke { level }`: 1 Atómica, 2 Hidrógeno, 3 portador MIRV, 4 ojiva MIRV | Elige la ficha |
| Radio interior | `nuke_inner_radius(level)`: 12 (Atómica y ojiva), 30 (Hidrógeno). Borra la propiedad y destruye edificios | Cráter, bola de fuego y hongo |
| Radio exterior | `nuke_outer_radius(level)` × `era_bonus.nuke_blast_range_multiplier`: 30 Atómica, 40 Hidrógeno y 18 ojiva | Onda de choque y daño a tropas |
| Detonación | `GameEvent::NukeDetonated { tile_x, tile_y, inner_radius, outer_radius, owner_id }` en `sim/events/mod.rs` → `BlastScene::spawn_nuke_detonation` | Punto de arranque |
| Avance del cráter | `crater_expand_duration(inner)` = 0.36 + 0.008·inner, entre 0.38 y 0.72 s, con curva `crater_front_fraction` (`map_renderer/crater.rs`) | Sincroniza fuego, onda y edificios |
| Edificios y barcos | `register_dying_buildings` y `register_dying_ships` con `match_nuke_wave_hit`: cada uno cae cuando el frente lo alcanza | Ver `docs/city-wipe-vfx.md` |
| Sonido | `SfxPlayer::play_nuke_impact(level)` → `AudioCue::NukeImpact` (30) | Golpe principal |

`NukeDetonated` no trae el `level`. El cliente lo deduce de los radios con `NukeBomb::from_radii` (`blasts.rs`): `inner ≥ 24` es Hidrógeno, y con `outer < 26` es ojiva MIRV (18, o 21.6 con Overpressure, contra los 30 o 36 de la Atómica). Las detonaciones de ojiva que caen dentro de 1.5 s y de `MIRV_SPREAD_RADIUS` forman una salva.

## Lo que hay hoy

| Capa | kind | Dónde | Vida |
| --- | --- | --- | --- |
| Aviso y retícula sobre el objetivo | 4, 5 | `shade_nuke_telegraph`, `shade_nuke_reticle` | Mientras vuela |
| Lanzamiento y división MIRV | 6, 7 | `shade_nuke_launch`, `shade_mirv_split`, con las piezas del núcleo (§ Núcleo) | Cortos |
| Cráter quemado en el suelo | 0 | `shade_ground_scorch`: corazón vítreo, carbón, banda de ceniza y grietas de magma, con borde de ruido (§ Núcleo) | 5.5 s |
| Núcleo de la explosión | 1 | `shade_nuke_air`, en un solo quad: onda de choque, bola de fuego, nube de Wilson (solo Hidrógeno) y destello (§ Núcleo) | 2.35 s |
| Bola de fuego y hongo | 34–36 | `NukeFx::detonate` en `blasts/nuke.rs`; `nuke_offset` y `shade_nuke` en `blast.wgsl` (fase 2) | Hasta ≈ 5.5 s |
| Polvo, escombro y luz de calor | 37, 38, 41 | Mismo `NukeFx::detonate` (`ground_layers`, `debris_layer`); polvo y luz en el pase de suelo (fase 3) | Hasta ≈ 2.4 s tras pasar la onda |
| Ceniza y collar | 39, 40 | `sky_layers` en `NukeFx::detonate` (fase 4) | Ceniza hasta ≈ 6 s |
| Revelado del cráter | — | `MapRenderer::enqueue_crater_reveal`: las casillas pasan a neutral con el frente | 0.38–0.72 s |
| Cámara | — | `trigger_camera_shake`: 2.8–6.2 px según proximidad, y en la Hidrógeno un retumbo de `NukeFx` (`RUMBLE`) cuando la onda llega al radio exterior | 0.3 s (0.45 s en la Hidrógeno) |
| Edificios y barcos | 3, 10 | `BuildingPop` y `EntityDeath` cuando llega la onda | 0.62–0.88 s |

### Dos defectos que corregir primero

1. **El texto tapaba la explosión (corregido).** La ovación de racha nuclear salía en el epicentro en el mismo frame de la detonación y cubría el destello y la bola de fuego. Ver § Texto.
2. **La Bomba de Hidrógeno no se veía como tal (corregido).** `shade_nuke_air` decidía `is_thermonuclear = inner_r >= 50.0`, pero el radio interior del Hidrógeno es 30, así que el anillo de Wilson, el labio blanco y el destello largo no salían nunca. Ahora el umbral es `inner_r >= 24.0`.

## Motor

`NukeFx` en `sow-client/src/render/world/blasts/nuke.rs`, hermano de `AttackFx` y `DefenseFx` y compartido con el SAM (`docs/sam-vfx.md`), con el mismo patrón:

- `VecDeque<Particle>` en anillo con pool por calidad (`NUKE_POOL = [96, 220, 400]`), aparte del pool del SAM. Lo nuevo reemplaza a lo más viejo.
- Cada partícula tiene `born`, `delay`, `life`, origen, velocidad, `kind` y `seed`. La posición y el color salen de la edad en el shader, sin estado por frame.
- Vida por capa con `timing(kind, a, b)`: rangos cortos y separación amplia entre mínimo y máximo, con `b²`, como en el ataque.
- `BlastScene::spawn_nuke_detonation` llama a `self.nuke.detonate(bomb, world, inner, owner, tile, now)` además de lo que ya hace (construido). Los números de cada capa viven en `nuke_layers`. La explosión de un solo quad (kind 1) es el **núcleo** (§ Núcleo): destello, bola de fuego, onda y Wilson. Las partículas se suman encima y debajo de ella.
- La onda dura `wave_dur = max(expand + 0.45, 0.72)`, la misma fórmula que el shader. En Rust la dueña es `blasts::nuke_wave_time(frac, expand)`, que usan `match_nuke_wave_hit` y la falda de polvo. Toda capa sincronizada con el frente usa esa función, nunca una copia.
- Dibujo en dos pases, como hoy: suelo (debajo de edificios) y aire.

### Núcleo

El quad de antes (kinds 0 y 1) dibujaba cada borde con senos del ángulo: 5 y 11 lóbulos en el cráter y en el revelado de casillas, y 7 en el frente de fuego (la única forma en calidad media y baja). Se leía como una estrella de puntas romas. Además le sumaba un anillo de humo, un aro Mach duro y ascuas en celdas. Se reemplazó entero. La regla del núcleo: **ningún borde ni ruptura depende del ángulo**. Todo sale de ruido en coordenadas del mundo, escalado al radio interior, así cada bomba hierve con el mismo número de celdas y nada tiene simetría de N puntas. El humo, las ascuas y el polvo son las partículas 34–41.

| Capa | t | Aspecto |
| --- | --- | --- |
| Onda de choque | 0–W | Sobre la curva de `nuke_wave_time` (los edificios caen en ella). Cresta fina, blanca cálida, alfa ≤ 0.42 y parte aditiva, con una franja oscura de rarefacción detrás. Se adelgaza al viajar y el ruido la rompe: se lee como aire, no como un radio dibujado |
| Bola de fuego | 0–E+0.95 (+0.35 en la Hidrógeno) | Disco que crece con `crater_front_fraction`, borde de fbm con domain warp y superficie que hierve hacia fuera. Temperatura de cuerpo negro (`fire_ramp`): blanco en el centro, naranja, rojo y hollín. Se erosiona desde el borde mientras las bolas 34 suben el fuego. Emite luz (aditiva según temperatura) |
| Nube de Wilson | 0.1–1.9 s, solo Hidrógeno | Velo blanco de 0.75 a 1.25·inner que cubre la bola, iluminado de naranja desde abajo al principio, y se evapora desde el borde |
| Destello | 0–0.24 s; Hidrógeno 0.18 + 0.34 s | Gaussiano de luz pura, mismos tiempos y tamaños que antes |
| Cráter (0) | 5.5 s | Corazón vítreo verdinegro, carbón y una banda de ceniza más clara hacia el borde, con borde de ruido y grietas de magma que se enfrían. Sin anillo de hollín |
| Revelado de casillas | E | `reveal_key_for_tile` (`crater.rs`): distancia más ruido de valor grueso (celdas de 5 casillas) y jitter por casilla, sin término angular |

Las piezas son funciones de `blast.wgsl` que comparten todos los estallidos de un solo quad: `shock_crest` (cresta y rarefacción), `fireball_disc` (bola de cuerpo negro que se erosiona), `billow` (nube grumosa de polvo o escape) y `core_over` (mezcla con parte aditiva). Con ellas se rehicieron los estallidos que aún dibujaban rayos por ángulo o anillos duros:

| kind | Estallido | Antes | Ahora |
| --- | --- | --- | --- |
| 3 | Explosión de edificio (`shade_building_pop`, 0.72 s) | Anillo de polvo, anillos de choque y esquirlas por senos de 8 y 13 | Nube de polvo iluminada, cresta (tiers 1–2), bola de fuego y destello. El dibujo se escala al radio de demolición (o al mínimo de 13 px) y no se mueve mientras crece el quad. Los restos son los trozos 42 |
| 6 | Lanzamiento desde el silo (0.42 s) | Anillo de polvo y rayos de 8 puntas | Nube de escape iluminada por el motor, llama en la boca y destello |
| 7 | División del MIRV (0.55 s) | Dos anillos y rayos de 12 puntas | Cresta, 7 fragmentos calientes con cola (4 en `fast_lod`) a rumbo y velocidad al azar, bola pequeña, destello y humo del bus |
| 9 | Destello sustituto en salvas densas | Anillo con núcleo | Con `expand_dur` 1 (núcleo): destello y bola de fuego pequeña con el reloj del núcleo (1.3 s). Con 0 (cráter): mancha irregular con brasas |

### Instancia

Mismo `BlastInstanceGpu`. Para no gastar kinds por bomba, la bomba viaja en la instancia como la Era en la defensa: `outer_radius = bomba + 0.99·fuerza`, con bomba 0 Atómica, 1 Hidrógeno y 2 ojiva MIRV (`NukeBomb::index`). El shader hace `floor` para la ficha y `fract` para la intensidad. `inner_radius` lleva el ángulo de salida (34), el instante de nacimiento tras la detonación (35) o el lugar en el anillo (36), y `lifetime_secs` la velocidad de subida en R/s (34) o una marca de movimiento (35, 36; 0 con movimiento reducido).

El hongo sube y se asienta con la misma curva en Rust y en el shader: altura del sombrero `H·(0.25 + 0.75·(1 − e^−t))` en radios interiores, con H = 3.0 (Atómica) o 3.4 (Hidrógeno) (`mushroom` y `cap_height` en `nuke.rs`, `nuke_mushroom` y `nuke_cap_height` en `blast.wgsl`). Vista desde arriba, la altura se dibuja hacia arriba en pantalla y el anillo del sombrero se aplasta a 0.38.

| kind | Capa | Pase |
| --- | --- | --- |
| 34 | Bola de fuego que sube | Aire |
| 35 | Columna del hongo | Aire |
| 36 | Sombrero del hongo (toro que rueda) | Aire |
| 37 | Falda de polvo en el frente de la onda | Suelo |
| 38 | Escombro incandescente | Aire |
| 39 | Ceniza que cae | Aire |
| 40 | Collar de condensación (solo Hidrógeno) | Aire |
| 41 | Luz de calor sobre el suelo, aditiva | Suelo |

Ocupados hoy: 0–51. Esta ficha usa 34–41, `docs/city-wipe-vfx.md` 42–44 y `docs/sam-vfx.md` 45–51. El siguiente libre queda en 52.

## Capas y tiempos

`t = 0` es la detonación. `E` = duración de expansión del cráter y `W` = duración de la onda. Los conteos van por calidad baja / media / alta.

### 1. Bomba Atómica (level 1)

| # | Capa | t | Vida | Conteo | Movimiento y aspecto |
| --- | --- | --- | --- | --- | --- |
| 1 | Destello | 0 | 0.24 s | 1 (existente) | Blanco cálido que crece hasta 1.27·inner y colapsa |
| 2 | Luz de calor (41) | 0 | 0.6–1.4 s | 1 | Disco aditivo naranja de 1.6·inner sobre el suelo. Ilumina el territorio vecino y se enfría a rojo |
| 3 | Bola de fuego del núcleo | 0–E+0.95 | — | 1 | Disco que hierve y crece con el cráter, de blanco a rojo, y se erosiona desde el borde (§ Núcleo) |
| 4 | Bola de fuego (34) | 0.02–0.2 | 0.5–1.6 s, b² | 6 / 12 / 20 | Bolas de `fire_puff` erosionadas que nacen dentro de 0.5·inner, suben a 1.2–2.2 tiles/s y se enfrían de blanco a naranja y a humo marrón |
| 5 | Onda de choque | 0–W | — | 1 | Cresta fina y translúcida con una franja oscura detrás, hasta el radio exterior (§ Núcleo) |
| 6 | Falda de polvo (37) | sobre el frente | 0.6–1.8 s, b² | 10 / 18 / 32 | Cada una nace donde está el frente en su `delay` (inverso de la curva de la onda), sale hacia fuera a 0.4–1.2 tiles/s y se aplana. Polvo de `forage_dust`, tono del suelo. Desde el aire se lee como el anillo de tierra levantada |
| 7 | Escombro (38) | 0.03–0.15 | 0.4–1.3 s, b² | 8 / 16 / 28 | Trozos con `fleck_path`, velocidad 3–9 tiles/s, sube y cae, estela aditiva y enfriamiento. Reemplaza a las ascuas en celdas del quad viejo |
| 8 | Columna (35) | 0.25–0.9 | 1.6–3.2 s, b² | 6 / 10 / 16 | Humo gris oscuro con base iluminada que sube del epicentro a 1.8 tiles/s y se estrecha. Une el suelo con el sombrero |
| 9 | Sombrero (36) | 0.35 | 2.2–3.6 s, b² | 8 / 14 / 22 | Puffs en un anillo de radio 0.45·inner a 3·inner de altura. Cada uno gira sobre el toro (sube por fuera y baja por dentro), con `attack_smoke` y la parte baja encendida de naranja los primeros 0.8 s |
| 10 | Ceniza (39) | 0.8–2.4 | 1.2–2.6 s, b² | 0 / 8 / 16 | Motas grises que caen del sombrero con deriva lateral y parpadeo. Poca: es una Atómica |
| 11 | Cráter | 0 | 5.5 s | 1 | § Núcleo |
| 12 | Cámara | 0 | 0.3 s | (existente) | Sin cambios |

Duración visible total ≈ 4 s, contra 2.35 s hoy. El hongo es la capa que más se nota.

### 2. Bomba de Hidrógeno (level 2)

Todo lo de la Atómica, escalado al radio interior de 30, más lo que la distingue:

| # | Capa | t | Vida | Conteo | Diferencia |
| --- | --- | --- | --- | --- | --- |
| 1 | Destello doble | 0 y 0.12 | 0.18 + 0.34 s | 2 | Primario de fisión corto y luego el secundario de fusión, más blanco y grande. Es la firma térmica |
| 2 | Luz de calor (41) | 0 | 0.9–2.0 s | 1 | 1.8·inner, de blanco azulado a naranja |
| 3 | Nube de Wilson | 0.1–1.9 | — | 1 | Velo de condensación que cubre la bola de fuego al pasar la onda y se evapora desde el borde (§ Núcleo). La bola es más blanca |
| 4 | Bola de fuego (34) | 0.02–0.3 | 0.8–2.2 s | 8 / 16 / 28 | Más lenta y más alta: 1.5–2.8 tiles/s |
| 6 | Falda de polvo (37) | sobre el frente | 0.8–2.4 s | 14 / 26 / 44 | Más densa y más clara |
| 7 | Escombro (38) | 0.03–0.2 | 0.5–1.6 s | 10 / 20 / 36 | Más lejos: 5–13 tiles/s |
| 8 | Columna (35) | 0.3–1.2 | 2.4–4.2 s | 8 / 14 / 22 | Más ancha |
| 9 | Sombrero (36) | 0.45 | 3.0–5.0 s | 10 / 18 / 30 | A 3.4·inner y con el anillo más ancho (0.55·inner) |
| 10 | Collar (40) | 0.9 | 1.0–1.8 s | 0 / 6 / 10 | Anillo blanco de condensación que rodea la columna a media altura y se desvanece. Solo Hidrógeno |
| 11 | Ceniza (39) | 1.0–3.5 | 1.6–3.4 s | 6 / 18 / 32 | Lluvia de ceniza sobre todo el radio exterior, con la deriva de un viento por semilla |
| 12 | Cámara | 0 y W | 0.45 s + 0.3 s | 2 | Golpe en la detonación y un retumbo menor cuando la onda llega al radio exterior |

Duración visible total ≈ 5.5 s.

### 3. Ojiva MIRV (level 4)

Hasta 28 caen juntas (`MIRV_SPREAD_RADIUS`). Cada ojiva usa la ficha Atómica **sin hongo propio**: destello, bola de fuego (3 / 6 / 10), falda de polvo (4 / 8 / 12) y escombro (3 / 6 / 10). Un solo hongo y una sola lluvia de ceniza salen del centroide de la salva. Así la salva se ve como un campo de impactos bajo una sola nube, y el pool alcanza.

Construido en `NukeFx::join_salvo` y `spawn_salvo_clouds`: una salva junta las ojivas del mismo dueño que caen dentro de 1.5 s de la primera y a menos de dos `MIRV_SPREAD_RADIUS`. El centroide se toma con las que llegan en los primeros 0.5 s (`SALVO_GATHER_SECS`) y ahí nace la nube: columna, sombrero y ceniza con los conteos de la Hidrógeno y el aspecto de la Atómica. El radio crece de 12 (una ojiva) a 30 (ocho o más), y la ceniza cubre la extensión de la salva. La ovación sale sobre la nube compartida (§ Texto).

## Texto

Ninguna letra sobre la explosión mientras se desarrolla:

- **Construido.** La ovación de racha nuclear ("NUCLEAR STRIKE!", etc.) se retiene 2.4 s en la Atómica y 3.2 s en la Hidrógeno, y sale **encima del hongo**, no en el epicentro. El dueño es `blasts::nuke_callout_anchor`: pone el ancla en la cima del sombrero a esa hora (`nuke::cap_top`).
- **Construido.** Una salva MIRV saca una sola ovación sobre su nube compartida. `BlastScene::nuke_callout`, llamado después de `spawn_nuke_detonation`, le pide a `NukeFx::salvo_callout` dos datos:
  - **Lugar:** el centroide de la salva, subido a la cima del sombrero compartido (`cap_top` de la Atómica por el radio de la nube, 12 → 30).
  - **Hora:** 0.5 s de reunión más 2.4 s desde la primera ojiva.
- Las placas de eliminación esperan a esa misma hora (`nuke_text_hold`).
- Sin efectos de explosión (`vfx_blasts` apagado), la ojiva vuelve a `nuke_callout_anchor`, sobre su humo (`y − 1.7·inner`).
- Una ovación que aún no se mostró se reprograma con cada detonación nueva de la misma racha (`stage_cascade_callout`): toma el sitio de la última y nunca adelanta su hora, así una salva MIRV produce una sola ovación.
- La notificación de HUD `hud.nuke_struck` ("{attacker} → {victim}") no cambia: va en la banda de avisos, fuera del mapa.
- **Construido.** Las placas de eliminación y botín por nuke esperan lo mismo que la ovación (`BlastScene::nuke_text_hold`, `docs/city-wipe-vfx.md` § Texto).

## Sonido

`NukeImpact` ya distingue el nivel. Se suman capas al mismo cue, sin cues nuevos. Construido en `renderNukeImpact` (`sow-web/shell/audio/world_fx.ts`); la ojiva MIRV conserva su golpe corto solo. W es 0.91 s en la Atómica y 1.05 s en la Hidrógeno (`nuke_wave_time(1, E)`), copiado como constante en el TS.

| Capa | Atómica | Hidrógeno |
| --- | --- | --- |
| Golpe | El de hoy | El de hoy, con un pre-chasquido de 60 ms antes, el primario |
| Retumbo de la onda | Sub grave en W | Sub grave más largo en W, sincronizado con el segundo golpe de cámara |
| Cola del hongo | Rumor de viento filtrado de 1.5 s | 2.5 s, con crujidos de escombro al azar |

## Calidad y movimiento

- **Baja:** sin ceniza en la Atómica, sin collar, mitad de escombro y polvo, `detail = 0` (fbm de una octava y sin domain warp). El núcleo baja a `fast_lod` bajo calidad alta, en pantalla chica o en salvas densas: una octava de ruido, sin domain warp y onda sin grano, con los mismos bordes sin puntas. Con demasiadas nukes en pantalla, las que no caben en el presupuesto pasan al destello sustituto (kind 9, § Núcleo).
- **Media y alta:** los conteos de las tablas.
- **Movimiento reducido:** solo el núcleo (destello, cráter instantáneo) y un sombrero estático que aparece y se desvanece en 1.5 s. Sin polvo, escombro, luz de calor, cámara ni ceniza que cae.
- **Fuera de pantalla o en niebla:** no se emite nada. La explosión ya cuenta como `has_active` para el redibujado.
- **Tope:** `MAX_BLAST_INSTANCES` = 1024 se comparte con el ataque y la defensa. La nuke tiene prioridad: si no cabe, se recortan primero las partículas del ataque.

## Construcción por fases

1. **Hecho.** Umbral del Hidrógeno corregido (el texto ya estaba hecho).
2. **Hecho.** `NukeFx::detonate` con bola de fuego, columna y sombrero (34–36), y la ovación sobre la cima del sombrero. La ojiva MIRV solo lleva su bola de fuego (3 / 6 / 10) hasta que la fase 5 le dé el hongo compartido.
3. **Hecho.** Falda de polvo que nace en el frente de la onda (37), escombro incandescente (38, con el aspecto de los restos del SAM) y luz de calor (41). La ojiva MIRV lleva polvo y escombro, sin luz de calor. Las ascuas en celdas del quad viejo se quitaron con el núcleo nuevo.
4. **Hecho.** Firma del Hidrógeno: destello doble en `shade_nuke_air` (primario de 0.18 s a 0.7 de tamaño y secundario a los 0.12 s, 0.34 s, más blanco y a 1.05), collar (40), ceniza (39, también en la Atómica desde calidad media, con un viento por detonación), golpe de cámara de 0.45 s y retumbo de 1.2–2.4 px y 0.3 s al llegar la onda al radio exterior (`nuke_wave_time(1, E)`).
5. **Hecho.** Hongo y ceniza compartidos de la salva MIRV, y sonido por capas: pre-chasquido de la Hidrógeno, retumbo de la onda en W, cola de viento del hongo (1.5 s y 2.5 s) y crujidos de escombro en la Hidrógeno.

## Revisión visual

El dueño acepta en juego. Puntos que mirar: el sombrero se lee como hongo con el zoom por defecto, la Hidrógeno se distingue de la Atómica sin ver el radio, ningún texto tapa la explosión, y una salva MIRV no satura en calidad baja.
