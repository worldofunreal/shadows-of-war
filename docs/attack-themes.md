# Temas del tap de ataque • Forage, Fuego y las eras

El motor del ataque (seguir el frente, spam, pool, reloj, instancias) está en `docs/attack-vfx.md` y es uno solo. Un tema solo cambia **qué** se dibuja en cada papel de la partitura: no toca cuándo, dónde ni cuánto. Todo tema nuevo se escribe aquí primero, con su partitura completa, y después se construye siguiendo esta especificación.

## Elección

`AttackTheme::pick(target_owner, era)` en `sow-client/src/render/world/blasts/attack.rs`. Se llama en `intents.rs` en el mismo tap, con la era del jugador local (`engine.eras.player(my_id).era()`, Ancient si no hay Council).

- **Wilderness** (`target_owner == 0`): siempre Forage, en cualquier era. Expandirse no es quemar, es abrirse paso.
- **Rival** (tribu, nación o humano): el tema de tu era.

| Era | Tema | Estado |
| --- | --- | --- |
| Ancient | Fuego: cerillo, lanzallamas y humo negro | Construido |
| Classical | Flechas encendidas | Propuesta, hoy usa Fuego |
| Medieval | Catapulta y ollas de fuego | Propuesta, hoy usa Fuego |
| Renaissance | Mosquetes y pólvora | Propuesta, hoy usa Fuego |
| Industrial | Cañones | Especificado, hoy usa Fuego |
| Atomic | Tanques | Especificado, hoy usa Fuego |
| Modern | Drones | Especificado, hoy usa Fuego |
| Future | Láser | Especificado, hoy usa Fuego |

Para activar un tema construido basta con cambiar su brazo en el `match era` de `pick`.

## Contrato de un tema (`Look`)

Cada tema es una constante `Look`. El motor llama a cada papel en el mismo momento para todos los temas:

| Papel | Campo | Cuándo nace (motor) | Fuego | Forage |
| --- | --- | --- | --- | --- |
| Marca del tap | `strike` | Cada tap (re-tap: cada ≥ 70 ms) | Cerillo (16) | Matorral que se abre (22) |
| Apagado | `snuff` | Al retirar tropas (`cease_attack`), junto con la despedida: chorro, lengua, chispa y penacho del tema con vida ×1.4 | Pabilo apagado (26) | Matorral que se calla (27) |
| Rociado del tap | `spray` | 6/10/14 con la marca, 0.9–2.6 R/s, ±0.9 rad | Brasas (19) | Hojas (23) |
| Chorro | `stream`, `stream_rate`, `stream_speed` | Continuo, `STREAM_RATE × stream_rate` por s sobre el frente | Bolas de fuego (17), ×1, 0.3–1.5 R/s | Polvo de terracería (24), ×0.3, 0.15–0.85 R/s |
| Ráfaga | `burst`, `burst_speed` | 10/18/28 al resolverse la orden, cono ±0.35 rad | Bolas (17), 1.8–4.2 R/s | Hojas (23), 1.2–2.8 R/s |
| Lengua | `lick` | 5/9/14 por tick en la punta y la muestra, deriva 0–0.6 R/s | Lenguas (18) | Hojas (23) |
| Chispa | `spark` | 3/5/8 por tick desde la punta, solo en fase direccional | Brasas (19) | Ramitas (25) |
| Penacho | `smoke` | 2/3/5 por tick en la muestra (opcional) | Humo (20) | Ninguno |
| Luz | `glow` | Bajo la cabeza mientras hay intensidad | Sí (21) | No |
| Suelo | `burns` | `attack_burn` en `map.wgsl` | Quemado | No |
| Cámara | `shake` | Primera ráfaga tras 0.6 s de calma | 1.3–1.9 px | 0 |

Las vidas son de cada kind, en `timing()`, siempre con sesgo `mín + rango · b²`: breves en general y con mucha dispersión.

### Construir un tema

