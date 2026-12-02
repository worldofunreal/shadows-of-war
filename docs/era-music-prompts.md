# Música por era — prompts de generación y prototipo de rotación

Fecha: 2026-12-02 (rev. 2: multicultural, 4 por era). Objetivo: varias canciones
por era, loopeadas, con shuffle al cambiar de era (y variación si el jugador
permanece mucho tiempo en la misma era).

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
  gameplay). El theme del menú NO se toca.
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

Rotación = **horizontal re-sequencing** (cambiar de pieza con crossfade), que es
exactamente lo que ya hacen los dos decks del shell. El shuffle recomendado es
un **shuffle bag** por era: barajar el pool, consumir sin repetir hasta agotarlo,
rebarajar evitando que la última track suene de inmediato otra vez.

## Prompts (4 por era, 32 en total)

Todos siguen el template base: misma estructura de cláusulas, ADN minimalista /
tenso / contenido / mezcla seca e íntima / loop-friendly. Lo que cambia por
prompt es la cultura, la instrumentación y la atmósfera. Pensados para el campo
**Style** de Suno v6 con **Instrumental** activado y lyrics vacío.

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

## Prototipo de rotación (loop + shuffle)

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

## Siguiente paso

1. Generar 4 tracks por era con los prompts (Suno v6, Style + Instrumental).
2. Cortar a compases enteros con ffmpeg y exportar `.webm` (Opus).
3. Auditar los 8 tracks fuente existentes como candidatos extra para los pools.
4. Cablear el shuffle bag + crossfade por era en el shell.
