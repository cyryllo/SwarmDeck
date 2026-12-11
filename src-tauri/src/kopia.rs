//! Kopia ustawień (Ustawienia → Ogólne → Eksportuj / Importuj): jeden plik JSON z plikami ustawień programu -
//! szablony, połączenia SSH (bez haseł - tych SwarmDeck nie trzyma), agenci, źródła Ollama / LiteLLM, internet,
//! ustawienia programu, ostatnie katalogi. Otwarte sesje NIE wchodzą (do tego „Zapisz wszystkie jako szablon…”).
//! Klucze API domyślnie są wycinane; import kopii bez kluczy zostawia klucze, które już są na tym komputerze.

use crate::jezyk::tr;
use serde_json::{json, Map, Value};
use std::path::Path;

/// Części kopii: nazwa w pliku kopii -> plik w katalogu ustawień.
pub const CZESCI: &[(&str, &str)] = &[
    ("program", "program.json"),
    ("agenci", "agenci.json"),
    ("szablony", "szablony.json"),
    ("ssh", "ssh.json"),
    ("zrodla", "zrodla.json"),
    ("internet", "internet.json"),
    ("katalogi", "katalogi.json"),
    ("wiedza", "wiedza.json"),
];

/// Pliki, w których bywają klucze - zapis tylko dla właściciela (0600).
const PRYWATNE: &[&str] = &["agenci", "zrodla", "internet"];

/// Zmienna środowiskowa agenta wyglądająca na sekret (OPENAI_API_KEY, GITHUB_TOKEN...).
fn czy_tajna(nazwa: &str) -> bool {
    let n = nazwa.to_ascii_uppercase();
    ["KEY", "TOKEN", "SECRET", "PASSWORD", "PASSWD"].iter().any(|s| n.contains(s))
}

fn zmienne(t: &str) -> Vec<(String, String)> {
    crate::profil::podziel_zmienne(t)
        .into_iter()
        .filter_map(|z| z.split_once('=').map(|(n, w)| (n.trim().to_string(), w.to_string())))
        .collect()
}

fn polacz_zmienne(lista: &[(String, String)]) -> String {
    lista.iter().map(|(n, w)| format!("{n}={w}")).collect::<Vec<_>>().join("\n")
}

/// „A=1; OPENAI_API_KEY=sk-…” -> „A=1\nOPENAI_API_KEY=”.
fn zmienne_bez_kluczy(t: &str) -> String {
    let lista: Vec<_> = zmienne(t).into_iter().map(|(n, w)| if czy_tajna(&n) { (n, String::new()) } else { (n, w) }).collect();
    polacz_zmienne(&lista)
}

/// Puste sekrety z kopii dostają wartość, która już jest na tym komputerze; reszta bez zmian.
fn zmienne_uzupelnij(z_kopii: &str, obecne: &str) -> String {
    let obecne = zmienne(obecne);
    let mut lista = zmienne(z_kopii);
    let mut zmiana = false;
    for (n, w) in &mut lista {
        if w.is_empty() && czy_tajna(n) {
            if let Some((_, o)) = obecne.iter().find(|(on, ow)| on == n && !ow.is_empty()) {
                *w = o.clone();
                zmiana = true;
            }
        }
    }
    if zmiana { polacz_zmienne(&lista) } else { z_kopii.to_string() }
}

fn ustaw_tekst(o: &mut Value, pole: &str, f: impl Fn(&str) -> String) {
    if let Some(t) = o.get(pole).and_then(Value::as_str).map(&f) {
        o[pole] = Value::String(t);
    }
}

/// Wycina klucze z części kopii.
fn usun_klucze(czesc: &str, v: &mut Value) {
    match czesc {
        "zrodla" => {
            for z in v.as_array_mut().into_iter().flatten() {
                ustaw_tekst(z, "klucz", |_| String::new());
            }
        }
        "internet" => ustaw_tekst(v, "ollama_klucz", |_| String::new()),
        "agenci" => {
            for p in v.get_mut("profile").and_then(Value::as_object_mut).into_iter().flat_map(|m| m.values_mut()) {
                ustaw_tekst(p, "zmienne", zmienne_bez_kluczy);
            }
            for a in v.get_mut("wlasne").and_then(Value::as_array_mut).into_iter().flatten() {
                ustaw_tekst(a, "zmienne", zmienne_bez_kluczy);
            }
        }
        _ => {}
    }
}

