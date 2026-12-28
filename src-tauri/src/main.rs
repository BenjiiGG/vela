// Sin consola en las compilaciones finales de Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    if let Err(error) = vela_lib::run() {
        eprintln!("VELA no ha podido arrancar: {error}");
        std::process::exit(1);
    }
}
