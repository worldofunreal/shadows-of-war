# Tap de ataque • motor del frente y tema Fuego

Derivado de `docs/deploy-vfx.md`: misma ruta de instancias, mismo reloj absoluto y mismas reglas de repetición. Aquí solo lo que cambia.

El aspecto de cada empuje lo pone un tema (`AttackTheme`). Este documento describe el motor que comparten todos (fuentes, seguir el frente, spam, instancias) y el tema Fuego, que es el de todo ataque a un rival. El Forage del wilderness y las armas que cada era suma encima están en `docs/attack-themes.md`.

## Intención y lectura

El dedo raspa un cerillo. Chispa, chasquido y una llama pequeña en el punto tocado. Un instante después la lumbre sale de tu frontera hacia ese punto. El fuego no es un dibujo encima del mapa: avanza exactamente por las casillas que tus tropas conquistan, quema la orilla nueva y deja tierra chamuscada y humo negro a su paso. Mientras el empuje es direccional (≈3 s), un chorro de lanzallamas encabeza la punta. Cuando el frente se abre, baja a lenguas sueltas y el humo se queda flotando.

Paleta de cuerpo negro: núcleo marfil, amarillo, naranja, rojo profundo en las puntas. Humo hollín casi negro, iluminado en naranja por debajo mientras hay llama cerca. Nada de azul ni violeta: el oro del deploy es divino, el fuego del ataque es terrenal.

## Fuentes de verdad

| Dato | Origen | Uso |
| --- | --- | --- |
| Punto del tap | `GameplayIntent::Attack` en `sow-client/src/input/intents.rs`, misma rama que `play_attack_order` | Cerillo inmediato, sin esperar al turno |
| Dirección provisional | Centroide del jugador local (`PlayerSnapshot::centroid_x/y`) → tap | Orienta el raspón del cerillo |
| Origen real | `AttackCommitment::origin_world` en `apply_intents_with_local_feedback` (`sim/turn.rs`), que es `AttackFocus::origin`: la casilla de tu frontera más cercana al tap | Ráfaga de salida y arranque de la cabeza |
| Dirección real | Origen → tap | Rumbo del chorro, la ráfaga y las chispas |
| Avance | `SimSnapshot::dirty_tiles` en `apply_snapshot_fx`, antes de fusionarlas con la instantánea anterior | Cada casilla que pasa a ser tuya alimenta el fuego |
| Ventana direccional | `2 × DIRECTIONAL_ATTACK_WEIGHT / 4` ticks × `tick_rate_ms` (32 ticks ≈ 3.2 s) | Cuánto dura la cabeza. Es el tiempo que tarda `tick × 4` en igualar la penalización angular máxima de `directional_bias` |
| Quemado del suelo | `clock_texture.x`: el tick de 64 Hz en que cada casilla cambió de dueño (`start_flash_at`) | El mapa quema la forma exacta conquistada |

Solo es feedback local. Sin RNG de simulación, mensajes, reglas, esperas ni cambios de red. Se mantienen los filtros que preceden a esa rama de `intents.rs`. Un ataque rechazado deja solo el cerillo, que se apaga solo.

## Partitura de un tap

`t` en segundos desde el tap. `R` es el radio de composición, `clamp(4 × zoom, 26, 64)` px, convertido a mundo. Todas las capas miden tamaño y recorrido en R, así que el fuego se lee de lejos sin tapar el mapa de cerca.

El fuego no es una figura grande, es una población: cientos de bolas pequeñas que se encimen y se suman en luz, como el chorro de un lanzallamas.

| Capa | kind | Pase | Vida | Movimiento y material |
| --- | --- | --- | --- | --- |
| Cerillo | 16 | aire | 0.62 s | Raspón marfil de 0.95 en 70 ms, 9 rayos de chispa, destello a los 50 ms. Luego una bola de fuego que florece 0 → 1.25 → 1 y se desgarra al morir. |
| Chispas del cerillo | 19 | aire | 0.15–0.8 s | 6/10/14 brasas a 0.9–2.6 R/s en abanico de ±0.9 rad. |
| Ráfaga | 17 | aire | 0.16–0.66 s | Al resolverse, 10/18/28 bolas salen del origen a 1.8–4.2 R/s en un cono de ±0.35 rad: el disparo del lanzallamas. Impulso de cámara de 1.3–1.9 px y 90 ms si no hubo otro en 0.6 s. |
| Chorro | 17 | aire | 0.16–0.66 s | Emisión continua de 30/90/160 bolas por segundo por fuego, escalada por calor e intensidad. El 60 % nace sobre las últimas 12 casillas tomadas y el resto junto a la cabeza, con ±0.8 de dispersión lateral. Avanzan a 0.3–1.5 R/s con arrastre. |
| Lenguas | 18 | aire | 0.2–0.7 s | 5/9/14 por tick (+2 con calor > 1.3) sobre la punta y la muestra. Más altas que anchas, suben desde su casilla con una deriva de 0–0.6 R/s en cualquier rumbo. |
| Brasas | 19 | aire | 0.15–0.8 s | 3/5/8 por tick desde la punta, a 1.2–3.2 R/s con arco. Estela alineada con la velocidad y parpadeo. |
| Humo | 20 | aire, primero | 0.9–2.9 s | 2/3/5 por tick, 0.08–0.38 s después del fuego. Sube rápido y se queda flotando, deriva contra el avance y con viento suave, crece ×4. |
| Luz | 21 | suelo | mientras arde | Charco de luz aditiva de 1.5R bajo la cabeza. Ilumina el terreno. |
| Suelo quemado | mapa | mapa | 2 s por casilla | Ver abajo. |