/// Przy imporcie: puste klucze z kopii uzupełnia tymi, które już są (źródło po adresie, agent po id).
fn uzupelnij_klucze(czesc: &str, v: &mut Value, obecne: &Value) {
    let tekst = |o: &Value, pole: &str| o.get(pole).and_then(Value::as_str).unwrap_or("").to_string();
    match czesc {
        "zrodla" => {
            let stare = obecne.as_array().cloned().unwrap_or_default();
            for z in v.as_array_mut().into_iter().flatten() {
                if tekst(z, "klucz").is_empty() {
                    let adres = tekst(z, "adres");
                    if let Some(k) = stare.iter().find(|s| tekst(s, "adres") == adres).map(|s| tekst(s, "klucz")).filter(|k| !k.is_empty()) {
                        z["klucz"] = Value::String(k);
                    }
                }
            }
        }
        "internet" => {
            if tekst(v, "ollama_klucz").is_empty() && !tekst(obecne, "ollama_klucz").is_empty() {
                v["ollama_klucz"] = Value::String(tekst(obecne, "ollama_klucz"));
            }
        }
        "agenci" => {
            if let Some(m) = v.get_mut("profile").and_then(Value::as_object_mut) {
                for (id, p) in m.iter_mut() {
                    let stare = obecne.get("profile").and_then(|o| o.get(id)).map(|o| tekst(o, "zmienne")).unwrap_or_default();
                    ustaw_tekst(p, "zmienne", |t| zmienne_uzupelnij(t, &stare));
                }
            }
            let wlasne = obecne.get("wlasne").and_then(Value::as_array).cloned().unwrap_or_default();
            for a in v.get_mut("wlasne").and_then(Value::as_array_mut).into_iter().flatten() {
                let id = tekst(a, "id");
                let stare = wlasne.iter().find(|w| tekst(w, "id") == id).map(|w| tekst(w, "zmienne")).unwrap_or_default();
                ustaw_tekst(a, "zmienne", |t| zmienne_uzupelnij(t, &stare));
            }
        }
        _ => {}
    }
}

fn czytaj(plik: &Path) -> Option<Value> {
    serde_json::from_str(&std::fs::read_to_string(plik).ok()?).ok()
}

/// Zapis przez plik tymczasowy (przerwany zapis nie psuje ustawień); pliki z kluczami - tylko dla właściciela.
pub fn zapisz(plik: &Path, tresc: &str, prywatny: bool) -> Result<(), String> {
    if let Some(k) = plik.parent() {
        std::fs::create_dir_all(k).map_err(|e| e.to_string())?;
    }
    let tymczasowy = plik.with_extension("tmp");
    std::fs::write(&tymczasowy, tresc).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    if prywatny {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&tymczasowy, std::fs::Permissions::from_mode(0o600));
    }
    #[cfg(not(unix))]
    let _ = prywatny;
    std::fs::rename(&tymczasowy, plik).map_err(|e| e.to_string())
}

/// Kopia ustawień z katalogu ustawień. `interfejs` - ustawienia trzymane w oknie (język), dołączone bez zmian.
pub fn eksport(katalog: &Path, klucze: bool, interfejs: Value, wersja: &str) -> Value {
    let mut czesci = Map::new();
    for (nazwa, plik) in CZESCI {
        if let Some(mut v) = czytaj(&katalog.join(plik)) {
            if !klucze {
                usun_klucze(nazwa, &mut v);
            }
            czesci.insert((*nazwa).into(), v);
        }
    }
    json!({ "swarmdeck_kopia": 1, "wersja": wersja, "klucze": klucze, "interfejs": interfejs, "czesci": czesci })
}

/// Przywraca kopię do katalogu ustawień (części z kopii zastępują obecne). Zwraca przywrócone części
/// i ustawienia okna (język) do zastosowania w interfejsie.
pub fn import(katalog: &Path, kopia: &Value) -> Result<(Vec<String>, Value), String> {
    if kopia.get("swarmdeck_kopia").and_then(Value::as_u64) != Some(1) {
        return Err(tr("To nie jest plik kopii ustawień SwarmDecka.", "This is not a SwarmDeck settings backup file.").into());
    }
    let czesci = kopia.get("czesci").and_then(Value::as_object).ok_or_else(|| tr("Kopia jest pusta.", "The backup is empty.").to_string())?;
    let mut przywrocone = vec![];
    for (nazwa, plik) in CZESCI {
        let Some(v) = czesci.get(*nazwa) else { continue };
        let mut v = v.clone();
        let sciezka = katalog.join(plik);
        if let Some(obecne) = czytaj(&sciezka) {
            uzupelnij_klucze(nazwa, &mut v, &obecne);
        }
        let tekst = serde_json::to_string_pretty(&v).map_err(|e| e.to_string())?;
        zapisz(&sciezka, &tekst, PRYWATNE.contains(nazwa))?;
        przywrocone.push((*nazwa).to_string());
    }
    Ok((przywrocone, kopia.get("interfejs").cloned().unwrap_or(Value::Null)))
}

