# Música por era — prompts de generación y prototipo de rotación

Fecha: 2026-12-20 (rev. 3: propuesta de música adaptativa por capas). Objetivo:
varias identidades musicales por era y una mezcla reactiva que evolucione según
el ritmo de la partida, sin perder continuidad ni repetir la misma canción en
cada partida. El diseño adaptativo de abajo es un borrador, todavía no está
implementado.

**Cobertura cultural**: cada era tiene 4 prompts de culturas distintas de esa
época — no solo euro-mediterráneo. Hay nórdico, estepario, mesopotámico, andino,
greco-romano, Han, indio, maya, malí, abasí, japonés, otomano, mogol, Ming, inca,
africano occidental, shona, árabe, tuareg, coreano, levantino y afrofuturista.
Europa aparece como una variante más, no como el default.

## Estado actual

- Las 8 eras están en `sow-core/src/era.rs`: `Ancient, Classical, Medieval,
  Renaissance, Industrial, Atomic, Modern, Future`. Las eras son **personales**
  (suben con el nivel de la capital de cada jugador), así que la música debe
  seguir la era del **jugador local**.
- El reproductor vive en `sow-web/shell/main_menu.shell.ts`: dos decks con
  crossfade (`MenuMusicCrossfade`), assets en streaming desde
  `assets/gameplay/music/` (`shadows-of-war.webm` menú, `circle-of-watchers.webm`
  gameplay). Ahora solo selecciona entre menú y partida; no adapta la música al
  reloj, el ranking o el combate. El theme del menú NO se toca.
- El HUD ya recibe `match_clock_seconds`, supervivencia local, `players` con
  rango, tropas y porcentaje de territorio, además de la era y el estado de
  partida (`sow-web/shell/main_menu.state.ts`). Son señales candidatas para un
  director musical; hay que confirmar sus frecuencias y valores en partida
  antes de implementar reglas. Los eventos puntuales de combate ya pasan por
  el audio procedural, pero no controlan la música.
- Tracks fuente existentes en `/home/bizkit/Music/new hawt shit/` (Circle of
  Watchers, Dune March, Kore Gida, Poetic Vengeance, Steppe's Primal Song,
  Taiko Heartbeat, Takt av Jord, The bird that listens). Pueden auditarse como
  candidatos extra para los pools.

## Hallazgos de la investigación (loops + rotación)

Los tracks generados por IA salen con estructura de canción (intro, desarrollo,
final) y **no loopean solos**. El arreglo es en dos pasos:

1. **Prompt loop-friendly**: tempo exacto ("exactly 66 BPM"), groove estable
   ("steady, no tempo changes"), sin final grande ni fade out. Evitar palabras
   como climax/finale/fade out. Por eso cada prompt de abajo termina con esa
   cláusula añadida al template.
2. **Cortar en línea de compás**: un compás de 4/4 dura `240 / BPM` segundos.
   Saltar la intro (2–4 compases) y cortar un número entero de compases, con el
   mismo acorde al inicio y al final. Ejemplo a 66 BPM: compás = 3.636 s,
   16 compases = 58.18 s.
   `ffmpeg -i track.mp3 -ss <intro_s> -t <compases*240/BPM> -c:a libopus track.webm`
3. **Formato**: Opus en `.webm` (el formato que ya usa el shell). MP3 añade
   padding/silencio del encoder que produce un gap al loopear. En Web Audio,
   `loopStart`/`loopEnd` en segundos; `<audio loop>` con MP3 deja hueco.
4. **Click en la costura**: mover el corte unos ms o aplicar crossfade de 5–10 ms.

La rotación entre canciones completas es **horizontal re-sequencing**: cambiar
de pieza con crossfade. Los dos decks del shell ya cubren ese caso. El shuffle
bag por era sigue sirviendo como protección contra repeticiones; el nuevo diseño
lo complementa con capas y reglas de intensidad, no lo reemplaza como mecanismo
de selección de canciones.

## Diseño adaptativo por capas (borrador de brainstorm)

