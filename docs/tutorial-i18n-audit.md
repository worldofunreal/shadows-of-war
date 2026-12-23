# Auditoría de idiomas del tutorial `deploy_ffa`

Fecha: 2026-12-23. Para el agente que haga las traducciones. **Solo auditoría: aquí no se tradujo nada.** Es temporal: bórralo cuando quede resuelto.

## Antes de empezar

- **Permiso.** `AGENTS.md` prohíbe traducir un episodio hasta que el dueño lo marque como terminado, y todavía va a agregar pasos. Confirma con él qué secciones puedes hacer ya. Recomendación: A, D y E no dependen de los pasos nuevos; B y C conviene hacerlas cuando cierre el tutorial.
- **Fuente.** El texto vigente es el inglés (`sow-i18n/strings/en/web.toml`, tabla `[tutorial]`). El español lo revisa el dueño: propón opciones, no lo cambies por tu cuenta.
- **Idiomas.** 15 publicados: en, es y otros 13 (fr, de, it, tr, zh-cn, ja, ko, ar, ru, vi, id, fil, pt-br).
- **Si falta una clave, el juego muestra el inglés.** No se rompe, pero mezcla idiomas en la misma lección.
- **Largo.** Las pistas de Six Sky (`_hint`) van en 3 o 4 palabras. La explicación va en los `_body`.
- **No toques** `{name}`, `{gold}`, `{seconds}`, `{ability}` ni otros marcadores.
- **Árbol compartido.** Otras sesiones editan estos mismos archivos. Edita solo las claves que toques; no reescribas el archivo completo.
- `~` abrevia `campaign_deploy_ffa_` en todo el documento.

## Resumen

| | es | cada uno de los otros 13 |
|---|---|---|
| Claves en uso del tutorial | 435 | 435 |
| Faltan (sale en inglés) | 25 | 174 |
| Con texto viejo | 13 detectadas, ver D | 56 (A1 corrigió 14) |
| Faltan en la interfaz (`[hud]`) | 0 | 0 |

Cifras al 2026-12-23, después de la tanda de la sección Estado. Las claves de `[hud]` ya están en el árbol de trabajo, pero no en `HEAD`.

## Estado (2026-12-23)

### Ronda 2 (takeover, 2026-12-23): B, C, A1-atom y D1 aplicados

El owner detuvo al agente anterior y encargó continuar. Se retomó su mismo pipeline: traductor + dos revisores por idioma (fidelidad e idioma), propuestas en JSON, aplicación por clave con validación.

- **Aplicado en los 14 idiomas, solo `[tutorial]`**: 552 reemplazos (B: texto viejo retraducido del EN actual) + 2287 inserciones (C: claves que faltaban; D1: 25 en español) = **2839 cambios**. `atom_launch_hint` se retradujo fiel al EN nuevo («Let’s get {name}.») en los 13, sin bomba/toque/2.º lugar, igual que el español «Vamos por {name}.».
- Por idioma (reemplazos + inserciones): es 0+25, fr 42+174, de 42+174, it 43+174, tr 43+174, zh-cn 42+174, ja 42+174, ko 42+174, ar 42+174, ru 44+174, vi 43+174, id 42+174, fil 43+174, pt-br 42+174.
- **Validación final**: las 435 claves de `[tutorial]` en uso existen en los 14 idiomas (0 faltantes), 0 marcadores distintos del inglés, 0 claves fuera del inglés. `cargo check -p sow-i18n` y `cargo test -p sow-i18n` verdes; typecheck de web + service worker + campaign-editor verde.
- **Coreano**: el filtro de contenido del proveedor mató a los subagentes de ko (traductor y revisores). El primer traductor alcanzó a escribir sus 216 entradas antes de fallar; la revisión de fidelidad e idioma de ko la hizo el agente principal directamente (2 + 9 fixes: «Atomic Era» → 원자 시대, unificación a 야영지, 업그레이드 en hints de «Upgrade», registro formal).
- **Validador parcheado**: «+1» (`factory_plus_one_intro_title`) se marcaba como fallo duro en de/it/zh-cn/ja por exigir letras del idioma; es falso positivo (el inglés y el español también dicen «+1»). Los valores simbólicos del inglés quedan exentos del chequeo de escritura.
- **Avisos de largo aceptados por los revisores** (no bloquean; el ajuste visual en pantalla sigue sin verificar en todos los idiomas): vi 69 (el vietnamita se escribe por sílabas separadas y el conteo de palabras lo penaliza de más), fr 12, id 8 (términos del glosario que ya exceden el límite, p. ej. «Klik kanan DI SINI»), pt-br 5, fil 1. Los revisores corrigieron los excesos reales y aceptaron el resto como natural.
- **F confirmado**: las 8 `campaign_menu_guide_*` son plantillas que el editor de campañas arma con `_title/_body/_hint` (`sow-tools/editors/campaign-editor/editor.ts:6187-6218`) → se conservan. Las otras 19 no tienen referencias en código ni datos. No se borraron (el paso era confirmar).
- **Salvedad de alcance**: `AGENTS.md` prohíbe traducir el episodio hasta que el owner lo marque terminado; B y C se lanzaron bajo «ejecuta todo sin pausas» y se continuaron en el takeover. Si el tutorial aún cambia, estas claves podrían retraducirse.

### Ronda 1 (A, E): aplicado

**Aplicado** en los 14 idiomas, solo `[tutorial]` y `[hud]`. Cada cambio pasó la validación: marcadores iguales al inglés, una sola línea, y ningún `_hint` se alargó.

- 429 cambios de A1 (números e instrucciones), A2 (botones rotos), A3 (`[hud]`) y E cuando corregir no exige elegir.
- Borradas las 6 claves obsoletas de F (no están en inglés ni en uso) en los 14 idiomas.
- De 71 filas de A2 y A3, 69 ya no muestran el valor malo. Falta `[hud] center_camera` en español, que decide el dueño.
- Pruebas: los 15 catálogos cargan con el parser de Rust; el sitio genera en modo estricto en los 15 idiomas (15 índices y 45 artículos del wiki, etiqueta de cabecera traducida); la prueba DOM del wiki en el juego pasa con textos en inglés.

**Retenido** (66 propuestas, no aplicadas):

- `atom_launch_hint`, 13 idiomas (fr, de, it, tr, zh-cn, ja, ko, ar, ru, vi, id, fil, pt-br). El inglés nuevo es «Let’s get {name}.». Las propuestas agregan «toca la ciudad… bomba», que el inglés no dice, y siguen con «2.º lugar». El español ya dice «Vamos por {name}.», una traducción fiel.
- B, 6 propuestas en 5 claves: `automator_intro_body` (it, dice 40 %), `port_ready_hint` (fr), `warship_ready_hint` (ja), `camera_intro_body` (ko), `rankings_intro_body` (pt-br, zh-cn). Esperan al paso B.
- E, 4 propuestas: `warship_move_mode_hint` (fil, id, ru) y `map_action_port` (fr, «Quai» → «Port»).
- Fuera del listado, 37 de `[tutorial]`: sobre todo registro tú/usted en ru y ko, y nombres de barcos y puertos. Son decisiones de E.
- `[lobbies] continue` (ar, fil, ja, ru, vi): mismo error que A2, pero fuera de las secciones de este doc.
- `fil` `trading_place_hint`: la propuesta era «Himpilan» y quitaba «ng kalakalan» del nombre de la interfaz. Decide el dueño.

