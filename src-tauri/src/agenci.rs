//! Ekran „Agenci”: katalog agentów konsolowych - czy są zainstalowani, w jakiej wersji, jaka jest najnowsza -
//! oraz instalacja / aktualizacja / odinstalowanie bez terminala.
//! Polecenia z oficjalnej dokumentacji agentów (sprawdzone 2026-12-08; zmieniają się - sprawdzać przy zmianach).
//! Wszystko BEZ sudo: Claude Code - jego instalator (~/.local/bin), paczki npm - `--prefix ~/.local`.
//! Niczego poza agentami nie instalujemy: brak npm = komunikat, co trzeba mieć. (Aider usunięty 2026-12-09 - decyzja użytkownika.)

use crate::jezyk::tr;
use serde::Serialize;
use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};
use std::time::Duration;

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Metoda {
    /// oficjalny skrypt instalacyjny (Claude Code)
    Skrypt,
    Npm,
}

pub struct Agent {
    pub id: &'static str,
    pub nazwa: &'static str,
    pub opis_pl: &'static str,
    pub opis_en: &'static str,
    pub program: &'static str,
    pub metoda: Metoda,
    /// paczka npm / PyPI (dla Claude Code - npm, tylko do sprawdzenia najnowszej wersji)
    pub paczka: &'static str,
}

pub const KATALOG: &[Agent] = &[
    Agent { id: "claude", nazwa: "Claude Code", opis_pl: "Agent Anthropic - kod, pliki, polecenia; hooki dają pewny stan", opis_en: "Anthropic's agent - code, files, commands; hooks give a reliable state", program: "claude", metoda: Metoda::Skrypt, paczka: "@anthropic-ai/claude-code" },
    Agent { id: "codex", nazwa: "OpenAI Codex CLI", opis_pl: "Agent OpenAI w terminalu", opis_en: "OpenAI's agent in the terminal", program: "codex", metoda: Metoda::Npm, paczka: "@openai/codex" },
    Agent { id: "gemini", nazwa: "Gemini CLI", opis_pl: "Agent Google - dla Gemini Code Assist (konta prywatne: Antigravity CLI)", opis_en: "Google's agent - for Gemini Code Assist (personal accounts: Antigravity CLI)", program: "gemini", metoda: Metoda::Npm, paczka: "@google/gemini-cli" },
    Agent { id: "qwen", nazwa: "Qwen Code", opis_pl: "Agent Qwen, działa też na modelach lokalnych", opis_en: "Qwen's agent, also works with local models", program: "qwen", metoda: Metoda::Npm, paczka: "@qwen-code/qwen-code" },
    Agent { id: "copilot", nazwa: "GitHub Copilot CLI", opis_pl: "Agent GitHub - wymaga konta z Copilotem", opis_en: "GitHub's agent - needs an account with Copilot", program: "copilot", metoda: Metoda::Npm, paczka: "@github/copilot" },
    Agent { id: "opencode", nazwa: "OpenCode", opis_pl: "Otwarty agent, wielu dostawców modeli", opis_en: "Open agent, many model providers", program: "opencode", metoda: Metoda::Npm, paczka: "@opencode/cli" },
    // nakładki ACP - panel okienkowy (rozmowa zamiast terminala) dla agentów, które nie mówią ACP same
    Agent { id: "claude-acp", nazwa: "Claude Code (ACP)", opis_pl: "Nakładka do panelu okienkowego; korzysta z zainstalowanego Claude Code", opis_en: "Add-on for the window panel; uses the installed Claude Code", program: "claude-agent-acp", metoda: Metoda::Npm, paczka: "@agentclientprotocol/claude-agent-acp" },
    Agent { id: "codex-acp", nazwa: "Codex (ACP)", opis_pl: "Nakładka do panelu okienkowego (zawiera własnego Codexa)", opis_en: "Add-on for the window panel (comes with its own Codex)", program: "codex-acp", metoda: Metoda::Npm, paczka: "@agentclientprotocol/codex-acp" },
];

pub fn agent(id: &str) -> Option<&'static Agent> {
    KATALOG.iter().find(|a| a.id == id)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Akcja {
    Instaluj,
    Aktualizuj,
    Odinstaluj,
}

/// Polecenie powłoki dla akcji (pokazywane też użytkownikowi w dymku).
pub fn polecenie(a: &Agent, akcja: Akcja) -> String {
    if cfg!(windows) {
        return polecenie_windows(a, akcja);
    }
    match (a.metoda, akcja) {
        (Metoda::Skrypt, Akcja::Instaluj) => "curl -fsSL https://claude.ai/install.sh | bash".into(),
        (Metoda::Skrypt, Akcja::Aktualizuj) => "claude update".into(),
        (Metoda::Skrypt, Akcja::Odinstaluj) => "rm -f ~/.local/bin/claude && rm -rf ~/.local/share/claude".into(),
        // npm bez sudo: wszystko do ~/.local (program w ~/.local/bin)
        (Metoda::Npm, Akcja::Instaluj | Akcja::Aktualizuj) => format!("npm install -g --prefix ~/.local {}@latest", a.paczka),
        (Metoda::Npm, Akcja::Odinstaluj) => format!("npm uninstall -g --prefix ~/.local {}", a.paczka),
    }
}