La idea es que la partida se sienta como una sesión mezclada: el sistema mantiene
una base musical continua y cambia densidad, pulso y color de forma legible. La
aleatoriedad vive dentro de un conjunto preparado de combinaciones compatibles;
no se eligen audios sin restricciones en cada actualización.

### Escala temporal de la partida

Los minutos son ventanas de lectura, no órdenes de cambiar de canción en un
segundo exacto. El juego puede ir más rápido o lento y el estado real de la
partida debe pesar junto con el reloj.

| Ventana inicial | Lectura musical | Unidad de frase propuesta |
| --- | --- | --- |
| 0–3 min | Vulnerabilidad: espacio, poca percusión, tensión contenida. Que la música no anuncie una victoria o derrota demasiado pronto. | Motivos de 4 compases (~14 s a 70 BPM) y capas de 8 compases (~27 s). |
| 3–5 min | Aparece el primer panorama: introducir un pulso o motivo más definido, manteniendo opciones de remontada. | Rotar detalle cada 4–8 compases; conservar la armonía base. |
| 5–10 min | Mid game: el ranking ya dibuja fuerzas, pero puede cambiar. El pulso puede ser más estable y las frases más reconocibles. | Frases de 16 compases (~55 s a 70 BPM); variar cada 1–2 frases. |
| 10+ min | Late game: sostener una narrativa larga con cambios graduales y espacio para giros. | Arcos de 32–64 compases (~1:50–3:39 a 70 BPM), con microcapas de 4–8 compases. |

La duración exacta sale del tempo y el número de compases: `segundos = compases ×
4 × 60 / BPM` en 4/4. Por eso conviene preparar ciclos de 4, 8 y 16 compases,
no exigir que todas las piezas duren exactamente 15, 30 o 60 segundos. A 70 BPM
resultan ~13.7, ~27.4 y ~54.9 segundos; a 64 BPM, ~15, ~30 y ~60 segundos.

### Capas musicales y reglas de compatibilidad

Una combinación inicial puede usar estas funciones; no tienen que sonar todas a
la vez:

| Capa | Función | Uso sugerido |
| --- | --- | --- |
| Base armónica | Dron, bajo sostenido o textura que fija tono y color. | Casi continua; cambia con el pool de era o con un arco musical. |
| Pulso | Ostinato acústico, bajo pulsado o secuencia suave. | Entra cuando empieza a tomar forma el mapa; no hace falta que sea batería. |
| Firma cultural | Motivo breve de un instrumento o gesto melódico concreto. | Variantes por era/cultura, con cooldown para no convertirlo en un loop molesto. |
| Actividad bélica | Percusión, golpes o tensión rítmica. | Sube con conflictos cercanos o actividad intensa, no solo por llegar a cierto minuto. |
| Acento | Stinger corto o golpe procedural. | Para eventos excepcionales; no debe reiniciar ni tapar la música sostenida. |

Los loops que se superponen necesitan compartir BPM, métrica, centro tonal o una
escala común y puntos de inicio alineados al compás. Dos canciones completas
generadas por separado no garantizan eso: sumarlas directamente puede producir
desfase, choques armónicos y una mezcla turbia. Las piezas largas de ACE sirven
para encontrar identidad y material temático; después hay que extraer frases
compatibles o crear stems que compartan una guía de tempo, tonalidad y forma.
Cada cultura debe nombrarse de forma específica en el prompt; evitar un “tribal”
genérico como sustituto de identidad histórica.

### Cómo puede reaccionar el director musical

Separar tres ejes evita que “más minutos” signifique siempre “más fuerte”:

- **Fase**: early / mid / late, estimada desde `match_clock_seconds` y revisada
  contra la duración real típica de cada modo.
- **Presión**: señales de amenaza o combate, como estar vivo, diferencia de
  rango/territorio y eventos recientes. El rango no debe causar por sí solo un
  crescendo de derrota o una fanfarria de líder.
- **Movimiento**: cambios recientes en territorio, tropas, eliminaciones,
  ataques u otros eventos relevantes. Usar tendencias cortas y no una foto
  aislada para que el arreglo no oscile con cada actualización del HUD.

Reglas iniciales para probar:

