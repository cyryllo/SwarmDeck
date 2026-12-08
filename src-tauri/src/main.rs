// Bez dodatkowego okna konsoli na Windowsie w wersji wydanej - NIE USUWAĆ.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // `swarmdeck --czat` = wbudowany czat z Ollamą / LiteLLM, uruchamiany przez SwarmDeck w terminalu panelu.
    if std::env::args().nth(1).as_deref() == Some("--czat") {
        std::process::exit(swarmdeck_lib::czat_main());
    }
    swarmdeck_lib::run()
}
