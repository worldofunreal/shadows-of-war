# Auditoría de idiomas del tutorial `deploy_ffa`

Fecha: 2026-12-23. Sigue abierta solo por los hallazgos para la próxima vuelta. Bórrala cuando no quede nada.

## Antes de empezar

- **Permiso.** El dueño confirmó que `deploy_ffa` está terminado (2026-12-23). Si el tutorial vuelve a cambiar, revisa estas mismas claves.
- **Fuente.** El texto vigente es el inglés (`sow-i18n/strings/en/web.toml`, tabla `[tutorial]`). Las palabras y el español los decidió el dueño.
- **Idiomas.** 15 publicados: en, es y otros 13 (fr, de, it, tr, zh-cn, ja, ko, ar, ru, vi, id, fil, pt-br).
- **Si falta una clave, el juego muestra el inglés.** No se rompe, pero mezcla idiomas en la misma lección.
- **Largo.** Las pistas de Six Sky (`_hint`) van en 3 o 4 palabras. La explicación va en los `_body`.
- **No toques** `{name}`, `{gold}`, `{seconds}`, `{ability}` ni otros marcadores.
- **Árbol compartido.** Otras sesiones editan estos mismos archivos. Edita solo las claves que toques.
- `~` abrevia `campaign_deploy_ffa_` en todo el documento.

## Resumen

| | es | 13 idiomas |
|---|---|---|
| Claves en uso del tutorial | 435 | 435 |
| Faltan (sale en inglés) | 0, salvo las 8 `campaign_menu_guide_*` (hallazgo 1) | 0, salvo esas mismas 8 |
| Texto que no coincidía con el inglés de hoy | 10, corregidas | 44, corregidas |
| Palabras distintas para lo mismo | corregido | 11 conceptos, corregidos |
| Faltan en la interfaz (`[hud]`, 57 claves) | 0 | 0 |

Cifras al 2026-12-23, tras aplicar D, E y F. Fuera de esta tabla: las 8 `campaign_menu_guide_*` solo existen en inglés (hallazgo 1).

## Estado

### Aplicado

- **A1** (números e instrucciones falsas: 25 %, nivel 6, Traicionar, segundo lugar): en los 15 idiomas.
- **A2** (botones rotos del tutorial, como `continue`, `complete`, `retry`, `loading`, `invalid`, `unavailable`): corregido en los 13 idiomas.
- **A3** (`[hud]` que el tutorial señala): corregido en los 13 idiomas.
- **B** (texto viejo, 13 idiomas): 44 valores corregidos y revisados por un segundo modelo. Los más afectados: `city_to_nuclear_hint`, `dominate_intro_body`, `resource_request_intro_body` (ar y ko seguían con la escena vieja) y `allies_turn_body`. Además: it `betrayal_attack_hint`, it `trading_ready_title` («Attendi l’Avamposto») y ko `dominate_hint`.
- **C** (claves que faltaban): 174 en los 13 idiomas y 25 en español (D1). Ninguna clave en uso falta.
- **`atom_launch_hint`:** fiel al inglés en los 13 idiomas. En tr el sufijo cambió a «{name} ile uğraşalım.».
- **Era atómica:** 26 valores en 12 idiomas que decían «nuclear» donde el inglés dice «Atomic Era».
- **Obsoletas:** las 6 claves que ya no existen en inglés se borraron en los 14 idiomas.
- **D2 y D3 (es):** 10 textos que no coincidían con el inglés de hoy, y nombres unificados: Puesto comercial, Era, Clasificaciones, Home, Mantén pulsado y datos del tutorial. En `city_districts_intro_body` quedó el plural «Puestos comerciales». Regla de ataque y conquista: el tutorial dice «conquista»; los botones siguen «ataque». `resource_request_intro_body` corregido el 2026-12-24 (hallazgo 15).
- **`center_camera` (es, hud):** «Centrar cámara».
- **E (una palabra por concepto):** fr Quai → Port (6); it Emporio → Avamposto (1); tr Ticaret Merkezi → Ticaret karakolu (1) y Hareket et → Taşı (1); id Gerak → Pindah (3); fil Lumipat → Ilipat (2); ja 軍営 → 軍事キャンプ (4 claves) y 戦艦 → 軍艦 (4); ko 군영 y 야영지 → 군사 캠프 (20 claves, con partículas corregidas); zh-cn 多弹头导弹 → MIRV (1).
- **E fuera de la tabla (criterio propio, revisar):** ko «야영지» suelta → 군사 캠프 (15 valores); tr «Hareket Emri Ver» → «Taşı Emri Ver». No cambié tr «İniş Noktası», que es el punto de aparición y no el puesto. Ko Torre ya usaba «방어탑» en todo el tutorial.
- **E-trato:** ru `city_intro_body`, «Твой» → «Ваш» (usted). ko `city_intro_title` → «정착지를 세우세요»; ko `city_intro_body` → «…있습니다.».
- **F (sin uso):** 19 claves borradas, 258 entradas en los 15 idiomas. Cuatro eran sin prefijo (`campaign_practice_open_city_title`, `building_mode_exit_*`). Verificado: ninguna referencia en código, JSON ni TS. Se conservan las 8 `campaign_menu_guide_*`, que arma el editor de campañas.
- **Quién pide ayuda (hallazgo 15, opción a, 2026-12-24):** `resource_decision_hint` pasa a «Help your new ally?» (en) y «¿Ayudas a tu aliado?» (es). Las otras 13 traducciones están en sus catálogos. Un revisor independiente (solo lectura) las revisó y ajustó tres: ja «新しい同盟国» y ko «새 동맹을» (el término que usa el resto del tutorial) y fil «Tulungan ang kaalyado mo?» (con «mo»). es `resource_request_intro_body` pasa a «Las ofertas de alianza y los pedidos de ayuda llegan a tu bandeja. A ver quién nos necesita esta vez.»
- **Comprobación:** los 15 catálogos parsean. Los marcadores coinciden con el inglés en las 15 lenguas. Sin cambios colaterales. Ninguna clave borrada sigue referenciada. El cargador Rust (`catalog-check`) carga los 15, y `cargo check -p sow-i18n` pasa. `cargo test -p sow-i18n` no tiene pruebas (0).
- **Revisión independiente** de los 70 textos nuevos: 68 correctos. Dos con corrección propuesta: es `resource_request_intro_body`, aplicada el 2026-12-24 con el visto bueno del dueño (hallazgo 15); fr `coast_city_place_hint`, sin aplicar (hallazgo 11). Un contraste posterior (defensor del texto aprobado y control de fidelidad) confirmó ambas: el «de tus aliados» de es contradice el flujo, y la deriva de fr ya existía antes de esta ronda.

