# Plan — Gestión de repositorios recientes

Spec: [`spec.md`](./spec.md). Constitución: persistencia y disco en Rust, Svelte solo pinta y llama comandos, cada regla de negocio con test.

## Módulos

### 1. Rust — `src-tauri/src/store.rs` + `src-tauri/src/lib.rs`

- Nueva función `store::forget(path) -> Result<(), String>`: lee `recents.json`, elimina la entrada cuyo `path` coincide, reescribe el archivo. No toca `remember` ni el tope de 20. *(RF-4, RF-5)*
- Nuevo comando Tauri `forget_recent(path: String)` en `lib.rs`, registrado en `invoke_handler` junto a `recents`. *(RF-4, RF-5, RF-8)*

### 2. JS helper puro — `src/lib/recents.js` (nuevo)

Funciones puras sin DOM ni Tauri, siguiendo la convención de `src/lib/*.js` + `*.test.js`:

- `visibleRecents(recents, shown)` → slice de la lista según cuántos bloques de 5 están revelados. *(RF-1, RF-2, RF-7)*
- `hasMore(recents, shown)` → si quedan repos ocultos (alimenta la visibilidad del botón). *(RF-2, RF-3)*
- `nextShown(shown)` → `shown + 5` para el botón "cargar más". *(RF-2)*
- `canForget(repo, openPaths)` → `false` si el repo tiene alguna pestaña abierta (alimenta el estado deshabilitado). *(RF-6)*
- `isRepoOpen(repo, openPaths)` → `true` si alguna pestaña abierta coincide con el repo (alimenta la marca "Abierto"). *(RF-9)*

### 3. Svelte — `src/routes/+page.svelte`

- Estado nuevo: `shownRecents` (número de items revelados, inicia en 5). La lista renderizada pasa de `recents` a `visibleRecents(recents, shownRecents)`. *(RF-1, RF-2, RF-7)*
- Botón "cargar más" bajo `.cards`, visible solo si `hasMore(...)`. *(RF-2, RF-3)*
- Acción de quitar por card (icono/botón, sin confirmación) que llama `call("forget_recent", { path })` dentro del wrapper `fail()` existente; en éxito refresca `recents` vía `call("recents")` y **no** resetea `shownRecents`. *(RF-4, RF-5, RF-7, RF-8)*
- La acción de quitar del repo activo se renderiza deshabilitada (`canForget`). *(RF-6)*
- Texto visible en español ("Quitar", "Cargar más"). *(constitución 6)*

## Modelo de datos

Sin cambios de esquema. `recents.json` sigue siendo `Vec<Recent>` con `{ path, name, branch }`, tope 20. La paginación es solo de presentación (estado efímero `shownRecents` en el componente, no se persiste). La eliminación es la única mutación nueva y reusa el formato existente.

## Decisiones justificadas

| Decisión | Alternativa descartada | Por qué |
|---|---|---|
| Paginación en cliente (slice en JS) | Paginación en Rust (comando con offset/límite) | `recents` ya carga la lista completa (máx. 20) en `boot()`; un slice local es trivial y testeable. Paginar en Rust añadiría parámetros y un segundo comando sin beneficio. *(RF-1, RF-2)* |
| Eliminación vía comando Rust `forget_recent` | Filtrar solo en el estado Svelte | La constitución exige que la persistencia viva en Rust; filtrar en UI no sobreviviría al reinicio. *(RF-5)* |
| `shownRecents` independiente de `recents.length` | Recalcular visibles como `min(5, length)` tras quitar | Si el usuario cargó 10 y quita uno, colapsar a 5 viola RF-7; el contador solo crece con "cargar más" y el slice se acota solo. |
| Comparar `repo.path` con los paths de `tabs` (vía `sameWorktreePath`) para marcar/deshabilitar | Consultar al backend si un path está abierto | Las pestañas abiertas ya viven en el estado del cliente; una llamada extra por card es complejidad innecesaria. `sameWorktreePath` normaliza separadores. *(RF-6, RF-9)* |
| `forget` elimina por coincidencia exacta de `path` ya normalizado | Búsqueda por `name` o normalización difusa | `remember` ya guarda paths normalizados; coincidencia exacta evita borrar el repo equivocado. Path inexistente → no-op (idempotente). |
| Error de persistencia → `fail()` muestra error y `recents` no se muta | Optimistic UI con rollback | Más simple y garantiza RF-8 sin estado intermedio. |

## Estrategia de tests

### `cargo test` (`src-tauri/tests/ops.rs`)

Siguiendo el patrón existente (`HOME_LOCK`, `tempfile`, HOME falso para `data_dir()`):

- `forget` elimina una entrada existente y el resto se conserva en orden. *(RF-4, RF-5)*
- `forget` sobre path inexistente no falla ni altera la lista (idempotente). *(RF-4)*
- `forget` + `recents` en round-trip: lo eliminado no reaparece al releer `recents.json` (persistencia real en disco). *(RF-5)*
- `remember` tras `forget` puede reinsertar el repo (la eliminación no rompe el ciclo de vida). *(RF-5)*

### `npm test` (`src/lib/recents.test.js`)

- `visibleRecents` con ≤5 devuelve todo; con 7 devuelve los 5 primeros; con 12 y `shown=10` devuelve 10. *(RF-1, RF-2)*
- `hasMore` es `true` con 6 items y `shown=5`, `false` con 5 items o `shown=12`. *(RF-2, RF-3)*
- `nextShown` incrementa en bloques de 5. *(RF-2)*
- `canForget` devuelve `false` solo para el path activo. *(RF-6)*
- Caso RF-7 como test de integración del helper: lista de 12, `shown=10`, quitar uno → `visibleRecents(listaSinUno, 10)` sigue devolviendo 9 items visibles sin colapsar. *(RF-7)*

### Verificación manual

- `npm run tauri dev`: lista ≤5, "cargar más" por bloques, quitar persiste tras reiniciar, repo activo deshabilitado.

## Cobertura RF → componentes

| RF | store/lib.rs | recents.js | +page.svelte | Tests |
|---|---|---|---|---|
| RF-1 | | `visibleRecents` | slice inicial | npm |
| RF-2 | | `visibleRecents`, `hasMore`, `nextShown` | botón | npm |
| RF-3 | | `hasMore` | `{#if}` botón | npm |
| RF-4 | `forget`, comando | | handler sin confirmación | cargo + npm |
| RF-5 | `forget` (solo `recents.json`) | | llama comando | cargo |
| RF-6 | | `canForget` | disabled | npm |
| RF-7 | | `visibleRecents` con shown fijo | no reset de `shownRecents` | npm |
| RF-8 | `forget` devuelve `Err` | | `fail()` + no mutar `recents` | cargo (error path) |

Tareas: ver [`task.md`](./task.md).