#[cfg(test)]
mod testy {
    use super::*;

    fn katalog(nazwa: &str) -> std::path::PathBuf {
        let k = std::env::temp_dir().join(format!("swarmdeck-kopia-{nazwa}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&k);
        std::fs::create_dir_all(&k).unwrap();
        k
    }

    fn pisz(k: &Path, plik: &str, v: Value) {
        std::fs::write(k.join(plik), v.to_string()).unwrap();
    }

    fn ustawienia(k: &Path) {
        pisz(k, "zrodla.json", json!([{ "id": "a", "rodzaj": "litellm", "nazwa": "router", "adres": "localhost:4000", "klucz": "sk-tajny", "model": "" }]));
        pisz(k, "internet.json", json!({ "wyszukiwarka": "ollama", "searxng": "", "ollama_klucz": "ol-tajny" }));
        pisz(k, "agenci.json", json!({ "profile": { "codex": { "zmienne": "OPENAI_API_KEY=sk-x; RUST_LOG=info" } }, "wlasne": [{ "id": "w1", "zmienne": "GITHUB_TOKEN=gh-y" }] }));
        pisz(k, "ssh.json", json!([{ "id": "p1", "host": "serwer" }]));
        pisz(k, "szablony.json", json!([{ "id": "sz1", "nazwa": "Mój" }]));
    }

    #[test]
    fn eksport_bez_kluczy_wycina_sekrety_a_reszte_zostawia() {
        let k = katalog("bez");
        ustawienia(&k);
        let v = eksport(&k, false, json!({ "jezyk": "pl" }), "0.5.5");
        let tekst = v.to_string();
        for sekret in ["sk-tajny", "ol-tajny", "sk-x", "gh-y"] {
            assert!(!tekst.contains(sekret), "w kopii został sekret {sekret}");
        }
        assert_eq!(v["czesci"]["agenci"]["profile"]["codex"]["zmienne"], "OPENAI_API_KEY=\nRUST_LOG=info");
        assert_eq!(v["czesci"]["ssh"][0]["host"], "serwer");
        assert_eq!(v["czesci"]["szablony"][0]["nazwa"], "Mój");
        assert_eq!(v["interfejs"]["jezyk"], "pl");
        assert!(v["czesci"].get("program").is_none(), "brak pliku = brak części");
        let _ = std::fs::remove_dir_all(&k);
    }

    #[test]
    fn eksport_z_kluczami_ma_sekrety() {
        let k = katalog("z");
        ustawienia(&k);
        let tekst = eksport(&k, true, Value::Null, "0.5.5").to_string();
        assert!(tekst.contains("sk-tajny") && tekst.contains("ol-tajny") && tekst.contains("gh-y"));
        let _ = std::fs::remove_dir_all(&k);
    }

    #[test]
    fn import_kopii_bez_kluczy_zostawia_obecne_klucze() {
        let k = katalog("imp");
        ustawienia(&k);
        let mut kopia = eksport(&k, false, Value::Null, "0.5.5");
        kopia["czesci"]["ssh"] = json!([{ "id": "p2", "host": "nowy" }]);
        let (czesci, _) = import(&k, &kopia).unwrap();
        assert!(czesci.contains(&"ssh".to_string()) && czesci.contains(&"zrodla".to_string()));
        assert_eq!(czytaj(&k.join("ssh.json")).unwrap()[0]["host"], "nowy");
        assert_eq!(czytaj(&k.join("zrodla.json")).unwrap()[0]["klucz"], "sk-tajny");
        assert_eq!(czytaj(&k.join("internet.json")).unwrap()["ollama_klucz"], "ol-tajny");
        let agenci = czytaj(&k.join("agenci.json")).unwrap();
        assert_eq!(agenci["profile"]["codex"]["zmienne"], "OPENAI_API_KEY=sk-x\nRUST_LOG=info");
        assert_eq!(agenci["wlasne"][0]["zmienne"], "GITHUB_TOKEN=gh-y");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let tryb = std::fs::metadata(k.join("zrodla.json")).unwrap().permissions().mode() & 0o777;
            assert_eq!(tryb, 0o600, "plik z kluczami tylko dla właściciela");
        }
        let _ = std::fs::remove_dir_all(&k);
    }

    #[test]
    fn import_odrzuca_obcy_plik() {
        let k = katalog("obcy");
        assert!(import(&k, &json!({ "cos": 1 })).is_err());
        let _ = std::fs::remove_dir_all(&k);
    }
}
