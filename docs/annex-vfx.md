# Captura por rodeo • el cerco se cierra en fuego

Código: `sow-client/src/render/world/blasts/attack/annex.rs`, kind 52 en `blast.wgsl` y la ola de color en `map_renderer/gpu.rs`. Usa el motor y las partículas de `docs/attack-vfx.md`.

## Cuándo sale

El core entrega de golpe una zona encerrada con `GameEvent::TileCaptureBatch` (2 casillas o más; nadie más emite ese evento). `close_ring` (`sim/events/mod.rs`) lo escucha si el que captura o la víctima es el jugador local. Sin cambios en `sow-core`. Rematar a un rival casi muerto es otra regla y no lleva este efecto. Con movimiento reducido o `vfx_blasts` apagado, el color cambia al instante.

## Partitura

`n` = casillas, `s = clamp((log2 n − 1) / 9, 0, 1)`. Mecha `F = 0.14 + 0.32s` s, cierre `T = 0.3 + 0.75s` s.

| Capa | Tiempo | Qué es |
| --- | --- | --- |
| Mecha | 0–F | Lenguas (18) y brasas (19) recorren el contorno en los dos sentidos desde el ataque vivo más cercano |
| Cierre | F | Destello (16) donde se juntan las dos puntas y toque de cámara |
| Ola | F–T | El suelo se quema de la orilla al centro |
| Color | con la ola | Cada casilla cambia de dueño a la vista cuando le llega el fuego. El dueño real cambia desde el tick |
| Llamas | con la ola | Bolas (17) jaladas al centro y humo (20) |
| Llamarada | T, 0.95 s | Corona de brasas y golpe de cámara en la casilla más profunda. La columna (52) está apagada (`PILLAR` en `annex.rs`) hasta que su arte convenza |
| Luz | F/2–T+0.8 | Charco (21) que se junta y revienta |
| Salida | T–T+2 | Humo, brasas y orilla al rojo |
| Arma | con la ola | Salva de la era del que captura, de la orilla hacia dentro (`docs/attack-themes.md`). Apagada por defecto |

## Ola de color

`spawn_annex` devuelve la espera de cada casilla y `MapRenderer::stage_capture_wave` la aplica en el siguiente `update`: sella `capture_texture` y `clock_texture` en el futuro. `map.wgsl` muestra al dueño anterior hasta que llega la hora. `FLASH_ANNEX_BIT` (bit 30) quema la casilla sin importar quién la tomó. Al alejar la cámara se omite el retraso del color, como con toda conquista.

## Coste

Cuentas fijas al cerrar: hasta 70/170/270 partículas por calidad, pool propio 90/220/340, 3 cercos vivos. El plan se calcula una vez por cerco. Falta medir GPU y móvil, y no tiene sonido propio.
