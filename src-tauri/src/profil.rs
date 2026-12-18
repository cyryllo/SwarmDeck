//! Profile agentów: co uruchomić i jak rozpoznać stan. Rozpoznawanie siedzi w profilu, nie w kodzie programu,
//! żeby dało się dodać własnego agenta (ekran „Agenci”: zmiany profili i własni agenci w agenci.json).

use crate::stan::Reguly;
use crate::zrodla::Rodzaj;
use serde::{Deserialize, Serialize};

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
    /// Agent zgłasza zdarzenia hookami (Claude Code) - SwarmDeck dokłada je przez `--settings`.
    pub hooki: bool,
    /// Jak uruchomić tego agenta w panelu okienkowym (ACP); None = tylko terminal.
    pub acp: Option<Acp>,
    /// Argumenty nowej sesji i wznowienia po ponownym uruchomieniu SwarmDecka; `{sesja}` = identyfikator
    /// rozmowy nadany przez SwarmDeck (UUID). Puste = agent startuje zawsze od nowa.
    #[serde(skip)]
    pub nowa_sesja: Vec<String>,
    #[serde(skip)]
    pub wznowienie: Vec<String>,
    /// Wzorce (wyrażenia regularne) na dolnych wierszach ekranu: czeka / pracuje.
    pub wzorce_czeka: Vec<String>,
    pub wzorce_pracuje: Vec<String>,
    #[serde(skip)]
    pub cisza_ms: u64,
    #[serde(skip)]
    pub dolne_wiersze: usize,
    /// Zmienne środowiskowe sesji („KLUCZ=wartość”) - z ekranu Agenci.
    pub zmienne: Vec<String>,
    /// Własny agent użytkownika (ekran Agenci) - dowolne polecenie.
    pub wlasny: bool,
}

/// Panel okienkowy: polecenie mówiące ACP (Agent Client Protocol) na stdin / stdout.
#[derive(Clone, Serialize, Debug)]
pub struct Acp {
    pub polecenie: String,
    pub argumenty: Vec<String>,
    /// Agent z ekranu Agenci, który instaluje to polecenie (nakładka ACP); None = ten sam program co terminal.
    pub nakladka: Option<String>,
}

fn acp(polecenie: &str, argumenty: &[&str], nakladka: Option<&str>) -> Option<Acp> {
    Some(Acp { polecenie: polecenie.into(), argumenty: argumenty.iter().map(|a| a.to_string()).collect(), nakladka: nakladka.map(String::from) })
}

/// Zmiany profilu wbudowanego agenta z ekranu Agenci (brak pola = domyślne z kodu).
#[derive(Clone, Default, Serialize, Deserialize, Debug, PartialEq)]
#[serde(default)]
pub struct Nadpisanie {
    pub polecenie: Option<String>,
    pub argumenty: Option<String>,
    pub zmienne: Option<String>,
    pub wzorce_czeka: Option<Vec<String>>,
    pub wzorce_pracuje: Option<Vec<String>>,
    pub zgoda: Option<String>,
    pub odmowa: Option<String>,
    pub hooki: Option<bool>,
    pub wznawianie: Option<bool>,
}

/// Własny agent: dowolne polecenie z własnymi wzorcami stanu.
#[derive(Clone, Default, Serialize, Deserialize, Debug, PartialEq)]
#[serde(default)]
pub struct WlasnyAgent {
    pub id: String,
    pub nazwa: String,
    pub polecenie: String,
    pub argumenty: String,
    pub zmienne: String,
    pub wzorce_czeka: Vec<String>,
    pub wzorce_pracuje: Vec<String>,
    pub zgoda: String,
    pub odmowa: String,
}

/// Ustawienia agentów z ekranu Agenci (~/.config/pl.cyryllo.swarmdeck/agenci.json).
#[derive(Clone, Default, Serialize, Deserialize, Debug, PartialEq)]
#[serde(default)]
pub struct UstawieniaAgentow {
    pub profile: std::collections::HashMap<String, Nadpisanie>,
    pub wlasne: Vec<WlasnyAgent>,
}

