//! Limity planu Claude (Pro / Max): zużycie limitu 5-godzinnego i tygodniowego + czas odnowienia - kafel na Pulpicie.
//! Źródło (oficjalne): pole `rate_limits` w danych paska stanu Claude Code (statusLine,
//! https://code.claude.com/docs/en/statusline.md). SwarmDeck podpina swój pasek przez `--settings` (obok hooków):
//! `swarmdeck-czat --pasek` dopisuje limity do pliku zdarzeń sesji, a na ekran oddaje wynik WŁASNEGO paska
//! użytkownika (statusLine z --settings zastępuje jego ustawienie, więc wołamy go sami - patrz `pasek_uzytkownika`).
//! Limity są wspólne dla konta, więc trzymamy jeden, ostatnio zgłoszony stan (z dowolnej sesji Claude).

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::Path;

/// Jedno okno limitu.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Okno {
    /// zużycie 0-100
    pub procent: f64,
    /// kiedy się odnowi (sekundy od 1970)
    pub odnowienie: u64,
}

/// Ostatnie znane limity konta.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Limity {
    pub piec_godzin: Option<Okno>,
    pub tydzien: Option<Okno>,
    /// kiedy przyszły (milisekundy od 1970)
    pub czas: u64,
    /// sesja SwarmDecka, która je zgłosiła
    pub sesja: String,
}

/// Jedno okno limitu Codexa - długość okna podaje sam Codex (5 h, tydzień; na darmowym koncie 30 dni).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct OknoCodexa {
    pub procent: f64,
    /// kiedy się odnowi (sekundy od 1970, 0 = nie wiadomo)
    pub odnowienie: u64,
    /// długość okna w minutach (0 = nie wiadomo)
    pub minuty: u64,
}

/// Ostatnie znane limity Codexa (plan ChatGPT) - z `quota/status` nakładki codex-acp, wspólne dla konta.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LimityCodexa {
    pub okna: Vec<OknoCodexa>,
    pub czas: u64,
    pub sesja: String,
}

fn okno(v: &Value) -> Option<Okno> {
    let procent = v.get("used_percentage")?.as_f64()?;
    let odnowienie = v.get("resets_at").and_then(|r| r.as_u64().or_else(|| r.as_f64().map(|f| f as u64))).unwrap_or(0);
    Some(Okno { procent: procent.clamp(0.0, 100.0), odnowienie })
}

/// `rate_limits` z paska stanu -> limity (None, gdy nie ma żadnego okna, np. logowanie kluczem API).
pub fn z_paska(rate_limits: &Value, sesja: &str, czas: u64) -> Option<Limity> {
    let piec_godzin = rate_limits.get("five_hour").and_then(okno);
    let tydzien = rate_limits.get("seven_day").and_then(okno);
    (piec_godzin.is_some() || tydzien.is_some()).then(|| Limity { piec_godzin, tydzien, czas, sesja: sesja.into() })
}

fn polecenie_paska(plik: &Path) -> Option<String> {
    let v: Value = serde_json::from_str(&std::fs::read_to_string(plik).ok()?).ok()?;
    v.get("statusLine")?.get("command")?.as_str().map(str::to_string).filter(|p| !p.trim().is_empty())
}

/// Własny pasek stanu użytkownika (polecenie), jak wybrałby go Claude Code: ustawienia projektu lokalne, projektu,
/// potem użytkownika (~/.claude albo CLAUDE_CONFIG_DIR). Pomijamy nasz własny pasek (gdyby ktoś go skopiował).
pub fn pasek_uzytkownika(projekt: &Path, katalog_claude: &Path) -> Option<String> {
    [projekt.join(".claude").join("settings.local.json"), projekt.join(".claude").join("settings.json"), katalog_claude.join("settings.json")]
        .iter()
        .filter_map(|p| polecenie_paska(p))
        .find(|p| !p.contains("swarmdeck-czat"))
}

#[cfg(test)]
mod testy {
    use super::*;
    use serde_json::json;

    #[test]
    fn limity_z_paska_stanu() {
        let v = json!({ "five_hour": { "used_percentage": 42.5, "resets_at": 1_800_000_000u64 }, "seven_day": { "used_percentage": 18, "resets_at": 1_800_300_000u64 } });
        let l = z_paska(&v, "s1", 5).unwrap();
        assert_eq!(l.piec_godzin, Some(Okno { procent: 42.5, odnowienie: 1_800_000_000 }));
        assert_eq!(l.tydzien.unwrap().procent, 18.0);
        assert_eq!((l.czas, l.sesja.as_str()), (5, "s1"));
    }

    #[test]
    fn brak_okien_to_brak_limitow_a_jedno_okno_wystarczy() {
        assert!(z_paska(&json!({}), "s", 0).is_none(), "klucz API - nic");
        assert!(z_paska(&json!({ "spend_limit": { "x": 1 } }), "s", 0).is_none());
        let l = z_paska(&json!({ "seven_day": { "used_percentage": 120.0 } }), "s", 0).unwrap();
        assert!(l.piec_godzin.is_none());
        assert_eq!(l.tydzien.unwrap(), Okno { procent: 100.0, odnowienie: 0 }, "przycięte do 100, brak czasu = 0");
    }

    #[test]
    fn pasek_uzytkownika_projekt_przed_uzytkownikiem() {
        let k = std::env::temp_dir().join(format!("swarmdeck-pasek-{}", std::process::id()));
        let (projekt, claude) = (k.join("projekt"), k.join("claude"));
        std::fs::create_dir_all(projekt.join(".claude")).unwrap();
        std::fs::create_dir_all(&claude).unwrap();
        assert_eq!(pasek_uzytkownika(&projekt, &claude), None);
        std::fs::write(claude.join("settings.json"), r#"{"statusLine":{"type":"command","command":"~/pasek.sh"}}"#).unwrap();
        assert_eq!(pasek_uzytkownika(&projekt, &claude).as_deref(), Some("~/pasek.sh"));
        std::fs::write(projekt.join(".claude").join("settings.json"), r#"{"statusLine":{"command":"npx ccstatus"}}"#).unwrap();
        assert_eq!(pasek_uzytkownika(&projekt, &claude).as_deref(), Some("npx ccstatus"));
        std::fs::write(projekt.join(".claude").join("settings.local.json"), r#"{"statusLine":{"command":"\"/opt/x/swarmdeck-czat\" --pasek"}}"#).unwrap();
        assert_eq!(pasek_uzytkownika(&projekt, &claude).as_deref(), Some("npx ccstatus"), "nasz pasek pominięty");
        let _ = std::fs::remove_dir_all(&k);
    }
}
