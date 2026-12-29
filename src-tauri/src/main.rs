// Evita que se abra una consola junto a la aplicación en Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    limpiador_lib::run()
}
