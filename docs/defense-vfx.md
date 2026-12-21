# Defensa • torres y ciudades por Era

Construido completo: las ocho Eras, los tres momentos y el sonido. Código: `sow-client/src/render/world/blasts/defense.rs`, `shade_defense` y `defense_offset` en `sow-render/src/shaders/blast.wgsl`, `renderDefensePcm` en `sow-web/shell/audio/combat_fx.ts`. Mismo motor que `docs/deploy-vfx.md` y `docs/attack-vfx.md`: instancias de `BlastRenderer`, reloj absoluto, partículas analíticas y temas que cambian solo el **qué**. Aquí se define cuándo, dónde y cómo se ve la defensa, y la ficha de cada Era.

## Intención y lectura

Una torre no es un icono: es un perímetro. Al levantarse, su alcance se dibuja una vez sobre tu territorio y se apaga. Cuando un enemigo empuja dentro de ese alcance, la defensa aparece **solo en el tramo del borde donde está el choque**: ahí se levanta la barrera de su Era, el puesto dispara hacia el frente y cada casilla que cae rompe un trozo de barrera. Lejos del choque no se ve nada.

Manda la **Era del edificio que defiende**, no la del jugador: una torre nivel 1 se defiende con empalizada aunque su dueño ya esté en Modern. Mejorar la torre cambia su estilo, así que la mejora se nota en combate.

## Mecánica que se ve (fuentes de verdad)

| Dato | Origen | Uso |
| --- | --- | --- |
| Puestos de defensa | Toda `Tower` terminada, y toda `City` si el dueño tomó la carta Hold the Line (`era_bonus.city_tower_defense`). `DefenseGrid::rebuild_with_policy` en `sow-core/src/building/core.rs` | Quién puede defender |
| Nivel y Era | `Building::active_level()` → `Era::from_index(level − 1)` (`Era::level` documenta 1 Ancient … 8 Future) | Tema visual del puesto |
| Alcance | `tower_range_for_level(level, cfg, líder × Perimeter Doctrine)`, el mismo que el campo de alcance de `overlays.rs` | Radio del perímetro |
| Cobertura | Plena hasta 3/4 del alcance y lineal hasta 0 en el borde (`add_weighted_coverage`) | Intensidad por casilla |
| Efecto en combate | `DefenseGrid::influence(x, y, w, defensor, atacante, seed, cfg)`: `capture_multiplier` (captura más lenta), `priority_bonus` (el frente prefiere esquivar la torre) y `attacker_loss_multiplier` (pérdida extra del atacante; Good Fences la multiplica ×1.45 antes del tope de +50 %) | Fuerza visible de la barrera y del impacto |
| Simulación local | El cliente corre el mismo `engine` en lockstep, así que `engine.defense_grid` está disponible. Solo se lee | Ninguna matemática paralela |
| Choque | `AttackSnapshot::front_cx/cy` (casilla del frente que el objetivo aún tiene) y `dir_x/y` para cada ataque contra un defensor con puestos | Dónde se sostiene la barrera |
| Brechas | `SimSnapshot::dirty_tiles` que pasan del defensor al atacante, leídas en `apply_snapshot_fx` antes de fusionarlas, como `feed_attack_gains` | Dónde se rompe la barrera |
| Levantar | Transiciones de `previous_buildings` en `snapshot_fx.rs`: `Tower` que termina o sube `active_level`, `City` que sube de nivel con Hold the Line, y el momento en que se toma Hold the Line | Activación |

El único acceso nuevo en el dueño canónico es `DefenseGrid::strongest_post(x, y, owner) -> Option<DefensePost>`. Es de solo lectura y recorre las mismas celdas que `weighted_coverage`, quedándose con el puesto de mayor `coverage × defense_weight`. La regla de 3/4 vive en un solo lugar, `tower_coverage`, que usan los dos. Así el cliente sabe qué torre, y qué Era, defiende cada tramo.

Ganchos en el cliente: `BlastScene::feed_defense` en `apply_snapshot_fx` (choques, brechas, Hold the Line y andanadas), `BlastScene::raise_defense` en el recorrido de `previous_buildings` y `take_defense_sound` justo después para el sonido.

Solo es feedback visual: sin RNG de simulación, mensajes, reglas ni cambios de red. Respeta la niebla (`fog_visible`) y `vfx_blasts`.

## Tres momentos

### 1. Levantar

Una torre termina o sube de nivel, o una ciudad pasa a ser puesto.

