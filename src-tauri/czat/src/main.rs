// swarmdeck-czat - czat z modelem z Ollamy / LiteLLM w terminalu panelu SwarmDecka (opis w lib.rs).
// `swarmdeck-czat --zdarzenie` - hook agenta (Claude Code) zgłasza zdarzenie sesji do SwarmDecka;
// `swarmdeck-czat --pasek` - pasek stanu Claude Code (limity planu do SwarmDecka + pasek użytkownika).
fn main() {
    if std::env::args().nth(1).as_deref() == Some("--zdarzenie") {
        std::process::exit(swarmdeck_czat::zdarzenie());
    }
    if std::env::args().nth(1).as_deref() == Some("--udawany-acp") {
        std::process::exit(swarmdeck_czat::udawany_acp::uruchom());
    }
    // czat z modelem w panelu okienkowym (ACP po stdio) zamiast w terminalu
    if std::env::args().nth(1).as_deref() == Some("--acp") {
        std::process::exit(swarmdeck_czat::acp::uruchom());
    }
    if std::env::args().nth(1).as_deref() == Some("--pasek") {
        std::process::exit(swarmdeck_czat::pasek());
    }
    std::process::exit(swarmdeck_czat::uruchom());
}