/// Argumenty z jednej linii tekstu, z cudzysłowami: `--model "gpt 5" -v` -> [--model, gpt 5, -v].
pub fn podziel_argumenty(t: &str) -> Vec<String> {
    let mut wynik = vec![];
    let mut biezacy = String::new();
    let mut cudzyslow: Option<char> = None;
    let mut cos = false;
    for c in t.chars() {
        match (c, cudzyslow) {
            ('"' | '\'', None) => {
                cudzyslow = Some(c);
                cos = true;
            }
            (c, Some(q)) if c == q => cudzyslow = None,
            (c, None) if c.is_whitespace() => {
                if cos {
                    wynik.push(std::mem::take(&mut biezacy));
                    cos = false;
                }
            }
            (c, _) => {
                biezacy.push(c);
                cos = true;
            }
        }
    }
    if cos {
        wynik.push(biezacy);
    }
    wynik
}

/// Zmienne „KLUCZ=wartość” z tekstu (linia albo średnik na zmienną); bez „=” pomijane.
pub fn podziel_zmienne(t: &str) -> Vec<String> {
    t.split(['\n', ';']).map(str::trim).filter(|z| z.contains('=') && !z.starts_with('=')).map(String::from).collect()
}

/// Wszystkie profile: wbudowane z nadpisaniami z ekranu Agenci + własni agenci użytkownika.
pub fn wszystkie(u: &UstawieniaAgentow) -> Vec<Profil> {
    let mut lista = wbudowane();
    for p in &mut lista {
        let Some(n) = u.profile.get(&p.id) else { continue };
        if let Some(v) = &n.polecenie {
            p.polecenie = v.clone();
        }
        if let Some(v) = &n.argumenty {
            p.argumenty = podziel_argumenty(v);
        }
        if let Some(v) = &n.zmienne {
            p.zmienne = podziel_zmienne(v);
        }
        if let Some(v) = &n.wzorce_czeka {
            p.wzorce_czeka = v.clone();
        }
        if let Some(v) = &n.wzorce_pracuje {
            p.wzorce_pracuje = v.clone();
        }
        if let Some(v) = &n.zgoda {
            p.zgoda = (!v.is_empty()).then(|| v.clone());
        }
        if let Some(v) = &n.odmowa {
            p.odmowa = (!v.is_empty()).then(|| v.clone());
        }
        if let Some(v) = n.hooki {
            p.hooki = v && p.id == "claude"; // hooki zna tylko Claude Code
        }
        if n.wznawianie == Some(false) {
            p.nowa_sesja.clear();
            p.wznowienie.clear();
        }
    }
    for w in &u.wlasne {
        lista.push(Profil {
            id: w.id.clone(),
            nazwa: w.nazwa.clone(),
            polecenie: w.polecenie.clone(),
            argumenty: podziel_argumenty(&w.argumenty),
            czat: None,
            zgoda: (!w.zgoda.is_empty()).then(|| w.zgoda.clone()),
            odmowa: (!w.odmowa.is_empty()).then(|| w.odmowa.clone()),
            hooki: false,
            acp: None,
            nowa_sesja: vec![],
            wznowienie: vec![],
            wzorce_czeka: w.wzorce_czeka.clone(),
            wzorce_pracuje: w.wzorce_pracuje.clone(),
            cisza_ms: 1500,
            dolne_wiersze: 12,
            zmienne: podziel_zmienne(&w.zmienne),
            wlasny: true,
        });
    }
    lista
}

/// Program `swarmdeck-czat` obok głównego (czat z modelami i odbiornik zdarzeń z hooków).
pub fn program_czatu() -> String {
    std::env::current_exe()
        .map(|p| p.with_file_name(if cfg!(windows) { "swarmdeck-czat.exe" } else { "swarmdeck-czat" }))
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|_| "swarmdeck-czat".into())
}