| t | Capa | Efecto |
| --- | --- | --- |
| 0 | Marca | El símbolo de la Era nace sobre el edificio (ver fichas) y se asienta en 0.3 s |
| 0–0.7 s | Onda de perímetro | Un anillo sale del edificio hasta el alcance con curva suave. Donde cruza **tu propio borde** dentro del alcance, ese tramo se enciende con la barrera de la Era a 40 % y se apaga en 0.5 s. Así ves exactamente qué frontera protege |
| 0.7 s | Asiento | Las partículas de la barrera caen y queda solo el campo de alcance normal si el edificio está seleccionado |

Hold the Line convierte todas tus ciudades a la vez: las ondas salen escalonadas por distancia a la capital, 90 ms entre una y otra, máximo 6 ondas. El resto solo hace la marca.

Solo la ve el dueño y quien tenga el edificio a la vista.

### 2. Sostener (choque)

Cada tick, para cada ataque visible cuyo objetivo tiene puestos:

1. Tomar `front_cx/cy`. Si `influence` en esa casilla da `attacker_loss_multiplier > 1`, hay choque.
2. Fuerza `f = (attacker_loss_multiplier − 1) / 0.5`, de 0 a 1. Puesto y Era con `strongest_post`.
3. Muestrear hasta 8 casillas del borde del defensor alrededor del ancla, perpendiculares a `dir`, a ±6 casillas: el **tramo**. Cada una con su `influence`; las que dan 1 se descartan, así la barrera termina donde termina la cobertura.

| Capa | Cuándo | Efecto |
| --- | --- | --- |
| Barrera | Mientras dura el choque, sobre el tramo | Segmentos de la Era sobre el borde, encarados al atacante. Opacidad `0.35 + 0.65f`. Entran en 120 ms y salen en 300 ms cuando el choque se va |
| Andanada | Con el reloj de las instantáneas, cada cadencia de su Era (`VOLLEYS`, 0.5–1.1 s con semilla) por puesto, si `f > 0.15` | Proyectiles del puesto a casillas del tramo. Número `1 + round(3f)` por calidad baja/media/alta ×1/×2/×3. Vuelo = distancia ÷ velocidad de la Era, entre 0.2 y 1.2 s |
| Impacto | Al llegar cada proyectil | Golpe de la Era sobre el frente atacante, del lado de afuera de la barrera |
| Retraso | Tramos con `f > 0.25` | Las partículas del ataque que nacen a menos de 1.5 casillas de un segmento salen a la mitad de velocidad (`AttackFx::set_walls`): el fuego **choca** contra el muro |

### 3. Ceder (brecha)

Una casilla con cobertura pasa del defensor al atacante:

| Capa | Efecto |
| --- | --- |
| Rotura | El segmento de barrera de esa casilla se rompe en 6/10/14 fragmentos de la Era, con `fleck_path`, vida 0.3–0.9 s con sesgo b². Hasta 3 brechas por choque y snapshot |
| Destello | Impacto grande de la Era (0.55R, 0.45 s) |
| Cámara | 0.5 px solo si el local es el defensor, como máximo una vez cada 0.8 s |

## Partitura compartida (`DefenseLook`)

Igual que `Look` del ataque: cada Era es una constante con un kind por papel. El motor llama a cada papel en el mismo momento para todas las Eras.

| Papel | Campo | Nace |
| --- | --- | --- |
| Papel | kind | Nace | Dónde se define la Era |
| --- | --- | --- | --- |
| Marca | 28 | Levantar, 0.9 s sobre el edificio | `def_mark`: polígono de la Era (triángulo, escudo, almena, estrella, hexágono, cuadrado, disco, hexágono) |
| Barrera | 29 | Choque, un segmento por casilla del tramo; también el destello de Levantar | `def_wall` → `wall_palisade`, `wall_shields`, `wall_merlons`, `wall_bastion`, `wall_trench`, `wall_bunker`, `wall_radar`, `wall_field` |
| Proyectil | 30 | Andanada | `defense_offset` (arco y tamaño por Era) y `def_shot` |
| Impacto | 31 | Llegada del proyectil y brecha | `def_hit`: polvo, humo o rizo hexagonal, con destello y anillo |
| Fragmento | 32 | Brecha | `defense_offset` y `def_shard` |
| Onda | 33 | Levantar, en el suelo hasta el alcance | `def_wave` |

En Rust la cadencia y la velocidad por Era están en `VOLLEYS`; todo lo visual, en el shader. La cámara solo se mueve en la brecha.