1. Evaluar cambios musicales una vez por frase (4 u 8 compases), no por frame.
2. Aplicar histéresis y cooldown: después de subir o bajar una capa, mantenerla
   al menos 20–40 s salvo un evento excepcional. Los estados de combate pueden
   entrar pronto y salir gradualmente.
3. Cuantizar entradas y salidas al siguiente compás; para capas sostenidas,
   probar crossfades de 1–2 compases. Evitar colas de reverb largas: la mezcla
   buscada es cercana y clara.
4. Barajar combinaciones compatibles con semilla por partida, cooldown por
   motivo y una bolsa que evita repetir la misma variante inmediatamente.
5. Reservar cabeza para SFX y voz. Como primer balance de mezcla, probar base a
   0 dB relativo, pulso entre −6 y −3 dB, motivo entre −4 y 0 dB, y percusión
   entre −9 y −3 dB; ajustar por material real y duckear solo lo necesario.

### Patrones de arreglo para escuchar

Estos son comportamientos posibles del arreglo, no presets cerrados. Ayudan a
que “procedural” signifique variación con intención y no una mezcla que cambia
sin motivo.

| Patrón | Capas | Disparo y duración | Sensación buscada |
| --- | --- | --- | --- |
| Mapa abierto | Base + un motivo escaso | Desde inicio; el motivo rota cada 2–4 frases. | Exposición y lectura; deja aire a SFX y decisiones. |
| Horizonte emergente | Base + pulso discreto | Tendencia creciente de actividad/territorio; entra en el siguiente bloque de 8 compases y queda al menos una frase. | El mapa empieza a moverse, sin declarar un ganador. |
| Frente activo | Base + pulso + percusión corta | Evento de combate/ataque, con permanencia máxima inicial de 1–2 frases antes de reevaluar. | Urgencia táctica que puede bajar sin cortar toda la pieza. |
| Cambio de balance | Mantener base; cambiar motivo o acento | Cambio sostenido de posición o una eliminación importante; transición de 1 frase. | Hace legible que la situación se movió sin fanfarria automática de líder. |
| Pulso tardío | Arco de 32–64 compases + microcapas variables | Late game; el arco cambia despacio y los overlays pueden entrar/salir cada 4–8 compases. | Escala y continuidad, con espacio para una remontada. |

Una manera simple de calcular la intensidad objetivo es mezclar una **base por
fase**, una **tendencia de partida** y una **actividad reciente**. El reloj
controla la escala y la densidad máxima; los cambios en territorio/tropas y los
eventos de combate mueven la mezcla dentro de ese rango. La posición local puede
inclinar qué motivos se seleccionan, pero nunca fuerza por sí sola un crescendo
de derrota ni una fanfarria de victoria. Como primera ventana de tendencia,
comparar dos lecturas separadas por ~20–30 s y aplicar el resultado solo al
siguiente compás/frase permitido.

### Reproductor y plan de prototipo

El shell actual usa dos `HTMLAudioElement` para cruzar canciones completas. No
ofrece por sí mismo arranque sample-accurate de varios stems. Para capas
sincronizadas, el prototipo debería programar los stems sobre un único
`AudioContext`/reloj de compás y controlar cada stem con su propio `GainNode`.
El crossfade de dos decks sigue siendo apropiado al cambiar de arreglo, era o
centro tonal. Mantener los ajustes globales de música, mute y pausa existentes.

1. **Prueba de identidad**: escuchar los cuatro temas largos de culturas/eras
   distintas y marcar motivos, timbres y frases utilizables; no publicar esos
   renders como loops finales todavía.
2. **Prueba de frase**: sacar para cada identidad versiones de 4, 8 y 16
   compases; comparar 15/30/60 s y confirmar costuras, tempo y tono.
3. **Prueba de mezcla**: empezar con 2 capas (base + pulso), sumar un motivo y
   después actividad bélica. Primero validar sincronía y legibilidad, luego
   añadir variación aleatoria.
4. **Prueba de director**: reproducir transiciones con señales grabadas de una
   partida corta y larga. Revisar que la música no salte al cambiar ranking, que
   el regreso de calma no sea brusco y que un loop no fatigue.