1. Escribir su sección aquí: papel por papel, kind, vida, movimiento, material, suelo, cámara y escuela de sonido.
2. Reservar kinds consecutivos en `sow-render/src/blast_renderer.rs`. Ocupados: Fuego 16–21 y 26, Forage 22–25 y 27, defensa 28–33 (`docs/defense-vfx.md`), reservados 34–51 para nukes, ciudades y SAM (`docs/nuke-vfx.md`, `docs/city-wipe-vfx.md`, `docs/sam-vfx.md`). El siguiente libre es 52.
3. Añadir sus rangos a `timing()`.
4. En `blast.wgsl`: movimiento en `attack_offset` (o un `<tema>_offset` como `forage_offset`) y material en `shade_attack` (o un `shade_<tema>`). Revisar en `vs_main` las dos condiciones por rango de kind: las partículas fijan opacidad 1 (su `lifetime_secs` es velocidad) y todo menos la luz va vertical en pantalla.
5. Declarar su `Look`, añadirlo a `look()` y a su brazo de `pick`.
6. Si marca el suelo, reutilizar la ventana de `attack_burn` con otro material antes de crear un uniforme nuevo.
7. Validar con naga, `cargo check` WASM y revisión visual del owner.

Reutilizar antes de crear: `fbm3`, `rotate2`, `fleck_path` (arco balístico), `fire_puff` (bola erosionada), `attack_smoke` (penacho volumétrico) y `forage_dust` (nube baja) cubren la mayoría de papeles con otra paleta.

## Forage • wilderness (construido)

Las tropas no queman el monte: se abren paso. El tap aparta el matorral, salen hojas, y el frente avanza levantando polvo de terracería y ramitas. Paleta de tierra: verdes de hoja, algunos amarillos y ocres de otoño (28 %), polvo beige, ramitas café. Mezcla normal en todo (`add = 0`): nada emite luz.

| Capa | kind | Vida | Movimiento y material |
| --- | --- | --- | --- |
| Matorral | 22 | 0.62 s | 13 hojas de pasto en abanico se inclinan hacia fuera en 100 ms y rebotan a la mitad. Abren un hueco de tierra oscura. Debajo, un anillo de polvo con ruido rueda hasta 0.72 y se disuelve. Movimiento reducido: un anillo beige quieto. |
| Hojas | 23 | 0.45–1.55 s | Salen pateadas hacia arriba (0.35–0.8 R) y hacia delante con arrastre, después caen despacio (0.3 R/s) meciéndose. Giran sobre sí y se voltean: el ancho se aplana con `leaf_flip` y la cara de atrás es más oscura. Hoja con punta y nervio central, 0.055–0.115 R. |
| Polvo | 24 | 0.35–1.25 s | Nube baja que se arrastra con el avance, sube poco (0.08–0.33 R) y se ensancha ×1.3. fbm con warp, iluminada desde arriba, opacidad 0.6 que se erosiona. Se dibuja antes que las hojas. |
| Ramitas | 25 | 0.25–0.75 s | Arco bajo con `fleck_path` (apogeo 0.15–0.45 R), girando de punta a punta, palito café de 0.05–0.08 R. |

Sin luz, quemado ni sacudida. El color territorial de las casillas nuevas ya es la recompensa.

**Escuela de sonido: foley de monte (construido).** `renderAttackOrderPcm` en `sow-web/shell/audio/combat_fx.ts`, rama `CombatAudioSubtype.Wilderness`. Es la única excepción aprobada a la regla "ZERO noise hiss" de `AttackOrder`:

| Capa | Síntesis | Tiempo |
| --- | --- | --- |
| Roce de follaje | 2 granos de `addNoiseSweep` (3 en el acento del combo), pasa banda que sube de 2.4–4.2 kHz a ×1.5–2.1, Q 1.1, 60–120 ms, alternando lados | Desde 0, cada 35 ms, con hasta 20 ms de jitter |
| Pisada en tierra | `addNoise` a 170 Hz con 140 Hz de ancho, más un `addPartial` de 88 Hz | 0 s |
| Ramita | `addNoise` corto a 2.6–4 kHz y un `addPartial` de 1.5–2.2 kHz con caída 140/s | 50–130 ms |
| Ancla tonal | `addVelvetPulse` en D3 al 18 % | 0 s, sube con el combo como los demás objetivos |

