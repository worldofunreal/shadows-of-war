# Temas del tap de ataque • Forage, Fuego y las eras

El motor del ataque (seguir el frente, spam, pool, reloj, instancias) está en `docs/attack-vfx.md` y es uno solo. Un tema solo cambia **qué** se dibuja en cada papel de la partitura: no toca cuándo, dónde ni cuánto. Todo tema nuevo se escribe aquí primero, con su partitura completa, y después se construye siguiendo esta especificación.

## Elección

`AttackTheme::pick(target_owner)`: **Wilderness** es siempre Forage y **un rival** es siempre Fuego. La era del atacante no cambia el tema: suma su arma encima (`blasts/attack/arms.rs`) y nunca quita una capa del fuego. Las armas tienen su propio pool (24/60/110), así que tampoco le roban partículas.

## Armas por era (construido, apagado)

**Apagadas para los jugadores** hasta que su arte convenza al owner: todo ataque a un rival muestra solo el fuego. Para verlas, panel de desarrollo, "Attack weapon Era" (`vfx_weapon_era`): una era concreta o "Player's Era" (9). El valor por defecto es "Off" (0).

Kinds por papel, con la era en `outer_radius`: 53 disparo, 54 impacto, 55 unidad o boca de fuego. Salvas mientras el frente está vivo, y otra al cerrar un cerco (`docs/annex-vfx.md`).

| Era | Arma | Cadencia | Por salva (baja/media/alta) |
| --- | --- | --- | --- |
| Ancient | Solo el fuego | | |
| Classical | Flechas encendidas en arco | 0.5 s | 3/5/8 |
| Medieval | Ollas de fuego en arco alto | 0.75 s | 1/2/3 |
| Renaissance | Línea de mosquetes: fogonazo y humo blanco | 0.6 s | 3/5/7 |
| Industrial | Cañones: fogonazo, obús e impacto | 0.6 s | 1/2/3 |
| Atomic | Tanques que avanzan y disparan | 0.95 s | 1/2/2 |
| Modern | Drones con misiles | 1.0 s | 2/3/4 |
| Future | Láser que barre el frente | 0.32 s | 1/1/2 |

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
2. Reservar kinds consecutivos en `sow-render/src/blast_renderer.rs`. Ocupados: Fuego 16–21 y 26, Forage 22–25 y 27, defensa 28–33 (`docs/defense-vfx.md`), 34–51 nukes, ciudades y SAM (`docs/nuke-vfx.md`, `docs/city-wipe-vfx.md`, `docs/sam-vfx.md`), 52 rodeo, 53–55 armas y 56–58 botadura (`docs/warship-launch-vfx.md`). El siguiente libre es 59.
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

**Escuela de sonido: foley de monte (construido).** Estaca clavada en tierra y tela de banderín: `renderBannerStakePcm` en `sow-web/shell/audio/wilderness_fx.ts`, con rangos en `BANNER_STAKE_RANGES`.

## Fuego • todo rival (construido)

Partitura completa en `docs/attack-vfx.md`. **Escuela de sonido: lumbre (construido).** `sow-web/shell/audio/fire_fx.ts`: golpe grave de brasero, llama lenta y chasquidos de leña. Una orden suelta suena a doble golpe; repetir en menos de 0.7 s aviva la misma llama con un golpe más. Tribu, nación y humano comparten la base y solo cambian un poco de tono y peso.

## Capas que pueden acompañar a cualquier tema

- **Polvo de marcha.** El polvo del Forage (24) a ras de suelo bajo cualquier tema, a `stream_rate` 0.1: las tropas siempre marchan.
- **Ceniza.** El movimiento de hoja (23) con paleta gris y caída lenta, tras el Fuego.
- **Borde vivo.** La orilla roja del quemado, con el color de cada tema (cian para el láser, blanco para el cañón).

## Sonido por tema

`SfxPlayer::play_attack_order` (`sow-client/src/app/sfx.rs`) empaca un `u8`: bits 0–1 el arquetipo del objetivo y bits 2–4 la variante. Los bits 5–7 están libres y alcanzan justo para las 8 eras. Plan para que cada tema suene a su escuela:

1. Pasar la era a `play_attack_order` junto con el arquetipo, desde la misma rama de `intents.rs` que elige el tema.
2. Empacar `era << 5` en el subtipo.
3. En `synthAttackOrder` (`recipes/combat.ts`), leer `(packed >> 5) & 7` y elegir la escuela del tema. El Wilderness sigue saliendo del arquetipo, así que no necesita bits.

Hasta aprobarse cada escuela, las eras sin sonido propio usan la lumbre. Forage y Fuego ya suenan a su escuela.