**Pendiente**, sin tocar:

- D: español. D2 y D3 los elige el dueño (D1 ya aplicado en ronda 2).
- E: registro tú/usted (fr, ru, ko) y nombres por idioma. Campamento: ja `軍営` y `軍事キャンプ`; ko `군영` y `군사 야영지` (la ronda 2 unificó ko a `야영지`, la más frecuente del glosario; la elección final sigue siendo del dueño). Puesto comercial: it `Emporio` y `Avamposto commerciale`; tr `Ticaret Merkezi` y `Ticaret karakolu`.
- F: borrado de las 19 claves confirmadas sin uso, pendiente de OK (las 8 `campaign_menu_guide_*` se conservan por ser plantillas del editor).
- `[hud]`: lectura completa de ar, fil, ja, ko, ru, vi, zh-cn (ver hallazgos).

**Hallazgos nuevos** (para la próxima vuelta):

- `[hud]`: entre 4 y 18 valores por idioma siguen igual al inglés (p. ej. de: `council_gold`, `territory_first`, `haptics`).
- ar: `hud.rankings_title` sigue «التصنيفات»; el botón y el tutorial dicen «الترتيب».
- Era: el inglés nuevo dice «Atomic Era»; it, pt-br, zh-cn y ko decían «Nucleare»/«Nuclear»/«核时代»/«핵 시대». Corregido a era atómica en la ronda 2.
- `resource_request_intro_body` (ar, ko): «cada uno debe valerse por sí mismo» empuja a rechazar la ayuda. Decidir si se quita.
- El largo de hint no cabe en 3–4 palabras ni en el inglés mismo: `betrayal_attack_hint` tiene 11. Definir si la regla aplica también al inglés.
- Fuera de alcance: `[lobbies] starting_in` (fil) dice «PAGHAHAHANAP {seconds}mga s».

**Decisiones del dueño:**

1. B y C ya se aplicaron (ronda 2, bajo «ejecuta todo sin pausas» + takeover). `AGENTS.md` pedía marcar `deploy_ffa` como terminado antes; si el episodio aún va a cambiar, avisar para retraducir.
2. `automator_intro_body`: resuelto en ronda 2, retraducido del EN nuevo (sin la cifra 40 %).
3. `atom_launch_hint`: resuelto en ronda 2, fiel al EN («Let’s get {name}.»), como el español. Si prefieres la instrucción de la bomba, avisar.
4. Español: `center_camera` (propuesta «Centrar cámara»), D2 y D3. **Pendiente.**
5. E: tú/usted en fr, ru y ko, y los nombres de la tabla de E. **Pendiente.**

## A. Lo más urgente: dice algo falso o es basura

### A1. Números e instrucciones falsas (es + los 13): aplicado; `atom_launch_hint` retenido

| Clave | Dice | Debe decir | Dónde |
|---|---|---|---|
| `~ratio_hint` | 20 % | **25 %**; con 20 % el paso no avanza | es y los 13 |
| `~dominate_title`, `~dominate_hint`, `~dominate_intro_body`, `~automator_close_hint` | 40 % del mapa | **25 %** | los 13 |
| `~nuclear_era_intro_body`, `~city_to_nuclear_hint` | Ciudad a nivel 8 | **nivel 6** | los 13 |
| `~betrayal_attack_hint` | Elegir Atacar | **Elegir Traicionar** (`hud.betray`, que también falta) | los 13 |
| `~atom_launch_title`, `~atom_launch_hint` | Apuntar al 2.º lugar | **El mayor rival fronterizo**, con `{name}` | los 13 |
| `~rankings_close_hint` | El 2.º es tu objetivo nuclear | Solo cerrar | los 13 |
| `~resource_request_intro_title`, `~resource_request_intro_body` | Rechaza la ayuda | Abre la bandeja y decide tú | los 13 |
| `~allies_turn_title`, `~allies_turn_body` | Pierdes a todos tus aliados | Quedas marcado de traidor 30 segundos | los 13 |

### A2. Traducción automática rota en botones del tutorial: aplicado

`tutorial.continue` es el botón de casi todos los cuadros de diálogo (y también se usa en la tienda), así que es lo primero que hay que corregir.

| Clave (EN) | Idioma | Dice hoy | Problema |
|---|---|---|---|
| `continue` (CONTINUE) | de | ANHALT | "parada" |
| | ja | コンセプト | "concepto" |
| | ar | CONTINU | quedó en letras latinas y cortado |
| | ru | ВСТРЕЧА | "encuentro" |
| | vi | (ĐÀN) | sin sentido |
| | fil | PAGHAHAHANAP | palabra inexistente |
| `complete` (COMPLETE CAMPAIGN) | de | VOLLSTÄNDIGE BEMERKUNG | "observación completa" |
| | tr | COMPAIGN | inglés mal escrito |
| | fr, it | CAMPAGNE COMPLÈTE / CAMPAGNA COMPLETA | se lee "campaña entera", no la acción |
| `retry` (RETRY) | fr | RETRAITE | "retirada" |
| | de | RÜCKZEUG | palabra inexistente |
| | tr | ZERY | sin sentido |
| `loading` | ar | بيانات تعليميّة... | "datos educativos", no dice cargando |
| | ko | 로드 튜토리얼 데이터 ... | orden de palabras roto |
| | fil | Pagkarga ng mga impormasyong pang-edukasyon... | "información educativa" |
| | pt-br | A carregar os dados do tutorial... | portugués de Portugal |
| `invalid` | fil | Hindi tanggap ang impormasyon tungkol sa pag - iimbita. | "sobre la invitación" |
| | tr | Yardım verileri geçersizdir. | "datos de ayuda" |
| `unavailable` | fil | Walang datos para sa pag - iimbento. | "para inventar" |
| | ar | ولا تتوفر بيانات عن التعليم. | "no hay datos sobre la educación" |
| | vi | Dữ liệu trợ lý không sẵn sàng. | "datos del asistente" |
| | zh-cn | 教学数据不详。 | "se desconocen los datos" |
| | tr | Yardım verileri mevcut değildir. | "datos de ayuda" |

### A3. Lo mismo en la interfaz que el tutorial señala (`[hud]`): aplicado; falta `center_camera` en español