Los valores de tiempos, cooldowns y ganancia son puntos de partida para
brainstorming, no balance final. La primera decisión de diseño que conviene
tomar con escucha es si las piezas cortas deben sostener la identidad por sí
solas o si la identidad debe venir de un motivo recurrente repartido por capas.

## Prompts (4 por era, 32 en total)

Todos siguen el template base: misma estructura de cláusulas, ADN minimalista /
tenso / contenido / mezcla seca e íntima / loop-friendly. Lo que cambia por
prompt es la cultura, la instrumentación y la atmósfera. Pensados para el campo
**Style** de Suno v6 con **Instrumental** activado y lyrics vacío. Son material
de partida histórico: para ACE Music conviene reescribirlos con el formato y
controles de Contrapunto, no asumir que el prompt se interpreta igual.

### Ancient

**A — Nórdico (template base, 66 BPM):**

> Minimalist neo-folk strategy-game soundtrack; instrumental, with a low throat-like drone texture; slow hypnotic pulse, tense and restrained; raw close-miked wood and hide, dry intimate mix; bowed tagelharpa leads a stark low melody over deep shamanic frame drums with restrained irregular accents and tense sustained acoustic strings, subtle shifting layers, ancient warfare atmosphere, seamless loop-friendly ending with no dramatic climax, exactly 66 BPM, steady, no tempo changes, no fade out

**B — Estepario / escita (70 BPM):**

> Minimalist steppe-nomad strategy-game soundtrack; instrumental, with a low khoomei throat-drone texture; slow hypnotic pulse, tense and restrained; raw close-miked bone and hide, dry intimate mix; horsehair fiddle leads a stark low melody over deep shamanic frame drums with restrained irregular accents and tense sustained jaw-harp drones, subtle shifting layers, scythian horse-lords warfare atmosphere, seamless loop-friendly ending with no dramatic climax, exactly 70 BPM, steady, no tempo changes, no fade out

**C — Mesopotámico / sumerio (64 BPM):**

> Minimalist ancient-Mesopotamian strategy-game soundtrack; instrumental, with a low reed-drone texture; slow hypnotic pulse, tense and restrained; raw close-miked wood and gut, dry intimate mix; bull-headed lyre leads a stark low melody over deep lilissu frame drums with restrained irregular accents and tense sustained double-pipe reeds, subtle shifting layers, ziggurat-and-city-state warfare atmosphere, seamless loop-friendly ending with no dramatic climax, exactly 64 BPM, steady, no tempo changes, no fade out

**D — Andino / Chavín (68 BPM):**

> Minimalist ancient-Andean strategy-game soundtrack; instrumental, with a low conch-shell drone texture; slow hypnotic pulse, tense and restrained; raw close-miked bone and hide, dry intimate mix; bone quena flute leads a stark low melody over deep hide bombo drums with restrained irregular accents and tense sustained siku panpipes, subtle shifting layers, highland temple-and-terrace warfare atmosphere, seamless loop-friendly ending with no dramatic climax, exactly 68 BPM, steady, no tempo changes, no fade out

### Classical

**A — Greco-romano (70 BPM):**

> Minimalist ancient-Mediterranean strategy-game soundtrack; instrumental, with a low sustained reed-drone texture; slow hypnotic pulse, tense and restrained; raw close-miked wood and bronze, dry intimate mix; aulos double-reed leads a stark modal melody over deep tapan frame drums with restrained irregular accents and tense sustained plucked kithara strings, subtle shifting layers, bronze-age empire warfare atmosphere, seamless loop-friendly ending with no dramatic climax, exactly 70 BPM, steady, no tempo changes, no fade out

**B — China Han (66 BPM):**

> Minimalist Han-dynasty strategy-game soundtrack; instrumental, with a low sheng mouth-organ drone texture; slow hypnotic pulse, tense and restrained; raw close-miked silk and stone, dry intimate mix; guqin leads a stark low melody over deep low drums with restrained irregular accents and tense sustained paixiao panpipes and bianqing stone chimes, subtle shifting layers, silk-road frontier warfare atmosphere, seamless loop-friendly ending with no dramatic climax, exactly 66 BPM, steady, no tempo changes, no fade out

