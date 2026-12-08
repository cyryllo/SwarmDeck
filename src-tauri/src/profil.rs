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
            wzorce_czeka: vec![],
            wzorce_pracuje: vec![],
            cisza_ms: 1200,
            dolne_wiersze: 10,
        },
    ];
    // Ollama i LiteLLM: wbudowany czat SwarmDecka (`swarmdeck --czat`), nic nie trzeba instalować.
    // Bez wzorców - pisze = pracuje, cisza = gotowe.
    let ten_program = std::env::current_exe().map(|p| p.to_string_lossy().into_owned()).unwrap_or_else(|_| "swarmdeck".into());
    for (id, nazwa, rodzaj) in [("ollama", "Ollama (model lokalny)", Rodzaj::Ollama), ("litellm", "LiteLLM (router modeli)", Rodzaj::Litellm)] {
        lista.push(Profil {
            id: id.into(),
            nazwa: nazwa.into(),
            polecenie: ten_program.clone(),
            argumenty: s(&["--czat"]),
            czat: Some(rodzaj),
            zgoda: None,
            odmowa: None,
            wzorce_czeka: vec![],
            wzorce_pracuje: vec![],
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