Las vidas salen de `timing()` con sesgo `mín + rango · b²` (b uniforme): la mayoría de las partículas es breve y unas pocas se quedan, así que ningún tipo se lee como un solo pulso. La media cae a un tercio del rango.

El humo se emite antes que el fuego dentro del lote aéreo, así las llamas quedan encima.

### Material del fuego (`fire_puff`)

Cada bola es una esfera suave con ruido fbm de 3 octavas, deformado por un domain-warp de 2 ruidos que sube a 3.2–4.5 unidades/s y gira con la semilla. El umbral de erosión sube con la vida (`0.16 + 0.12u + 0.7u²`), así la bola se desgarra en jirones. La temperatura sale de la densidad sobre el umbral menos la edad y pinta con la rampa de cuerpo negro: marfil, amarillo, naranja, rojo. Lo que se enfría al final pasa a hollín. La bola crece ×2.2, la empuja la flotación (`0.9t²`) y se tambalea lateralmente.

### Humo

fbm con domain-warp que gira y se erosiona más despacio que el fuego. Auto-sombra: más claro arriba a la izquierda, vientre oscuro. Mientras es joven, el vientre recibe luz naranja del fuego. Opacidad máxima 0.78 y mezcla normal: tapa, no ilumina.

### Mezcla

`BlastRenderer` usa mezcla premultiplicada (`One, OneMinusSrcAlpha`). `fs_main` escribe `(rgb·a, a·(1 − add))` con alpha limitado a [0, 1]. Las capas existentes tienen `add = 0` y se ven idénticas a la mezcla `SrcAlpha` anterior. El fuego usa `add ≈ 0.85` y al encimarse suma luz hacia el blanco. El hollín baja `add` a 0, el humo usa hasta 0.35 solo en su vientre iluminado y la luz del suelo usa 1.

## Seguir el frente (lo "sentient")

`BlastScene::feed_attack_gains` recorre las casillas sucias del tick. Para cada casilla que ahora es del jugador local:

1. Se asigna al fuego vivo y resuelto cuya cabeza está más cerca.
2. Se proyecta sobre la dirección del fuego desde su origen. Las seis con mayor proyección forman la punta.
3. Las demás pasan por una selección por hash: se quedan las 12 con menor `hash(índice, semilla)`, una muestra uniforme sin RNG ni asignaciones.

Con eso, por fuego y por tick:

- **Cabeza**: su destino es la media de la punta. Se desliza en 300 ms con curva suave y reloj absoluto: no salta.
- **Frente**: la punta y la muestra (hasta 12 casillas) son donde nace el chorro hasta el siguiente tick.
- Lenguas, humo y brasas según la partitura. Tras la ventana direccional, lenguas y humo bajan a la mitad, las brasas paran y el chorro baja al 45 %. Al terminar la ventana + 1.0 s se deja de alimentar el fuego.

Si un tick no trae casillas, nada nace. Si pasan 0.3 s sin ganancias el chorro y la luz empiezan a apagarse, y en 0.5 s ya no hay. Un ataque que se frena o se queda sin tropas apaga solo su fuego. Uno que el jugador cancela se corta de golpe (ver abajo).

## Alto al fuego (retirar tropas)

Retirar tropas es una orden, así que no se desvanece: se corta en seco y se lee como una señal. `GameplayIntent::CancelAttack` en `intents.rs`, en la misma condición que `reset_advance_for` (ya no queda otro ataque tuyo sin retirar a ese objetivo), llama a `BlastScene::cease_attack(target)`. El empuje vivo más reciente de ese objetivo queda `ceased` y retirado:

