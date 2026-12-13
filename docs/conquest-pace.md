# Ritmo de conquista: cuántas casillas toma un ataque por tick

Este documento es la fuente única de cómo se decide la velocidad de un ataque. Cualquier cambio a una de estas perillas se refleja aquí en el mismo cambio. El código manda: los nombres de función y constante de cada sección son el lugar exacto.

Archivo principal: `sow-core/src/execution/combat_tiles.rs`, función `execute_combat_using`.

## Las dos preguntas separadas

Un ataque responde dos cosas cada tick, con sistemas distintos:

1. **Hacia dónde avanza** → prioridad de cada casilla (sección 6). No cambia la velocidad.
2. **Cuántas casillas toma** → presupuesto ÷ costo por casilla (secciones 1 a 5). No cambia la dirección.

No mezclar las dos al diagnosticar.

## 1. Presupuesto por tick

```
frente      = casillas del objetivo que tocan tu territorio en este ataque, cada una una vez
              (contra jugadores nunca menos de MIN_PLAYER_FRONT = 25)

base        neutral: frente × 2.0
            jugador: poder × frente × factor_frente × multiplicador_tropas

presupuesto = base × (tick_rate_ms / 100) × game_speed
tope         = tope_por_tropas × política_Atómica
presupuesto = mín(presupuesto, tope × (tick_rate_ms / 100) × game_speed)

después del tope (el tope no los limita):
            neutral: × NEUTRAL_CAPTURE_SPEED_MULTIPLIER (6.0) × ritmo_del_mapa (1.0–1.15)
            jugador: × endgame (1.0–1.35) × defensor_chico (1.0–2.0)
            todos:   × campamentos (apagado) × habilidades de héroe
```

| Pieza | Valor | Dónde | Origen |
|---|---|---|---|
| frente | casillas únicas en la cola del ataque (`to_conquer.len()`) | `execute_combat` → `frontier_size` | OpenFront (`borderSize`) |
| frente mínimo contra jugadores | 25 | `MIN_PLAYER_FRONT` | nuestro |
| factor neutral | 2.0 | `base_budget` en `execute_combat_using` | OpenFront (`borderSize * 2`) |
| poder | `clamp(10 × tus_tropas / tropas_defensor, 0.01, 0.5)`; casi siempre 0.5 | `base_budget` | nuestro |
| factor de frente | tribus (`PlayerType::Bot`) 6, naciones y humanos 4 | `front_factor` | nuestro |
| multiplicador de tropas | 1.0 en 1k → 1.25 en 100M, curva suave | `pvp_troop_speed_multiplier` | nuestro |
| game_speed | 0.12 normal | `sow-dist/config/game-speed.json` (`normal_game_speed`) | nuestro |
| tope por tropas | `4 × (tropas_ataque / 1000)^0.60`, mínimo 1 | `max_tiles_cap_for_troops` en `game_config.rs` | nuestro, OpenFront no tiene tope |
| política Atómica | ×1.35 al tope por tropas | `EraBonus::max_tiles_per_tick_multiplier` en `combat_tiles.rs` | nuestro |
| bono neutral | 6.0 | `NEUTRAL_CAPTURE_SPEED_MULTIPLIER` | nuestro |
| ritmo del mapa (neutral) | 1.0 hasta 50% ocupado, 1.15 en 90% | `neutral_expansion_pacing_multiplier` | nuestro |
| endgame (jugador) | 1.0 hasta 15% del mapa tuyo, 1.35 en 50% | `endgame_conquest_multiplier` | nuestro |
| defensor chico (jugador) | 2.0 con ≤200 casillas del defensor, 1.0 con ≥2,000 | `small_defender_multiplier` | nuestro |
| campamentos | `1 + puntos/300`; apagado porque `camp_capture_base_points = 0` | `camp_conquest_multiplier` en `building/core.rs` | nuestro |

### Qué manda en cada situación