La variante del objetivo (`slot`, aleatoria en el wilderness) y el paso del combo siembran el jitter, así que no suenan igual dos taps seguidos. El combo sube el tono del roce y de la ramita con el mismo `lift` que los demás arquetipos.

## Fuego • Ancient (construido)

Partitura completa en `docs/attack-vfx.md`. **Escuela de sonido: lumbre.** Raspón de cerillo, soplido de llama y crepitar. Hoy usa el pulso de `AttackOrder` por arquetipo.

## Industrial • Cañones (especificado)

Una batería en tu frontera dispara y los obuses caen sobre el frente. Paleta: fogonazo blanco y amarillo, humo de pólvora gris claro, tierra levantada.

| Papel | Qué es | Kind | Reutiliza |
| --- | --- | --- | --- |
| Marca | Retícula de tiro de 4 marcas que se cierran en 120 ms y un golpe de polvo | nuevo | Anillo de `forage_rustle` |
| Rociado | Terrones | nuevo (o 25 con paleta de tierra) | `fleck_path` |
| Ráfaga | Fogonazos de boca en el origen más humo blanco que rueda hacia atrás | nuevo | `fire_puff` con calor alto y vida 0.1–0.2 s; `attack_smoke` con paleta clara |
| Chorro | Obuses: punto oscuro con estela que vuela del origen a una casilla del frente y explota | nuevo | `fleck_path` con apogeo alto. La velocidad se elige como distancia ÷ tiempo de vuelo (0.35–0.6 s) |
| Lengua | Impacto: bola de fuego corta y columna de tierra | 17 + nuevo | `fire_puff`, `forage_dust` |
| Chispa | Metralla | 19 | Brasas con paleta blanca |
| Penacho | Humo de pólvora gris claro, más bajo que el del fuego | nuevo | `attack_smoke` |
| Luz | Destello por impacto, 80 ms | 21 | Sí |
| Suelo | Cráteres: anillo oscuro con centro claro que se rellena en 2 s | `attack_burn` con otro material | Ventana de quemado |
| Cámara | 1.6–2.4 px por la ráfaga | | `shake` |

**Escuela de sonido: artillería.** Estampido grave (`addSubDrop`), silbido descendente del obús y golpe sordo de tierra.

## Atomic • Tanques (especificado)

Columnas acorazadas ruedan hacia el frente. Sin figuras de tanques: se leen por lo que dejan. Paleta: humo diésel negro azulado, fogonazos cortos, polvo pesado.

| Papel | Qué es | Reutiliza |
| --- | --- | --- |
| Marca | Flecha de avance estampada en el suelo que se desvanece | Matorral (22) como base |
| Ráfaga | Tres fogonazos de cañón en fila en el origen | `fire_puff` breve |
| Chorro | Escape diésel: bocanadas negras pequeñas a ras de suelo | `attack_smoke` con vida 0.4–1.2 s |
| Lengua | Polvo pesado a los lados de cada casilla nueva | `forage_dust` más oscuro |
| Chispa | Trazadoras rectas, sin arco | `fleck_path` con apogeo 0 y paleta naranja |
| Suelo | Huellas de oruga: dos líneas paralelas alineadas al empuje en las casillas nuevas, 2 s | `attack_burn` con un material de bandas orientadas por `inner_radius` |
| Cámara | Retumbo continuo de 0.6 px mientras hay intensidad | `shake` sostenido |

**Escuela de sonido: blindados.** Rumor de motor diésel en bucle corto, golpes metálicos de oruga y disparo de cañón.

## Modern • Drones (especificado)

Un enjambre sale de tu frontera, busca y golpea con precisión. Paleta: puntos oscuros con LED rojo y blanco, destellos limpios, humo fino.

