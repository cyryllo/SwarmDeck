//! Wbudowany czat z modelem z Ollamy albo LiteLLM - „agent” Ollama / LiteLLM w panelu.
//! Osobny mały program `swarmdeck-czat` (konsolowy), uruchamiany w terminalu panelu jak każdy inny agent,
//! więc działa z nim
//! wszystko inne: kolor sesji, stan pracuje / gotowe, panele, tło. Obie usługi mają API zgodne z OpenAI
//! (/v1/chat/completions), więc jeden klient wystarcza. Nic nie trzeba instalować - tylko adres.
//! Ustawienia przez zmienne środowiskowe (klucz nie trafia do listy procesów, jak przy argumentach).
//! Osobny program, a nie tryb głównego: na Windowsie program okienkowy (bez konsoli) nie dostałby
//! wejścia/wyjścia w terminalu panelu (ConPTY).

use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

pub const ZM_RODZAJ: &str = "SWARMDECK_CZAT_RODZAJ";
pub const ZM_ADRES: &str = "SWARMDECK_CZAT_ADRES";
pub const ZM_KLUCZ: &str = "SWARMDECK_CZAT_KLUCZ";
pub const ZM_MODEL: &str = "SWARMDECK_CZAT_MODEL";
/// Język komunikatów czatu: „pl” albo „en” (ustawiany przez SwarmDeck wg języka interfejsu).
pub const ZM_JEZYK: &str = "SWARMDECK_JEZYK";

/// Adres bazowy bez końcowego „/” i „/v1”, zawsze z http(s)://. Przyjmuje „192.168.1.5:11434” itp.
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

/// Tekst w języku z ZM_JEZYK (domyślnie polski).
fn tr(pl: &'static str, en: &'static str) -> &'static str {
    static EN: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if *EN.get_or_init(|| std::env::var(ZM_JEZYK).is_ok_and(|j| j == "en")) { en } else { pl }
}

const SZARY: &str = "\x1b[90m";
const NIEBIESKI: &str = "\x1b[94m";
const CZERWONY: &str = "\x1b[31m";
const ZWYKLY: &str = "\x1b[0m";

pub fn uruchom() -> i32 {
    let zm = |k: &str| std::env::var(k).unwrap_or_default();
    let (rodzaj, adres, klucz, model) = (zm(ZM_RODZAJ), zm(ZM_ADRES), zm(ZM_KLUCZ), zm(ZM_MODEL));
    if adres.is_empty() || model.is_empty() {
        eprintln!("{} ({ZM_ADRES}, {ZM_MODEL}).", tr("Brak adresu albo modelu", "No address or model"));
        return 2;
    }
    let url = format!("{}/v1/chat/completions", adres_bazowy(&adres));
    let przerwij = Arc::new(AtomicBool::new(false));
    {
        // Ctrl+C przerywa odpowiedź modelu, a nie zamyka sesji.
        let p = przerwij.clone();
        let _ = ctrlc::set_handler(move || p.store(true, Ordering::SeqCst));
    }
    let nazwa = if rodzaj == "litellm" { "LiteLLM" } else { "Ollama" };
    println!("{nazwa} · \x1b[1m{model}{ZWYKLY} {SZARY}({}){ZWYKLY}", adres_bazowy(&adres));
    println!("{SZARY}{}{ZWYKLY}", tr("/nowa - nowa rozmowa · Ctrl+C - przerwij odpowiedź · Ctrl+D - koniec", "/new - new conversation · Ctrl+C - stop the answer · Ctrl+D - quit"));

    let mut historia: Vec<Value> = vec![];
    let wejscie = std::io::stdin();
    loop {
        print!("\n{NIEBIESKI}>{ZWYKLY} ");
        let _ = std::io::stdout().flush();
        let mut linia = String::new();
        match wejscie.lock().read_line(&mut linia) {
            Ok(0) => return 0,
            Ok(_) => {}
            Err(_) => continue,
        }
        let tekst = linia.trim();
        match tekst {
            "" => continue,
            "/nowa" | "/new" => {
                historia.clear();
                println!("{SZARY}{}{ZWYKLY}", tr("(nowa rozmowa)", "(new conversation)"));
                continue;
            }
            "/koniec" | "/quit" => return 0,
            _ => {}
        }
        historia.push(json!({"role": "user", "content": tekst}));
        przerwij.store(false, Ordering::SeqCst);
        println!();
        let mut wyjscie = std::io::stdout();
        match wyslij(&url, &klucz, &model, &historia, &przerwij, &mut wyjscie) {
            Ok(odp) => historia.push(json!({"role": "assistant", "content": odp})),
            Err(e) => {
                println!("{CZERWONY}{e}{ZWYKLY}");
                historia.pop();
            }
        }
    }
}

