# Cuánto rinde un edificio

Fuente única de las dos reglas que bajan lo que suma un edificio: oro, tropas, cupo de tropas y peso de conquista del Campamento. No tocan defensa, alcance, misiles ni cupo de barcos. Código: `sow-core/src/building/core.rs`.

## 1. Por cantidad (permanente)

De cada tipo de edificio se ordenan los niveles base de mayor a menor y el lugar `r` rinde `1/√r` de esa base (`rank_share_sum`, `BaseFalloff`): 100%, 71%, 58%, 50%… el décimo 32%, el centésimo 10%. No tiene piso, y otro edificio siempre suma algo.

- **Base** (`Building::base_level`): el nivel 1 de lo que construyes, el nivel con el que se funda una City y todos los niveles de un edificio capturado.
- Los niveles mejorados después rinden completos.

Es el freno principal al que va ganando. No quitarlo ni suavizarlo sin decisión del dueño del juego.

## 2. Captura reciente (temporal)

`CapturedBuilding`, en `SowEngine::captured_buildings`. Se multiplica encima de la regla anterior.

| Qué pasa | Efecto |
| --- | --- |
| Lo captura alguien que no es su constructor | Rinde 30% y sube parejo a 100% en 1 minuto (`CAPTURE_START_SHARE`, `CAPTURE_RECOVERY_BEATS`) |
| Lo vuelve a capturar un tercero | El minuto empieza de cero |
| Quien lo tiene termina una mejora que él pagó | 100% de inmediato, y pasa a ser su constructor |
| Termina una obra que pagó el dueño anterior | No cambia nada |
| Lo recupera su constructor | Sin déficit, y sus niveles pagados vuelven a contar como pagados |

Constructor es el último que lo fundó o lo mejoró, sin importar cuánto tiempo lo tuvo otro.

Las carretas del Trading Post pagan fuera de los totales, así que `execute_land_trade_arrivals` aplica la menor recuperación entre el puesto y la parada.

## Determinismo y costo

El avance se cuenta en segundos globales (`tick / 10`), no desde cada captura. Todos los clientes recalculan en el mismo tick y muchas capturas comparten un solo recálculo por segundo. Sin capturas recientes no hay recálculo extra.

## Lo que ve el jugador

Sólo en sus propios edificios, y nunca en Torres, que no pierden nada (`render/world/recovery.rs`, curvas en `render/motion.rs`, `building_power` en `text_glow.wgsl`):

- **Entrada:** al capturarlo se sacude y su color se vacía hacia abajo.
- **Mientras dura:** el color lo llena desde la base hasta lo que rinde ahora (30% a 100%) y el resto queda gris. De lejos, el icono se llena igual. Va dentro del mismo dibujo, sin elementos extra.
- **Salida:** al llegar a 100% salta y le cruza un brillo, hasta 12 a la vez y sin brillo en gráficos bajos. Si fue por mejora, se llena de golpe con el festejo dorado de siempre.
- Barra roja con los segundos que faltan, sólo al seleccionarlo o pasarle el mouse (`feedback/upgrades.rs`).
- El panel del edificio muestra lo que rinde ahora, y la mejora muestra lo que rendirá sin déficit.
- Tutorial: interrupción `captured_building` de `deploy_ffa`, una sola vez, con la primera captura.
