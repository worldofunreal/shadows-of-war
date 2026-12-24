# Auditoría de idiomas del tutorial `deploy_ffa`

Fecha: 2026-12-23. Sigue abierta solo por decisiones del dueño (D, E y F) y por hallazgos para la próxima vuelta. Bórrala cuando no quede nada.

## Antes de empezar

- **Permiso.** El dueño confirmó que `deploy_ffa` está terminado (2026-12-23). Las claves ya están traducidas; si el tutorial vuelve a cambiar, revisa estas mismas claves.
- **Fuente.** El texto vigente es el inglés (`sow-i18n/strings/en/web.toml`, tabla `[tutorial]`). El español lo revisa el dueño: propón opciones, no lo cambies por tu cuenta.
- **Idiomas.** 15 publicados: en, es y otros 13 (fr, de, it, tr, zh-cn, ja, ko, ar, ru, vi, id, fil, pt-br).
- **Si falta una clave, el juego muestra el inglés.** No se rompe, pero mezcla idiomas en la misma lección.
- **Largo.** Las pistas de Six Sky (`_hint`) van en 3 o 4 palabras. La explicación va en los `_body`.
- **No toques** `{name}`, `{gold}`, `{seconds}`, `{ability}` ni otros marcadores.
- **Árbol compartido.** Otras sesiones editan estos mismos archivos. Edita solo las claves que toques; no reescribas el archivo completo.
- `~` abrevia `campaign_deploy_ffa_` en todo el documento.

## Resumen

| | es | 13 idiomas |
|---|---|---|
| Claves en uso del tutorial | 435 | 435 |
| Faltan (sale en inglés) | 0 | 0 |
| Texto que no coincide con el inglés de hoy | 10 (D2) | 44 corregidas |
| Faltan en la interfaz (`[hud]`, 57 claves del tutorial) | 0 | 0 |
| Palabras distintas para lo mismo (E) | — | 11 conceptos |

Cifras al 2026-12-23, tras la ronda 2 y la comprobación de B contra el inglés de hoy.

## Estado

### Aplicado

- **A1** (números e instrucciones falsas: 25 %, nivel 6, Traicionar, segundo lugar): en los 15 idiomas.
- **A2** (botones rotos del tutorial, como `continue`, `complete`, `retry`, `loading`, `invalid`, `unavailable`): corregido en los 13 idiomas.
- **A3** (`[hud]` que el tutorial señala): corregido en los 13 idiomas. Pendiente solo `center_camera` en español (D).
- **C** (claves que faltaban): 174 en los 13 idiomas y 25 en español (D1). Ninguna clave en uso falta.
- **`[hud]`** (57 claves que el tutorial señala): presentes en los 15 idiomas.
- **B** (texto viejo): revisé las 58 claves de B en los 13 idiomas (754 valores) contra el inglés de hoy. 44 decían el significado viejo y ya se corrigieron, y un segundo modelo verificó cada cambio. Cuatro claves concentran casi todo: `city_to_nuclear_hint` (13 idiomas; seguía con «sigue expandiéndote mientras acumulas oro»), `dominate_intro_body` (13; faltaban construir y el Automator), `resource_request_intro_body` (10; incluye ar y ko, que seguían con la escena vieja «tu aliado pide oro y tropas») y `allies_turn_body` (5; faltaba que los ataques de aliados no cuentan como traición y la vulnerabilidad). Además: it `betrayal_attack_hint` (ahora «del tuo alleato»), it `trading_ready_title` («Attendi l’Avamposto») y ko `dominate_hint` (ahora «정복하세요»).
- **`atom_launch_hint`:** fiel al inglés («Let’s get {name}.») en los 13 idiomas. En tr se cambió el sufijo `'i` pegado a `{name}` por «{name} ile uğraşalım.», porque el sufijo depende de la vocal del nombre.
- **Era atómica:** el título y el cuerpo de la era decían «nuclear» donde el inglés dice «Atomic Era». Se corrigieron 26 valores en 12 idiomas. Las palabras de armas nucleares no cambiaron.
- **Obsoletas:** las 6 claves que ya no existen en inglés se borraron en los 14 idiomas.
- **Comprobación:** los 15 catálogos parsean. El cargador Rust (`catalog-check`) carga los 15 con 232 claves de `[wiki]` y el tutorial. `cargo check -p sow-i18n` pasa. `cargo test -p sow-i18n` pasa, pero no tiene pruebas (0). Los marcadores de las 15 lenguas coinciden con el inglés (0 diferencias).
- El detalle de A, B, C y D1 (tablas con el texto anterior) está en el historial: `git show 3a1f0a91:docs/tutorial-i18n-audit.md`.

