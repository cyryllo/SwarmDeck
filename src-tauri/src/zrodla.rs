//! Źródła modeli lokalnych: Ollama i router LiteLLM. SwarmDeck niczego tu nie instaluje - tylko się łączy
//! (adres IP:port, dla LiteLLM opcjonalny klucz). Lista zapisana w ustawieniach programu; przy pierwszym
//! uruchomieniu odczytana z LamaDecka, jeśli jest zainstalowany.

use serde::{Deserialize, Serialize};
use std::path::Path;
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Rodzaj {
    Ollama,
    Litellm,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Zrodlo {
    pub id: String,
    pub rodzaj: Rodzaj,
    pub nazwa: String,
    /// Jak wpisał użytkownik: „192.168.1.5:11434”, „http://serwer:4000/v1” itp.
    pub adres: String,
    #[serde(default)]
    pub klucz: String,
    /// Ostatnio wybrany model z tego źródła.
    #[serde(default)]
    pub model: String,
}

/// Adres bazowy bez końcowego „/” i „/v1”, zawsze z http(s)://.
pub fn adres_bazowy(adres: &str) -> String {
    let mut a = adres.trim().trim_end_matches('/').to_string();
    if let Some(bez) = a.strip_suffix("/v1") {
        a = bez.to_string();
    }
    if !a.starts_with("http://") && !a.starts_with("https://") {
        a = format!("http://{a}");
    }
    a
}

pub fn lista_modeli(z: &Zrodlo) -> Result<Vec<String>, String> {
    let baza = adres_bazowy(&z.adres);
    let url = match z.rodzaj {
        Rodzaj::Ollama => format!("{baza}/api/tags"),
        Rodzaj::Litellm => format!("{baza}/v1/models"),
    };
    let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(4))).build().into();
    let mut zapytanie = agent.get(&url);
    if !z.klucz.is_empty() {
        zapytanie = zapytanie.header("Authorization", &format!("Bearer {}", z.klucz));
    }
    let json: serde_json::Value = match zapytanie.call() {
        Ok(mut odp) => odp.body_mut().read_json().map_err(|e| format!("dziwna odpowiedź z {url}: {e}"))?,
        Err(ureq::Error::StatusCode(401 | 403)) => return Err("odmowa dostępu - zły albo brak klucza".into()),
        Err(ureq::Error::StatusCode(k)) => return Err(format!("{url} odpowiada kodem {k}")),
        Err(e) => return Err(format!("brak połączenia z {baza}: {e}")),
    };
    let (tablica, pole) = match z.rodzaj {
        Rodzaj::Ollama => ("models", "name"),
        Rodzaj::Litellm => ("data", "id"),
    };
    let mut modele: Vec<String> = json[tablica]
        .as_array()
        .ok_or_else(|| format!("{url}: brak listy modeli w odpowiedzi"))?
        .iter()
        .filter_map(|m| m[pole].as_str().map(str::to_string))
        // modele do wektorów (embed) nie nadają się dla agenta
        .filter(|m| !m.contains("embed"))
        .collect();
    modele.sort();
    Ok(modele)
}

pub fn wczytaj(plik: &Path) -> Option<Vec<Zrodlo>> {
    let tekst = std::fs::read_to_string(plik).ok()?;
    serde_json::from_str(&tekst).ok()
}

pub fn zapisz(plik: &Path, lista: &[Zrodlo]) -> Result<(), String> {
    if let Some(k) = plik.parent() {
        std::fs::create_dir_all(k).map_err(|e| e.to_string())?;
    }
    let tekst = serde_json::to_string_pretty(lista).map_err(|e| e.to_string())?;
    std::fs::write(plik, tekst).map_err(|e| e.to_string())?;
    // W pliku mogą być klucze - tylko dla właściciela.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(plik, std::fs::Permissions::from_mode(0o600));
    }
    Ok(())
}