| t | Capa | Efecto |
| --- | --- | --- |
| 0 | Empuje | Intensidad 0 al instante: no más chorro, lenguas, chispas ni luz. Deja de alimentarse y su ventana de quemado se cierra. El cerillo de ese empuje desaparece. Lo que ya estaba en el aire termina su vida normal. |
| 0– | Despedida | `AttackFx::farewell`: una sola floración con cada kind del tema desde la cabeza y las últimas casillas del frente, en todas direcciones, con calor +0.3 y vida ×1.4 (`FAREWELL_LIFE`). Por calidad: humo 3/5/8 (si el tema tiene), chorro 10/18/28, lenguas 8/12/18 y chispas 6/10/16. Fuego: bolas, lenguas, brasas y humo. Forage: polvo, hojas y ramitas. |
| 0–1 s | Marca de apagado | En la cabeza, 0.8R. Fuego (26): anillo incandescente que colapsa en 90 ms, chispa final, después un "pfft" de humo gris y un hilo de pabilo que sube ondulando. Forage (27): el anillo de polvo rueda hacia dentro en 120 ms y asienta una nube baja. |
| 0 | Cámara | Golpe seco de 0.6 × `shake` del tema (Fuego 0.8 px, Forage nada). |

Hay hasta 3 apagados vivos. Movimiento reducido: un anillo gris o beige quieto de 0.4 s, sin despedida. El sonido es el `play_attack_cancelled` de siempre.

## Suelo quemado en el mapa

`MapGlobals::attack_burn` (`cpu_prep.rs`) y `Globals.attack_burn` (`map.wgsl`) son un vec4:

- X: hace cuántos ticks de 64 Hz empezó la ventana de quemado.
- Y: hace cuántos ticks termina. Es negativo mientras sigue abierta.
- Z: semilla + 1. Con 0 se desactiva.
- W: calor, 1–1.6.

El shader quema una casilla si es del jugador local y su `clock_texture.x` (sin el bit de habilidad) cae entre Y y X, con edad menor de 2 s (128 ticks). Edad `a` en segundos:

| a | Efecto |
| --- | --- |
| 0–0.32 | Brasa viva: mezcla hacia naranja incandescente hasta 55 %, parpadeo con ruido. La orilla local de esa casilla pasa a rojo vivo: el borde arde. |
| 0.06–2.0 | Hollín: oscurece el color territorial hasta 45 % con manchas de ruido y se limpia entre 1 y 2 s. |
| 0.08–1.1 | Grietas de brasa: líneas finas de ruido que brillan en naranja y se enfrían. |

La ventana es la unión de los fuegos vivos: desde el primer tap aún vivo hasta `tap + ventana direccional + 1.0 s` del último. Solo cuentan los temas con `burns`. El uniforme se apaga 2 s después de cerrarse. Coste: una lectura extra de `clock_texture` y dos ruidos, solo en casillas locales con quemado activo.

## Repetición y spam

Atacar es lo que más se repite, así que el spam es parte del diseño:

- **Un empuje por objetivo.** Es la misma clave que `show_troop_order` y la fusión del core. Un re-tap toma el tema del momento.
- **Re-tap al mismo objetivo.** El core reinicia la ola direccional en ese tick, y el fuego también: el reloj de la ventana vuelve a cero. Sube el calor +0.3, con tope de +0.6 sobre 1, que decae con constante de 1.4 s. El calor aumenta el chorro, el tamaño de las bolas, las lenguas y el quemado. Spamear se ve más fuerte, pero con techo.
- **Cerillo nuevo en cada tap**, salvo que el anterior del mismo fuego tenga menos de 70 ms. Así solo se aviva.
- **Origen nuevo.** Si se desplaza más de 3 casillas hay ráfaga nueva y la cabeza se desliza al nuevo frente. Si no, solo se reorienta.
- **Topes.** 3 fuegos vivos, y el cuarto retira al más antiguo con 0.25 s de salida. 4 cerillos. Pool de partículas de 96/280/480 por calidad, en anillo: lo nuevo sustituye a lo más viejo. El chorro emite como máximo 8/12/16 por frame y nunca paga atrasos de más de 0.25 s.
- **Sin resolución en 0.9 s** (ataque rechazado o sin contacto), el fuego se descarta. El cerillo termina su vida.
- **Sacudida**: solo la primera ráfaga tras 0.6 s de calma. El spam no marea.
- `BlastScene::clear` lo borra todo. No hay temporizadores externos.

| Secuencia | Resultado |
| --- | --- |
| Tap A en 0, B (mismo objetivo) en 40 ms | Un cerillo, calor 1.3, una sola resolución con el origen de B |
| Taps a 5 Hz durante 2 s sobre un rival | 10 cerillos con 4 vivos a la vez, chorro más denso que siempre apunta al último tap, calor en el tope, una sacudida |
| Expansión neutral y ataque a rival a la vez | Dos empujes: Forage hacia el wilderness y Fuego con el arma de tu era hacia el rival. Cada casilla alimenta la cabeza más cercana. |
| Tap sin frontera de contacto | Cerillo solo, sin ráfaga, chorro ni quemado |
| Tutorial en pausa | El cerillo y la ráfaga corren con el reloj visual. El chorro se apaga a 0.5 s sin ganancias y revive con el primer tick. |