### Pendiente: decisiones del dueño

Una sola respuesta cierra estos puntos. Recomendado en cada uno:

1. **D2** (español, 10 claves): aplicar las propuestas de la tabla D2.
2. **D3** (español, nombres): aplicar las propuestas de D3.
3. **`center_camera`** (español): «Centrar cámara», en vez de «Cámara central».
4. **E** (palabras): usar en todo el tutorial la palabra de la interfaz. Tabla en E.
5. **E** (trato): en ru, `city_intro_body` pasa de «Твой» (tú) a usted, como el resto de ru. En ko, `city_intro_title` y `city_intro_body` pasan de informal a formal.
6. **F** (sin uso): borrar las 19 claves sin referencias y conservar las 8 `campaign_menu_guide_*`, que arma el editor de campañas.

### Hallazgos para la próxima vuelta (fuera de esta auditoría)

- **`[lobbies] continue`** en ar (`CONTINU`), fil (`PAGHAHAHANAP`), ja (`コンセプト`), ru (`ВСТРЕЧА`) y vi (`(ĐÀN)`): el mismo error que A2. Usar en cada idioma el valor ya revisado de `[tutorial] continue`.
- **`[lobbies] starting_in`** (fil): «PAGHAHAHANAP {seconds}mga s».
- **`[hud]` ko, partículas tras `{name}`:** `alliance_formed` y `alliance_renewed` usan «{name}와», `alliance_ended` «{name}와의» y `betrayal` «{name}가». La partícula depende de la última letra del nombre; hay que usar una forma neutra o la de la lección (`을(를)`).
- **`[hud]` es, `council_nukes_body`:** dice «desde Atomic» (inglés suelto). Propuesta: «desde la Era Atómica».
- **`[hud]` ar, `rankings_title`:** «التصنيفات», pero el botón dice «الترتيب».
- **`[hud]`, lectura completa pendiente** en ar, fil, ja, ko, ru, vi y zh-cn. En la ronda 1 quedaron entre 4 y 18 valores por idioma iguales al inglés (p. ej., de `council_gold`, `territory_first`, `haptics`).
- **Regla de 3–4 palabras:** `betrayal_attack_hint` en inglés tiene 11. Decidir si la regla aplica también al inglés.

## D. Español (decide el dueño)

Las propuestas son opciones: no se han aplicado.

### D2. No coincide con el inglés de hoy

