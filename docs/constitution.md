# Constitución de StashMango

1. Stack: Tauri 2, Svelte 5, Rust estable y el `git` del sistema. No se añade framework, base de datos ni runtime extra.
2. Spec: todo cambio de comportamiento se escribe primero en una spec. Si spec y código discrepan, se corrige el código.
3. Capas: Git, disco, red y secretos viven en Rust. Svelte solo pinta estado y llama comandos; no ejecuta Git ni persiste datos.
4. Tests: cada regla de negocio tiene test automático (`cargo test` en el núcleo, `npm test` en helpers JS). Un bug se cierra con un test que fallaba antes del arreglo.
5. Datos: el estado Git vive en el repositorio. Preferencias y metadatos van en JSON en el directorio de la app. Tokens solo en el llavero del sistema.
6. Idioma: identificadores, archivos y commits en inglés. Mensajes al usuario y errores visibles en español.
