# VFX de muerte de un jugador y de rachas

Dos actos: el **PRE** responde "¿a quién maté?" y la **fila de la paloma** responde "¿qué gané?".

| Acto | Qué se ve | Héroe / imperio / facción de campaña | Tribu |
|---|---|---|---|
| PRE: subir | El nameplate sale del tamaño que tenía en el mapa y crece hasta leerse; la cara de un héroe pasa a miedo | 0–0.16 s, avatar de 84 px | 0–0.10 s, 52 px |
| PRE: aguantar | Se infla un poco más | hasta 0.34 s, +14 % y temblor leve | hasta 0.18 s, +5 % |
| PRE: remate | Sale de una de estas formas, elegida por semilla | hasta 0.50 s: implota, se aplasta, revienta o asciende | hasta 0.28 s: implota o se aplasta |
| Fila de la paloma | Paloma → avatar → nombre, 1.5 s, en el punto del remate. Oro a los 0.5 s y racha después | anillo de 46 px | anillo de 31 px |

- **Remate sincronizado:** el estallido `EntityDeath`, el anillo, el sonido `PlayerEliminated` y su vibración caen juntos al final del PRE (`climax_delay`). Dos excepciones suenan de inmediato: la nuke, que tiene su propio reloj (`docs/city-wipe-vfx.md` § Texto), y tu propia muerte, que además sacude la cámara (`BlastScene::kick_camera`).
- **Tu kill:** solo ahí el retrato se carga de luz dorada en el shader (`face_dilate` en `shade_sprite`), sube durante el aguante y se apaga en la fila. Las muertes en las que no participas salen al 72 %.
- **Costo:** el PRE dibuja un retrato y las letras del nombre, menos que la fila que lo sigue. Entra en el mismo tope de filas (`FeedbackLayout::place`), así que muchas muertes juntas no se enciman.
- **Movimiento reducido:** sin PRE; sale directo la fila quieta.
- El PRE dura menos que `ELIMINATION_GAP` (0.55 s); si se alarga, el sonido pendiente se reemplazaría.

Dónde: curvas en `sow-client/src/death_motion.rs`, dibujo en `render_death_pre` y `render_death_nameplate` (`render/world/feedback.rs`), entrada de la fila en `death_row_motion` (`render/motion.rs`), disparo en `sim/events/elimination.rs`.

## Fuego de la racha

Cada actividad tiene sus propios hitos y tiempo de inactividad en `sow-client/src/app/streaks.rs`. Las capturas se cuentan por defensor. La rotación de frases se comparte entre frentes y sobrevive al reinicio de la racha. Cada grupo agota sus frases antes de repetir y evita repetir la última al volver a empezar.

Una ráfaga aporta todos sus eventos al contador. El cliente reúne los hitos de actividad durante 220 ms para mostrar el más alto. Respeta el letrero visible y guarda como máximo una celebración pendiente. Hay una pausa de 2.1 s entre avisos de actividad y de 7 s para repetir la misma categoría a igual o menor nivel. Las bajas tienen prioridad. Los combos de tropas actualizan su total sin repetir la entrada entre hitos.

Fuera del tutorial, `CAPTURED` solo aparece al abrir una ráfaga si en ese turno no se anunció otro hito de actividad. Hacen falta 2 s sin capturas para abrir otra ráfaga.

El calor (0–1) de `CascadeCalloutKind::streak_heat` determina el fuego del letrero.

| Racha | Calor | Qué se ve |
|---|---|---|
| KILL! (primer kill) | 0 | Letrero normal, sin fuego |
| Kills 2–3 | 0.14–0.29 | Halo, llamas bajas y pocas chispas |
| Kills 4–6 | 0.43–0.71 | Llamas magenta con corazón dorado; desde 0.5, segundo anillo |
| Kills 7 y más | 0.86–1 | Llamas altas casi blancas, letras 18 % más grandes, muchas chispas |
| Naval, desembarco, mejoras, capturas | 0–1 en pasos de 0.20 | Primer hito sin fuego, después crece en el color de cada racha |
| Nuclear | 0.23–0.92 | Una salva MIRV cuenta como una detonación |
| Combo de ataque o defensa | 0.15–0.27 | Fuego bajo; en defensa sale azul |

- **Vida:** prende con el golpe (130 %), se asienta y se apaga justo antes de que se vaya el letrero (`streak_fire_power`). Un salto recorre las letras una vez y luego oscilan apenas.
- **Costo:** halo, llamas y chispas son un solo cuadro detrás del letrero (`KIND_STREAK_FIRE`, `shade_streak_fire` en `text_glow.wgsl`), sin partículas en CPU. Entra en el tope `take_effects`. En calidad Baja usa una octava de ruido y una capa de chispas en lugar de dos.
- **Movimiento reducido:** sin fuego ni salto; solo el letrero, con su tamaño.