/// Ustawienia hooków dla `claude --settings`: każde ważne zdarzenie woła `swarmdeck-czat --zdarzenie`, które dopisuje je
/// do pliku zdarzeń sesji. Hooki z --settings łączą się z własnymi hookami użytkownika (jego zostają).
/// Do tego pasek stanu `swarmdeck-czat --pasek` - limity planu (kafel na Pulpicie); ten zastępuje pasek użytkownika,
/// więc `--pasek` woła go sam (polecenie w zmiennej SWARMDECK_PASEK, patrz limity.rs).
pub fn ustawienia_hookow(program_zdarzen: &str) -> String {
    let polecenie = format!("\"{program_zdarzen}\" --zdarzenie");
    let zdarzenia = ["UserPromptSubmit", "PreToolUse", "PostToolUse", "PermissionRequest", "Notification", "Stop", "StopFailure", "SessionStart"];
    let hooki: serde_json::Map<String, serde_json::Value> = zdarzenia
        .iter()
        .map(|z| (z.to_string(), serde_json::json!([{"hooks": [{"type": "command", "command": polecenie, "timeout": 10}]}])))
        .collect();
    let pasek = format!("\"{program_zdarzen}\" --pasek");
    serde_json::json!({ "hooks": hooki, "statusLine": { "type": "command", "command": pasek } }).to_string()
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
        // powłoka i SSH bez agenta na serwerze (z agentem sesja ma id i wzorce tego agenta - ssh::profil_zdalny)
        let powloka = matches!(self.id.as_str(), "powloka" | "ssh");
        let mut czeka = self.wzorce_czeka.clone();
        if powloka {
            czeka.extend(crate::stan::pytania_powloki());
        }
        let r = Reguly::z_wzorcow(&czeka, &self.wzorce_pracuje, self.cisza_ms, self.dolne_wiersze)?;
        Ok(if powloka { r.z_monitem() } else { r })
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
            hooki: true,
            acp: acp("claude-agent-acp", &[], Some("claude-acp")),
            nowa_sesja: s(&["--session-id", "{sesja}"]),
            wznowienie: s(&["--resume", "{sesja}"]),
            // okna dialogowe Claude Code (2.1.x, sprawdzone na żywo 2026-12-08): pytania o zgodę i zaufanie do katalogu
            // („Yes, I trust this folder”, stopka „Enter to confirm · Esc to cancel”) - hooki zgłaszają też zgodę same
            wzorce_czeka: s(&[
                r"(?i)do you want to (proceed|make this edit|create|allow|run|delete)",
                r"❯\s*1\.\s*Yes",
                r"(?i)trust this folder",
                r"(?i)enter to confirm",
                // pytanie z wyborem odpowiedzi (AskUserQuestion): „↑/↓ to navigate · Enter to select · Esc to cancel”
                r"(?i)enter to select.*esc to cancel",
            ]),
            wzorce_pracuje: s(&[r"(?i)esc to interrupt"]),
            cisza_ms: 1500,
            dolne_wiersze: 14,
            zmienne: vec![],
            wlasny: false,
        },
        Profil {
            id: "codex".into(),
            nazwa: "OpenAI Codex CLI".into(),
            polecenie: "codex".into(),
            argumenty: vec![],
            czat: None,
            zgoda: Some("y".into()),
            odmowa: Some("\x1b".into()),
            hooki: false,
            acp: acp("codex-acp", &[], Some("codex-acp")),
            nowa_sesja: vec![],
            wznowienie: vec![],
            wzorce_czeka: s(&[r"(?i)would you like to (run|make|apply)", r"(?i)allow command\?", r"(?i)yes, proceed"]),
            wzorce_pracuje: s(&[r"(?i)esc to interrupt"]),
            cisza_ms: 1500,
            dolne_wiersze: 14,
            zmienne: vec![],
            wlasny: false,
        },
        // Pozostali agenci z ekranu Agenci (2026-12-08; Aider usunięty 2026-12-09): wzorce WSTĘPNE z dokumentacji i makiety - do sprawdzenia
        // na żywo (za zgodą użytkownika); bez nich i tak działa ogólna reguła: pisze po Enterze = pracuje, cisza = gotowe.
        Profil {
            id: "gemini".into(),
            nazwa: "Gemini CLI".into(),
            polecenie: "gemini".into(),
            argumenty: vec![],
            czat: None,
            zgoda: Some("1".into()),
            odmowa: Some("\x1b".into()),
            hooki: false,
            acp: acp("gemini", &["--acp"], None),
            nowa_sesja: vec![],
            wznowienie: vec![],
            wzorce_czeka: s(&[r"(?i)allow execution", r"(?i)apply this change", r"(?i)waiting for user confirmation"]),
            wzorce_pracuje: s(&[r"(?i)esc to cancel"]),
            cisza_ms: 1500,
            dolne_wiersze: 14,
            zmienne: vec![],
            wlasny: false,
        },
        Profil {
            id: "qwen".into(),
            nazwa: "Qwen Code".into(),
            polecenie: "qwen".into(),
            argumenty: vec![],
            czat: None,
            zgoda: Some("1".into()),
            odmowa: Some("\x1b".into()),
            hooki: false,
            acp: None,
            nowa_sesja: vec![],
            wznowienie: vec![],
            wzorce_czeka: s(&[r"(?i)allow execution", r"(?i)apply this change", r"(?i)waiting for user confirmation"]),
            wzorce_pracuje: s(&[r"(?i)esc to cancel"]),
            cisza_ms: 1500,
            dolne_wiersze: 14,
            zmienne: vec![],
            wlasny: false,
        },
        Profil {
            id: "copilot".into(),
            nazwa: "GitHub Copilot CLI".into(),
            polecenie: "copilot".into(),
            argumenty: vec![],
            czat: None,
            zgoda: Some("1".into()),
            odmowa: Some("\x1b".into()),
            hooki: false,
            acp: None,
            nowa_sesja: vec![],
            wznowienie: vec![],
            wzorce_czeka: s(&[r"(?i)do you want to", r"(?i)allow .* to run"]),
            wzorce_pracuje: s(&[r"(?i)esc to (cancel|interrupt)"]),
            cisza_ms: 1500,
            dolne_wiersze: 14,
            zmienne: vec![],
            wlasny: false,
        },
        Profil {
            id: "opencode".into(),
            nazwa: "OpenCode".into(),
            polecenie: "opencode".into(),
            argumenty: vec![],
            czat: None,
            zgoda: None,
            odmowa: None,
            hooki: false,
            acp: None,
            nowa_sesja: vec![],
            wznowienie: vec![],
            wzorce_czeka: s(&[r"(?i)allow once", r"(?i)permission required"]),
            wzorce_pracuje: s(&[r"(?i)esc interrupt"]),
            cisza_ms: 1500,
            dolne_wiersze: 14,
            zmienne: vec![],
            wlasny: false,
        },
        Profil {
            id: "powloka".into(),
            nazwa: "Powłoka (terminal)".into(),
            polecenie: domyslna_powloka(),
            argumenty: vec![],
            czat: None,
            zgoda: None,
            odmowa: None,
            hooki: false,
            acp: None,
            nowa_sesja: vec![],
            wznowienie: vec![],
            wzorce_czeka: vec![],
            wzorce_pracuje: vec![],
            cisza_ms: 1200,
            dolne_wiersze: 10,
            zmienne: vec![],
            wlasny: false,
        },
        // SSH: połączenie z listy (Ustawienia → Połączenia SSH); argumenty `ssh` dokłada uruchom_sesje. Pytanie
        // o hasło = czeka. Z agentem na serwerze sesja bierze wzorce tego agenta (ssh::profil_zdalny).
        Profil {
            id: "ssh".into(),
            nazwa: "SSH (zdalny serwer)".into(),
            polecenie: "ssh".into(),
            argumenty: vec![],
            czat: None,
            zgoda: None,
            odmowa: None,
            hooki: false,
            acp: None,
            nowa_sesja: vec![],
            wznowienie: vec![],
            wzorce_czeka: crate::ssh::wzorce_czeka(),
            wzorce_pracuje: vec![],
            cisza_ms: 1200,
            dolne_wiersze: 10,
            zmienne: vec![],
            wlasny: false,
        },
    ];
    // Ollama i LiteLLM: czat SwarmDecka (program `swarmdeck-czat` obok głównego), nic nie trzeba instalować.
    // Pytanie o zgodę (zapis pliku, polecenie) = czeka; „model myśli…” / „polecenie działa…” = pracuje.
    let czat = program_czatu();
    for (id, nazwa, rodzaj) in [("ollama", "Ollama (model lokalny)", Rodzaj::Ollama), ("litellm", "LiteLLM (router modeli)", Rodzaj::Litellm)] {
        lista.push(Profil {
            id: id.into(),
            nazwa: nazwa.into(),
            polecenie: czat.clone(),
            argumenty: vec![],
            czat: Some(rodzaj),
            zgoda: Some("1\r".into()),
            odmowa: Some("2\r".into()),
            hooki: false,
            // ten sam czat w panelu okienkowym (ACP) - bez nakładki do instalowania
            acp: acp(&czat, &["--acp"], None),
            nowa_sesja: vec![],
            wznowienie: vec![],
            wzorce_czeka: s(&[r"Zezwolić\? 1 = tak", r"Allow\? 1 = yes"]),
            wzorce_pracuje: s(&[r"model myśli…|model is thinking…|polecenie działa…|command running…"]),
            cisza_ms: 1500,
            dolne_wiersze: 10,
            zmienne: vec![],
            wlasny: false,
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
            hooki: false,
            acp: acp(&program_czatu(), &["--udawany-acp"], None),
            nowa_sesja: vec![],
            wznowienie: vec![],
            wzorce_czeka: s(&[r"(?i)do you want to proceed"]),
            wzorce_pracuje: s(&[r"(?i)esc to interrupt"]),
            cisza_ms: 1200,
            dolne_wiersze: 10,
            zmienne: vec![],
            wlasny: false,
        });
    }
    lista
}