### Hallazgos para la próxima vuelta

1. **`campaign_menu_guide_*` (8 claves):** solo existen en inglés, en los 15 idiomas. El editor de campañas las arma (`sow-tools/editors/campaign-editor/editor.ts`, ~6187), pero hoy ningún archivo de campaña las usa. Traducirlas cuando se usen.
2. **`[hud]` ko, botón del mapa:** `map_action_military_camp` dice «군사 야영지». El resto de la interfaz y el tutorial dicen «군사 캠프». El jugador toca ese botón: elegir uno y dejarlo igual en todo. **Resuelto 2026-12-24:** → «군사 캠프».
3. **`[hud]` tr, puesto comercial:** tres nombres: «Ticaret karakolu» (botón del mapa), «Ticaret Merkezi» (2 claves del Consejo) y «Ticaret Noktası» (tarjeta de era). El tutorial ya usa «karakolu». **Resuelto 2026-12-24:** «Ticaret Merkezi» (2 del Consejo) y «Ticaret Noktası» (era) → «Ticaret karakolu».
4. **Regla de 3–4 palabras:** 45 de 114 pistas `_hint` en inglés y 40 de 112 en español pasan de 4 palabras (p. ej., `betrayal_attack_hint` tiene 11). Decidir si la regla aplica al inglés y, si sí, acortarlas.
5. **`[lobbies] continue`:** corregido (hallazgo 17).
6. **`[lobbies] starting_in`:** corregido (hallazgo 17).
7. **`[hud]` ko, partículas tras `{name}`:** `alliance_formed` y `alliance_renewed` usan «{name}와», `alliance_ended` «{name}와의» y `betrayal` «{name}가». La partícula depende de la última letra del nombre: usar una forma neutra o `을(를)`.
8. **`[hud]` es, `council_nukes_body`:** dice «desde Atomic». Propuesta: «desde la Era Atómica».
9. **`[hud]` ar, `rankings_title`:** «التصنيفات», pero el botón dice «الترتيب». **Resuelto 2026-12-24:** → «الترتيب».
10. **`[hud]`, lectura completa pendiente** en ar, fil, ja, ko, ru, vi y zh-cn. En la ronda 1 quedaron entre 4 y 18 valores por idioma iguales al inglés (p. ej., de `council_gold`, `territory_first`, `haptics`).
11. **`coast_city_place_hint`, deriva previa** (fr, es, it): el inglés dice «Tap the coast to build a City **for a Port**» (para poder construir un Puerto). Las tres traducciones lo leen como una segunda acción: fr «et bâtir un Port», es «y abrir Puerto», it «e avere un Porto». La siguiente lección pide construir el Puerto, así que la pista adelanta un paso. Este cambio solo sustituyó Quai por Port. Opciones: fr «Touchez la côte pour poser une Ville afin de bâtir un Port.»; es «Toca la costa para poner una Ciudad y poder abrir un Puerto.»; it «Tocca la costa per fondare una Città per avere un Porto.» Para es decide el dueño. **fr resuelto 2026-12-24:** «Touchez la côte pour bâtir une Ville destinée à un Port.» it y es pendientes (es decide el dueño).
12. **`[tutorial]` ru, `city_intro_body`:** usa «эпохи»; el resto del tutorial dice «эра» (3 valores). Unificar cuando se cierre el término de era de es (D3).
13. **`[tutorial]` tr, `pan_title`:** «Kamerayı Hareket Ettir» no entra en la tabla E, porque la búsqueda distinguió «Hareket et» en minúscula. En id la cámara sí cambió a «Pindahkan». Decidir si tr usa «Taşı» también para la cámara.
14. **Estilo (no bloquea):** tr mezcla apóstrofo recto y curvo (`Taşı'yı` en `warship_orders_intro_body`; `Taşı’yı` en otra pista). es `era2_intro_title` dice «Avanza de era» y su título hermano «Avanza de Era». es `loading` usa «...» donde el inglés usa «…».
15. **Quién pide ayuda: cerrado el 2026-12-24.** El flujo pide la decisión solo si quien pide ayuda ya es aliado vivo (`deploy_ffa_resource_decision`, `skip_when` «not live_allies includes requested_ally»). La alianza se sella antes (`deploy_ffa_ally_sealed`). Las ofertas vienen de vecinos que todavía no son aliados (`deploy_ffa_offer_intro`), así que «de tus aliados» es falso para las ofertas. La pista decía «Help this stranger?» (es «¿Ayudas a este extraño?»), y eso contradecía el flujo. Decisión del dueño (2026-12-24): quien pide ayuda es un aliado recién sellado (opción a). Cambios en Aplicado. Se descarta la opción b (que el flujo cambie para que sea un extraño).
16. **Tres claves nuevas del tutorial** (`~captured_building_title`, `~captured_building_body`, `~tribe_hunt_action`): traducidas a los 13 idiomas el 2026-12-24.
17. **`[lobbies]`:** corregido el 2026-12-23 en zh-cn, ja, ko, ar, ru, vi, id, fil y pt-br (439 textos). Se revisó la tabla completa contra el inglés; lo que ya estaba bien quedó igual. `LIVE`, `SOLO` y `ONLINE` siguen en inglés en los 15 idiomas, también en es.
18. **`[hud]` pt-br:** 7 textos corregidos el 2026-12-24 (`defeat`, `gift`, `view_shop`, `border_darkness`, `conquest_duration`, `resource_request_declined`, `close_rankings`).
19. **`[hud]` es:** 8 textos corregidos el 2026-12-24 con el visto bueno del dueño (`close_settings`, `resource_request_declined`, «Oro» en 4 avisos, «Buque de guerra» en 2).
20. **`[hud]` sueltos:** corregidos ko `close_settings` y vi `map_action_sam`.
21. **Avisos de sala** (`[menu]` y `[auth]`, 5 claves): corregidos el 2026-12-24 en zh-cn, ja, ko, ar, ru, vi, id, fil y pt-br.
22. **Residuo fuera de tutorial, cerrado el 2026-12-24 (28 claves, 13 idiomas, revisor independiente 0 correcciones):** `site step_build_body` traducido en los 13; fil `lobbies` (`single_player`, `procedural_seed`, `sync`, `red_team`, `blue_team`), `site leaderboards_title` y `store` (`bundle_skins_title`, `skin_hex_bastion`, `skin_imperial_vanguard`). `numbered_team` de de/fil NO se toca: «TEAM» es préstamo establecido en ambos. El conteo mecánico «igual al inglés» sobreestima: heroes (82 en fil) son nombres propios, menu son marcas/autóglotonimos, hud/profile son unidades y marcadores. `cargo check -p sow-i18n` y typecheck verdes.

