# Deploy • caída e impacto

## Intención y lectura

El jugador local marca un lugar. Un haz vertical recorta una figura con manto. La figura acelera y al tocar el mapa la energía cambia de dirección, se abre sobre el suelo y levanta material. La parte luminosa dura menos que la tierra en suspensión. Mantener visible el centro al final para leer el territorio. Paleta de marfil caliente en el centro, oro en los bordes, arcilla y sombra tostada en la tierra. La silueta es anónima, sin retrato ni textura externa. Los demás jugadores, incluidos los Ghosts controlados por IA, reciben el mismo golpe visual en su hogar resuelto; esa versión no sacude la cámara ni controla el revelado del mapa local.

## Contrato de entrada

En sow-client/src/input/intents.rs, en la misma rama de GameplayIntent::Spawn que reproduce play_deploy, usar el centro solicitado (x + 0.5, y + 0.5). Es feedback local inmediato del tap. El motor puede ajustar el destino. Cuando se conoce el hogar real antes del contacto, el haz y la figura se centran allí. La apertura del territorio usa siempre el hogar resuelto. Se mantienen los filtros de zona, pausa y frecuencia anteriores a esa rama, incluido el límite normal de 10 por 3 segundos en ticks y su excepción de tutorial. Un rechazo en esos filtros deja intacta la caída vigente. Sin mensajes, RNG de simulación, cambios de reglas, esperas ni sonidos nuevos.

En sow-client/src/sim/turn.rs, cada cliente compara los hogares remotos antes y después de cada tick durante Spawning. El primer cambio de has_spawned a true y las recolocaciones posteriores inician el efecto en el hogar confirmado del motor. Así funciona para órdenes de personas y para los spawns y saltos escalonados de Ghosts. El detector no añade campos al protocolo ni cambia el motor; los efectos se descartan si su hogar queda fuera de la vista. Una sola instancia por jugador puede estar activa, con un límite global de 64 y tres pares de roca y sombra por impacto remoto.

## Partitura de un tap

Tiempo real en segundos desde la entrada. D es la duración hasta contacto, 0.28–0.33 s en un tap aislado. T = edad − D. R es el radio de composición en pantalla, acotado para que las piedras sigan siendo visibles lejos y la nube no cubra el mapa de cerca.

| Capa | Ventana | Movimiento y material |
| --- | --- | --- |
| Marca de suelo | inicio a D | Anillo fino y halo cálido. Se contrae hacia los pies mientras aumenta la luz. Sigue el plano del tablero. |
| Columna | inicio hasta T = 0.12 | Haz estrecho con núcleo marfil, envolvente ámbar y hebras finas. Dos escalas de ruido animado rompen la simetría. Al contacto se acorta desde arriba. |
| Figura | caída hasta T = 0.10 | Cabeza, hombros y manto recortados por distancia al contorno. Borde luminoso, centro oscuro y deriva lateral que se anula al llegar. Pies anclados al destino. |
| Estela | acompaña a la figura | Encima de los hombros aumenta la densidad. Filamentos con fase propia fluyen hacia arriba respecto de la caída. |
| Golpe | T = 0 a 0.10 | El núcleo se ensancha y pierde intensidad. Impulso de cámara amortiguado, de pocos píxeles, sin mover la posición persistente. |
| Frente | T = 0 a 0.34 | Anillo irregular de expansión rápida y frenado cuadrático. Borde claro, tierra oscura detrás. |
| Fragmentos | T = 0 a 0.76 | Salida radial con dispersión angular, parábola vertical, giro y dos caras iluminadas. Cada sombra acompaña la componente horizontal y se atenúa con la altura. |
| Polvo | T = 0 a 1.20 | Corona de arcilla en grumos, hueco central, dos octavas de ruido en movimiento. Se ensancha y pierde opacidad más lentamente que el frente. |

## Revelado del territorio y la placa

El territorio local responde al golpe. Durante la caída queda visible la superficie natural con su relieve. El color del jugador nace bajo los pies y recorre las casillas ocupadas. Una cresta de luz cálida toca el contorno y expone su trazo definitivo. La placa sube cuando el centro ya tiene color y las piedras se han separado. Para jugadores remotos, el territorio sincronizado sigue su render normal; el VFX añade el despliegue, y la placa remota entra con el mismo ascenso sincronizado al contacto.

### Reloj compartido