## Instancias

Mismo registro de 44 bytes y los mismos 18 vértices. Para los kinds 16–21 del Fuego (los de cada tema siguen el mismo contrato, ver `docs/attack-themes.md`):

| Campo | Uso |
| --- | --- |
| `world_pos` | Anclaje en el suelo (proyectado por `project_tabletop`) |
| `bound_radius` | R en mundo (0.55R el cerillo, 1.5R la luz) |
| `inner_radius` | Ángulo del empuje en mundo, en radianes |
| `outer_radius` | Calor, 1–1.6 (−1 marca el cerillo de movimiento reducido) |
| `age_secs` | Edad ya descontado el retraso. Las partículas con edad negativa no se empujan. |
| `expand_dur` | Vida total |
| `lifetime_secs` | Opacidad de salida en cerillo y luz. En las partículas 17–20 es la velocidad en R/s, y el vértice fija su opacidad en 1. |
| `seed` | Semilla propia: tamaño, giro, arco y ruido |
| `lift` | Altura sobre el suelo para `project_tabletop`. 0 en todo el ataque; la usan los efectos en el aire (`docs/sam-vfx.md`) |

En `vs_main` todo es vertical en pantalla salvo la luz (21), que usa `board_y_scale`. La dirección en pantalla es `normalize(dir.x, dir.y × board_y_scale)`. Movimiento analítico en `attack_offset`:

- **Bola (17) y lengua (18)**: `d · v(1 − e^(−3.2t))/3.2` + tambaleo − flotación. Tamaño `r0 · (0.6 + 1.6u^0.7)` con r0 = 0.15–0.27 (bola) o 0.10–0.18 (lengua, ×1.3 de alto).
- **Brasa (19)**: `fleck_path` = `d · v · t(1 − 0.4u) − (0, 4hu(1−u))`, con el quad alineado a la derivada.
- **Humo (20)**: `(−0.8d + lateral + viento) · ease − (0, 0.25 + 2.6 ease)`, escala `(0.42–0.72) · (0.55 + 1.9√u)`.

En `fs`, `shade_out` devuelve `BlastColor { rgb, a, add }`. Funciones: `fire_ramp`, `fbm3`, `fire_puff`, `attack_strike` y `attack_smoke`.

## Coste y accesibilidad

Calidad baja: chorro de 30/s, pool de 96 partículas, 8 de chorro por frame como máximo y ruido de una octava sin domain warp en el shader (`BlastGlobals::detail`, ver `docs/defense-vfx.md` § Calidad baja). Luz y cerillos: hasta 3 + 4 instancias. Alto al fuego: hasta 3 marcas; la despedida entra en el pool de partículas. Partículas: hasta 480 en alta, 280 en media y 96 en baja. Las bolas miden de 4 a 40 px de radio, así que el coste está en el solape y no en el número de instancias. Todo comparte el límite de 1024 de `BlastRenderer`. No hay texturas, postproceso ni lectura de GPU. Movimiento reducido: el cerillo es una marca quieta de 0.42 s, sin partículas, luz, quemado ni sacudida. Con `vfx_blasts` desactivado no hay nada nuevo. El marcador de orden de tropas (`show_troop_order`) se mantiene en ambos casos porque lleva la fuerza enviada.

## Revisión visual para iteraciones

- Expansión neutral hacia el tap: el chorro debe ir por delante del color y el humo quedarse atrás. Repetir lejos y cerca.
- Ataque a un rival con frente ancho: tras ~3 s el chorro baja y solo quedan lenguas dispersas.
- Spam a 5 Hz: el último tap manda, el calor se nota y el pool no parpadea al llenarse.
- Suelo claro y oscuro, piel de territorio con patrón: el hollín debe leerse sin tapar el color propio pasados 2 s.
- Medir en móvil el solape del chorro y del humo antes de subir conteos. Lo primero que se recorta es `STREAM_RATE` y el pool de calidad baja.
- Puntos de ajuste: tamaño en `r0` de `attack_offset`, densidad en `STREAM_RATE` y en los conteos por tick, frecuencia del ruido en `fire_puff` (`q × 3.3` y el warp × 2.1), velocidad de subida en `scroll` y erosión en `thr`.
- Puntos de ajuste de lo efímero: rangos de `timing()` (mín y rango por kind) y el apagado por inactividad en `intensity()`.
- Al cambiar tiempos, mantener sincronizados Rust (`blasts/attack.rs`), WGSL (`shade_attack`, `attack_burn`) y esta partitura.