Para no gastar 48 kinds, los kinds van **por papel** y la Era viaja en la instancia: `outer_radius = era + 0.99 × fuerza`. El shader hace `def_era` y `def_strength`, y elige paleta (`def_base`, `def_accent`, `def_glow`) y forma. Kinds ocupados: 28–33. Reservados 34–41 para `docs/nuke-vfx.md`, 42–44 para `docs/city-wipe-vfx.md` y 45–51 para `docs/sam-vfx.md`; el siguiente libre es 52.

## Fichas por Era

| Era (nivel) | Barrera | Andanada | Impacto y brecha | Paleta | Escuela de sonido |
| --- | --- | --- | --- | --- | --- |
| Ancient (1) | **Empalizada**: estacas de madera que brotan del borde inclinadas hacia fuera, con antorchas cada 3 | Piedras de honda en arco medio (movimiento de las rocas del deploy) | Polvo de tierra; brecha: astillas café | Madera, ocre, fuego de antorcha | Madera golpeada, piedra contra tierra |
| Classical (2) | **Muro de escudos**: escudos redondos de bronce que se traslapan y brillan al recibir | Lluvia de flechas en arco alto, en grupos | Chispa metálica; brecha: escudos que giran y caen | Bronce, rojo, lino | Bronce (`addCobre`), cuerda de arco |
| Medieval (3) | **Almenas**: merlones de piedra gris que suben del borde | Virotes de ballesta rectos y rápidos; aceite que humea en la brecha | Polvo de piedra; brecha: bloques con `fleck_path` | Piedra, hierro, humo | Piedra, mecanismo de ballesta |
| Renaissance (4) | **Bastión**: terraplén en punta de estrella con gaviones | Cañonazos desde el puesto con humo blanco en la boca | Bola que levanta tierra; brecha: gaviones que se abren | Tierra, latón, pólvora blanca | Pólvora, estampido medio |
| Industrial (5) | **Trinchera**: sacos y alambre de púas que tiembla | Trazadoras de ametralladora en ráfaga, casi rectas | Tierra salpicada; brecha: alambre que salta | Caqui, barro, trazadora amarilla | Tableteo, metal |
| Atomic (6) | **Búnker**: bloques de hormigón y un reflector que barre el tramo | Flak: estallidos en el aire sobre el frente | Destello y humo negro; brecha: hormigón que se agrieta | Hormigón, sodio, negro | Sirena grave, flak |
| Modern (7) | **Defensa activa**: un arco de radar sobre el tramo y láseres designadores rojos | Interceptores rápidos con estela fina que bajan a los objetivos | Destello limpio y blanco; brecha: chispas | Gris, blanco, rojo de designador | Zumbido de radar, ráfaga corta |
| Future (8) | **Campo de fuerza**: paneles hexagonales cian que ondulan donde pegan | Pulsos de luz que viajan en línea recta | Onda en el panel; brecha: el hexágono se fractura en triángulos | Cian, blanco, ribete magenta, aditivo | Energía: zumbido y barrido senoidal |

### Reutilizar antes de crear

- Arcos: `fleck_path` (honda, flechas, cañón, fragmentos).
- Rocas: el movimiento de `BLAST_KIND_DEPLOY_ROCK` (15) para piedras y bloques.
- Humo: `attack_smoke` con paleta clara (pólvora) u oscura (búnker).
- Polvo: `forage_dust` para tierra y piedra.
- Bolas: `fire_puff` para antorchas, fogonazos y flak.
- Destello aditivo: el de `attack_strike`, y la luz 21 con otra paleta.
- Barrera en el borde: segmento orientado por `inner_radius` (ángulo hacia el atacante), del tamaño de la casilla.

## Lectura por lado

| Local | Qué ve |
| --- | --- |
| Defensor | Todo, a intensidad plena. La sacudida de brecha es solo para él |
| Atacante | Todo menos la sacudida. Los impactos caen sobre su frente: entiende por qué va lento |
| Tercero | Solo si está a la vista, con barrera al 50 % y sin andanada |

## Repetición y topes