En sow-client/src/sim/turn.rs, apply_intents_with_local_feedback lee el último Spawn local del lote y el home posterior a la aplicación de órdenes. Esta ruta también cubre el despliegue con el tutorial pausado. BlastScene::resolve_deploy compara la casilla solicitada con la caída vigente y descarta respuestas a otros destinos. Dos órdenes idénticas sobre la misma casilla son indistinguibles por coordenadas. Se conserva el reloj del último tap. El resto visual de una caída anterior nunca gobierna el mapa local. Las entradas remotas se inician desde el hogar confirmado y conservan su reloj independiente por jugador.

El instante cero del revelado es el mayor entre el contacto previsto y la recepción del hogar. Todo continúa con el reloj visual aunque el tick de simulación esté detenido.

| Tiempo desde el revelado | Señal visual |
| --- | --- |
| Antes de 0 | Ocultar relleno, patrón, borde y placa locales. El haz mantiene la referencia del tap. |
| 0–100 ms | Arranca el color desde el hogar con aceleración inicial alta. La cresta ámbar recorre la huella. |
| 100–320 ms | Entra la placa con opacidad suave y ascenso desde 9 px CSS por debajo del ancla. En paralelo el frente ilumina el perímetro real según la distancia. |
| 320–360 ms | Texto ya opaco. El radio cubre las esquinas y el margen de suavizado. |
| 360–380 ms | Se asienta el pequeño rebote de la placa. Se desactiva el uniforme de apertura. Las piedras y el polvo siguen sus relojes propios. |

Si la orden se aplica después del golpe, las piedras conservan su trayectoria y el mapa abre en el centro resuelto al recibirlo. Pasados 550 ms desde el golpe sin resolución se retira la máscara y se usa la presentación normal. La espera es exclusivamente visual. No se altera el propietario, la entrada, el cálculo de casillas ni la red. Movimiento reducido o vfx_blasts desactivado muestran territorio y placa de inmediato.

### Territorios presentes al abrir el mapa

Antes de la primera actualización de cada MapRenderer, render/frame/mod.rs obtiene los propietarios de GameMap::owner_states con PLAYER_ID_MASK. Así la visibilidad y el cálculo de fronteras parten del tablero completo, incluso si se reemplazó la primera instantánea o se recreó la superficie. La primera carga descarta los cambios que ya están en esa base para evitar destellos de conquista al entrar. Los siguientes frames vuelven a procesar únicamente los cambios pendientes. El revelado de deploy solo corresponde al jugador local que toca el mapa.

### Relleno, contorno y suavizado

MapGlobals::deploy_reveal en sow-render/src/map_renderer/cpu_prep.rs y Globals en map.wgsl tienen el mismo vec4. XY es el centro en mundo, Z el radio en casillas y W la semilla más uno. W = 0 desactiva el efecto. En la caída Z = 0 mantiene el suelo sin color local. El CPU calcula u = clamp(t / 0.32, 0, 1) y radio = (SPAWN_RADIUS + 2.7) × u × (2 − u). El margen cubre las esquinas, el contorno y la transición suave. El radio se expresa en casillas para seguir la geometría al cambiar el zoom.

El shader considera tanto contour.owner como contour.other. Esto evita que la franja de antialiasing dibuje un contorno fantasma en el lado neutral. Durante la espera sustituye las contribuciones locales por suelo libre. En movimiento, dos ondas con fases derivadas de la semilla perturban la distancia hasta 0.23 casillas. El ancho de transición se adapta al zoom entre 0.24 y 0.54 casillas. territory_fill interpola el terreno iluminado y el color final con su skin antes de mezclar vecinos. El borde local multiplica su cobertura por la misma apertura y recibe una pasada de luz en la cresta de 0.72 casillas. El color de otros jugadores, la línea costera y el tinte de zona de equipo conservan sus rutas.

### Placa y modos de detalle

overlays.rs obtiene deploy_plate_progress para el jugador local y pasa la escena a nameplates.rs para consultar los despliegues remotos activos. La muestra espacial sigue actualizándose mientras espera y omite cada placa en despliegue hasta 100 ms después del contacto. Al entrar, el ancla se desplaza con spring_overshoot amortiguado y vuelve exactamente a su centro. El render conserva su selección normal de placa completa o estrella compacta. TextRenderer::fade_nameplate_since aplica la misma opacidad al intervalo de instancias de esa placa, incluidos texto, contornos, avatar, tropas e insignias. El resto de placas se dibuja con sus propios tiempos.