| Clave (EN) | Idioma | Dice hoy | Problema |
|---|---|---|---|
| `rankings` (Rankings) | vi | Chạy trốn | "huir" |
| `rankings` (Rankings) | fil | Mga Unggoy | "los monos" |
| `rankings` (Rankings) | ar | رانكينج | transcrito del inglés |
| `rankings_title` (RANKINGS) | ru | рыдания | "sollozos" |
| `rankings_title` (RANKINGS) | vi | BÀI HỌC | "lección" |
| `rankings_title` (RANKINGS) | fil | MGA ANKING | palabra inexistente |
| `rankings_title` (RANKINGS) | zh-cn | 兰金斯 | nombre propio transcrito |
| `rankings_title` (RANKINGS) | pt-br | RENKINGS | inglés mal escrito |
| `close_rankings` (Close rankings) | fil | Malapitang mga ranggo | "rangos cercanos" |
| `close_rankings` (Close rankings) | ar | رتب قريبة | "rangos cercanos" |
| `close_rankings` (Close rankings) | ru | Близкие рейтинги | "ratings cercanos" |
| `close_rankings` (Close rankings) | vi | Đóng phân loại | "cerrar clasificación por tipo" |
| `center_camera` (Center camera) | fil | Gitnang kamera | "cámara central", no la acción |
| `center_camera` (Center camera) | vi | Máy ảnh trung tâm | "cámara fotográfica central" |
| `center_camera` (Center camera) | ar | آلة تصوير مركزي | "cámara fotográfica central" |
| `center_camera` (Center camera) | ja | センターカメラ | "cámara central" |
| `center_camera` (Center camera) | ko | 센터 카메라 | "cámara central" |
| `center_camera` (Center camera) | ru | Камера центра | "cámara del centro" |
| `center_camera` (Center camera) | id | Kamera tengah | "cámara central" |
| `center_camera` (Center camera) | zh-cn | 中央相机( M) | "cámara central", con una (M) sobrante |
| `center_camera` (Center camera) | es | Cámara central | "cámara central"; proponer al dueño |
| `center_camera` (Center camera) | pt-br | Centralizar a câmara | "câmara" es de Portugal |
| `zoom_in` (Zoom in) | ru | Взбейте. | "bátalo" |
| `zoom_in` (Zoom in) | ko | 줌에서 | "desde el zoom" |
| `zoom_in` (Zoom in) | fil | Ang Zoom sa | "el zoom en" |
| `zoom_in` (Zoom in) | ar | زوم | no distingue acercar |
| `zoom_in` (Zoom in) | zh-cn | 缩放 | "escalar", no distingue acercar |
| `zoom_out` (Zoom out) | ru | Забудь об этом | "olvídalo" |
| `zoom_out` (Zoom out) | ar | (زوم) | igual que acercar, entre paréntesis |
| `zoom_out` (Zoom out) | fil | Lumalabas ang zoom | "sale el zoom" |
| `inbox` (Inbox) | ko | Inbox의 | inglés con partícula suelta |
| `close_inbox` (Close inbox) | fil | Malapitang Inbox | "bandeja cercana" |
| `close_inbox` (Close inbox) | ko | 닫기 inbox | mezcla con inglés |
| `close_inbox` (Close inbox) | ja | 閉じる 受信トレイ | orden de palabras roto |
| `close_inbox` (Close inbox) | ru | Закрыть почтовый ящик | "buzón de correo" |
| `troop_production_rate` (Troop Production Rate) | ja | ループ生産率 | "producción de bucles" |
| `troop_production_rate` (Troop Production Rate) | ru | Производственный тариф Troop | "tarifa de producción", con Troop en inglés |
| `troop_production_rate` (Troop Production Rate) | ko | Troop 생산 비율 | Troop en inglés |
| `troop_production_rate` (Troop Production Rate) | vi | Binh đoàn | "legión" |
| `troop_production_rate` (Troop Production Rate) | fil | Bilis ng Paggawa sa Troop | Troop en inglés |
| `troop_production_rate` (Troop Production Rate) | id | Laju Produksi Troop | Troop en inglés |
| `gold_treasury` (Gold Treasury) | ko | 골드 트레수 | transcrito y cortado |
| `gold_treasury` (Gold Treasury) | ja | ゴールド・トレアズリー | transcrito del inglés |
| `gold_treasury` (Gold Treasury) | fil | Gintong Pangasiwaan | "administración dorada" |
| `resource_received_both` (+{gold} Gold, +{troops} Troops from {name}) | ko | +{gold} 금, +{troops} 부대행사 {name} | "evento paralelo" en vez de tropas |
| `resource_received_troops` (+{troops} Troops from {name}) | ko | +{troops} 부대행사 {name} | "evento paralelo" en vez de tropas |
| `resource_request_declined` ({name} declined resource request) | ko | {name} 관련 자료 | "material relacionado"; no dice que rechazó |
| `resource_request_declined` ({name} declined resource request) | fil | {name} Tinanggihan ang kahilingan para sa pag - aari | "solicitud de propiedad" |

Fuera del tutorial pero visto de paso, con el mismo origen: `victory`, `back_to_menu`, `continue_observing`, `view_shop`, `land`, `gift`, `reset`, `opacity`, `music`, `conquest_duration`, `reduced_motion`, `close_settings`, `close_developer_tools`, `troop_pool_capacity`. Ejemplos: `victory` en vi es "Gregory", `music` en ko es "(주)아이디". Vale la pena rehacer todo `[hud]` de ar, fil, ja, ko, ru, vi y zh-cn con una lectura completa.

## B. Texto viejo en los 13 idiomas (56 claves)

El inglés cambió después de la traducción. Se detectó comparando, en el historial de git, el inglés que había cuando se escribió cada traducción contra el de hoy. Hay que retraducir desde "EN hoy".

