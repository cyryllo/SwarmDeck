//! Profile agentów: co uruchomić i jak rozpoznać stan. Rozpoznawanie siedzi w profilu, nie w kodzie programu,
//! żeby dało się dodać własnego agenta (później: profile z pliku + ekran „Agenci”).

use crate::stan::Reguly;
use crate::zrodla::Rodzaj;
use serde::Serialize;

#[derive(Clone, Serialize)]
pub struct Profil {
    pub id: String,
    pub nazwa: String,
    pub polecenie: String,
    pub argumenty: Vec<String>,
    /// Czat z modelem (Ollama / LiteLLM) - w „Nowej sesji” trzeba podać adres i model.
    pub czat: Option<Rodzaj>,
    /// Co wysłać do terminala, gdy użytkownik kliknie „Zezwól” / „Odrzuć” (Pulpit, widok sesji).
    pub zgoda: Option<String>,
    pub odmowa: Option<String>,
    /// Argumenty nowej sesji i wznowienia po ponownym uruchomieniu SwarmDecka; `{sesja}` = identyfikator
    /// rozmowy nadany przez SwarmDeck (UUID). Puste = agent startuje zawsze od nowa.
    #[serde(skip)]
    pub nowa_sesja: Vec<String>,
    #[serde(skip)]
    pub wznowienie: Vec<String>,
    #[serde(skip)]
    pub wzorce_czeka: Vec<String>,
    #[serde(skip)]
    pub wzorce_pracuje: Vec<String>,
    #[serde(skip)]
    pub cisza_ms: u64,
    #[serde(skip)]
    pub dolne_wiersze: usize,
}

impl Profil {
    /// Argumenty startu sesji: nowa rozmowa albo wznowienie rozmowy `sesja` (jeśli agent to umie).
    pub fn argumenty_startu(&self, sesja: Option<&str>, wznow: bool) -> Vec<String> {
        let Some(sesja) = sesja else { return vec![] };
        let wzor = if wznow { &self.wznowienie } else { &self.nowa_sesja };
        wzor.iter().map(|a| a.replace("{sesja}", sesja)).collect()
    }

    pub fn wznawia(&self) -> bool {
        !self.wznowienie.is_empty()
    }

    pub fn reguly(&self) -> Result<Reguly, String> {
        Reguly::z_wzorcow(&self.wzorce_czeka, &self.wzorce_pracuje, self.cisza_ms, self.dolne_wiersze)
    }
}

/// Udawany agent do testów i trybu pokazowego (SWARMDECK_DEMO=1) - bez prawdziwego modelu.
pub const UDAWANY_AGENT: &str = include_str!("udawany_agent.sh");

fn s(v: &[&str]) -> Vec<String> {
    v.iter().map(|x| x.to_string()).collect()
}

