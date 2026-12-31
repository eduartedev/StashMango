# Tareas — Gestión de repositorios recientes

Spec: [`spec.md`](./spec.md) · Plan: [`plan.md`](./plan.md)

- [x] **T1 — Helper puro `recents.js` + tests** *(RF-1, RF-2, RF-3, RF-6, RF-7)*
  Crear `src/lib/recents.js` con `visibleRecents`, `hasMore`, `nextShown`, `canForget` y `src/lib/recents.test.js` cubriendo todos los casos del plan.
  *Hecho cuando:* `npm test` pasa con los tests nuevos en verde.

- [x] **T2 — `store::forget` + tests Rust** *(RF-4, RF-5)*
  Añadir `forget` en `src-tauri/src/store.rs` y tests en `src-tauri/tests/ops.rs`: elimina existente, idempotente en path inexistente, round-trip de persistencia.
  *Hecho cuando:* `cargo test` pasa con los tests nuevos en verde.

- [x] **T3 — Comando Tauri `forget_recent`** *(RF-4, RF-5, RF-8)*
  Registrar el comando en `lib.rs` y en `invoke_handler`, delegando en `store::forget`.
  *Hecho cuando:* el comando aparece en `invoke_handler` y compila sin warnings nuevos.

- [x] **T4 — Paginación en `+page.svelte`** *(RF-1, RF-2, RF-3, RF-7)*
  Estado `shownRecents` inicializado en 5, render con `visibleRecents`, botón "cargar más" condicionado por `hasMore` que incrementa con `nextShown`.
  *Hecho cuando:* en `tauri dev` la home muestra 5 cards, el botón revela bloques de 5 y desaparece al agotar la lista.

- [x] **T5 — Acción de quitar en cards** *(RF-4, RF-5, RF-6, RF-7, RF-8)*
  Botón de quitar por card (deshabilitado en el repo activo vía `canForget`), llama `forget_recent` dentro de `fail()`, refresca `recents` con `call("recents")` sin resetear `shownRecents`.
  *Hecho cuando:* quitar elimina al instante sin confirmación, persiste tras reiniciar, el activo está deshabilitado y quitar con bloques cargados no colapsa la lista.

- [x] **T6 — Marcar repos abiertos y bloquear su eliminación** *(RF-6, RF-9)*
  `isRepoOpen`/`canForget` comparan contra todos los paths de `tabs`; badge "Abierto" en la card y ✕ deshabilitada para cualquier repo con pestaña abierta.
  *Hecho cuando:* una card con tab abierto muestra la marca "Abierto" y su ✕ deshabilitada (activa o en segundo plano); las demás siguen quitables.