| Papel | Qué es | Reutiliza |
| --- | --- | --- |
| Marca | Retícula de fijado: corchetes que se cierran y parpadean dos veces | Paleta de la retícula nuclear (kind 5) en un kind nuevo |
| Ráfaga | 10/18/28 drones salen en abanico | Nuevo kind de punto con LED |
| Chorro | Drones que orbitan la cabeza en espirales analíticas (`ángulo = seed + t·ω`, radio que se cierra) | Nuevo movimiento |
| Lengua | Ataque de precisión: destello pequeño y un anillo de humo apretado | `fire_puff` pequeño, `attack_smoke` |
| Chispa | Chispas blancas | 19 con paleta blanca |
| Luz | Punto rojo de designador bajo la cabeza | 21 con paleta roja y radio 0.3 R |
| Suelo | Sin marca | |

**Escuela de sonido: drones.** Zumbido de rotores con batido entre dos tonos, chirrido de fijado y golpe seco.

## Future • Láser (especificado)

Un rayo sale de tu frontera y barre el frente. Lo que toca queda vitrificado y se enfría. Paleta: cian y blanco, ribetes magenta, todo aditivo.

| Papel | Qué es | Reutiliza |
| --- | --- | --- |
| Marca | Anillo de carga que se contrae y se descarga en un destello | Destello del cerillo (16) con paleta cian |
| Ráfaga | Rayo: un quad estirado entre el origen y la cabeza durante 0.3 s, con núcleo blanco y halo cian | Nuevo movimiento: `world_pos` en el origen, largo en `lifetime_secs` |
| Chorro | Plasma: chispas cian que suben y se apagan | `fire_puff` con rampa cian |
| Lengua | Pilares de luz de 0.2 s | Nuevo |
| Chispa | Arcos eléctricos en zigzag | `fleck_path` + ruido |
| Luz | Charco cian | 21 con paleta cian |
| Suelo | Vidrio: las casillas nuevas brillan cian y se enfrían a gris en 2 s | `attack_burn` con otra rampa |

**Escuela de sonido: energía.** Barrido senoidal ascendente de carga, zumbido del rayo y crujido eléctrico.

## Propuestas para Classical, Medieval y Renaissance

- **Classical • Flechas encendidas.** Andanadas de estelas finas en arco (`fleck_path` con apogeo alto) que encienden pequeñas lenguas donde caen. Es el puente entre el Fuego y la artillería.
- **Medieval • Catapulta.** Rocas en arco alto (`deploy` ya tiene piedras, kind 15) y ollas de fuego que revientan en `fire_puff`. Polvo de escombro.
- **Renaissance • Mosquetes.** Líneas de fogonazos a lo largo del frente, en salvas, y bancos de humo blanco de pólvora que se quedan (`attack_smoke` claro y de vida larga).

## Capas que pueden acompañar a cualquier tema

- **Polvo de marcha.** El polvo del Forage (24) a ras de suelo bajo cualquier tema, a `stream_rate` 0.1: las tropas siempre marchan.
- **Ceniza.** El movimiento de hoja (23) con paleta gris y caída lenta, tras el Fuego.
- **Borde vivo.** La orilla roja del quemado, con el color de cada tema (cian para el láser, blanco para el cañón).

## Sonido por tema

`SfxPlayer::play_attack_order` (`sow-client/src/app/sfx.rs`) empaca un `u8`: bits 0–1 el arquetipo del objetivo y bits 2–4 la variante. Los bits 5–7 están libres y alcanzan justo para las 8 eras. Plan para que cada tema suene a su escuela:

1. Pasar la era a `play_attack_order` junto con el arquetipo, desde la misma rama de `intents.rs` que elige el tema.
2. Empacar `era << 5` en el subtipo.
3. En `synthAttackOrder` (`recipes/combat.ts`), leer `(packed >> 5) & 7` y elegir la escuela del tema. El Wilderness sigue saliendo del arquetipo, así que no necesita bits.

Hasta aprobarse cada escuela, el sonido actual por arquetipo se queda. El Forage ya suena a su escuela.
