//! Rozpoznawanie stanu sesji: pracuje / czeka / gotowe / bezczynna.
//!
//! Czysta logika (bez terminala i bez Tauri), żeby dało się ją testować na sztucznych ekranach i czasie.
//! Źródła informacji, od najpewniejszego:
//! 1. wzorce z profilu agenta na dolnych wierszach ekranu (np. „Do you want to proceed?” = czeka,
//!    „esc to interrupt” = pracuje),
//! 2. ruch na wyjściu po tym, jak użytkownik wysłał polecenie (Enter) = pracuje,
//! 3. cisza po pracy = gotowe.
//! Zdarzenia od samego agenta (hooki Claude Code: wysłane polecenie, prośba o zgodę, koniec odpowiedzi) są pewniejsze
//! niż ekran i mają pierwszeństwo - ekran zostaje jako zapas (agenci bez hooków, zmienione teksty agenta).

use regex::Regex;
use serde::Serialize;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Stan {
    Pracuje,
    Czeka,
    Gotowe,
    Bezczynna,
}

/// Skompilowane reguły z profilu agenta.
#[derive(Clone)]
pub struct Reguly {
    pub czeka: Vec<Regex>,
    pub pracuje: Vec<Regex>,
    /// Po ilu ms ciszy uznajemy, że praca się skończyła.
    pub cisza: Duration,
    /// Ile dolnych (niepustych) wierszy ekranu sprawdzać wzorcami - pytania agentów są na dole,
    /// a wyżej może stać zwykły tekst z tymi samymi słowami.
    pub dolne_wiersze: usize,
}

impl Reguly {
    pub fn z_wzorcow(czeka: &[String], pracuje: &[String], cisza_ms: u64, dolne_wiersze: usize) -> Result<Self, String> {
        let kompiluj = |w: &[String]| -> Result<Vec<Regex>, String> {
            w.iter().map(|s| Regex::new(s).map_err(|e| format!("zły wzorzec „{s}”: {e}"))).collect()
        };
        Ok(Self { czeka: kompiluj(czeka)?, pracuje: kompiluj(pracuje)?, cisza: Duration::from_millis(cisza_ms), dolne_wiersze })
    }
}

/// Zdarzenie zgłoszone przez agenta (hook), już przetłumaczone na to, co znaczy dla stanu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ZdarzenieAgenta {
    /// użytkownik wysłał polecenie albo agent używa narzędzia
    Praca,
    /// agent prosi o zgodę
    Czeka,
    /// agent skończył odpowiadać
    Koniec,
}

/// Co dla stanu znaczy zdarzenie z hooka Claude Code (None = nic).
pub fn z_hooka(z: &serde_json::Value) -> Option<ZdarzenieAgenta> {
    match z["hook_event_name"].as_str()? {
        // pytanie z wyborem odpowiedzi i akceptacja planu - narzędzia, które czekają na człowieka
        "PreToolUse" if czeka_na_czlowieka(z) => Some(ZdarzenieAgenta::Czeka),
        "UserPromptSubmit" | "PreToolUse" | "PostToolUse" => Some(ZdarzenieAgenta::Praca),
        "PermissionRequest" => Some(ZdarzenieAgenta::Czeka),
        "Notification" if z["notification_type"].as_str() == Some("permission_prompt") => Some(ZdarzenieAgenta::Czeka),
        "Stop" | "StopFailure" => Some(ZdarzenieAgenta::Koniec),
        _ => None,
    }
}

/// Narzędzie agenta, które samo w sobie jest pytaniem do użytkownika (Claude Code: AskUserQuestion, ExitPlanMode).
pub fn czeka_na_czlowieka(z: &serde_json::Value) -> bool {
    matches!(z["tool_name"].as_str(), Some("AskUserQuestion" | "ExitPlanMode"))
}

pub struct Rozpoznawanie {
    reguly: Reguly,
    stan: Stan,
    /// Użytkownik wysłał polecenie (Enter) - ruch na wyjściu od teraz to praca, nie echo pisania.
    uzbrojona: bool,
    /// Od uzbrojenia (albo od wykrycia wzorca) była praca - po ciszy przejdziemy w „gotowe”.
    pracowala: bool,
    ostatnie_wyjscie: Option<Instant>,
    /// Agent zgłosił prośbę o zgodę - czeka, dopóki użytkownik nie odpowie albo agent nie ruszy dalej.
    czeka_z_hooka: bool,
    /// Agent zgłosił koniec odpowiedzi - przy następnej ocenie „gotowe” bez czekania na ciszę.
    koniec_z_hooka: bool,
}

impl Rozpoznawanie {
    pub fn nowe(reguly: Reguly) -> Self {
        Self {
            reguly,
            stan: Stan::Bezczynna,
            uzbrojona: false,
            pracowala: false,
            ostatnie_wyjscie: None,
            czeka_z_hooka: false,
            koniec_z_hooka: false,
        }
    }