**C — India Gupta (72 BPM):**

> Minimalist ancient-Indian strategy-game soundtrack; instrumental, with a low tanpura-like drone texture; slow hypnotic pulse, tense and restrained; raw close-miked gut and gourd, dry intimate mix; fretted veena leads a stark low melody over deep mridangam drums with restrained irregular accents and tense sustained bansuri flute, subtle shifting layers, gupta empire-and-elephant warfare atmosphere, seamless loop-friendly ending with no dramatic climax, exactly 72 BPM, steady, no tempo changes, no fade out

**D — Maya (68 BPM):**

> Minimalist ancient-Mesoamerican strategy-game soundtrack; instrumental, with a low ocarina drone texture; slow hypnotic pulse, tense and restrained; raw close-miked clay and wood, dry intimate mix; clay flute leads a stark low melody over deep huehuetl drums with restrained irregular accents and tense sustained teponaztli slit-drum tones, subtle shifting layers, jungle-city-state warfare atmosphere, seamless loop-friendly ending with no dramatic climax, exactly 68 BPM, steady, no tempo changes, no fade out

### Medieval

**A — Malí / griot (74 BPM):**

> Minimalist West-African griot strategy-game soundtrack; instrumental, with a low ngoni drone texture; slow hypnotic pulse, tense and restrained; raw close-miked wood and hide, dry intimate mix; kora leads a stark low melody over deep dunun drums with restrained irregular talking-drum accents and tense sustained balafon resonance, subtle shifting layers, mali-empire cavalry warfare atmosphere, seamless loop-friendly ending with no dramatic climax, exactly 74 BPM, steady, no tempo changes, no fade out

**B — Abasí / Baghdad (70 BPM):**

> Minimalist Abbasid strategy-game soundtrack; instrumental, with a low ney breath-drone texture; slow hypnotic pulse, tense and restrained; raw close-miked wood and gut, dry intimate mix; oud leads a stark low maqam melody over deep daf frame drums with restrained irregular accents and tense sustained qanun strings, subtle shifting layers, golden-age caliphate intrigue-and-war atmosphere, seamless loop-friendly ending with no dramatic climax, exactly 70 BPM, steady, no tempo changes, no fade out

**C — Japón Heian / gagaku (62 BPM):**

> Minimalist gagaku-inspired strategy-game soundtrack; instrumental, with a low sho mouth-organ drone texture; slow hypnotic pulse, tense and restrained; raw close-miked bamboo and silk, dry intimate mix; hichiriki leads a stark low melody over deep kakko drums with restrained irregular accents and tense sustained ryuteki flute and biwa, subtle shifting layers, heian court-and-campaign atmosphere, seamless loop-friendly ending with no dramatic climax, exactly 62 BPM, steady, no tempo changes, no fade out

**D — Nórdico / vikingo (68 BPM):**

> Minimalist Norse strategy-game soundtrack; instrumental, with a low bowed-harp drone texture; slow hypnotic pulse, tense and restrained; raw close-miked wood and hide, dry intimate mix; bowed tagelharpa leads a stark low melody over deep shamanic frame drums with restrained irregular accents and tense sustained willow-flute drones, subtle shifting layers, longship-raiding warfare atmosphere, seamless loop-friendly ending with no dramatic climax, exactly 68 BPM, steady, no tempo changes, no fade out

### Renaissance

**A — Otomano (76 BPM):**

> Minimalist Ottoman strategy-game soundtrack; instrumental, with a low ney breath-drone texture; slow hypnotic pulse, tense and restrained; raw close-miked wood and skin, dry intimate mix; tanbur leads a stark low maqam melody over deep kudum kettle drums with restrained irregular bendir accents and tense sustained kemence strings, subtle shifting layers, crescent-and-siege warfare atmosphere, seamless loop-friendly ending with no dramatic climax, exactly 76 BPM, steady, no tempo changes, no fade out

**B — Mogol / dhrupad (72 BPM):**