- **Frente chico** (poco contacto): el presupuesto queda abajo del tope y la velocidad la decide el frente. Por eso existen el frente mínimo y el bono por defensor chico.
- **Frente grande** (frontera larga): el presupuesto choca con el tope y la velocidad la deciden **las tropas del ataque**. Ese es el **burst**. Más frontera ya no acelera; solo más tropas suben el techo.
- **Mechanized Advance** sube ese techo un 35%. Solo acelera cuando el presupuesto base ya chocaba con el tope; no cambia la fuerza de ataque, el costo ni las pérdidas por casilla. Si habilita más conquistas en un tick, también puede aumentar las pérdidas totales de ese tick.
- **El burst se apaga** porque cada casilla le cuesta tropas al ataque (sección 3). Menos tropas bajan el tope y suben el costo por casilla.
- **Tus casillas** no cambian la velocidad, salvo el endgame a partir de 15% del mapa.
- **El tamaño del defensor** solo cuenta por el bono de defensor chico y por el remate (sección 5). Que un enemigo grande parezca más rápido de comer es porque te toca en más casillas, no por su tamaño.

## 2. Costo de cada casilla

El presupuesto se gasta casilla por casilla. Si no alcanza para la siguiente, se tira un dado con la fracción restante.

```
neutral: costo = clamp(2000 × velocidad_terreno / tropas_efectivas, 5, 100)
jugador: costo = clamp(tropas_defensor / (5 × tropas_efectivas), 0.2, 1.5)
                 × velocidad_terreno × defensa_de_torres × variación ±10%
```

- `velocidad_terreno`: llano 16.5, colina 20, montaña 25 (`terrain_capture_speed`).
- Los multiplicadores de héroe específicos de asedio y defensa de ciudad solo aplican en la casilla que ocupa la ciudad (`BuildingGrid::city_covers_tile`).
- Contra jugador, un defensor con tantas tropas como tu ataque, o menos, cuesta lo mínimo (0.2). Con 7.5 veces tus tropas o más, cuesta 7.5 veces más (1.5).
- `tropas_efectivas = tropas_ataque × fuerza_ataque_héroe × ataque_cartas / (fuerza_defensa_héroe × defensa_cartas)`. **Impenetrable Terrain** aumenta 50% la defensa global del jugador: baja las tropas efectivas del atacante y multiplica por 1.5 sus pérdidas por casilla capturada. No depende del alcance de torres.

## 3. Lo que cuesta en tropas (cuánto dura el ataque)

Esto no cambia la velocidad del tick, pero decide cuánto dura el burst.

- **Atacante contra jugador**: `attack_cost_enemy (2.0) × clamp(tropas_defensor / tropas_ataque, 0.6, 2.0) × (1 + 0.21 × densidad)`. La densidad son las tropas del defensor por casilla (`defender_army_loss_multiplier`). Un territorio chico y lleno de tropas sale caro por casilla.
- **Defensor**: pierde su densidad (tropas ÷ casillas) por cada casilla tomada.
- **Neutral**: `attack_cost_neutral (1.0)` por casilla, con modificadores de terreno.

## 4. El frente sin duplicados

Desde el commit `5f7e3806` (2026-11-29) cada casilla está en la cola una sola vez. Se guarda la de mejor prioridad (`deduplicate_frontier` y `merge_frontiers` en `intent/combat.rs`; `index_pending_frontier` y `push_pending_tile` en `combat_tiles.rs`).

Antes, una casilla tocada por 2 o 3 casillas tuyas entraba 2 o 3 veces e inflaba el frente unas 2 veces. Quitar duplicados mejoró el rendimiento, pero bajó la velocidad a la mitad sin tocar ninguna variable. Por eso los factores de frente subieron.

OpenFront sí deja duplicados en la cola, pero su velocidad sale de un conteo aparte de casillas únicas (`borderSize`). Además le suma de 0 a 5 casillas al azar cada tick. Nosotros no sumamos ese azar; en su lugar usamos el frente mínimo.

## 5. Remate de jugadores chicos

Si el defensor tiene pocas casillas y un ataque lo toca, se elimina de golpe (`finishing_tile_threshold`, `FinishingForce`).

- Umbral: 8 casillas al inicio, sube en línea recta hasta `FINISHING_TILES_MAX` = 80 a los 5 minutos.
- No aplica entre aliados ni compañeros de equipo (`can_finish_attack_pair`).

Es la herramienta contra los jugadores escurridizos que sobreviven con muy poco.

## 6. Dirección (click del ataque)