### Casos para revisión

- Antes del primer tap, comprobar el relleno y el borde de las tribus. Tras la primera expansión, revisar que el núcleo siga pintado y sin un anillo interior neutral.
- Sobre costa, observar la diferencia entre tap y hogar válido. El color debe recortarse por la tierra disponible.
- Al desplegar junto a un rival, comprobar que la franja compartida conserva el color rival y que el anillo inicial no anticipa el perímetro propio.
- Con varios taps en un turno, verificar que solo el destino vigente revela placa y territorio. Repetir en zoom lejano para ver la estrella.
- En una partida multijugador, comprobar el despliegue de otro jugador y de un Ghost dentro de vista, y confirmar que un spawn fuera de vista no añade partículas.
- Comparar con movimiento reducido y con efectos desactivados. En ambos casos el mapa debe ser legible desde la primera actualización.
- Medir el coste del shader en móvil antes de publicar. Las operaciones de distancia y seno quedan restringidas al frente activo del jugador local, sin bucles de jugadores ni texturas nuevas.

## Repetición

Una entrada principal y un resto como máximo. Al repetir antes del contacto, congelar la altura del haz anterior y desvanecerlo en 0.10 s, sin figura, sacudida ni impacto diferido. El nuevo destino tiene su propia marca inmediata y una caída abreviada. Si ya hubo contacto, dejar el polvo y las piedras avanzando durante una salida de 0.22 s. Un tercer tap sustituye el resto más antiguo. Nunca encolar golpes. Tras una ráfaga siempre aterriza el último tap admitido si no se abandona la escena. El reloj absoluto evita integrar pasos perdidos cuando el navegador suspende un frame.

### Casos de corte

| Secuencia | Resultado previsto |
| --- | --- |
| A en 0 ms, B en 90 ms, C en 170 ms | A sale en el segundo tap y desaparece al tercero. De B queda solo el haz hasta 270 ms. C toca tierra entre 330 y 370 ms. |
| A en 0 ms, B en 410 ms | A ya golpeó. El material sale hasta 630 ms. B cae a velocidad normal y golpea entre 690 y 740 ms. |
| Dos taps en el mismo instante | El haz previo tiene apertura cero. Solo la segunda figura se hace visible. |
| Repetición sobre la misma casilla | El centro no se desplaza. Cambian semilla, distribución de piedras, deriva y turbulencia. |
| Nuevo tap justo en D | Se considera aterrizado. Solo la entrada principal puede mover la cámara. |
| Se limpia BlastScene | Se eliminan la caída y el resto. No hay temporizadores externos. |

## Implementación y puntos de ajuste

1. **Entrada y estado.** BlastScene::spawn_deploy en sow-client/src/render/world/blasts/deploy.rs toma una semilla s de alloc_seed, el contador mezclado de los efectos locales. Es reproducible para el mismo orden de eventos visuales. Se conserva durante toda la caída. D = 0.28 + 0.05s o 0.16 + 0.04s al interrumpir, con s como factor adimensional. spawn_remote_deploy usa la misma caída para el hogar confirmado, pero conserva por jugador solo efectos remotos dentro de vista, limita el total a 64 y emite tres pares de fragmentos. DeployFx::pack calcula la edad desde Instant y retira el estado vencido antes de dibujar. La secuencia principal termina antes; el polvo conserva 1.20 s y las piedras 420–760 ms.
2. **Encuadre.** DropFx::pack calcula R = clamp(10 × zoom, 62, 118) × (0.94 + 0.12 × fract(7s)) en píxeles físicos. Entrega R/zoom al renderer. El descarte usa el centro proyectado y margen superior del haz de casi 4R. La posición de las instancias permanece en mundo hasta project_tabletop. En el suelo se aplica board_y_scale. La figura y el haz permanecen verticales en pantalla. Sombra y roca usan idéntica proyección radial para coincidir al aterrizar.
3. **Pipeline.** sow-client/src/render/frame/mod.rs inicia la preparación diferida de BlastRenderer al entrar en Spawning con efectos activados. El primer cuadro visible depende de cuándo termine de compilar el navegador. El lote de suelo queda debajo de edificios y unidades. El aéreo queda encima y debajo de los nombres. La mezcla SrcAlpha / OneMinusSrcAlpha conserva la opacidad del polvo. El halo usa caídas exponenciales locales y color cálido, sin postproceso ni textura. Se conservan las dos salidas de color del shader.
4. **Instancias.** sow-render/src/blast_renderer.rs define los tipos y sow-render/src/shaders/blast.wgsl los interpreta en vs_main y shade_deploy. Cada octágono usa los 18 vértices existentes. No se amplían el uniforme ni el registro de 40 bytes. Para estos cinco tipos, expand_dur lleva D, age_secs la edad, lifetime_secs la opacidad de salida y bound_radius el radio en mundo. El vértice multiplica la opacidad por la envolvente de cada piedra antes de pasarla al fragmento.