> Minimalist Mughal strategy-game soundtrack; instrumental, with a low tanpura drone texture; slow hypnotic pulse, tense and restrained; raw close-miked gut and gourd, dry intimate mix; rudra veena leads a stark low dhrupad melody over deep pakhawaj drums with restrained irregular accents and tense sustained sarangi strings, subtle shifting layers, akbar-court-and-conquest atmosphere, seamless loop-friendly ending with no dramatic climax, exactly 72 BPM, steady, no tempo changes, no fade out

**C — China Ming (78 BPM):**

> Minimalist Ming-dynasty strategy-game soundtrack; instrumental, with a low sheng drone texture; slow hypnotic pulse, tense and restrained; raw close-miked silk and bamboo, dry intimate mix; guzheng leads a stark low melody over deep low drums with restrained irregular accents and tense sustained dizi flute and pipa tremolo, subtle shifting layers, forbidden-city intrigue-and-wall warfare atmosphere, seamless loop-friendly ending with no dramatic climax, exactly 78 BPM, steady, no tempo changes, no fade out

**D — Inca (74 BPM):**

> Minimalist Inca strategy-game soundtrack; instrumental, with a low pututu conch drone texture; slow hypnotic pulse, tense and restrained; raw close-miked bone and hide, dry intimate mix; quena flute leads a stark low melody over deep bombo drums with restrained irregular accents and tense sustained siku panpipes, subtle shifting layers, andean terrace-empire warfare atmosphere, seamless loop-friendly ending with no dramatic climax, exactly 74 BPM, steady, no tempo changes, no fade out

### Industrial

**A — África occidental / reinos (80 BPM):**

> Minimalist West-African strategy-game soundtrack; instrumental, with a low balafon drone texture; slow hypnotic pulse, tense and restrained; raw close-miked wood and hide, dry intimate mix; ngoni leads a stark low melody over deep dunun drums with restrained irregular talking-drum accents and tense sustained balafon resonance, subtle shifting layers, ashanti-and-zulu resistance warfare atmosphere, seamless loop-friendly ending with no dramatic climax, exactly 80 BPM, steady, no tempo changes, no fade out

**B — Japón Meiji (82 BPM):**

> Minimalist Meiji strategy-game soundtrack; instrumental, with a low shakuhachi breath-drone texture; slow hypnotic pulse, tense and restrained; raw close-miked bamboo and silk, dry intimate mix; shamisen leads a stark low melody over deep taiko drums with restrained irregular accents and tense sustained shakuhachi, subtle shifting layers, modernization-and-steel warfare atmosphere, seamless loop-friendly ending with no dramatic climax, exactly 82 BPM, steady, no tempo changes, no fade out

**C — India / era colonial (78 BPM):**

> Minimalist Indian strategy-game soundtrack; instrumental, with a low tanpura drone texture; slow hypnotic pulse, tense and restrained; raw close-miked gut and wood, dry intimate mix; sarangi leads a stark low melody over deep tabla drums with restrained irregular accents and tense sustained sitar sympathetic strings, subtle shifting layers, raj-era tension-and-mutiny atmosphere, seamless loop-friendly ending with no dramatic climax, exactly 78 BPM, steady, no tempo changes, no fade out

**D — Industrial-folk europeo (80 BPM):**

> Minimalist industrial-folk strategy-game soundtrack; instrumental, with a low factory-hum drone texture; slow hypnotic pulse, tense and restrained; raw close-miked iron and wood, dry intimate mix; bowed double bass leads a stark low melody over deep anvil-and-hide drums with restrained irregular accents and tense sustained accordion drones, subtle shifting layers, coal-and-steel total-war atmosphere, seamless loop-friendly ending with no dramatic climax, exactly 80 BPM, steady, no tempo changes, no fade out

### Atomic

**A — Guerra fría euroamericana (74 BPM):**

> Minimalist cold-war strategy-game soundtrack; instrumental, with a low eerie sine-like drone texture; slow hypnotic pulse, tense and restrained; raw close-miked wire and skin, dry intimate mix; tremolo violin leads a stark low melody over deep muted kettle drums with restrained irregular accents and tense sustained theremin-like tones, subtle shifting layers, atomic dread-under-calm atmosphere, seamless loop-friendly ending with no dramatic climax, exactly 74 BPM, steady, no tempo changes, no fade out