Cada casilla de la cola tiene una prioridad; menor se toma primero (`calc_priority` en `execution/mod.rs`):

- `(azar 0–7 + 10) × (4 − 2 × vecinos_tuyos + terreno) + tick × 4`. Prefiere casillas que ya rodeas y terreno llano.
- Torres del defensor (`defense_grid.priority_bonus`).
- `directional_bias`: si hiciste click, castiga las casillas fuera de la dirección del click (`DIRECTIONAL_ATTACK_WEIGHT = 64`) y la distancia al punto del tap (`DIRECTIONAL_DIST_STEP = 3`, tope `DIRECTIONAL_DIST_MAX = 96`, con piso para clicks lejanos). Cada nuevo click con objetivo reinicia la ola direccional al tick actual.

Cambia **cuáles** casillas se toman primero, nunca **cuántas**. Con un frente ancho, todo el presupuesto se gasta primero en la zona del click, así que un frente ancho empuja la punta más rápido.

## Ejemplos con los valores actuales

100k tropas en el ataque, game_speed 0.12, tick de 100 ms:

- tope por tropas: 4 × 100^0.60 × 0.12 ≈ **7.6** por tick; con Mechanized Advance ≈ **10.3**
- multiplicador de tropas ≈ 1.09

| Objetivo | Presupuesto antes del tope | Después | Costo | Casillas por tick |
|---|---|---|---|---|
| Tribu de 150 casillas, 10 de contacto (frente mínimo 25) | 25 × 0.5 × 6 × 1.09 × 0.12 ≈ 9.8 → 7.6 | × 2.0 defensor chico = 15.2 | 0.2 × 16.5 = 3.3 | **≈ 4.6** |
| Humano de 5,000 casillas con 1M tropas, 300 de contacto | 300 × 0.5 × 4 × 1.09 × 0.12 ≈ 78 → 7.6 | × 1.0 | 1.5 × 16.5 ≈ 24.8 | **≈ 0.3** |
| Humano de 5,000 casillas con 80k tropas, 300 de contacto | ≈ 78 → 7.6 | × 1.0 | 0.2 × 16.5 = 3.3 | **≈ 2.3** (burst) |
| Neutral, 40 de contacto | 40 × 2.0 × 0.12 = 9.6 → 7.6 | × 6.0 × 1.0 = 45.6 | 5 | **≈ 9.1** |

## Cómo leer una queja de ritmo

1. ¿Es dirección o cantidad? Dirección → sección 6. Cantidad → seguir.
2. ¿Cuánto contacto hay con ese objetivo? Poco → manda el frente. Mucho → manda el tope por tropas.
3. ¿Cuántas tropas tiene el defensor frente al ataque? Eso decide el costo por casilla (sección 2).
4. ¿Qué bonos aplican después del tope? Neutral ×6, endgame, defensor chico, héroes.

No adivinar con una sola pieza: calcular las cuatro con los números de la partida.

## Historial de cambios

- **2026-11-29**: frente sin duplicados (`5f7e3806`). Neutral: bono 3.0 → 6.0 y se quitó el freno de 0.7 al inicio. Factor de frente contra jugador 3.0 → 6.0.
- **2026-11-30**: multiplicador de tropas de 1.5x en 10M → 1.25x en 100M. Factor de frente: tribus 6, naciones y humanos 4. Endgame 1.75x → 1.35x. Frente mínimo 25 contra jugadores. Bono por defensor chico (2.0 → 1.0 entre 200 y 2,000 casillas). Remate máximo 36 → 80 casillas. Exponente del tope por tropas 0.65 → 0.60.
- **2026-12-03**: Gunboat Diplomacy suma ×1.25 al presupuesto de conquista después del tope, contra cualquier objetivo.
- **2026-12-12**: Mechanized Advance sube ×1.35 el tope por tropas antes de calcular el presupuesto; Impenetrable Terrain aumenta ×1.5 la defensa de todo el territorio.
- **2026-12-12**: Gunboat Diplomacy sale de Futuro. Avance mecanizado queda como política de ritmo de conquista.
- **Pendiente**: campamentos militares sobre el frente, antes del tope y con un máximo; siguen apagados hasta balancear lo demás.
