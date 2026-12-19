// Pas de console noire derrière le launcher en version finale
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    solvarix_lib::run()
}