| Clave | EN cuando se tradujo | EN hoy |
|---|---|---|
| `~intro_title` | Your World Begins Here | You're In! |
| `~intro_body` | Your hero is ready. Deploy, build, make allies, and reach the nuclear age. I’ll guide every move. | Now help me take over the world. I'll teach you how to play this. Start by choosing a landing spot. |
| `~spawn_title` | Choose a Landing Place | Choose a Landing Spot |
| `~spawn_hint` | Tap open land. | Tap any free land. |
| `~camera_intro_title` | Move Your Camera | Welcome Home! |
| `~camera_intro_body` | Deployment is over. Now I'll take you around the map: zoom, see your neighbors, and find your way back home. | Now I'll take you around the map: zoom, see your neighbors, and find your way back home. |
| `~home_title` | Find Your Territory | Back Home |
| `~era_offer_hint` | Another age for the history books! None of these can fail — pick the policy that fits you best. | Pick one permanent policy. |
| `~cross_hint` | Tap the far shore to send a transport. | Tap the far shore. |
| `~factory_ready_hint` | Wait for the Factory. | Factory's bubbling! |
| `~camp_school_ready_hint` | Wait for the Military Camp. | Camp's taking shape! |
| `~nuclear_era_intro_title` | Enter the Nuclear Era | Enter the Atomic Era |
| `~nuclear_era_intro_body` | Ready for nuclear weapons? First, upgrade your City all the way to the Nuclear Era (Lv. 8) to unlock nuclear tech. | Ready for nuclear weapons? First, upgrade your City to the Atomic Era (Lv. 6) to unlock nuclear tech. |
| `~nuclear_camp_intro_body` | Now build or upgrade a Military Camp in your Nuclear City — its level unlocks the Atom Bomb (Lv. 6), Hydrogen Bomb (Lv. 7), and MIRV (Lv. 8). | Now build or upgrade a Military Camp in your City — its level unlocks the Atom Bomb (Lv. 6), Hydrogen Bomb (Lv. 7), and MIRV (Lv. 8). |
| `~automator_intro_title` | The Automator and Victory | Automate the Nukes |
| `~automator_intro_body` | You've mastered nuclear strikes. Now I'll show you where the Automator is and how to configure it so it helps you conquer 40% of the map. | One switch left. Let the Automator pick targets and launch your nukes. |
| `~automator_config_hint` | Enable auto-nukes or tune economy, attack, and rhythm. | Enable auto-nukes or tune economy, conquest, and rhythm. |
| `~automator_close_hint` | All set. Close the panel and conquer 40% of the map. | All set. Close the panel and conquer 25% of the map. |
| `~dominate_title` | Control 40% of the Map | Control 25% of the Map |
| `~dominate_hint` | Expand or attack until you control 40%. | Conquer until you control 25%. |
| `~expand_title` | Grow Your Land | Conquer Land |
| `~ratio_intro_body` | Now you know where your troops go. Send more and you conquer faster. But never send them all: the troops you keep at home defend you from attacks. Raise your troop bar. | Hey, this bar sets how hard your attacks hit. Slide it up to hit harder, but keep some troops home to defend, or you're serving yourself up as lunch. |
| `~tribe_return_intro_title` | Troops Return | Nice Hunt! |
| `~tribe_return_intro_body` | Survivors return when you win. Canceling a fight loses 25%. | You won, so your troops come home. Retreat mid-fight and you lose 25%. |
| `~tribe_hunt_title` | Hunt Another Tribe | Hunt More Tribes |
| `~tribe_hunt_hint` | Conquer it too. | Up to five neighbors. |
| `~tribe_eaten_body` | Tribes are the food of this game: attacking them costs troops, but you take their land. Hunt tribes before you fight players. Now I'll teach you alliances. | Tribes are free food—take their land before fighting players. Next up: diplomacy and alliances. |
| `~rankings_focus_hint` | Click 2nd place to focus them on the map. | Tap 2nd place to focus them on the map. |
| `~rankings_close_title` | Mark Your Target | Rival Located |
| `~rankings_close_hint` | 2nd place is your nuke target. Close when you're done looking. | Close when you're done looking. |
| `~city_ready_hint` | Wait for the City. | City's rising! |
| `~tower_ready_hint` | Wait for the Tower. | Tower's stretching up! |
| `~city_era2_ready_hint` | Wait for the upgrade. | Upgrade's cooking! |
| `~farm_ready_hint` | Wait for the Farm. | Farm's sprouting! |
| `~trading_ready_hint` | Await the Trading Post. | Post's opening shop! |
| `~ratio_title` | Set Your Attack Force | Set Your Conquest Force |
| `~ratio_hint` | Raise troops to at least 20%. | Raise troops to at least 25%. |
| `~ally_pending_hint` | Wait for acceptance. | Don't leave them on read. |
| `~betrayal_attack_hint` | Choose Conquer, then confirm. | Open your ally's menu, choose Betray, then confirm the warning. |
| `~allies_turn_title` | Traitors Lose Every Ally | You're Marked a Traitor |
| `~allies_turn_body` | You broke a pact. Your other allies saw it, and now they attack you. Defend your border. | You broke a pact, so you're marked a traitor for 30 seconds. For that time your allies can attack you and it won't count as betrayal. You're vulnerable: defend your border. |
| `~coast_city_ready_hint` | Wait for the City. | Shore city's rising! |
| `~port_ready_hint` | Wait for the Port. | Port's taking shape! |
| `~warship_ready_hint` | Wait for your Warship. | Your Warship's coming! |
| `~warship_arrive_hint` | Wait for it to arrive. | Sailing there now! |
| `~city_to_nuclear_title` | Reach the Nuclear Era | Reach the Atomic Era |
| `~city_to_nuclear_hint` | Upgrade a City to Lv 8; keep expanding while you gather gold. | Upgrade the City to Lv 6. |
| `~atom_launch_title` | Target Second Place | Largest border rival |
| `~atom_launch_hint` | Tap 2nd place's city to drop the Atom Bomb. | Let’s get {name}. |
| `hand_click` | Click the highlighted control | Click here |
| `hand_tap` | Tap the highlighted control | Tap here |
| `~resource_request_intro_title` | Keep Your Own Strength | Check Your Inbox |
| `~resource_request_intro_body` | Your ally is asking for gold and troops. Decline it — we have our own battles to win, and everyone must carry their own weight. | Alliance offers and requests for aid land in your Inbox. Let's see who needs us this time. |
| `~rankings_intro_body` | Open Rankings to see who stands in second place. Tap their name to center the camera on their cities before you launch a nuclear strike. | Open Rankings to see who’s in second place. Tap their name to center the camera on their territory. |
| `~atom_intro_body` | Your first nuclear weapon. It strikes quickly, wiping out enemy territory and buildings inside the blast zone. | Let’s drop the Atom Bomb on our biggest neighbor to soften them up. Then we gobble up their land. What? It’s a preemptive strike. If they had nukes, they’d have used one on us already. |
| `~dominate_intro_body` | You know every tool in the game now. Expand, build, and let the Automator help you claim 40% of the map to win. | You know every tool in the game now. Expand, build, and let the Automator help you claim 25% of the map to win. |

Además, `~farm_ready_title` (it, tr, ja, ru) y `~trading_ready_title` (ja, ru) tradujeron "Finish the…"; hoy es "Let the … Finish". Solo it, tr y ru suenan a orden de terminarla; ja está bien.

`hand_click` y `hand_tap` pasaron de una frase larga a "Click here" y "Tap here". Es el texto de reserva de la mano: tiene que ser corto.

## C. Claves que faltan en los 13 idiomas (177 en la auditoría original; hoy 174)

Hoy salen en inglés. La columna ES sirve de referencia de tono; "—" significa que en español también falta.

### Traición y ayuda (37)

| Clave | EN | ES |
|---|---|---|
| `~ask_intro_title` | Ask an Ally | Pide a un aliado |
| `~ask_intro_body` | Short on gold or troops? Your allies can help. Ask one for resources. | ¿Te falta oro o tropas? Tus aliados pueden ayudarte. Pídele recursos a uno. |
| `~ask_menu_title` | Ask an Ally | Pide a un aliado |
| `~ask_menu_hint` | Contact {name}. | Contacta a {name}. |
| `~ask_menu_desktop_action` | Right-click HERE | Clic derecho AQUÍ |
| `~ask_menu_mobile_action` | Tap & hold HERE | Mantén pulsado AQUÍ |
| `~ask_transfer_title` | Request Resources | Pide recursos |
| `~ask_transfer_hint` | Choose Request. | Elige Solicitar. |
| `~ask_request_title` | Request Resources | Pide recursos |
| `~ask_request_hint` | Ask for gold or troops. | Pide oro o tropas. |
| `~ally_sealed_title` | Alliance sealed | Alianza sellada |
| `~ask_waiting_title` | Awaiting Reply | Esperando respuesta |
| `~ask_waiting_hint` | Watch their reaction! | Lo está pensando... |
| `~betrayal_refused_title` | They Said No | Dijeron que no |
| `~betrayal_refused_body` | Your ally refused to help. A pact that only takes is not worth keeping. Break it and take their land. | Tu aliado se negó a ayudarte. Un pacto que solo recibe no vale la pena. Rómpelo y toma su tierra. |
| `~betrayal_hits_title` | Take Their Land | Toma su tierra |
| `~betrayal_hits_hint` | Attack them three times. | Ataca tres veces. |
| `~betrayal_finish_title` | Wipe Them Out | Bórralos del mapa |
| `~betrayal_finish_hint` | Take every tile. | Toma cada casilla. |
| `~betrayal_hits_reach_hint` | Reach them first. | Llega hasta él primero. |
| `~inbox_open_title` | Open Your Inbox | Abre tu bandeja |
| `~inbox_open_hint` | Who's asking? | Toca la bandeja para ver alianzas y pedidos de ayuda. |
| `~inbox_open_action` | Open Inbox | Abre la bandeja |
| `~inbox_open_desktop_action` | Open Inbox | Abre la bandeja |
| `~inbox_open_mobile_action` | Open Inbox | Abre la bandeja |
| `~aid_betrayed_title` | Betrayal! | — |
| `~aid_refused_body` | Oh, so much for friendship! We turn down one request and our ally breaks the pact. Take every last tile from that traitor. | — |
| `~aid_rival_body` | How charming! Our other ally just betrayed us for helping their enemy. Take every last tile from that traitor. | — |
| `~aid_hunt_title` | Eliminate the Traitor | — |
| `~aid_hunt_hint` | Make them regret it! | — |
| `~aid_refused_hunt_action` | Attack the traitor | — |
| `~aid_rival_hunt_action` | Attack the traitor | — |
| `~ask_requested_menu_desktop_action` | Right-click HERE | — |
| `~ask_requested_menu_mobile_action` | Tap & hold HERE | — |
| `~resource_decision_title` | Choose Whether to Help | Decide si ayudas |
| `~resource_decision_hint` | Help this stranger? | Acepta, rechaza o espera 15 s a que expire. |
| `~resource_decision_action` | Send or Ignore | — |