- Un choque por par atacante-defensor y por ancla. Si el ancla se mueve más de 4 casillas, el tramo se desliza en 300 ms, sin salto (como la cabeza del ataque).
- Hasta 4 choques vivos, 6 puestos disparando y 8 segmentos por tramo.
- Cadencia de andanada por puesto con semilla propia, para que dos torres no disparen al mismo tiempo.
- Pool propio de 64/128/192 instancias temporales por calidad, en anillo. Una ola de Hold the Line nunca supera 6 ondas; las demás ciudades solo hacen la marca y su destello de borde.
- Levantar enciende 10/16/24 casillas de borde por calidad, elegidas por hash para que se repartan.
- Calidad baja: sin onda en el suelo, menos andanadas, destellos y fragmentos, y el shader con ruido de una octava (ver abajo).
- Movimiento reducido: barrera quieta al 60 % sin partículas, sin andanada y sin sacudida. Levantar solo deja la marca.

## Instancias

Mismo registro de 40 bytes. Para 28–34:

| Campo | Uso |
| --- | --- |
| `world_pos` | Casilla del tramo, puesto o punto de impacto |
| `bound_radius` | R del motor del ataque: barrera 0.6R, marca 0.8R, proyectil 0.12R, impacto 0.45–0.55R, fragmento 1R; la onda mide el alcance en mundo |
| `inner_radius` | Ángulo hacia el atacante (barrera, impacto, fragmento) o rumbo del proyectil |
| `outer_radius` | `era + 0.99 × fuerza` |
| `age_secs` | Edad |
| `expand_dur` | Vida (proyectil, impacto, fragmento, onda); en marca y barrera, ±1 marca el movimiento reducido |
| `lifetime_secs` | Opacidad en marca, barrera, impacto y onda; distancia en radios propios para el proyectil; velocidad en R/s para el fragmento |
| `seed` | Semilla propia |

Todo va de pie en pantalla salvo la onda (33), que usa `board_y_scale`. La barrera se dibuja sobre una línea de suelo en `y = 0.45` de su quad y crece desde ella con un rebote de 160 ms.

## Sonido

`AudioCue::Defense` (70) en `app/audio.rs` y `types.ts`. `SfxPlayer::play_defense` empaca la Era en los bits 0–2, el momento en los 3–4 (0 levantar, 1 andanada, 2 brecha) y una variante en los 5–6, con 280 ms entre sonidos. Solo suena si el local es el dueño, el atacante o el defensor. Por instantánea gana el momento más fuerte: brecha, luego levantar, luego andanada.

| Era | Escuela | Síntesis (`renderDefensePcm`) |
| --- | --- | --- |
| Ancient | Madera | Zumbido de honda (`addNoiseSweep`) y dos golpes de piedra en estaca |
| Classical | Bronce | Tres cuerdas de arco y un escudo que suena (`addCobre`) |
| Medieval | Piedra | Cuerda de ballesta y golpe seco de piedra |
| Renaissance | Pólvora | Estampido de cañón (`addSubDrop`) con cola |
| Industrial | Ametralladora | Ráfaga de cinco golpes sobre barro |
| Atomic | Flak | Dos golpes de aire sobre una sirena grave |
| Modern | Radar | Dos chirridos y una ráfaga corta de interceptores |
| Future | Energía | Carga ascendente y un golpe brillante sobre el campo |

Levantar suma una quinta tranquila al gesto de la escuela, así una muralla nueva se lee como buena noticia. La brecha suma escombro y una caída grave.

## Calidad baja

Aplica a todos los VFX del pase de blasts (deploy, ataque y defensa):

- `BlastGlobals::detail` = 0 en Low. `fbm3` baja a una octava y `warp2` se salta el domain warp, así que fuego, humo, polvo, impactos y muros cuestan unas 5 veces menos ruido por fragmento.
- Ataque: chorro de 30/s (antes 45), pool de 96 (antes 140) y como máximo 8 partículas de chorro por frame (12 en media y 16 en alta).
- Defensa: los conteos por calidad de arriba y sin onda en el suelo.
- Deploy ya usaba 6 rocas en Low.

## Revisión visual

- Torre nivel 1 contra un ataque frontal: estacas solo en el tramo cubierto, terminan donde termina la cobertura.
- La misma torre al subir a nivel 8: en el siguiente choque ya es campo de fuerza.
- Frente que esquiva la torre por `priority_bonus`: la barrera se desliza siguiendo el ancla, sin parpadear.
- Ciudad con Hold the Line: ondas escalonadas, después defiende con la Era de su propio nivel.
- Ataque con Fuego contra muralla: las llamas se frenan en el muro y la rotura se lee en cada casilla que cae.
- Medir en móvil antes de subir conteos. Lo primero que se recorta es la cadencia de andanada.