| Clave | EN hoy | ES hoy | Propuesta | Nota |
|---|---|---|---|---|
| `~camera_intro_title` | Welcome Home! | Mueve la cámara | ¡Bienvenido a casa! | Texto viejo |
| `~camera_intro_body` | Now I'll take you around the map: zoom, see your neighbors, and find your way back home. | Terminó el despliegue. Ahora te llevo por el mapa: acercar, ver a tus vecinos y encontrar el camino de vuelta a casa. | Ahora te llevo por el mapa: acércate, mira a tus vecinos y encuentra el camino de vuelta a casa. | Todavía anuncia el fin del despliegue |
| `~ask_waiting_hint` | Watch their reaction! | Lo está pensando... | ¡Mira su reacción! | Texto viejo |
| `~inbox_open_hint` | Who's asking? | Toca la bandeja para ver alianzas y pedidos de ayuda. | ¿Quién pide ayuda? | Pasa de 4 palabras |
| `~resource_decision_hint` | Help this stranger? | Acepta, rechaza o espera 15 s a que expire. | ¿Ayudas a este extraño? | Pasa de 4 palabras |
| `~resource_request_intro_body` | Alliance offers and requests for aid land in your Inbox. Let's see who needs us this time. | Las alianzas entrantes se aceptan directo desde la notificación, pero también viven en tu bandeja junto con los pedidos de ayuda. Ábrela ahora: puedes aceptar, rechazar o dejar expirar la solicitud de 15 s. | Las ofertas y pedidos de ayuda de tus aliados llegan a tu bandeja. A ver quién nos necesita esta vez. | Explica de más |
| `~automator_config_hint` | Enable auto-nukes or tune economy, conquest, and rhythm. | Activa nukes automáticas o ajusta economía, ataque y ritmo. | Activa nukes automáticas o ajusta economía, conquista y ritmo. | El panel dice «Conquista» |
| `~dominate_hint` | Conquer until you control 25%. | Expándete o ataca hasta controlar el 25%. | Conquista hasta controlar el 25%. | Ver la nota |
| `~ratio_title` | Set Your Conquest Force | Ajusta tu fuerza de ataque | Ajusta tu fuerza de conquista | Ver la nota |
| `~expand_title` | Conquer Land | Expande tu tierra | Conquista tierra | Ver la nota |

**Nota de ataque y conquista.** En estas claves el inglés cambió «Attack» por «Conquer/Conquest». Las propuestas siguen el inglés nuevo: «conquista». Los botones de ataque siguen «ataque», como en el commit `89c43dee`. Confirma con el dueño si quiere esa regla.

### D3. Mismo concepto, nombres distintos

| Concepto | Hoy | Propuesta |
|---|---|---|
| Puesto comercial | `city_districts_intro_body` dice «Puestos de comercio»; `trading_place_hint` dice «Puesto Comercial» | «Puesto comercial» en ambas |
| Era | `era2_intro_title` dice «Avanza de época»; `era2_intro_body` y `city_districts_intro_body` dicen «época» o «épocas»; el resto dice «Era» | «Era» en todo: «Avanza de era» |
| Clasificaciones | `rankings_open_hint` dice «Ranking»; `rankings_open_action` dice «Abre rankings»; `rankings_intro_body` dice «Clasificaciones» | «Clasificaciones» en todo |
| Botón de inicio | `home_desktop_action` y `home_mobile_action` dicen «botón de inicio»; `hand_click_home` y `hand_tap_home` dicen «Home» | «Home», que ya usa el tutorial en `hand_*_home` |
| Gesto de mantener | `ally_menu_mobile_action` dice «Mantén presionado»; `ask_menu_mobile_action` dice «Mantén pulsado» | «Mantén pulsado» en ambos |
| Mensajes de carga | «datos tutoriales» en `loading`, `invalid` y `unavailable` | «datos del tutorial» |

«Atacar es el mismo tap» y «strike preventivo» son la voz del personaje. No los cambies sin preguntar.

## E. Palabras distintas para lo mismo (decide el dueño)

Regla: usar la palabra de la interfaz (`[hud]`). El jugador busca en pantalla la palabra que leyó. Las cifras son apariciones en las claves de `[tutorial]` y `[hud]`.