/// Źródła z ustawień LamaDecka (QSettings, plik INI): serwery Ollama z [serwery] lista,
/// router LiteLLM na :4000 z kluczem z [litellm] klucz.
pub fn z_lamadecka(conf: &str) -> Vec<Zrodlo> {
    let mut sekcja = "";
    let mut serwery = String::new();
    let mut klucz = String::new();
    let mut jest_litellm = false;
    for linia in conf.lines() {
        let linia = linia.trim();
        if linia.starts_with('[') {
            sekcja = linia;
            jest_litellm |= linia == "[litellm]";
            continue;
        }
        let Some((k, v)) = linia.split_once('=') else { continue };
        match (sekcja, k) {
            ("[serwery]", "lista") => serwery = odcytuj_qsettings(v),
            ("[litellm]", "klucz") => klucz = odcytuj_qsettings(v),
            _ => {}
        }
    }
    let mut lista = vec![];
    if let Ok(serde_json::Value::Array(s)) = serde_json::from_str::<serde_json::Value>(&serwery) {
        for (i, x) in s.iter().enumerate() {
            if let Some(adres) = x["adres"].as_str() {
                lista.push(Zrodlo {
                    id: format!("ollama-{}", i + 1),
                    rodzaj: Rodzaj::Ollama,
                    nazwa: format!("Ollama · {}", x["nazwa"].as_str().unwrap_or(adres)),
                    adres: adres.to_string(),
                    klucz: String::new(),
                    model: String::new(),
                });
            }
        }
    }
    if jest_litellm {
        lista.push(Zrodlo { id: "litellm-1".into(), rodzaj: Rodzaj::Litellm, nazwa: "LiteLLM · router".into(), adres: "http://localhost:4000".into(), klucz, model: String::new() });
    }
    lista
}

/// Wartość z pliku QSettings: w cudzysłowie, z \" i \\ wewnątrz.
fn odcytuj_qsettings(v: &str) -> String {
    let v = v.trim();
    let Some(srodek) = v.strip_prefix('"').and_then(|x| x.strip_suffix('"')) else { return v.to_string() };
    let mut wynik = String::with_capacity(srodek.len());
    let mut znaki = srodek.chars();
    while let Some(c) = znaki.next() {
        if c == '\\' {
            if let Some(n) = znaki.next() {
                wynik.push(n);
            }
        } else {
            wynik.push(c);
        }
    }
    wynik
}

pub fn domyslne() -> Vec<Zrodlo> {
    vec![Zrodlo { id: "ollama-1".into(), rodzaj: Rodzaj::Ollama, nazwa: "Ollama · lokalna".into(), adres: "http://localhost:11434".into(), klucz: String::new(), model: String::new() }]
}

#[cfg(test)]
mod testy {
    use super::*;
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;

    #[test]
    fn adres_bazowy_przyjmuje_rozne_zapisy() {
        assert_eq!(adres_bazowy("192.168.1.5:11434"), "http://192.168.1.5:11434");
        assert_eq!(adres_bazowy(" http://localhost:4000/v1/ "), "http://localhost:4000");
        assert_eq!(adres_bazowy("https://llm.example.com/"), "https://llm.example.com");
    }

    #[test]
    fn odczyt_ustawien_lamadecka() {
        let conf = r#"[czat]
katalogi_ostatnie="[]"

[litellm]
klucz=sk-abc123
wymagaj_klucza=false

[serwery]
lista="[{\"nazwa\": \"Lokalny\", \"adres\": \"http://localhost:11434\"}, {\"nazwa\": \"GPU\", \"adres\": \"http://10.0.0.7:11434\"}]"
"#;
        let z = z_lamadecka(conf);
        assert_eq!(z.len(), 3);
        assert_eq!(z[0].nazwa, "Ollama · Lokalny");
        assert_eq!(z[1].adres, "http://10.0.0.7:11434");
        assert_eq!(z[2].rodzaj, Rodzaj::Litellm);
        assert_eq!(z[2].klucz, "sk-abc123");
        assert!(z_lamadecka("[inne]\na=b").is_empty());
    }

