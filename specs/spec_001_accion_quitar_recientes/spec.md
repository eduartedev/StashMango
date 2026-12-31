# Spec — Gestión de repositorios recientes

## Contexto

La pantalla de inicio muestra la lista de repositorios recientes (`recents`, persistida en `recents.json`, tope actual de 20). Hoy la lista se muestra completa y no se puede editar.

## Requisitos funcionales (EARS)

- **RF-1** — CUANDO la pantalla de inicio se carga, el sistema DEBE mostrar como máximo los 5 repositorios recientes más prioritarios. *Por qué:* la lista completa puede saturar la vista inicial; los más recientes son los de uso probable.

- **RF-2** — MIENTRAS existan repositorios recientes no visibles, el sistema DEBE ofrecer un botón "cargar más" que, AL pulsarlo, DEBE revelar el siguiente bloque de 5 repositorios. *Por qué:* el usuario puede acceder al resto sin cargar la lista entera de golpe.

- **RF-3** — CUANDO no queden repositorios recientes ocultos, el sistema NO DEBE mostrar el botón "cargar más". *Por qué:* el botón sin efecto confunde al usuario.

- **RF-4** — CUANDO el usuario activa la acción de quitar en un repo reciente, el sistema DEBE eliminarlo de inmediato, sin pedir confirmación. *Por qué:* la acción es reversible solo reabriendo el repo; una confirmación añade fricción innecesaria.

- **RF-5** — CUANDO el usuario quita un repo reciente, el sistema DEBE eliminarlo únicamente de la lista de recientes persistida, sin tocar el repositorio en disco, las pestañas abiertas ni ninguna otra parte de la app. *Por qué:* "quitar de recientes" no debe destruir ni cerrar trabajo del usuario.

- **RF-6** — CUANDO el repo de un item tiene una pestaña abierta (activa o en segundo plano), el sistema DEBE mostrar la acción de quitar deshabilitada para ese elemento. *Por qué:* quitar de recientes un repo en uso produciría una entrada obsoleta inmediata; `refresh` lo reinserta al volver a su pestaña.

- **RF-7** — SI el usuario ha cargado bloques adicionales y quita un repo, el sistema DEBE mantener visibles los repositorios ya revelados (el contador de cargados se ajusta, no colapsa). *Por qué:* colapsar la lista mientras el usuario interactúa con ella es desconcertante.

- **RF-8** — SI la eliminación falla al persistirse, el sistema DEBE informar del error y conservar el repo en la lista. *Por qué:* la UI no debe reflejar un estado que no se guardó.

- **RF-9** — CUANDO un repo reciente tiene una pestaña abierta, el sistema DEBE mostrar una marca "Abierto" visible en su card. *Por qué:* el usuario debe distinguir de un vistazo qué repos están en uso antes de intentar quitarlos.

- **RF-10** — EL SISTEMA DEBE normalizar las rutas de recientes a un único formato (sin prefijo `\\?\` de Windows, separadores `/`) tanto al guardar como al comparar. *Por qué:* hoy conviven `E:/repo` y `\\?\E:\repo`, lo que duplica entradas, muestra paths rotos y rompe la comparación con las pestañas abiertas.

## Fuera de alcance

- Deshacer la eliminación de un repo reciente.
- Eliminar el repositorio del disco o del sistema de archivos.
- Reordenar, buscar o filtrar la lista de recientes.
- Quitar varios repos de una vez.
- Cambiar el tope de almacenamiento de `recents.json` (sigue en 20).
- Cualquier cambio en el resto de la app fuera de la lista de recientes de la pantalla de inicio.

## Criterios de finalización

- [ ] La lista muestra máximo 5 repos al inicio y el botón "cargar más" revela bloques de 5 hasta agotar la lista.
- [ ] El botón desaparece cuando no quedan repos ocultos.
- [ ] Cada item (salvo el repo activo) tiene acción de quitar inmediata, sin confirmación.
- [ ] Quitar persiste en `recents.json` vía comando Rust y sobrevive a reiniciar la app; el repo en disco no se ve afectado.
- [ ] La acción de quitar del repo activo aparece deshabilitada.
- [ ] Quitar con bloques cargados no colapsa lo ya visible.
- [ ] Tests automatizados cubren: paginación de 5, eliminación persistente, caso del repo activo y fallo de persistencia (regla 4 de la constitución).
- [ ] `npm test` y `cargo test` pasan.
