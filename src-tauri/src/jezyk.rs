//! Język komunikatów backendu (błędy pokazywane w interfejsie, czat w nowych sesjach).
//! Interfejs ustawia go poleceniem `ustaw_jezyk` przy starcie i przy każdej zmianie.

use std::sync::atomic::{AtomicBool, Ordering};

static ANGIELSKI: AtomicBool = AtomicBool::new(false);

pub fn ustaw(jezyk: &str) {
    ANGIELSKI.store(jezyk == "en", Ordering::Relaxed);
}

pub fn angielski() -> bool {
    ANGIELSKI.load(Ordering::Relaxed)
}

/// Tekst w bieżącym języku.
pub fn tr(pl: &'static str, en: &'static str) -> &'static str {
    if angielski() { en } else { pl }
}