    #[test]
    fn zapis_i_odczyt_pliku() {
        let plik = std::env::temp_dir().join(format!("swarmdeck-test-{}/zrodla.json", std::process::id()));
        let lista = z_lamadecka("[litellm]\nklucz=x");
        zapisz(&plik, &lista).unwrap();
        assert_eq!(wczytaj(&plik).unwrap(), lista);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(&plik).unwrap().permissions().mode() & 0o777, 0o600);
        }
        let _ = std::fs::remove_dir_all(plik.parent().unwrap());
    }

    /// Udawany serwer HTTP: odpowiada `tresc` na jedno zapytanie, zwraca nagłówek Authorization (jeśli był).
    fn udawany_serwer(status: &'static str, tresc: &'static str) -> (String, std::thread::JoinHandle<String>) {
        let s = TcpListener::bind("127.0.0.1:0").unwrap();
        let adres = s.local_addr().unwrap().to_string();
        let w = std::thread::spawn(move || {
            let (mut pol, _) = s.accept().unwrap();
            let mut czyt = BufReader::new(pol.try_clone().unwrap());
            let mut naglowki = String::new();
            loop {
                let mut l = String::new();
                czyt.read_line(&mut l).unwrap();
                if l == "\r\n" || l.is_empty() {
                    break;
                }
                naglowki.push_str(&l);
            }
            write!(pol, "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{tresc}", tresc.len()).unwrap();
            naglowki
        });
        (adres, w)
    }

    #[test]
    fn modele_z_ollamy_bez_embeddingow() {
        let (adres, w) = udawany_serwer("200 OK", r#"{"models":[{"name":"qwen4:35b"},{"name":"nomic-embed-text"},{"name":"gemma4:26b"}]}"#);
        let z = Zrodlo { id: "o".into(), rodzaj: Rodzaj::Ollama, nazwa: "o".into(), adres, klucz: String::new(), model: String::new() };
        assert_eq!(lista_modeli(&z).unwrap(), vec!["gemma4:26b", "qwen4:35b"]);
        assert!(w.join().unwrap().starts_with("GET /api/tags"));
    }

    #[test]
    fn modele_z_litellm_z_kluczem() {
        let (adres, w) = udawany_serwer("200 OK", r#"{"data":[{"id":"gemma4"},{"id":"qwen-coder"}],"object":"list"}"#);
        let z = Zrodlo { id: "l".into(), rodzaj: Rodzaj::Litellm, nazwa: "l".into(), adres: format!("{adres}/v1"), klucz: "sk-tajny".into(), model: String::new() };
        assert_eq!(lista_modeli(&z).unwrap(), vec!["gemma4", "qwen-coder"]);
        let n = w.join().unwrap().to_lowercase();
        assert!(n.starts_with("get /v1/models"));
        assert!(n.contains("authorization: bearer sk-tajny"));
    }

    #[test]
    fn zly_klucz_i_brak_serwera_daja_czytelny_blad() {
        let (adres, w) = udawany_serwer("401 Unauthorized", r#"{"error":"bad key"}"#);
        let z = Zrodlo { id: "l".into(), rodzaj: Rodzaj::Litellm, nazwa: "l".into(), adres, klucz: "zly".into(), model: String::new() };
        assert!(lista_modeli(&z).unwrap_err().contains("klucza"));
        w.join().unwrap();
        let z = Zrodlo { adres: "127.0.0.1:1".into(), ..z };
        assert!(lista_modeli(&z).unwrap_err().contains("brak połączenia"));
    }
}

/// Zapamiętuje użyte źródło (adres, klucz, model) na początku listy - następnym razem podpowiada się samo.
pub fn zapamietaj(lista: &mut Vec<Zrodlo>, rodzaj: Rodzaj, adres: &str, klucz: &str, model: &str) {
    let baza = adres_bazowy(adres);
    let poz = lista.iter().position(|z| z.rodzaj == rodzaj && adres_bazowy(&z.adres) == baza);
    let mut z = match poz {
        Some(i) => lista.remove(i),
        None => Zrodlo {
            id: format!("{}-{}", if rodzaj == Rodzaj::Ollama { "ollama" } else { "litellm" }, lista.len() + 1),
            rodzaj,
            nazwa: baza.trim_start_matches("http://").trim_start_matches("https://").to_string(),
            adres: baza.clone(),
            klucz: String::new(),
            model: String::new(),
        },
    };
    z.klucz = klucz.to_string();
    z.model = model.to_string();
    lista.insert(0, z);
}

#[cfg(test)]
#[test]
fn zapamietaj_przesuwa_na_poczatek_i_nie_dubluje() {
    let mut l = domyslne();
    zapamietaj(&mut l, Rodzaj::Litellm, "10.0.0.2:4000/v1", "sk", "gemma4");
    zapamietaj(&mut l, Rodzaj::Ollama, "localhost:11434", "", "qwen4");
    assert_eq!(l.len(), 2);
    assert_eq!((l[0].rodzaj, l[0].model.as_str()), (Rodzaj::Ollama, "qwen4"));
    assert_eq!((l[1].adres.as_str(), l[1].klucz.as_str()), ("http://10.0.0.2:4000", "sk"));
}