pub fn wbudowane() -> Vec<Profil> {
    // Wzorce agentów sprawdzone na ich ekranach z 2026 r.; do weryfikacji na żywo (za zgodą użytkownika),
    // bo agenci zmieniają teksty. „esc to interrupt” pokazują Claude Code i Codex w czasie pracy.
    let mut lista = vec![
        Profil {
            id: "claude".into(),
            nazwa: "Claude Code".into(),
            polecenie: "claude".into(),
            argumenty: vec![],
            czat: None,
            // okno zgody Claude Code: cyfra wybiera opcję, Esc = nie
            zgoda: Some("1".into()),
            odmowa: Some("\x1b".into()),
            // własny identyfikator rozmowy - po ponownym uruchomieniu każda sesja wraca do SWOJEJ rozmowy
            nowa_sesja: s(&["--session-id", "{sesja}"]),
            wznowienie: s(&["--resume", "{sesja}"]),
            wzorce_czeka: s(&[r"(?i)do you want to (proceed|make this edit|create|allow|run|delete)", r"❯\s*1\.\s*Yes"]),
            wzorce_pracuje: s(&[r"(?i)esc to interrupt"]),
            cisza_ms: 1500,
            dolne_wiersze: 14,
        },
        Profil {
            id: "codex".into(),
            nazwa: "OpenAI Codex CLI".into(),
            polecenie: "codex".into(),
            argumenty: vec![],
            czat: None,
            zgoda: Some("y".into()),
            odmowa: Some("\x1b".into()),
            nowa_sesja: vec![],
            wznowienie: vec![],
            wzorce_czeka: s(&[r"(?i)would you like to (run|make|apply)", r"(?i)allow command\?", r"(?i)yes, proceed"]),
            wzorce_pracuje: s(&[r"(?i)esc to interrupt"]),
            cisza_ms: 1500,
            dolne_wiersze: 14,
        },
        Profil {
            id: "powloka".into(),
            nazwa: "Powłoka (terminal)".into(),
            polecenie: domyslna_powloka(),
            argumenty: vec![],
            czat: None,
            zgoda: None,
            odmowa: None,
            nowa_sesja: vec![],
            wznowienie: vec![],
            wzorce_czeka: vec![],
            wzorce_pracuje: vec![],
            cisza_ms: 1200,
            dolne_wiersze: 10,
        },
    ];
    // Ollama i LiteLLM: czat SwarmDecka (program `swarmdeck-czat` obok głównego), nic nie trzeba instalować.
    // Pytanie o zgodę (zapis pliku, polecenie) = czeka; „model myśli…” / „polecenie działa…” = pracuje.
    let czat = std::env::current_exe()
        .map(|p| p.with_file_name(if cfg!(windows) { "swarmdeck-czat.exe" } else { "swarmdeck-czat" }))
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|_| "swarmdeck-czat".into());
    for (id, nazwa, rodzaj) in [("ollama", "Ollama (model lokalny)", Rodzaj::Ollama), ("litellm", "LiteLLM (router modeli)", Rodzaj::Litellm)] {
        lista.push(Profil {
            id: id.into(),
            nazwa: nazwa.into(),
            polecenie: czat.clone(),
            argumenty: vec![],
            czat: Some(rodzaj),
            zgoda: Some("1\r".into()),
            odmowa: Some("2\r".into()),
            nowa_sesja: vec![],
            wznowienie: vec![],
            wzorce_czeka: s(&[r"Zezwolić\? 1 = tak", r"Allow\? 1 = yes"]),
            wzorce_pracuje: s(&[r"model myśli…|model is thinking…|polecenie działa…|command running…"]),
            cisza_ms: 1500,
            dolne_wiersze: 10,
        });
    }
    if cfg!(unix) {
        lista.push(Profil {
            id: "udawany".into(),
            nazwa: "Udawany agent (test)".into(),
            polecenie: "bash".into(),
            argumenty: s(&["-c", UDAWANY_AGENT, "udawany-agent"]),
            czat: None,
            zgoda: Some("1\r".into()),
            odmowa: Some("2\r".into()),
            nowa_sesja: vec![],
            wznowienie: vec![],
            wzorce_czeka: s(&[r"(?i)do you want to proceed"]),
            wzorce_pracuje: s(&[r"(?i)esc to interrupt"]),
            cisza_ms: 1200,
            dolne_wiersze: 10,
        });
    }
    lista
}

pub fn domyslna_powloka() -> String {
    if cfg!(windows) {
        "powershell.exe".into()
    } else {
        std::env::var("SHELL").unwrap_or_else(|_| "bash".into())
    }
}

#[cfg(test)]
#[test]
fn argumenty_nowej_sesji_i_wznowienia() {
    let p = wbudowane();
    let claude = p.iter().find(|x| x.id == "claude").unwrap();
    assert_eq!(claude.argumenty_startu(Some("abc"), false), ["--session-id", "abc"]);
    assert_eq!(claude.argumenty_startu(Some("abc"), true), ["--resume", "abc"]);
    assert!(claude.argumenty_startu(None, true).is_empty());
    let powloka = p.iter().find(|x| x.id == "powloka").unwrap();
    assert!(!powloka.wznawia() && powloka.argumenty_startu(Some("abc"), true).is_empty());
}

#[cfg(test)]
#[test]
fn czat_pytanie_o_zgode_to_czeka_a_myslenie_to_praca() {
    use crate::stan::{Rozpoznawanie, Stan};
    use std::time::Instant;
    let ollama = wbudowane().into_iter().find(|p| p.id == "ollama").unwrap();
    // teksty dokładnie takie, jakie wypisuje swarmdeck-czat (czat/src/narzedzia.rs, lib.rs)
    for (ekran, stan) in [
        ("Model chce uruchomić polecenie (w piaskownicy):\n  $ npm test\nZezwolić? 1 = tak, 2 = nie", Stan::Czeka),
        ("The model wants to create the file a.txt\nAllow? 1 = yes, 2 = no, 3 = yes, until the session ends", Stan::Czeka),
        ("⠋ model myśli… (Ctrl+C przerywa)", Stan::Pracuje),
        ("⠙ model is thinking… (Ctrl+C stops)", Stan::Pracuje),
        ("⏳ polecenie działa… (Ctrl+C przerywa)", Stan::Pracuje),
        ("⏳ command running… (Ctrl+C stops it)", Stan::Pracuje),
    ] {
        let mut r = Rozpoznawanie::nowe(ollama.reguly().unwrap());
        assert_eq!(r.ocen(ekran, Instant::now()), Some(stan), "{ekran}");
    }
}
