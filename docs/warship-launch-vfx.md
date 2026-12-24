# Chapuzón de barcos: botadura del Warship, salida y desembarco de tropas

Código: `sow-client/src/render/world/blasts/launch.rs` (`Splash`), kinds 56–58 en `blast.wgsl` y `birth_motion` en `movers.rs`. Los tres casos usan las mismas capas; solo cambian los números de `Splash::score`.

| Caso | Cuándo sale | Dónde |
| --- | --- | --- |
| `Warship` | Evento `WarshipSpawned` propio, junto con su sonido (0.48 s) | Casilla donde nace |
| `BoatOut` | Primera vez que se ve un barco de tropas propio (`take_boat_departures`). El sonido suena antes, al dar la orden | Primera casilla de la ruta |
| `BoatIn` | Evento `TransportShipLanded`, propio o en territorio propio, junto con su sonido | Orilla donde desembarca |

En la orilla, `waterline` corre el chapuzón hacia el agua. Un barco que regresa a casa no lo tiene: no emite evento de desembarco.

| Capa | Warship | Salida | Desembarco | Qué es |
| --- | --- | --- | --- | --- |
| Corona (57) | 0.7 s, alto 1 | 0.5 s, 0.7 | 0.6 s, 0.8 | Chorros que se abren. La mitad de atrás va bajo el barco y la de delante encima |
| Gotas (58) | 6/12/20 | 3/6/10 | 4/8/14 | Por calidad, en arco |
| Espuma (56) | 1.7 s | 1.1 s | 1.4 s | Dos ondas y un parche que se deshace |
| Radio | 2 casillas, 46–116 px | 1.3, 32–78 px | 1.6, 38–94 px | El barco tampoco baja de un tamaño mínimo |
| Barco | 1.2 s | 1.2 s | No | Crece del 20 al 100 % con rebote y da un salto de 0.45 s. El dueño, la ruta y el clic no cambian |

Máximo 12 chapuzones vivos y 23 instancias cada uno, sin coste fuera de pantalla. Movimiento reducido o `vfx_blasts` apagado: sin efecto, y suena igual.

La orden de mover un Warship conserva su anillo (`warship_launch_pulse`).