23. **`[store]` `skins`, pestaña de aspectos:** corregida el 2026-12-24 en ru (decía «patines»), ar, fil, pt-br y vi (decían «piel» del cuerpo). Clave nueva `skin`, en singular, en los 15 idiomas. El mismo día, con el visto bueno del dueño: `equip` y `equipped` corregidos en ar, fil, id, ja, ko, ru, vi y zh-cn. Los avisos que el juego muestra hoy son `[menu]` `account_setup_required` y `[store]` `action_unavailable`: corregidos en esos ocho y en pt-br (ru `action_unavailable` ya estaba bien). Borradas de los 15 idiomas, con el visto bueno del dueño, las cuatro claves de `[menu]` que el código ya no usaba: `skin_change_setup_required`, `skin_unlock_unavailable`, `skin_equip_unavailable` y `leader_unlock_unavailable`.

## G. Alcance y límites

- Las claves en uso de `[tutorial]` se revisaron en los 15 idiomas: faltantes, marcadores, texto igual al inglés, y B contra el inglés de hoy (13 idiomas).
- `[hud]`: solo las 57 claves que el tutorial señala.
- No lo vi en pantalla: falta comprobar cortes de texto y el árabe de derecha a izquierda.
- Lo juzgaron modelos, no hablantes nativos. Las decisiones del dueño (D, E, F) no se volvieron a discutir; los textos nuevos sí se revisaron en gramática y marcadores.
- `[wiki]`: 232 claves en los 15 idiomas. Fuera de esta auditoría.

## Al terminar

Cuando los hallazgos de arriba estén cerrados o movidos a otro documento, borra este archivo. Mientras tanto, cualquier cambio de copy del tutorial: `tomllib` en los 15 catálogos, el cargador Rust (`catalog-check`), `cargo check -p sow-i18n`, y marcadores iguales al inglés.