**B — Shona / mbira (76 BPM):**

> Minimalist Shona strategy-game soundtrack; instrumental, with a low mbira drone texture; slow hypnotic pulse, tense and restrained; raw close-miked metal and gourd, dry intimate mix; mbira dzavadzimu leads a stark low interlocking melody over deep ngoma drums with restrained irregular hosho rattle accents and tense sustained wordless vocal drones, subtle shifting layers, chimurenga liberation-war atmosphere, seamless loop-friendly ending with no dramatic climax, exactly 76 BPM, steady, no tempo changes, no fade out

**C — Árabe / orquestal (72 BPM):**

> Minimalist mid-century Arab strategy-game soundtrack; instrumental, with a low oud drone texture; slow hypnotic pulse, tense and restrained; raw close-miked gut and skin, dry intimate mix; qanun leads a stark low maqam melody over deep riq frame drums with restrained irregular accents and tense sustained orchestral strings and ney, subtle shifting layers, non-aligned intrigue-and-revolution atmosphere, seamless loop-friendly ending with no dramatic climax, exactly 72 BPM, steady, no tempo changes, no fade out

**D — Andino / nueva canción (78 BPM):**

> Minimalist Andean strategy-game soundtrack; instrumental, with a low quena breath-drone texture; slow hypnotic pulse, tense and restrained; raw close-miked wood and hide, dry intimate mix; charango leads a stark low melody over deep bombo leguero drums with restrained irregular accents and tense sustained siku panpipes, subtle shifting layers, nueva-cancion protest-and-cordillera atmosphere, seamless loop-friendly ending with no dramatic climax, exactly 78 BPM, steady, no tempo changes, no fade out

### Modern

**A — Tensión euroamericana (84 BPM):**

> Minimalist modern-tension strategy-game soundtrack; instrumental, with a low muted bass-drone texture; slow hypnotic pulse, tense and restrained; raw close-miked metal and skin, dry intimate mix; muted electric bass leads a stark low melody over deep dry taiko-like drums with restrained irregular accents and tense sustained dissonant strings, subtle shifting layers, perpetual surveillance-war atmosphere, seamless loop-friendly ending with no dramatic climax, exactly 84 BPM, steady, no tempo changes, no fade out

**B — Tuareg / desert blues (86 BPM):**

> Minimalist Tuareg desert-blues strategy-game soundtrack; instrumental, with a low dry guitar drone texture; slow hypnotic pulse, tense and restrained; raw close-miked wire and skin, dry intimate mix; dry electric guitar leads a stark low assouf melody over deep tinde drums with restrained irregular handclap accents and tense sustained low vocal drones, subtle shifting layers, sahara patrol-and-rebellion atmosphere, seamless loop-friendly ending with no dramatic climax, exactly 86 BPM, steady, no tempo changes, no fade out

**C — Corea / sanjo (82 BPM):**

> Minimalist Korean strategy-game soundtrack; instrumental, with a low daegeum drone texture; slow hypnotic pulse, tense and restrained; raw close-miked silk and bamboo, dry intimate mix; gayageum leads a stark low sanjo melody over deep janggu drums with restrained irregular accents and tense sustained daegeum flute, subtle shifting layers, divided-peninsula standoff atmosphere, seamless loop-friendly ending with no dramatic climax, exactly 82 BPM, steady, no tempo changes, no fade out

**D — Levantino / electroacústico (88 BPM):**

> Minimalist electro-acoustic Levantine strategy-game soundtrack; instrumental, with a low microtonal synth drone texture; slow hypnotic pulse, tense and restrained; raw close-miked wire and skin, dry intimate mix; oud leads a stark low maqam melody over deep dry frame drums with restrained irregular electronic ticks and tense sustained ney-like microtonal tones, subtle shifting layers, levant drone-age standoff atmosphere, seamless loop-friendly ending with no dramatic climax, exactly 88 BPM, steady, no tempo changes, no fade out

### Future

**A — Dark ambient (78 BPM):**

