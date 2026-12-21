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
| Impacto (0–0.72 del colapso) | `overlays.rs`, `Collapsing` | Anillo rojo de retícula y una cruz amarilla |
| Colapso (620 ms) | `overlays.rs` | Squash-stretch del sprite, trozos UV del propio sprite y hundimiento |
| Explosión | `advance_dying_buildings` → `BuildingPop` (kind 3) | Onda y escombro de 0.72 s |
| Presupuesto | `destruction_vfx_budget` | 16 / 36 / 72 por calidad |

El anillo y la cruz son lenguaje de interfaz ("objetivo destruido"). Encima de la nube se leen como marcas, no como destrucción, y tapan el edificio que cae. Se reemplazan por capas físicas.

## Motor

Las partículas viven en el mismo `NukeFx` del módulo `blasts/nuke.rs` (`docs/nuke-vfx.md`), con su propio sub-pool (`RUIN_POOL = [48, 120, 220]`) para que una ciudad grande no le quite el hongo a la explosión. `advance_dying_buildings` sigue siendo el reloj: en `trigger_at` llama a `self.nuke.collapse(edificio, era, blast_dir, tier, now)`.

Kinds nuevos: 42 trozo de material, 43 polvo de derrumbe y 44 ruina en el suelo. Se reutilizan sin cambios los del ataque: 17 fuego, 18 llama y 20 humo (`docs/attack-vfx.md`), con el tema Fire. La Era viaja en `outer_radius = era + 0.99·tier/2`, como en la defensa, y el shader reusa `def_base` y `def_accent` para la paleta de material.

## Capas y tiempos

`t = 0` es `trigger_at`, el instante en que el frente alcanza el edificio. Conteos por calidad baja / media / alta para una Ciudad (tier 2). Tier 1 usa ×0.6 y tier 0 ×0.35, redondeado y con mínimo 1.

| # | Capa | t | Vida | Conteo | Movimiento y aspecto |
| --- | --- | --- | --- | --- | --- |
| 1 | Temblor | antes de 0 | — | (existente) | Se conserva. Suma polvo que cae del techo: 0 / 2 / 4 motas de 43 en el último 30 % de la espera |
| 2 | Quemadura del destello | si el destello lo alcanza | 0.15 s | — | Si el edificio está dentro del destello de la nuke, el sprite pasa a silueta blanca un instante. Se tiñe en el mismo `push_building_sprite`, sin instancias |
| 3 | Golpe | 0 | 0.18 s | (existente) | Squash-stretch del sprite **inclinado según `blast_dir`**: se aplasta del lado del epicentro |
| 4 | Trozos de material (42) | 0–0.08 | 0.5–1.4 s, b² | 6 / 12 / 20 | Salen con `fleck_path` en un cono de ±50° alrededor de `blast_dir`, a 2–7 tiles/s, giran y caen. Forma y color por Era (tabla de abajo) |
| 5 | Polvo de derrumbe (43) | 0.1–0.4 | 0.8–2.2 s, b² | 3 / 6 / 10 | Nube baja que nace en la base, se ensancha y se deja llevar 0.6 tiles/s en `blast_dir`. Gris del material, con `attack_smoke` |
| 6 | Hundimiento | 0.18–0.62 | (existente) | — | Se conserva |
| 7 | Focos de fuego (17 y 18) | 0.3–0.6 | 0.6–1.8 s, b² | 1 / 2 / 4 | Fuego del ataque sobre la ruina, con emisión decreciente durante 2.5 s. Solo en Eras con fuego (todas menos Future, que suelta chispas azules con 19) |
| 8 | Humo de la ruina (20) | 0.5–3.0 | 1.0–2.8 s, b² | 2 / 4 / 7 | Columnas finas que suben de los focos y se inclinan con el viento de la nuke |
| 9 | Ruina (44) | 0.4 | 6–8 s | 1 | Mancha de escombro en el suelo (pase de suelo), del tamaño de la huella: montones del material, brasas que se apagan en 2 s y luego se desvanece con el cráter |
| 10 | Explosión | 0 | 0.72 s | (existente) | `BuildingPop` se conserva para tier 0–1. En tier 2 se reemplaza por las capas 4 y 5 |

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

Ningún texto mientras la ciudad cae. La placa de eliminación (`DeathNameplateAnimation`) y la ovación de captura salen cuando termina el hundimiento (t ≥ 0.62 s del último edificio del jugador). Si la nuke sigue en pantalla, esperan también a que el sombrero del hongo deje de crecer (`docs/nuke-vfx.md` § Texto).

## Sonido

`BuildingDemolished` ya agrupa por tick y se agacha bajo la nuke. Se suma una capa sin cue nuevo: crujido del material por Era (madera, piedra, metal o vidrio) en el subtype, con un derrumbe grave cuando cae una Ciudad.

## Calidad y movimiento

- **Baja:** sin polvo de techo, un foco de fuego por ciudad, sin humo de ruina, ruina sin brasas y `detail = 0`. `destruction_vfx_budget` sigue mandando sobre los sprites.
- **Movimiento reducido:** sin temblor ni trozos; el sprite se desvanece en 0.4 s y deja la ruina quieta.
- **Niebla y pantalla:** como hoy, no se emite lo que no se ve.
- **Muchas ciudades a la vez (Hidrógeno o MIRV):** se ordenan por cercanía a la cámara. Las 4 / 8 / 12 más cercanas reciben la ficha completa y el resto solo trozos y polvo.

## Construcción por fases

1. Quitar el anillo y la cruz, e inclinar el golpe según `blast_dir`.
2. Trozos de material y polvo de derrumbe por Era (42 y 43).
3. Focos de fuego y humo reutilizando el ataque (17, 18 y 20).
4. Ruina en el suelo (44) y quemadura del destello.
5. Espera del texto y capa de sonido.

## Revisión visual

El dueño acepta en juego. Puntos que mirar: la ciudad cae hacia fuera del epicentro, el material se reconoce por Era, una Hidrógeno sobre varias ciudades no satura en calidad baja, y ninguna placa tapa el derrumbe.
