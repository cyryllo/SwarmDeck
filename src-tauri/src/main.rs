// Bez dodatkowego okna konsoli na Windowsie w wersji wydanej - NIE USUWAĆ.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    swarmdeck_lib::run()
}