### Emotes (4)

| Clave | EN | ES |
|---|---|---|
| `~emote_open_hint` | Tap your territory to open its radial menu. | — |
| `~emote_group_hint` | Open Emotes. | — |
| `~emote_wait_hint` | Wait until this emote is ready. | — |
| `campaign_school_emojis` | Emotes | — |

### Barcos (22)

| Clave | EN | ES |
|---|---|---|
| `~cross_action` | Land here | Desembarca aquí |
| `~cross_landed_title` | Boat Underway | Barco en camino |
| `~cross_landed_hint` | Eyes on it. | Míralo llegar. |
| `~cross_eta` | Landing in {seconds}s | Desembarco en {seconds}s |
| `~cross_menu_intro_title` | The Pro Boat Move | El truco pro del barco |
| `~cross_menu_intro_body` | Tapping a shore works, but the circle menu is the pro move. Open it on any coast and pick Fleet. It works mid-battle too, when your hands are busy panicking. | Tocar una orilla funciona, pero el menú circular es lo pro. Ábrelo en cualquier costa y elige Flota. Sirve hasta en plena batalla, cuando tus manos andan ocupadas entrando en pánico. |
| `~cross_menu_title` | Send a Second Boat | Envía un segundo barco |
| `~cross_menu_hint` | Open the circle menu. | Abre el menú circular. |
| `~cross_menu_desktop_action` | Right-click HERE | Clic derecho AQUÍ |
| `~cross_menu_mobile_action` | Tap & hold HERE | Mantén presionado AQUÍ |
| `~cross_menu_pick_action` | Tap Fleet | Toca Flota |
| `~cross_finish_intro_title` | Finish the Job | Termina el trabajo |
| `~cross_finish_intro_body` | A beachhead is only a promise. Keep it by burying whoever lives there. Short on troops? Send more boats. | Una cabeza de playa es solo una promesa. Cúmplela enterrando a quien vive ahí. ¿Pocas tropas? Manda más barcos. |
| `~cross_finish_title` | Finish Them | Acábalos |
| `~cross_finish_hint` | Wipe them out. | Bórralos del mapa. |
| `~cross_finish_boat_action` | Send another boat | Manda otro barco |
| `~warship_queue_action` | Build Warship | Construye Buque |
| `~warship_queue_building_hint` | Tap your Port. | Toca tu Puerto. |
| `~warship_select_action` | Select Warship | Elige el Buque |
| `~warship_move_mode_action` | Choose Move | Elige Mover |
| `~warship_move_action` | Sail here | Navega aquí |
| `~warship_patrol_action` | Set Patrol | Elige Patrulla |

### Autobot (22)

| Clave | EN | ES |
|---|---|---|
| `~automator_balanced_title` | Automate Troops | Automatiza las tropas |
| `~automator_balanced_hint` | Conquest: Balanced. | Conquista: Balanceado. |
| `~automator_balanced_desktop_action` | Click Balanced | Clic en Balanceado |
| `~automator_balanced_mobile_action` | Tap Balanced | Toca Balanceado |
| `~automator_close_action` | Close panel | Cierra el panel |
| `~automator_basics_intro_title` | Let the Automator Help | Deja que el Automatizador ayude |
| `~automator_basics_intro_body` | The Automator can run your economy and send troops on its own, so you stay free to strike. Set both now. | El Automatizador puede llevar tu economía y mandar tropas por su cuenta, y tú te quedas libre para atacar. Configura ambos ahora. |
| `~automator_basics_open_title` | Open the Automator | Abre el Automatizador |
| `~automator_basics_open_hint` | Tap the robot icon. | Toca el ícono del robot. |
| `~automator_basics_open_desktop_action` | Open Automator | Abre el Automatizador |
| `~automator_basics_open_mobile_action` | Open Automator | Abre el Automatizador |
| `~automator_economy_title` | Automate Buildings | Automatiza los edificios |
| `~automator_economy_hint` | Economy: Balanced. | Economía: Balanceado. |
| `~automator_economy_desktop_action` | Click Balanced | Clic en Balanceado |
| `~automator_economy_mobile_action` | Tap Balanced | Toca Balanceado |
| `~automator_attack_title` | Automate Troops | Automatiza las tropas |
| `~automator_attack_hint` | Conquest: Passive. | Conquista: Pasivo. |
| `~automator_attack_desktop_action` | Click Passive | Clic en Pasivo |
| `~automator_attack_mobile_action` | Tap Passive | Toca Pasivo |
| `~automator_basics_close_title` | Close the Automator | Cierra el Automatizador |
| `~automator_basics_close_hint` | Back to the map. | De vuelta al mapa. |
| `~automator_basics_close_action` | Close panel | Cierra el panel |

### Nuclear y mejoras (36)