| kind | Pase | Campos y forma |
| --- | --- | --- |
| 11 | suelo | outer_radius negativo activa marca quieta. deploy_soil combina marca, onda y nube en un octágono. |
| 12 | aire | deploy_beam estira el octágono de −3.92R a +0.08R en Y, con semiancho 0.49R. |
| 13 | aire | deploy_feet comparte la trayectoria con la estela. deploy_figure calcula el contorno local. |
| 14 | suelo | inner_radius = i/N, outer_radius = i+1. Mancha oscura elíptica, más tenue en el ápice. |
| 15 | aire | Misma pareja de índices que su sombra. Giro local, volumen simulado por un corte diagonal. |

### Movimiento y materiales en WGSL

- **Caída.** u = min(edad/D, 1) con apertura suave de 65 ms. Altura = 2.68R × (1 − u²). La oscilación horizontal tiene amplitud máxima 0.09R y se anula en los extremos. El color del manto pasa a marfil entre −55 y +25 ms. Para dar más peso, ajustar primero D y la curva de deploy_feet, compartida por cabeza de estela y figura.
- **Luz.** El flujo usa ruido de valor a dos frecuencias con pesos 0.65 y 0.35. La fase vertical avanza con la edad y la fase lateral depende de s. El umbral detrás de los pies separa la guía tenue de la estela intensa. Ajustar w para el ancho de las hebras y los exponentes de core y glow para separar núcleo y halo.
- **Frente y polvo.** El frente viaja de 0.14R a 0.88R en 0.34 s. La deriva del polvo tiende a 0.66R y conserva su salida de 1.20 s. El ruido desplaza el borde y aclara los grumos densos. La atenuación exterior evita cortar la nube en la geometría. Ajustar este reloj aparte del frente para mantener la cola del impacto.
- **Piedras.** Cada índice deriva de s y de su ordinal un ángulo con desviación de ±0.15 radianes, duración de 420–760 ms, tamaño de 0.032–0.078R, giro y altura H de 0.18–0.70R. Con v = tiempo de vuelo normalizado, la altura es 4Hv(1−v). El avance horizontal es lineal. La opacidad cae en el último 16 % del vuelo. Sin integración de partículas, colisiones ni lectura de GPU.
- **Sacudida.** DeployFx::shake usa dos oscilaciones con envolvente cuadrática de 100 ms y amplitud vertical inicial de 2.6–3.6 px. El movimiento existente de explosiones tiene prioridad. Se restaura la cámara al terminar el frame.

## Coste y accesibilidad

Calidad baja, media y alta emiten 6, 10 y 16 pares de roca y sombra para el despliegue local. En alta, un impacto local tiene hasta 17 instancias de suelo y 18 de aire. Cada impacto remoto emite cuatro instancias de suelo y cinco de aire, con un máximo de 64 despliegues remotos activos y visibles. Antes del contacto solo hay tres instancias principales. Un resto local jamás contiene figura. Son límites de geometría por diseño, no mediciones de tiempo de GPU. Los lotes comparten el límite de BlastRenderer con otros efectos. Movimiento reducido deja una marca fija hasta 360 ms, sin haz, escombros, sacudida ni resto. Si se desactiva vfx_blasts se conserva el marcador genérico previo.

## Revisión visual para iteraciones

Observar el primer tap en frío, con zoom mínimo y máximo, cerca del borde superior y sobre suelo claro y oscuro. Revisar una ráfaga alternando dos destinos y otra sobre el mismo punto. Buscar que el último golpe se lea, que las sombras sigan las rocas y que la nube permita identificar el territorio. Comparar a 30 y 60 fps con el mismo instante de contacto. En móvil revisar el coste del área transparente del haz y el polvo antes de aumentar partículas. Al modificar tiempos, mantener sincronizados los cortes de Rust, las envolventes WGSL y esta partitura.