    pub fn stan(&self) -> Stan {
        self.stan
    }

    pub fn dolne_wiersze(&self) -> usize {
        self.reguly.dolne_wiersze
    }

    pub fn wyjscie(&mut self, teraz: Instant) {
        self.ostatnie_wyjscie = Some(teraz);
    }

    pub fn wejscie(&mut self, dane: &[u8]) {
        if dane.contains(&b'\r') || dane.contains(&b'\n') {
            self.uzbrojona = true;
        }
        // każdy klawisz przy prośbie o zgodę = odpowiedź (cyfra, Enter, Esc)
        self.czeka_z_hooka = false;
    }

    pub fn zdarzenie(&mut self, z: ZdarzenieAgenta, teraz: Instant) {
        match z {
            ZdarzenieAgenta::Praca => {
                // jak świeży ruch na ekranie: dalej pracę podtrzymuje kręciołek agenta, a po przerwaniu (Esc -
                // agent wtedy nie zgłasza końca) zwykła cisza da „gotowe”
                self.ostatnie_wyjscie = Some(teraz);
                self.uzbrojona = true;
                self.pracowala = true;
                self.czeka_z_hooka = false;
                self.koniec_z_hooka = false;
            }
            ZdarzenieAgenta::Czeka => {
                self.czeka_z_hooka = true;
                self.uzbrojona = true;
                self.pracowala = true;
            }
            ZdarzenieAgenta::Koniec => {
                self.czeka_z_hooka = false;
                self.koniec_z_hooka = true;
            }
        }
    }

    /// Użytkownik zobaczył sesję (kliknął panel) - „gotowe” gaśnie do „bezczynna”.
    pub fn widziana(&mut self) -> Option<Stan> {
        if self.stan == Stan::Gotowe {
            self.stan = Stan::Bezczynna;
            return Some(self.stan);
        }
        None
    }

    /// Ocena na podstawie dolnych wierszy ekranu. Zwraca nowy stan, jeśli się zmienił.
    pub fn ocen(&mut self, dol_ekranu: &str, teraz: Instant) -> Option<Stan> {
        let pasuje = |w: &[Regex]| w.iter().any(|r| r.is_match(dol_ekranu));
        let swiezy_ruch = self.ostatnie_wyjscie.is_some_and(|t| teraz.duration_since(t) < self.reguly.cisza);

        let nowy = if pasuje(&self.reguly.czeka) || self.czeka_z_hooka {
            // Po odpowiedzi na pytanie agent zwykle pracuje dalej - liczymy to jako pracę.
            self.uzbrojona = true;
            self.pracowala = true;
            Stan::Czeka
        } else if self.koniec_z_hooka {
            // agent sam powiedział, że skończył - nie czekamy na ciszę na ekranie
            self.koniec_z_hooka = false;
            self.pracowala = false;
            self.uzbrojona = false;
            Stan::Gotowe
        } else if pasuje(&self.reguly.pracuje) || (self.uzbrojona && swiezy_ruch) {
            self.pracowala = true;
            Stan::Pracuje
        } else if self.pracowala {
            self.pracowala = false;
            self.uzbrojona = false;
            Stan::Gotowe
        } else if self.stan == Stan::Gotowe {
            Stan::Gotowe
        } else {
            Stan::Bezczynna
        };

        if nowy != self.stan {
            self.stan = nowy;
            Some(nowy)
        } else {
            None
        }
    }
}

/// Dolne `n` niepustych wierszy tekstu ekranu (pomijamy puste wiersze pod treścią).
pub fn dolne(tekst: &str, n: usize) -> String {
    let wiersze: Vec<&str> = tekst.trim_end().lines().collect();
    let od = wiersze.len().saturating_sub(n);
    wiersze[od..].join("\n")
}

#[cfg(test)]
mod testy {
    use super::*;

    fn reguly() -> Reguly {
        Reguly::z_wzorcow(&[r"(?i)do you want to proceed".into()], &[r"(?i)esc to interrupt".into()], 1000, 5).unwrap()
    }

    #[test]
    fn start_jest_bezczynny_a_rysowanie_bez_entera_to_nie_praca() {
        let mut r = Rozpoznawanie::nowe(reguly());
        let t = Instant::now();
        r.wyjscie(t); // agent rysuje swój ekran powitalny
        assert_eq!(r.ocen("Witaj\n> ", t), None);
        assert_eq!(r.stan(), Stan::Bezczynna);
        r.wejscie(b"abc"); // echo pisania
        r.wyjscie(t);
        assert_eq!(r.ocen("> abc", t), None);
    }