pub fn domyslna_powloka() -> String {
    if cfg!(windows) {
        "powershell.exe".into()
    } else {
        // macOS: domyślna powłoka to zsh (program z Findera może nie mieć SHELL)
        std::env::var("SHELL").unwrap_or_else(|_| if cfg!(target_os = "macos") { "/bin/zsh" } else { "bash" }.into())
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

#[cfg(test)]
#[test]
fn nadpisania_i_wlasni_agenci() {
    assert_eq!(podziel_argumenty(r#"--model "gpt 5" -v 'a b'"#), ["--model", "gpt 5", "-v", "a b"]);
    assert_eq!(podziel_zmienne("A=1\nzle\nB=x=y; C=3"), ["A=1", "B=x=y", "C=3"]);
    let mut u = UstawieniaAgentow::default();
    u.profile.insert("claude".into(), Nadpisanie { argumenty: Some("--model opus".into()), wznawianie: Some(false), hooki: Some(false), ..Default::default() });
    u.wlasne.push(WlasnyAgent { id: "wlasny-1".into(), nazwa: "Mój".into(), polecenie: "htop".into(), wzorce_czeka: vec!["pytanie".into()], ..Default::default() });
    let w = wszystkie(&u);
    let c = w.iter().find(|p| p.id == "claude").unwrap();
    assert_eq!(c.argumenty, ["--model", "opus"]);
    assert!(!c.hooki && c.argumenty_startu(Some("x"), true).is_empty(), "bez hooków i wznawiania");
    let m = w.iter().find(|p| p.id == "wlasny-1").unwrap();
    assert!(m.wlasny && m.reguly().is_ok() && m.zgoda.is_none());
}

#[cfg(test)]
#[test]
fn claude_pytanie_z_wyborem_to_czeka() {
    use crate::stan::{Rozpoznawanie, Stan};
    use std::time::Instant;
    let claude = wbudowane().into_iter().find(|p| p.id == "claude").unwrap();
    // stopka pytania AskUserQuestion w Claude Code (zrzut użytkownika 2026-12-09)
    let ekran = "❯ 1. Tak, uruchom czl-mint\n  2. Nie, tylko Flathub\n  3. Type something else\n\n↑/↓ to navigate · ←/→ to switch · Enter to select · Esc to cancel";
    let mut r = Rozpoznawanie::nowe(claude.reguly().unwrap());
    assert_eq!(r.ocen(ekran, Instant::now()), Some(Stan::Czeka));
}