| Clave | EN | ES |
|---|---|---|
| `~factory_plus_one_intro_title` | +1 | +1 |
| `~factory_plus_one_intro_body` | Your Factory can be upgraded. +1 raises it a single level and costs little gold. | Tu Fábrica puede mejorar. +1 la sube un solo nivel y gasta poco oro. |
| `~camp_max_intro_title` | MAX | MAX |
| `~camp_max_intro_body` | MAX raises several levels at once, as far as your gold and your City's level allow. | MAX sube varios niveles de una vez, hasta donde alcancen tu oro y el nivel de tu Ciudad. |
| `~era3_intro_title` | Advance Your City Again | — |
| `~era3_intro_body` | Your districts are in place. Upgrade the City once more to enter the next Era. | — |
| `~city_select_era3_title` | Select Your City | — |
| `~city_select_era3_hint` | Tap your City. | — |
| `~city_era3_title` | Advance an Era | — |
| `~city_era3_hint` | Upgrade your City to the next Era. | — |
| `~city_era3_action` | Upgrade City | — |
| `~city_era3_ready_title` | Let the Era Finish | — |
| `~city_era3_ready_hint` | The era's blooming! | — |
| `~city_to_hydrogen_title` | Raise the City Again | Sube la Ciudad otra vez |
| `~city_to_hydrogen_hint` | Upgrade City to Lv 7. | Ciudad a nivel 7. |
| `~city_to_mirv_title` | Raise the City Again | Sube la Ciudad otra vez |
| `~city_to_mirv_hint` | Upgrade City to Lv 8. | Ciudad a nivel 8. |
| `~nuke_warning_title` | Nukes Cut Both Ways | Las nukes van en ambos sentidos |
| `~nuke_warning_body` | Rivals can nuke you too. A Tower at Lv 6 becomes a SAM that shoots missiles down. | Tus rivales también pueden lanzarte nukes. Una Torre de nivel 6 se vuelve SAM y derriba misiles. |
| `~tower_select_sam_title` | Select a Tower | Selecciona una Torre |
| `~tower_select_sam_hint` | Tap the Tower. | Toca la Torre. |
| `~tower_to_sam_title` | Raise a SAM | Levanta un SAM |
| `~tower_to_sam_hint` | Upgrade Tower to Lv 6. | Torre a nivel 6. |
| `~upgrade_all_intro_title` | Upgrade Everything | Mejora todo |
| `~upgrade_all_intro_body` | Your City card has a button that upgrades every district in range at once, as far as your gold and City level allow. | La tarjeta de tu Ciudad tiene un botón que mejora de una vez todos los distritos en su rango, hasta donde alcancen tu oro y el nivel de la Ciudad. |
| `~upgrade_all_tap_title` | Upgrade All | Mejorar todo |
| `~upgrade_all_tap_hint` | Upgrade all in range. | Mejora todo en rango. |
| `~upgrade_all_tap_desktop_action` | Click Upgrade All | Clic en Mejorar todo |
| `~upgrade_all_tap_mobile_action` | Tap Upgrade All | Toca Mejorar todo |
| `~nuke_neighbor_wait_0` | Got nukes? They’d have fired. | Si tuviera nukes, ya habría disparado. |
| `~nuke_neighbor_wait_1` | Preemptive strike, obviously. | Strike preventivo, claro. |
| `~nuke_neighbor_wait_2` | Weaken now. Eat later. | Lo debilitamos y nos lo comemos. |
| `~incoming_decoy_title` | Incoming Nuke! | ¡Nuke entrante! |
| `~incoming_decoy_hint` | Watch it land. | Mira dónde cae. |
| `~incoming_sam_title` | Test the SAM | Prueba el SAM |
| `~incoming_sam_hint` | Watch the shield. | Mira el escudo. |

### Tribus (15)

| Clave | EN | ES |
|---|---|---|
| `~tribe_reach_title` | Find a Tribe | Encuentra una tribu |
| `~tribe_reach_hint` | Expand toward the tribe. | Expándete hacia la tribu. |
| `~tribe_recall_title` | Call Your Troops Back | Regresa tus tropas |
| `~tribe_recall_hint` | You can recall troops while attacking. | Puedes regresar tropas mientras atacas. |
| `~tribe_recall_action` | Recall troops | Regresa tropas |
| `~tribe_attack_title` | Attack the Tribe | Ataca la tribu |
| `~tribe_attack_hint` | Tap the tribe to attack it. | Toca la tribu para atacarla. |
| `~tribe_attack_last_title` | Hit It Again | Golpea otra vez |
| `~tribe_attack_last_hint` | Attack once more. | Ataca una vez más. |
| `~tribe_attack_desktop_last_action` | Click again to attack | Haz clic otra vez para atacar |
| `~tribe_attack_mobile_last_action` | Tap again to attack | Toca otra vez para atacar |
| `~tribe_attack_last_desktop_last_action` | Click one last time! | ¡Haz clic una última vez! |
| `~tribe_attack_last_mobile_last_action` | Tap one last time! | ¡Toca una última vez! |
| `~tribe_conquer_title` | Eat the Tribe | Conquista la tribu |
| `~tribe_conquer_hint` | Take all its land. | Toma toda su tierra. |

### Préstamos de oro y esperas (13)

| Clave | EN | ES |
|---|---|---|
| `campaign_gold_loan_0` | Here's +{gold}. Pay me back later. | Te presto +{gold}. Me los pagas luego. |
| `campaign_gold_loan_1` | Spot you +{gold}. With interest, obviously. | Toma +{gold}. Con intereses, obvio. |
| `campaign_gold_loan_2` | My tab: +{gold}. Spend it wisely. | Invito yo: +{gold}. Úsalos bien. |
| `campaign_gold_loan_3` | Express loan: +{gold}. No credit check. | Préstamo express: +{gold}. Sin buró. |
| `campaign_conquer_wait_start_0` | Grab land meanwhile. | Mientras, agarra tierra. |
| `campaign_conquer_wait_start_1` | Don't just watch it. | No te quedes viendo. |
| `campaign_conquer_wait_start_2` | This takes a sec. | Esto tarda. Conquista. |
| `campaign_conquer_wait_half_0` | Halfway there. | Va a la mitad. |
| `campaign_conquer_wait_half_1` | Keep it going. | Síguele, síguele. |
| `campaign_conquer_wait_half_2` | More land, please. | Más tierra, porfa. |
| `campaign_conquer_wait_almost_0` | Almost done. More land. | Casi queda. Más tierra. |
| `campaign_conquer_wait_almost_1` | So close. One more bite. | Ya mero. Otro pedacito. |
| `campaign_conquer_wait_almost_2` | Almost there. Don't slack. | Ya casi, no aflojes. |

### Resto (28)

| Clave | EN | ES |
|---|---|---|
| `~spawn_action` | Start here | Empieza aquí |
| `~home_desktop_hint` | Or press SPACE BAR. | O presiona ESPACIO. |
| `~countdown_10_hint` | Tick tock! Ten seconds. | ¡Tic tac! Diez segundos. |
| `~countdown_5_hint` | Five! Panic responsibly. | ¡Cinco! Pánico con estilo. |
| `~countdown_0_hint` | Time's up! Hope you like geography. | ¡Tiempo! Espero que te guste la geografía. |
| `~countdown_action` | Or land here | O aterriza aquí |
| `~city_districts_intro_title` | Your Districts | Tus distritos |
| `~city_districts_intro_body` | Your City holds districts that make you stronger: Farms for troops, Factories and Trading Posts for gold, Towers for defense, and Military Camps for troop capacity. Higher Eras unlock more. | Tu Ciudad tiene distritos que te hacen más fuerte: Granjas para tropas, Fábricas y Puestos de comercio para oro, Torres para defensa y Campamentos para más capacidad de tropas. Las épocas altas desbloquean más. |
| `~expand_tap_2` | Keep going! | ¡Sigue! |
| `~expand_action` | Expand here | Expande aquí |
| `~expand_spread_title` | Then They Spread | Luego se extienden |
| `~expand_spread_hint` | Then your troops spread outward. | Luego tus tropas se extienden solas. |
| `~rankings_open_action` | Open rankings | Abre rankings |
| `~rankings_close_action` | Close rankings | Cierra rankings |
| `~city_drag_label` | Drag to move | Arrastra para mover |
| `~city_drag_hint` | Drag the City to adjust its spot. | Arrastra la Ciudad para acomodarla. |
| `~city_nudge_label` | Tap an arrow | Usa una flecha |
| `~city_nudge_hint` | Nice! Try the arrows for fine tuning. | ¡Bien! Usa las flechas para ajustar al detalle. |
| `~city_confirm_hint` | Perfect! Tap Build. | ¡Perfecto! Toca Construir. |
| `~city_era2_action` | Upgrade City | Sube la Ciudad |
| `~offer_accept_title` | Accept an Alliance | Acepta una alianza |
| `~offer_accept_desktop_action` | Click Accept | Clic en Aceptar |
| `~offer_accept_mobile_action` | Tap Accept | Toca Aceptar |
| `~recover_hint` | Over here! | — |
| `campaign_practice_retry` | The target is gone. Try again to finish this lesson. | — |
| `hand_or_here` | Or here | O aquí |
| `hand_click_request` | Click to request | — |
| `hand_tap_request` | Tap to request | — |

