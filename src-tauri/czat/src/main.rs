// swarmdeck-czat - czat z modelem z Ollamy / LiteLLM w terminalu panelu SwarmDecka (opis w lib.rs).
// `swarmdeck-czat --zdarzenie` - hook agenta (Claude Code) zgłasza zdarzenie sesji do SwarmDecka.
fn main() {
    if std::env::args().nth(1).as_deref() == Some("--zdarzenie") {
        std::process::exit(swarmdeck_czat::zdarzenie());
    }
    std::process::exit(swarmdeck_czat::uruchom());
}
