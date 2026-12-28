#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    let mut args = std::env::args().skip(1);
    let first = args.next();
    if let Some(action) = first.as_deref() {
        if matches!(action, "get" | "store" | "erase") {
            stashmango_lib::credential(action);
            return;
        }
    }
    // ssh ejecuta $SSH_ASKPASS con el prompt como argumento, no con "askpass".
    // La variable solo existe en el entorno del comando git que la necesita.
    if first.as_deref() == Some("askpass") || std::env::var_os("STASHMANGO_SSH_PASS_FILE").is_some() {
        stashmango_lib::askpass();
        return;
    }
    stashmango_lib::run()
}