| Idioma | Concepto | Interfaz (`[hud]`) | Tutorial hoy | Recomendado |
|---|---|---|---|---|
| fr | Puerto | Quai 1 · Port 1 | Quai 6 · Port 5 | Port |
| it | Puesto comercial | Avamposto 1 | Avamposto 4 · Emporio 1 | Avamposto |
| tr | Puesto comercial | karakolu 1 | karakol 3 · Merkez 1 · Nokta 1 | karakolu |
| tr | Mover | Taşı 3 | Taşı 2 · Hareket et 1 | Taşı |
| id | Mover | Pindah 6 | Gerak 3 · Pindah 2 | Pindah |
| fil | Mover | Ilipat 6 | Lumipat 2 · Ilipat 2 | Ilipat |
| ja | Campamento militar | 軍事キャンプ 7 · 軍営 4 | 軍事キャンプ 13 · 軍営 5 | 軍事キャンプ |
| ja | Buque de guerra | 軍艦 9 | 軍艦 7 · 戦艦 4 | 軍艦 |
| ko | Campamento militar | 군사 캠프 8 · 군사 야영지 2 | 군영 5 · 군사 야영지 1 | 군사 캠프 |
| ko | Torre | 방어탑 1 · 탑 1 | 방어탑 11 · 탑 11 | 방어탑 |
| zh-cn | MIRV | MIRV 1 | MIRV 6 · 多弹头导弹 1 | MIRV |

Resueltos desde la ronda 1: fr Ciudad (ya no aparece «Cité»), pt-br Puesto comercial y Clasificaciones, vi Granja, Puesto comercial y bomba de hidrógeno, id Granja, fil Puesto comercial, ja Torre, ru Buque de guerra y MIRV, zh-cn Clasificaciones.

**Trato al jugador.** Hoy se mezcla dentro del mismo idioma. Propuesta: el registro que usa el resto del idioma.
- ru: `city_intro_body` usa «Твой» (tú); el resto usa usted.
- ko: `city_intro_title` y `city_intro_body` son informales; el resto es formal.

## F. No traducir (decide el dueño)

**Sin uso (27).** Recomendado: borrar las 19 de la primera lista y conservar las 8 `campaign_menu_guide_*`.

- **Borrar (19):** `landed_title`, `landed_body`, `diplomacy_intro_title`, `diplomacy_intro_body`, `expand_tap_3`, `offscreen_hint`, `campaign_practice_open_city_title`, `building_mode_exit_title`, `building_mode_exit_mobile_hint`, `building_mode_exit_desktop_hint`, `resource_reject_desktop_action`, `resource_reject_mobile_action`, `city_to_nuclear_wait_hint`, `city_to_hydrogen_wait_hint`, `city_to_mirv_wait_hint`, `camp_to_atom_wait_hint`, `camp_to_hydrogen_wait_hint`, `camp_to_mirv_wait_hint`, `tower_to_sam_wait_hint`.
- **Conservar (8):** `campaign_menu_guide_{opening,campaign,replay,ending}_{title,body}` y los `_hint` de campaign y replay. El editor de campañas los arma (`sow-tools/editors/campaign-editor/editor.ts`).
- En ko, `camp_to_hydrogen_wait_hint` y `tower_to_sam_wait_hint` son informales. Si se conservan, hay que corregirlas.

Ya borradas en la ronda 1 (no estaban en inglés): `resource_reject_title`, `resource_reject_hint`, `tribe_found_title`, `tribe_found_body`, `tribe_spotted_title`, `tribe_spotted_body`.

## G. Alcance y límites

- Las claves en uso de `[tutorial]` se revisaron en los 15 idiomas: faltantes, marcadores, texto igual al inglés, y B contra el inglés de hoy (13 idiomas).
- `[hud]`: solo las 57 claves que el tutorial señala. La lectura completa de ar, fil, ja, ko, ru, vi y zh-cn queda pendiente.
- No lo vi en pantalla: falta comprobar cortes de texto y el árabe de derecha a izquierda.
- Lo juzgó un modelo, no hablantes nativos. En E y en D conviene un segundo criterio.
- `[wiki]`: 232 claves en los 15 idiomas. Está fuera de esta auditoría.

## Al terminar

Compara las claves en uso con el inglés: 0 faltantes y los mismos `{marcadores}` en cada idioma. Valida con `tomllib` y con el cargador Rust (`catalog-check`); `cargo check -p sow-i18n` valida que los archivos carguen. Cuando las decisiones D, E y F estén tomadas, borra este doc.