/// Wysyła rozmowę i wypisuje odpowiedź na bieżąco (strumień SSE). Zwraca pełny tekst odpowiedzi.
pub fn wyslij(url: &str, klucz: &str, model: &str, historia: &[Value], przerwij: &AtomicBool, wyjscie: &mut impl Write) -> Result<String, String> {
    let agent: ureq::Agent = ureq::Agent::config_builder().timeout_connect(Some(Duration::from_secs(5))).build().into();
    let mut zapytanie = agent.post(url);
    if !klucz.is_empty() {
        zapytanie = zapytanie.header("Authorization", &format!("Bearer {klucz}"));
    }
    // Zwarty JSON (send_json w ureq formatuje z wcięciami - przy długiej rozmowie to sporo zbędnych bajtów).
    let cialo = serde_json::to_vec(&json!({"model": model, "messages": historia, "stream": true})).map_err(|e| e.to_string())?;
    let odp = match zapytanie.header("Content-Type", "application/json").send(&cialo[..]) {
        Ok(o) => o,
        Err(ureq::Error::StatusCode(401 | 403)) => return Err(tr("Odmowa dostępu - zły albo brak klucza.", "Access denied - wrong or missing key.").into()),
        Err(ureq::Error::StatusCode(404)) => {
            return Err(format!("{} „{model}” ({url}).", tr("Nie ma takiego modelu albo zły adres:", "No such model or wrong address:")));
        }
        Err(ureq::Error::StatusCode(k)) => return Err(format!("{} {k}.", tr("Serwer odpowiedział kodem", "The server answered with code"))),
        Err(e) => return Err(format!("{}: {e}", tr("Brak połączenia", "No connection"))),
    };
    let mut tekst = String::new();
    let mut mysli = false; // modele „myślące” wysyłają rozumowanie osobno - pokazujemy je na szaro
    for linia in BufReader::new(odp.into_body().into_reader()).lines() {
        if przerwij.load(Ordering::SeqCst) {
            let _ = write!(wyjscie, "{ZWYKLY}\n{SZARY}{}{ZWYKLY}", tr("[przerwano]", "[stopped]"));
            break;
        }
        let linia = linia.map_err(|e| format!("{}: {e}", tr("Przerwane połączenie", "Connection broken")))?;
        let Some(dane) = linia.strip_prefix("data:").map(str::trim) else { continue };
        if dane == "[DONE]" {
            break;
        }
        let Ok(v) = serde_json::from_str::<Value>(dane) else { continue };
        let d = &v["choices"][0]["delta"];
        let rozumowanie = d["reasoning"].as_str().or(d["reasoning_content"].as_str()).unwrap_or("");
        if !rozumowanie.is_empty() {
            if !mysli {
                let _ = write!(wyjscie, "{SZARY}");
                mysli = true;
            }
            let _ = write!(wyjscie, "{rozumowanie}");
        }
        let tresc = d["content"].as_str().unwrap_or("");
        if !tresc.is_empty() {
            if mysli {
                let _ = write!(wyjscie, "{ZWYKLY}\n\n");
                mysli = false;
            }
            let _ = write!(wyjscie, "{tresc}");
            tekst.push_str(tresc);
        }
        let _ = wyjscie.flush();
    }
    let _ = writeln!(wyjscie, "{ZWYKLY}");
    Ok(tekst)
}

#[cfg(test)]
mod testy {
    use super::*;
    use std::io::Read;
    use std::net::TcpListener;

    /// Udawany serwer zgodny z OpenAI: odsyła strumień SSE, zwraca otrzymane zapytanie.
    fn serwer(sse: &'static str) -> (String, std::thread::JoinHandle<String>) {
        let s = TcpListener::bind("127.0.0.1:0").unwrap();
        let adres = s.local_addr().unwrap().to_string();
        let w = std::thread::spawn(move || {
            let (mut pol, _) = s.accept().unwrap();
            pol.set_read_timeout(Some(Duration::from_millis(300))).unwrap();
            let mut zap = vec![0u8; 16384];
            let mut n = 0;
            while let Ok(k) = pol.read(&mut zap[n..]) {
                if k == 0 {
                    break;
                }
                n += k;
            }
            write!(pol, "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n{sse}").unwrap();
            String::from_utf8_lossy(&zap[..n]).into_owned()
        });
        (adres, w)
    }

    #[test]
    fn strumien_z_rozumowaniem_i_trescia() {
        let (adres, w) = serwer(concat!(
            "data: {\"choices\":[{\"delta\":{\"reasoning\":\"hmm\"}}]}\n\n",
            "data: {\"choices\":[{\"delta\":{\"content\":\"Cześć\"}}]}\n\n",
            ": komentarz SSE\n\n",
            "data: {\"choices\":[{\"delta\":{\"content\":\", świecie!\"}}]}\n\n",
            "data: [DONE]\n\n"
        ));
        let mut ekran = Vec::new();
        let hist = vec![json!({"role": "user", "content": "hej"})];
        let url = format!("{}/v1/chat/completions", adres_bazowy(&adres));
        let odp = wyslij(&url, "sk-x", "qwen4", &hist, &AtomicBool::new(false), &mut ekran).unwrap();
        assert_eq!(odp, "Cześć, świecie!");
        let ekran = String::from_utf8(ekran).unwrap();
        assert!(ekran.contains("hmm") && ekran.contains("Cześć, świecie!"));
        let zap = w.join().unwrap();
        assert!(zap.starts_with("POST /v1/chat/completions"));
        assert!(zap.to_lowercase().contains("authorization: bearer sk-x"));
        assert!(zap.contains("\"model\":\"qwen4\"") && zap.contains("\"stream\":true"), "zapytanie: {zap}");
    }

    #[test]
    fn brak_serwera_to_czytelny_blad() {
        let e = wyslij("http://127.0.0.1:1/v1/chat/completions", "", "m", &[], &AtomicBool::new(false), &mut Vec::new()).unwrap_err();
        assert!(e.starts_with("Brak połączenia"), "{e}");
    }
}