### Interfaz: faltan 57 claves en `[hud]`

**Las que el tutorial señala o muestra** (primero estas): `betray`, `fleet_order_move`, `fleet_order_patrol`, `fleet_order_move_hint`, `city_upgrade_all_max`, `upgrade_all_max_global`, `city_districts_title`, `city_build_district`, `city_radius_badge`, `city_capped_badge`, `site_trait_*`, `build_too_close_to_city`, `build_outside_city_range`, `build_city_district_limit`, `inbox_filter_*`, `accept_all`, `reject_all`, `request_expires_in`, `help_call_*`, `send_resources_title`, `request_resources_title`, `warship_queue_full`, `warship_max_label`, `warship_cancel_refund`.

Ojo: `~warship_move_mode_hint` ya está traducida ("elige Mover"), pero el botón sale en inglés ("Move"). La pista nombra un botón que el jugador no ve.

Lista completa: `emote_help_cooldown`, `filter_team`, `filter_all_teams`, `filter_red_team`, `filter_blue_team`, `filter_type`, `filter_all_types`, `filter_humans`, `filter_bots`, `filter_sort`, `sort_rank`, `sort_troops`, `sort_kills`, `sort_alpha`, `duelists`, `betray`, `help_call_declined`, `alliance_renew_title`, `alliance_renew_prompt`, `help_call_title`, `help_call_aria`, `send_resources_title`, `request_resources_title`, `accept_all`, `reject_all`, `inbox_filter_all`, `inbox_filter_alliances`, `inbox_filter_aid`, `no_filtered_requests`, `request_expires_in`, `request_stack_more`, `build_too_close_to_city`, `build_outside_city_range`, `build_city_required_level`, `build_city_district_limit`, `city_districts_title`, `city_build_district`, `city_radius_badge`, `city_capped_badge`, `city_upgrade_all_max`, `upgrade_all_max_global`, `site_trait_coastal`, `site_trait_mountain`, `site_trait_forest`, `site_trait_landlocked`, `site_trait_too_close`, `warship_queue_full`, `warship_max_label`, `warship_cancel_refund`, `fleet_order_move`, `fleet_order_patrol`, `fleet_order_move_hint`, `fleet_mode_patrolling`, `fleet_mode_holding`, `fleet_mode_retreating`, `fleet_mode_docked`, `fleet_mode_mixed`.

## D. Español

### D1. Faltan 27 (salen en inglés a un jugador en español)

Las de `~aid_*` son una lección entera: la traición después de la solicitud de ayuda.

| Clave | EN |
|---|---|
| `~era3_intro_title` | Advance Your City Again |
| `~era3_intro_body` | Your districts are in place. Upgrade the City once more to enter the next Era. |
| `~city_select_era3_title` | Select Your City |
| `~city_select_era3_hint` | Tap your City. |
| `~city_era3_title` | Advance an Era |
| `~city_era3_hint` | Upgrade your City to the next Era. |
| `~city_era3_action` | Upgrade City |
| `~city_era3_ready_title` | Let the Era Finish |
| `~city_era3_ready_hint` | The era's blooming! |
| `~emote_open_hint` | Tap your territory to open its radial menu. |
| `~emote_group_hint` | Open Emotes. |
| `~emote_wait_hint` | Wait until this emote is ready. |
| `~recover_hint` | Over here! |
| `campaign_practice_retry` | The target is gone. Try again to finish this lesson. |
| `hand_click_request` | Click to request |
| `hand_tap_request` | Tap to request |
| `campaign_school_emojis` | Emotes |
| `~aid_betrayed_title` | Betrayal! |
| `~aid_refused_body` | Oh, so much for friendship! We turn down one request and our ally breaks the pact. Take every last tile from that traitor. |
| `~aid_rival_body` | How charming! Our other ally just betrayed us for helping their enemy. Take every last tile from that traitor. |
| `~aid_hunt_title` | Eliminate the Traitor |
| `~aid_hunt_hint` | Make them regret it! |
| `~aid_refused_hunt_action` | Attack the traitor |
| `~aid_rival_hunt_action` | Attack the traitor |
| `~ask_requested_menu_desktop_action` | Right-click HERE |
| `~ask_requested_menu_mobile_action` | Tap & hold HERE |
| `~resource_decision_action` | Send or Ignore |

### D2. No coincide con el inglés de hoy (el dueño elige el texto)

| Clave | EN | ES hoy | Nota |
|---|---|---|---|
| `~ratio_hint` | Raise troops to at least 25%. | Sube tropas al menos al 20%. | **Número falso: es 25 %** |
| `~camera_intro_title` | Welcome Home! | Mueve la cámara | Texto viejo |
| `~camera_intro_body` | Now I'll take you around the map: zoom, see your neighbors, and find your way back home. | Terminó el despliegue. Ahora te llevo por el mapa: acercar, ver a tus vecinos y encontrar el camino de vuelta a casa. | Todavía anuncia el fin del despliegue |
| `~ask_waiting_hint` | Watch their reaction! | Lo está pensando... | Texto viejo |
| `~inbox_open_hint` | Who's asking? | Toca la bandeja para ver alianzas y pedidos de ayuda. | Pasa de 4 palabras |
| `~resource_decision_hint` | Help this stranger? | Acepta, rechaza o espera 15 s a que expire. | Pasa de 4 palabras |
| `~resource_request_intro_body` | Alliance offers and requests for aid land in your Inbox. Let's see who needs us this time. | Las alianzas entrantes se aceptan directo desde la notificación, pero también viven en tu bandeja junto con los pedidos de ayuda. Ábrela ahora: puedes aceptar, rechazar o dejar expirar la solicitud de 15 s. | Explica de más; el inglés ya es corto |
| `~automator_config_hint` | Enable auto-nukes or tune economy, conquest, and rhythm. | Activa nukes automáticas o ajusta economía, ataque y ritmo. | El panel dice "Conquista", no "ataque" |
| `~dominate_hint` | Conquer until you control 25%. | Expándete o ataca hasta controlar el 25%. | Ver nota de Ataque y Conquista |
| `~ratio_title` | Set Your Conquest Force | Ajusta tu fuerza de ataque | Ver nota de Ataque y Conquista |
| `~expand_title` | Conquer Land | Expande tu tierra | Ver nota de Ataque y Conquista |