    #[test]
    fn enter_ruch_cisza_daje_pracuje_potem_gotowe_potem_widziana() {
        let mut r = Rozpoznawanie::nowe(reguly());
        let t = Instant::now();
        r.wejscie(b"zrob to\r");
        r.wyjscie(t);
        assert_eq!(r.ocen("> zrob to", t), Some(Stan::Pracuje));
        let pozniej = t + Duration::from_millis(1500);
        assert_eq!(r.ocen("Zrobione.\n> ", pozniej), Some(Stan::Gotowe));
        assert_eq!(r.ocen("Zrobione.\n> ", pozniej + Duration::from_secs(5)), None, "gotowe trwa do obejrzenia");
        assert_eq!(r.widziana(), Some(Stan::Bezczynna));
    }

    #[test]
    fn wzorce_ekranu_wygrywaja_z_cisza() {
        let mut r = Rozpoznawanie::nowe(reguly());
        let t = Instant::now();
        // praca bez Entera (np. zadanie podane w argumencie) - rozpoznana po „esc to interrupt”
        assert_eq!(r.ocen("⠋ Myślę... (esc to interrupt)", t), Some(Stan::Pracuje));
        let t2 = t + Duration::from_secs(10);
        assert_eq!(r.ocen("Do you want to proceed?\n❯ 1. Yes", t2), Some(Stan::Czeka));
        assert_eq!(r.ocen("Do you want to proceed?\n❯ 1. Yes", t2 + Duration::from_secs(60)), None, "czeka mimo ciszy");
        // po odpowiedzi pytanie znika, agent pracuje dalej, potem cisza
        assert_eq!(r.ocen("✔ zgoda\n⠋ Pracuję (esc to interrupt)", t2), Some(Stan::Pracuje));
        assert_eq!(r.ocen("Gotowe.\n> ", t2 + Duration::from_secs(70)), Some(Stan::Gotowe));
    }

    #[test]
    fn zdarzenia_agenta_maja_pierwszenstwo_przed_ekranem() {
        let mut r = Rozpoznawanie::nowe(reguly());
        let t = Instant::now();
        r.zdarzenie(ZdarzenieAgenta::Praca, t);
        assert_eq!(r.ocen("", t), Some(Stan::Pracuje), "polecenie wysłane - pracuje, choć ekran cichy");
        // prośba o zgodę, której ekranowe wzorce nie znają (np. zmieniony tekst agenta)
        r.zdarzenie(ZdarzenieAgenta::Czeka, t);
        assert_eq!(r.ocen("Nowy tekst pytania agenta", t + Duration::from_secs(9)), Some(Stan::Czeka));
        assert_eq!(r.ocen("Nowy tekst pytania agenta", t + Duration::from_secs(60)), None, "czeka mimo ciszy");
        r.wejscie(b"1"); // użytkownik odpowiedział
        r.wyjscie(t + Duration::from_secs(61));
        assert_eq!(r.ocen("⠋ Running… (esc to interrupt)", t + Duration::from_secs(61)), Some(Stan::Pracuje));
        // koniec od agenta - od razu gotowe, bez czekania na ciszę
        r.wyjscie(t + Duration::from_secs(62));
        r.zdarzenie(ZdarzenieAgenta::Koniec, t);
        assert_eq!(r.ocen("Zrobione.", t + Duration::from_secs(62)), Some(Stan::Gotowe));
    }

    #[test]
    fn pytanie_agenta_z_hooka_to_czeka() {
        use serde_json::json;
        assert_eq!(z_hooka(&json!({"hook_event_name": "PreToolUse", "tool_name": "AskUserQuestion"})), Some(ZdarzenieAgenta::Czeka));
        assert_eq!(z_hooka(&json!({"hook_event_name": "PreToolUse", "tool_name": "ExitPlanMode"})), Some(ZdarzenieAgenta::Czeka));
        assert_eq!(z_hooka(&json!({"hook_event_name": "PreToolUse", "tool_name": "Bash"})), Some(ZdarzenieAgenta::Praca));
        // po odpowiedzi agent pracuje dalej
        assert_eq!(z_hooka(&json!({"hook_event_name": "PostToolUse", "tool_name": "AskUserQuestion"})), Some(ZdarzenieAgenta::Praca));
    }

    #[test]
    fn dolne_wiersze_pomijaja_pusty_dol_i_stary_tekst() {
        let ekran = "Do you want to proceed?\na\nb\nc\nd\ne\nf\n\n\n";
        assert_eq!(dolne(ekran, 3), "d\ne\nf");
        let mut r = Rozpoznawanie::nowe(reguly());
        assert_eq!(r.ocen(&dolne(ekran, 5), Instant::now()), None, "stare pytanie wysoko na ekranie się nie liczy");
    }
}