> Minimalist dark-ambient sci-fi strategy-game soundtrack; instrumental, with a deep sub-bass drone texture; slow hypnotic pulse, tense and restrained; raw close-miked metal and glass, dry intimate mix; bowed metallic strings lead a stark low melody over deep synthetic pulse drums with restrained irregular accents and tense sustained glassy pads, subtle shifting layers, post-human cold-war atmosphere, seamless loop-friendly ending with no dramatic climax, exactly 78 BPM, steady, no tempo changes, no fade out

**B — Afrofuturista (80 BPM):**

> Minimalist Afrofuturist strategy-game soundtrack; instrumental, with a deep sub-bass drone texture; slow hypnotic pulse, tense and restrained; raw close-miked metal and gourd, dry intimate mix; granular kora leads a stark low melody over deep polyrhythmic machine pulses with restrained irregular accents and tense sustained processed mbira tones, subtle shifting layers, orbital Lagos standoff atmosphere, seamless loop-friendly ending with no dramatic climax, exactly 80 BPM, steady, no tempo changes, no fade out

**C — Asia oriental granular (76 BPM):**

> Minimalist East-Asian futurist strategy-game soundtrack; instrumental, with a deep granular breath-drone texture; slow hypnotic pulse, tense and restrained; raw close-miked bamboo and wire, dry intimate mix; processed shakuhachi leads a stark low melody over deep soft machine pulses with restrained irregular accents and tense sustained granular gayageum tones, subtle shifting layers, pacific-rim post-human atmosphere, seamless loop-friendly ending with no dramatic climax, exactly 76 BPM, steady, no tempo changes, no fade out

**D — Estepario futurista (72 BPM):**

> Minimalist steppe-futurist strategy-game soundtrack; instrumental, with a deep granular throat-drone texture; slow hypnotic pulse, tense and restrained; raw close-miked metal and hide, dry intimate mix; processed horsehair fiddle leads a stark low melody over deep soft machine pulses with restrained irregular accents and tense sustained glassy overtone tones, subtle shifting layers, orbital steppe cold-war atmosphere, seamless loop-friendly ending with no dramatic climax, exactly 72 BPM, steady, no tempo changes, no fade out

## Rotación de canciones completas (baseline)

Este es el baseline de resecuenciación entre canciones completas. La propuesta
adaptativa de arriba lo amplía con stems sincronizados; no hace falta desechar
este mecanismo para los cambios de era o los cruces entre arreglos.

- **Assets**: `assets/gameplay/music/era/<era-key>-<n>.webm`, con `<era-key>`
  igual a `Era::key()` (`ancient`, `classical`, … `future`) y `<n>` 1–4. Opus,
  cortado a compases enteros según la fórmula de arriba.
- **Disparo**: la era del jugador local (su capital). Al cambiar de era,
  crossfade al pool de la nueva era usando los dos decks que ya existen en
  `main_menu.shell.ts`.
- **Shuffle bag por era**: barajar el pool de 4 al entrar, consumir sin repetir;
  al agotarse, rebarajar evitando repetir de inmediato la última track.
- **Permanencia larga en una era**: cada track loopea; tras N loops (p. ej. 3–4,
  configurable) crossfade a la siguiente track del bag de la misma era. Así hay
  variación sin depender del cambio de era.
- **Menú intacto**: el theme `shadows-of-war.webm` no se toca; esto es solo
  gameplay, igual que Circle of Watchers.

## Siguientes pasos de diseño

1. Elegir con escucha 2–3 identidades que aguanten repetición; ajustar el set
   de prompts y el tempo al carácter de cada una.
2. Para cada identidad, probar frases de 4, 8 y 16 compases, confirmar BPM,
   centro tonal y costuras; después decidir si hace falta escribir o generar
   stems compatibles.
3. Prototipar una mezcla de base + pulso antes de sumar más capas y reglas.
4. Confirmar la frecuencia y semántica de las señales del HUD en partidas
   reales antes de fijar thresholds de presión, ranking o actividad.
5. Auditar los 8 tracks fuente existentes como posibles canciones completas
   para pools, sin mezclarlos como stems hasta validar su compatibilidad.