fn polecenie_windows(a: &Agent, akcja: Akcja) -> String {
    match (a.metoda, akcja) {
        (Metoda::Skrypt, Akcja::Instaluj) => "irm https://claude.ai/install.ps1 | iex".into(),
        (Metoda::Skrypt, Akcja::Aktualizuj) => "claude update".into(),
        (Metoda::Skrypt, Akcja::Odinstaluj) => "Remove-Item -Force $HOME\\.local\\bin\\claude.exe; Remove-Item -Recurse -Force $HOME\\.local\\share\\claude".into(),
        // na Windowsie globalne paczki npm są i tak w profilu użytkownika - bez uprawnień administratora
        (Metoda::Npm, Akcja::Instaluj | Akcja::Aktualizuj) => format!("npm install -g {}@latest", a.paczka),
        (Metoda::Npm, Akcja::Odinstaluj) => format!("npm uninstall -g {}", a.paczka),
    }
}

/// Czego brakuje do instalacji (None = można instalować). Sprawdzane w PATH z powłoki logowania.
pub fn brakuje(a: &Agent, znajdz: impl Fn(&str) -> bool) -> Option<String> {
    match a.metoda {
        Metoda::Npm if !znajdz("npm") => Some(tr("wymaga Node.js (npm)", "needs Node.js (npm)").into()),
        Metoda::Skrypt if !cfg!(windows) && !znajdz("curl") => Some(tr("wymaga curl", "needs curl").into()),
        _ => None,
    }
}

/// Pierwszy numer wersji w tekście („claude 2.1.340 (Claude Code)” -> 2.1.340).
pub fn numer_wersji(t: &str) -> Option<String> {
    let re = regex::Regex::new(r"\d+\.\d+(\.\d+)?([-.][0-9A-Za-z.]+)?").ok()?;
    re.find(t).map(|m| m.as_str().to_string())
}

/// Wersja zainstalowanego programu (`program --version`, z limitem czasu).
pub fn wersja(sciezka_programu: &std::path::Path, path: &str) -> Option<String> {
    let mut proces = crate::bez_okna(&mut Command::new(sciezka_programu))
        .arg("--version")
        .env("PATH", path)
        .env("NO_COLOR", "1")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .inspect_err(|e| eprintln!("swarmdeck: {} --version: {e}", sciezka_programu.display()))
        .ok()?;
    let start = std::time::Instant::now();
    loop {
        if proces.try_wait().ok()?.is_some() {
            break;
        }
        if start.elapsed() > Duration::from_secs(10) {
            let _ = proces.kill();
            return None;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let w = proces.wait_with_output().ok()?;
    numer_wersji(&format!("{}{}", String::from_utf8_lossy(&w.stdout), String::from_utf8_lossy(&w.stderr)))
}

/// Najnowsza wersja z rejestru npm albo PyPI.
pub fn najnowsza(a: &Agent) -> Option<String> {
    let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(8))).build().into();
    let (url, wskaznik) = (format!("https://registry.npmjs.org/{}/latest", a.paczka), "/version");
    let json: serde_json::Value = agent.get(&url).call().ok()?.body_mut().read_json().ok()?;
    json.pointer(wskaznik)?.as_str().map(String::from)
}

/// Uruchamia akcję w powłoce (bez terminala dla użytkownika); każda linia wyjścia idzie do `linia`.
/// Zwraca kod wyjścia.
pub fn wykonaj(polecenie: &str, path: &str, mut linia: impl FnMut(String)) -> Result<i32, String> {
    let mut cmd = if cfg!(windows) {
        let mut c = Command::new("powershell");
        // błędy PowerShella też do wyjścia (jak `exec 2>&1` w bashu) - inaczej okno instalacji nie pokaże, co poszło źle
        c.args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-Command", &format!("& {{ {polecenie} }} 2>&1 | Out-String -Stream")]);
        c
    } else {
        let mut c = Command::new("bash");
        c.args(["-c", &format!("exec 2>&1\n{polecenie}")]);
        c
    };
    let mut proces = crate::bez_okna(&mut cmd)
        .env("PATH", path)
        .env("NO_COLOR", "1")
        .env("CI", "1") // bez pytań i animacji w instalatorach
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| e.to_string())?;
    if let Some(wy) = proces.stdout.take() {
        for l in BufReader::new(wy).lines().map_while(Result::ok) {
            // paski postępu przewijają linię przez \r - pokazujemy ostatni stan
            let l = l.rsplit('\r').next().unwrap_or("").trim_end().to_string();
            if !l.is_empty() {
                linia(l);
            }
        }
    }
    Ok(proces.wait().map_err(|e| e.to_string())?.code().unwrap_or(-1))
}

#[cfg(test)]
mod testy {
    use super::*;

    #[test]
    fn numery_wersji() {
        assert_eq!(numer_wersji("2.1.340 (Claude Code)").as_deref(), Some("2.1.340"));
        assert_eq!(numer_wersji("codex-cli 0.98.0").as_deref(), Some("0.98.0"));
        assert_eq!(numer_wersji("qwen 0.86.2.dev").as_deref(), Some("0.86.2.dev"));
        assert_eq!(numer_wersji("brak"), None);
    }

    #[test]
    fn polecenia_bez_sudo() {
        for a in KATALOG {
            for akcja in [Akcja::Instaluj, Akcja::Aktualizuj, Akcja::Odinstaluj] {
                assert!(!polecenie(a, akcja).contains("sudo"), "{} {akcja:?}", a.id);
            }
        }
        assert_eq!(polecenie(agent("codex").unwrap(), Akcja::Instaluj), "npm install -g --prefix ~/.local @openai/codex@latest");
    }

    #[test]
    fn wykonaj_przekazuje_linie_i_kod() {
        let mut linie = vec![];
        let kod = wykonaj("echo jeden; echo dwa >&2; printf 'pasek 10%%\\rpasek 100%%\\n'; exit 3", &std::env::var("PATH").unwrap(), |l| linie.push(l)).unwrap();
        assert_eq!(kod, 3);
        assert_eq!(linie, ["jeden", "dwa", "pasek 100%"]);
    }
}