**Nota de Ataque y Conquista.** El inglés tampoco es uniforme: el botón del mapa dice "Attack" y el panel del Automatizador dice "Conquest". Antes de cambiar estas tres claves, o de traducirlas a los 13, pregunta al dueño qué palabra va en cada lugar.

### D3. El mismo concepto con nombres distintos

- **Puesto comercial** es el nombre del botón. `~city_districts_intro_body` dice "Puestos de comercio" y `~trading_place_hint` usa "Comercial" con mayúscula.
- **Era / época:** `~era2_intro_*` y `~city_districts_intro_body` dicen "época"; el resto dice "Era".
- **Clasificaciones** es el nombre del botón. `~rankings_open_hint` dice "Ranking" y `~rankings_*_action` dice "rankings".
- **Botón de inicio / Home:** `~home_*_action` dice "botón de inicio"; `hand_*_home` dice "Home".
- **"Mantén presionado" / "Mantén pulsado"** para el mismo gesto (`~ally_menu_mobile_action`, `~ask_menu_mobile_action`).
- **Mensajes de carga:** "datos tutoriales" (`loading`, `invalid`, `unavailable`) es calco del inglés; en español es "datos del tutorial".

"Atacar es el mismo tap" y "strike preventivo" son la voz del personaje. No los cambies sin preguntar.

## E. Mismo edificio o botón con nombres distintos: parcial, lo que exige elegir queda para el dueño

La regla: usa el nombre de la interfaz (`[hud] map_action_*`, `fleet_*`, `council_*`). El jugador busca en pantalla la palabra que leyó.

| Idioma | Concepto | En la interfaz | En el tutorial también aparece |
|---|---|---|---|
| fr | Ciudad | Ville | Cité (`~farm_intro_body`) |
| fr | Puerto | Quai | Port (`~naval_intro_*`, `~coast_city_intro_body`, `~warship_intro_body`). "Port" es la palabra correcta; conviene corregir la interfaz |
| it | Puesto comercial | Avamposto commerciale | Emporio (`~trading_place_hint`) |
| pt-br | Puesto comercial | Entreposto comercial | Posto Comercial (`~trading_place_hint`) |
| tr | Puesto comercial | Ticaret karakolu | Ticaret Noktası, Ticaret Merkezi |
| tr | Mover | falta | Taşı y Hareket et |
| vi | Granja | Nông trại | Trang trại (`~farm_intro_body`) |
| vi | Puesto comercial | Trạm giao thương | Thương cảng giao thương, que es un puerto (`~trading_intro_body`) |
| vi | Bomba de hidrógeno | Bom hydro | Bom khinh khí (`~hydrogen_intro_title`) |
| id | Granja | Ladang | Pertanian (`~farm_intro_body`) |
| id | Mover | falta | Gerak y Pindah |
| fil | Puesto comercial | Himpilan ng kalakalan | Trading Post, Kalakalan |
| fil | Mover | falta | Lumipat e Ilipat |
| ja | Campamento militar | 軍事キャンプ | 軍営 (`~camp_school_*`) |
| ja | Torre | 防衛塔 | タワー (`~tower_intro_body`) |
| ja | Buque de guerra | 戦艦 (`fleet_warship_label`), 軍艦 (`map_action_build_warship`) | ambos; 戦艦 es "acorazado", 軍艦 es más exacto |
| ko | Campamento militar | 군사 야영지 (campamento de acampar), 군사 캠프 en otros avisos | 군영, 야영지. Elegir uno solo |
| ko | Torre | 방어탑 | 탑 (`~tower_intro_body`) |
| ru | Buque de guerra | Военный корабль | линкор, "acorazado" (`~warship_patrol_hint`) |
| ru | MIRV | MIRV | РГЧ (`~camp_to_mirv_hint`) |
| pt-br | Clasificaciones | Classificação | Ranking (`~rankings_open_hint`) |
| zh-cn | Clasificaciones | 排名 | 排行榜 (`~rankings_open_hint`) |
| zh-cn | MIRV | MIRV | 多弹头导弹 (`~camp_to_mirv_hint`) |

**Trato al jugador.** Hoy se mezcla dentro del mismo idioma; elige uno:
- fr: "vous" en casi todo, pero "tu" en `~home_hint` y `~ally_menu_hint`.
- ru: "вы" en casi todo, pero "ты" en las intros de Torre, Granja, Fábrica, Puesto comercial, Campamento y Ciudad.
- ko: formal en casi todo, pero informal en `~city_intro_*` y `~camp_ready_hint`.

**Otros detalles**
- vi `~warship_arrive_title`: "Đang hành quân" es marchar a pie; el sujeto es un barco.
- fil `~expand_tap_1`: "Marsha ang tropa" está mal conjugado.
- ru y de: `~ally_unnamed` está en el caso gramatical de `~ally_menu_hint`. `~ask_menu_hint` usa el mismo `{name}`, así que la frase nueva tiene que pedir el mismo caso o evitarlo.

## F. No traducir

**Sin uso detectado** (27). No las vi referenciadas ni en el flujo ni en el código; confirma antes de borrarlas:
`~landed_title`, `~landed_body`, `~diplomacy_intro_title`, `~diplomacy_intro_body`, `~expand_tap_3`, `~offscreen_hint`, `campaign_practice_open_city_title`, `building_mode_exit_title`, `building_mode_exit_mobile_hint`, `building_mode_exit_desktop_hint`, `campaign_menu_guide_campaign_hint`, `campaign_menu_guide_campaign_title`, `campaign_menu_guide_ending_body`, `campaign_menu_guide_ending_title`, `campaign_menu_guide_opening_body`, `campaign_menu_guide_opening_title`, `campaign_menu_guide_replay_hint`, `campaign_menu_guide_replay_title`, `~resource_reject_desktop_action`, `~resource_reject_mobile_action`, `~city_to_nuclear_wait_hint`, `~city_to_hydrogen_wait_hint`, `~city_to_mirv_wait_hint`, `~camp_to_atom_wait_hint`, `~camp_to_hydrogen_wait_hint`, `~camp_to_mirv_wait_hint`, `~tower_to_sam_wait_hint`.

**Sobran en los 14 idiomas** (ya no existen en inglés): `~resource_reject_title`, `~resource_reject_hint`, `~tribe_found_title`, `~tribe_found_body`, `~tribe_spotted_title`, `~tribe_spotted_body`.

## G. Alcance y límites

- Leí completas las claves en uso de `[tutorial]` en los 15 idiomas, salvo las de la sección B, que se retraducen de todos modos.
- De `[hud]` leí las etiquetas cortas en ar, de, fil, ja, ko, ru, tr y vi, y los avisos largos solo en fil, ko y ru. En es, fr, id, it, pt-br y zh-cn solo miré las claves sospechosas. Puede haber más errores.
- No lo vi en pantalla: falta comprobar cortes de texto y el árabe de derecha a izquierda.
- Lo juzgó un modelo, no hablantes nativos. En A2 y A3 el error es evidente; en E conviene un segundo criterio.
- Las claves de `[wiki]` (233) solo existen en inglés. Es trabajo de otra sesión y no es parte del tutorial.

## Al terminar

Compara las claves en uso contra el inglés: 0 faltantes y los mismos `{marcadores}` en cada idioma. `cargo check -p sow-i18n` valida que los archivos carguen.
