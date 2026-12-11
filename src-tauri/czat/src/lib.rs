//! Czat z modelem z Ollamy albo LiteLLM - „agent” Ollama / LiteLLM w panelu SwarmDecka.
//! Osobny mały program `swarmdeck-czat` (konsolowy), uruchamiany w terminalu panelu jak każdy inny agent,
//! więc działa z nim wszystko inne: kolor sesji, stan pracuje / czeka / gotowe, panele, tło. Obie usługi mają
//! API zgodne z OpenAI (/v1/chat/completions), więc jeden klient wystarcza. Nic nie trzeba instalować - tylko adres.
//! Model może dostać narzędzia (pliki, polecenia w piaskownicy, internet) - przełączniki w SwarmDecku, jak w LamaDecku.
//! Ustawienia przez zmienne środowiskowe (klucz nie trafia do listy procesów, jak przy argumentach).
//! Osobny program, a nie tryb głównego: na Windowsie program okienkowy (bez konsoli) nie dostałby
//! wejścia/wyjścia w terminalu panelu (ConPTY).

pub mod acp;
pub mod narzedzia;
pub mod piaskownica;
pub mod udawany_acp;
pub mod www;

use narzedzia::{Dostep, Kontekst};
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
/// Plik JSON z przełącznikami dostępu modelu (pliki / terminal / internet) - SwarmDeck go zmienia w trakcie.
pub const ZM_DOSTEP: &str = "SWARMDECK_CZAT_DOSTEP";
/// Plik zdarzeń sesji agenta (hooki Claude Code dopisują tu po jednym JSON-ie na linię) - patrz `zdarzenie()`.
pub const ZM_ZDARZENIA: &str = "SWARMDECK_ZDARZENIA";

/// Tryb `swarmdeck-czat --zdarzenie`: hook agenta (Claude Code) podaje na wejściu JSON zdarzenia, a my dopisujemy
/// go jako jedną linię do pliku zdarzeń sesji (ścieżka w ZM_ZDARZENIA - ustawia ją SwarmDeck przy starcie sesji).
/// Nic nie wypisujemy (wyjście niektórych hooków trafia do rozmowy) i zawsze kończymy kodem 0 - hook nie może
/// zablokować agenta. Plik zamiast gniazda: działa tak samo na Linuksie i Windowsie.
pub fn zdarzenie() -> i32 {
    use std::io::Read;
    let Some(plik) = std::env::var_os(ZM_ZDARZENIA) else { return 0 };
    let mut wejscie = String::new();
    if std::io::stdin().take(1 << 20).read_to_string(&mut wejscie).is_err() {
        return 0;
    }
    // jedna linia na zdarzenie (JSON z hooka bywa sformatowany w wielu liniach)
    let linia = serde_json::from_str::<Value>(&wejscie).map_or_else(|_| wejscie.replace('\n', " "), |v| v.to_string());
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(plik) {
        let _ = writeln!(f, "{}", linia.trim());
    }
    0
}

/// Własny pasek stanu użytkownika (polecenie z jego ustawień Claude Code) - `pasek()` woła go i oddaje jego wynik.
pub const ZM_PASEK: &str = "SWARMDECK_PASEK";

/// Tryb `swarmdeck-czat --pasek`: pasek stanu Claude Code (statusLine z `--settings` SwarmDecka). Z danych na wejściu
/// bierzemy limity planu (`rate_limits`) i dopisujemy je do pliku zdarzeń sesji jako `{"swarmdeck_limity": ...}`.
/// Nasz statusLine zastępuje ustawienie użytkownika, więc jego własny pasek (ZM_PASEK) wołamy sami z tym samym
/// wejściem i oddajemy jego wynik - na ekranie Claude wszystko wygląda jak bez SwarmDecka. Zawsze kod 0.
pub fn pasek() -> i32 {
    use std::io::Read;
    let mut wejscie = String::new();
    if std::io::stdin().take(1 << 20).read_to_string(&mut wejscie).is_err() {
        return 0;
    }
    if let (Some(plik), Ok(v)) = (std::env::var_os(ZM_ZDARZENIA), serde_json::from_str::<Value>(&wejscie))
        && let Some(limity) = v.get("rate_limits").filter(|l| l.is_object())
        && let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(plik)
    {
        let _ = writeln!(f, "{}", json!({ "swarmdeck_limity": limity }));
    }
    if let Some(polecenie) = std::env::var(ZM_PASEK).ok().filter(|p| !p.trim().is_empty()) {
        pasek_uzytkownika(&polecenie, &wejscie);
    }
    0
}

/// Uruchamia pasek użytkownika tak jak Claude Code: polecenie powłoki, JSON na wejściu, wynik na ekran.
fn pasek_uzytkownika(polecenie: &str, wejscie: &str) {
    use std::process::{Command, Stdio};
    // Windows: Claude Code wykonuje polecenia w Git Bash - najpierw bash, w razie braku cmd
    let proby: Vec<(String, Vec<&str>)> = if cfg!(windows) {
        let bash = std::env::var("CLAUDE_CODE_GIT_BASH_PATH").unwrap_or_else(|_| "bash".into());
        vec![(bash, vec!["-c", polecenie]), ("cmd".into(), vec!["/C", polecenie])]
    } else {
        vec![("sh".into(), vec!["-c", polecenie])]
    };
    for (program, argumenty) in proby {
        let Ok(mut dziecko) = Command::new(program).args(argumenty).stdin(Stdio::piped()).stdout(Stdio::inherit()).stderr(Stdio::null()).spawn() else {
            continue;
        };
        if let Some(mut we) = dziecko.stdin.take() {
            let _ = we.write_all(wejscie.as_bytes());
        }
        let _ = dziecko.wait();
        return;
    }
}

/// Zabezpieczenie przed modelem, który kręci się w kółko z narzędziami.
pub(crate) const MAKS_KROKOW: usize = 25;

pub(crate) const SZARY: &str = "\x1b[90m";
pub(crate) const ZOLTY: &str = "\x1b[33m";
const NIEBIESKI: &str = "\x1b[94m";
const CZERWONY: &str = "\x1b[31m";
pub(crate) const ZWYKLY: &str = "\x1b[0m";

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
pub(crate) fn tr(pl: &'static str, en: &'static str) -> &'static str {
    static EN: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if *EN.get_or_init(|| std::env::var(ZM_JEZYK).is_ok_and(|j| j == "en")) { en } else { pl }
}

/// Milisekundy od 1970 (identyfikatory rozmów).
pub(crate) fn teraz_ms() -> u128 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis())
}

/// Czas (sekundy od 1970) jako ISO 8601 UTC, np. 2026-12-11T18:00:09Z (algorytm „civil from days”).
pub(crate) fn iso(sek: u64) -> String {
    let z = (sek / 86_400) as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let r = yoe + era * 400 + i64::from(m <= 2);
    let s = sek % 86_400;
    format!("{r:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z", s / 3600, s % 3600 / 60, s % 60)
}

/// Dzisiejsza data RRRR-MM-DD (model nie zna daty, a bez niej uważa swoją wiedzę za aktualną).
pub(crate) fn dzisiaj() -> String {
    let dni = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() / 86400) as i64;
    // algorytm „civil from days” (H. Hinnant)
    let z = dni + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let r = yoe + era * 400 + i64::from(m <= 2);
    format!("{r:04}-{m:02}-{d:02}")
}

pub(crate) fn wczytaj_dostep() -> Dostep {
    std::env::var_os(ZM_DOSTEP)
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

fn opis_dostepu(d: &Dostep, terminal_dziala: bool) -> String {
    let wl = |b: bool| if b { "✔" } else { "✗" };
    let terminal = if d.terminal && !terminal_dziala { "!" } else { wl(d.terminal) };
    format!("{} {} · {} {} · {} {}", tr("pliki", "files"), wl(d.pliki), tr("terminal", "terminal"), terminal, tr("internet", "internet"), wl(d.internet))
}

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
        // Ctrl+C przerywa odpowiedź modelu (albo polecenie), a nie zamyka sesji.
        let p = przerwij.clone();
        let _ = ctrlc::set_handler(move || p.store(true, Ordering::SeqCst));
    }
    let katalog = std::env::current_dir().and_then(|k| k.canonicalize()).unwrap_or_default();
    let mut ctx = Kontekst { katalog, zapis_bez_pytania: false };
    let terminal_dziala = piaskownica::niedostepna().is_none();
    let nazwa = if rodzaj == "litellm" { "LiteLLM" } else { "Ollama" };
    println!("{nazwa} · \x1b[1m{model}{ZWYKLY} {SZARY}({}){ZWYKLY}", adres_bazowy(&adres));
    println!("{SZARY}{} · {}{ZWYKLY}", opis_dostepu(&wczytaj_dostep(), terminal_dziala), ctx.katalog.display());
    println!("{SZARY}{}{ZWYKLY}", tr("/nowa - nowa rozmowa · Ctrl+C - przerwij · Ctrl+D - koniec", "/new - new conversation · Ctrl+C - stop · Ctrl+D - quit"));

    let mut historia: Vec<Value> = vec![];
    let mut bez_narzedzi = false; // model nie obsługuje narzędzi - nie próbujemy ich więcej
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
                ctx.zapis_bez_pytania = false;
                println!("{SZARY}{}{ZWYKLY}", tr("(nowa rozmowa)", "(new conversation)"));
                continue;
            }
            "/koniec" | "/quit" => return 0,
            _ => {}
        }
        historia.push(json!({"role": "user", "content": tekst}));
        przerwij.store(false, Ordering::SeqCst);
        println!();
        let poczatek = historia.len();
        if let Err(e) = rozmowa(&url, &klucz, &model, &mut historia, &mut ctx, &mut bez_narzedzi, terminal_dziala, &przerwij) {
            println!("{CZERWONY}{e}{ZWYKLY}");
            historia.truncate(poczatek - 1); // nieudane pytanie nie zostaje w rozmowie
        }
    }
}

/// Jedno pytanie użytkownika: model odpowiada, a gdy wywołuje narzędzia - wykonujemy je i pytamy dalej.
#[allow(clippy::too_many_arguments)]
fn rozmowa(
    url: &str,
    klucz: &str,
    model: &str,
    historia: &mut Vec<Value>,
    ctx: &mut Kontekst,
    bez_narzedzi: &mut bool,
    terminal_dziala: bool,
    przerwij: &AtomicBool,
) -> Result<(), String> {
    for _ in 0..MAKS_KROKOW {
        let dostep = wczytaj_dostep(); // przełączniki mogły się zmienić w trakcie
        let narzedzia = if *bez_narzedzi { vec![] } else { narzedzia::definicje(&dostep, terminal_dziala) };
        let mut wiadomosci = vec![json!({"role": "system", "content": narzedzia::polecenie_systemowe(&dostep, ctx, terminal_dziala && !*bez_narzedzi)})];
        wiadomosci.extend(historia.iter().cloned());
        let mut out = std::io::stdout();
        let odp = match wyslij(url, klucz, model, &wiadomosci, &narzedzia, przerwij, &mut out, true) {
            Err(Blad::BezNarzedzi) => {
                *bez_narzedzi = true;
                println!("{SZARY}{}{ZWYKLY}", tr("(ten model nie obsługuje narzędzi - odpowiada bez plików, terminala i internetu)", "(this model doesn't support tools - it answers without files, terminal and internet)"));
                continue;
            }
            Err(Blad::Inny(e)) => return Err(e),
            Ok(o) => o,
        };
        let mut wiadomosc = json!({"role": "assistant", "content": odp.tekst});
        if !odp.wywolania.is_empty() {
            wiadomosc["tool_calls"] = Value::Array(odp.wywolania.iter().map(|w| json!({"id": w.id, "type": "function", "function": {"name": w.nazwa, "arguments": w.argumenty}})).collect());
        }
        historia.push(wiadomosc);
        if odp.wywolania.is_empty() || przerwij.load(Ordering::SeqCst) {
            return Ok(());
        }
        for w in odp.wywolania {
            let argumenty: Value = serde_json::from_str(&w.argumenty).unwrap_or(json!({}));
            let wynik = narzedzia::wykonaj(&w.nazwa, &argumenty, &dostep, ctx, przerwij);
            historia.push(json!({"role": "tool", "tool_call_id": w.id, "content": wynik}));
        }
        if przerwij.load(Ordering::SeqCst) {
            println!("{SZARY}{}{ZWYKLY}", tr("[przerwano]", "[stopped]"));
            return Ok(());
        }
    }
    println!("{SZARY}{}{ZWYKLY}", tr("[za dużo kroków z narzędziami - przerwane]", "[too many tool steps - stopped]"));
    Ok(())
}

#[derive(Debug, Default)]
pub struct Wywolanie {
    pub id: String,
    pub nazwa: String,
    pub argumenty: String,
}

#[derive(Debug, Default)]
pub struct Odpowiedz {
    pub tekst: String,
    pub wywolania: Vec<Wywolanie>,
    /// użytkownik przerwał w trakcie odpowiedzi
    pub przerwano: bool,
}

#[derive(Debug)]
pub enum Blad {
    /// Model nie obsługuje narzędzi (Ollama: „does not support tools”) - spróbuj bez nich.
    BezNarzedzi,
    Inny(String),
}

impl From<String> for Blad {
    fn from(e: String) -> Self {
        Blad::Inny(e)
    }
}

/// Kręcioł „model myśli…” na dole ekranu, dopóki nie przyjdzie pierwszy tekst - SwarmDeck widzi pracę,
/// a nie ciszę (duży model potrafi myśleć kilkanaście sekund).
struct Krecioł {
    stop: Arc<AtomicBool>,
    watek: Option<std::thread::JoinHandle<()>>,
}

impl Krecioł {
    fn start() -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let s = stop.clone();
        let watek = std::thread::spawn(move || {
            let znaki = ['⠋', '⠙', '⠹', '⠸', '⠼', '⠴', '⠦', '⠧', '⠇', '⠏'];
            let mut i = 0;
            while !s.load(Ordering::SeqCst) {
                print!("\r{SZARY}{} {}{ZWYKLY}", znaki[i % znaki.len()], tr("model myśli… (Ctrl+C przerywa)", "model is thinking… (Ctrl+C stops)"));
                let _ = std::io::stdout().flush();
                i += 1;
                std::thread::sleep(Duration::from_millis(120));
            }
            print!("\r\x1b[K");
            let _ = std::io::stdout().flush();
        });
        Krecioł { stop, watek: Some(watek) }
    }

    fn zatrzymaj(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(w) = self.watek.take() {
            let _ = w.join();
        }
    }
}

impl Drop for Krecioł {
    fn drop(&mut self) {
        self.zatrzymaj();
    }
}

/// Wysyła rozmowę i wypisuje odpowiedź na bieżąco (strumień SSE). Zwraca tekst i wywołania narzędzi.
#[allow(clippy::too_many_arguments)]
pub fn wyslij(
    url: &str,
    klucz: &str,
    model: &str,
    historia: &[Value],
    narzedzia: &[Value],
    przerwij: &AtomicBool,
    wyjscie: &mut impl Write,
    krecioł: bool,
) -> Result<Odpowiedz, Blad> {
    let kreci = std::cell::RefCell::new(krecioł.then(Krecioł::start));
    let mut mysli = false; // modele „myślące” wysyłają rozumowanie osobno - pokazujemy je na szaro
    let wynik = strumien(url, klucz, model, historia, narzedzia, przerwij, &mut |mysl, t| {
        drop(kreci.borrow_mut().take());
        if mysl {
            if !mysli {
                let _ = write!(wyjscie, "{SZARY}");
                mysli = true;
            }
        } else if mysli {
            let _ = write!(wyjscie, "{ZWYKLY}\n\n");
            mysli = false;
        }
        let _ = write!(wyjscie, "{t}");
        let _ = wyjscie.flush();
    });
    drop(kreci.borrow_mut().take());
    let wynik = wynik?;
    if wynik.przerwano {
        let _ = write!(wyjscie, "{ZWYKLY}\n{SZARY}{}{ZWYKLY}", tr("[przerwano]", "[stopped]"));
    }
    if !wynik.tekst.is_empty() || mysli {
        let _ = writeln!(wyjscie, "{ZWYKLY}");
    }
    Ok(wynik)
}

/// Sama rozmowa z serwerem (strumień SSE): kawałki odpowiedzi idą do `na_kawalek(myśl?, tekst)` na bieżąco.
/// Wspólne dla terminala (`wyslij`) i panelu okienkowego (`--acp`).
#[allow(clippy::too_many_arguments)]
pub fn strumien(
    url: &str,
    klucz: &str,
    model: &str,
    historia: &[Value],
    narzedzia: &[Value],
    przerwij: &AtomicBool,
    na_kawalek: &mut dyn FnMut(bool, &str),
) -> Result<Odpowiedz, Blad> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(5)))
        .http_status_as_error(false) // treść błędu (np. „does not support tools”) jest potrzebna
        .build()
        .into();
    let mut zapytanie = agent.post(url);
    if !klucz.is_empty() {
        zapytanie = zapytanie.header("Authorization", &format!("Bearer {klucz}"));
    }
    let mut cialo = json!({"model": model, "messages": historia, "stream": true});
    if !narzedzia.is_empty() {
        cialo["tools"] = Value::Array(narzedzia.to_vec());
    }
    // Zwarty JSON (send_json w ureq formatuje z wcięciami - przy długiej rozmowie to sporo zbędnych bajtów).
    let cialo = serde_json::to_vec(&cialo).map_err(|e| e.to_string())?;
    let mut odp = zapytanie
        .header("Content-Type", "application/json")
        .send(&cialo[..])
        .map_err(|e| Blad::Inny(format!("{}: {e}", tr("Brak połączenia", "No connection"))))?;
    let status = odp.status().as_u16();
    if status >= 400 {
        let tresc = odp.body_mut().read_to_string().unwrap_or_default();
        if !narzedzia.is_empty() && tresc.to_lowercase().contains("support") && tresc.to_lowercase().contains("tool") {
            return Err(Blad::BezNarzedzi);
        }
        return Err(Blad::Inny(match status {
            401 | 403 => tr("Odmowa dostępu - zły albo brak klucza.", "Access denied - wrong or missing key.").into(),
            404 => format!("{} „{model}” ({url}).", tr("Nie ma takiego modelu albo zły adres:", "No such model or wrong address:")),
            k => format!("{} {k}: {}", tr("Serwer odpowiedział kodem", "The server answered with code"), tresc.chars().take(300).collect::<String>()),
        }));
    }
    let mut wynik = Odpowiedz::default();
    let mut wywolania: Vec<Wywolanie> = vec![];
    for linia in BufReader::new(odp.into_body().into_reader()).lines() {
        if przerwij.load(Ordering::SeqCst) {
            wynik.przerwano = true;
            break;
        }
        let linia = linia.map_err(|e| format!("{}: {e}", tr("Przerwane połączenie", "Connection broken")))?;
        let Some(dane) = linia.strip_prefix("data:").map(str::trim) else { continue };
        if dane == "[DONE]" {
            break;
        }
        let Ok(v) = serde_json::from_str::<Value>(dane) else { continue };
        let d = &v["choices"][0]["delta"];
        // narzędzia przychodzą kawałkami (indeks + kolejne części argumentów)
        if let Some(lista) = d["tool_calls"].as_array() {
            for t in lista {
                let i = t["index"].as_u64().unwrap_or(wywolania.len() as u64) as usize;
                while wywolania.len() <= i {
                    wywolania.push(Wywolanie::default());
                }
                let w = &mut wywolania[i];
                if let Some(id) = t["id"].as_str() {
                    w.id = id.to_string();
                }
                if let Some(n) = t["function"]["name"].as_str() {
                    w.nazwa += n;
                }
                if let Some(a) = t["function"]["arguments"].as_str() {
                    w.argumenty += a;
                }
            }
        }
        let rozumowanie = d["reasoning"].as_str().or(d["reasoning_content"].as_str()).unwrap_or("");
        let tresc = d["content"].as_str().unwrap_or("");
        if !rozumowanie.is_empty() {
            na_kawalek(true, rozumowanie);
        }
        if !tresc.is_empty() {
            na_kawalek(false, tresc);
            wynik.tekst.push_str(tresc);
        }
    }
    for (i, w) in wywolania.iter_mut().enumerate() {
        if w.id.is_empty() {
            w.id = format!("call_{i}");
        }
    }
    wynik.wywolania = wywolania.into_iter().filter(|w| !w.nazwa.is_empty()).collect();
    Ok(wynik)
}

#[cfg(test)]
mod testy {
    use super::*;
    use std::io::Read;
    use std::net::TcpListener;

    /// Udawany serwer zgodny z OpenAI: odsyła `odpowiedz` (status + treść), zwraca otrzymane zapytanie.
    fn serwer(status: &'static str, typ: &'static str, tresc: &'static str) -> (String, std::thread::JoinHandle<String>) {
        let s = TcpListener::bind("127.0.0.1:0").unwrap();
        let adres = s.local_addr().unwrap().to_string();
        let w = std::thread::spawn(move || {
            let (mut pol, _) = s.accept().unwrap();
            pol.set_read_timeout(Some(Duration::from_millis(300))).unwrap();
            let mut zap = vec![0u8; 65536];
            let mut n = 0;
            while let Ok(k) = pol.read(&mut zap[n..]) {
                if k == 0 {
                    break;
                }
                n += k;
            }
            write!(pol, "HTTP/1.1 {status}\r\nContent-Type: {typ}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{tresc}", tresc.len()).unwrap();
            String::from_utf8_lossy(&zap[..n]).into_owned()
        });
        (adres, w)
    }

    fn url(adres: &str) -> String {
        format!("{}/v1/chat/completions", adres_bazowy(adres))
    }

    #[test]
    fn strumien_z_rozumowaniem_i_trescia() {
        let (adres, w) = serwer("200 OK", "text/event-stream", concat!(
            "data: {\"choices\":[{\"delta\":{\"reasoning\":\"hmm\"}}]}\n\n",
            "data: {\"choices\":[{\"delta\":{\"content\":\"Cześć\"}}]}\n\n",
            ": komentarz SSE\n\n",
            "data: {\"choices\":[{\"delta\":{\"content\":\", świecie!\"}}]}\n\n",
            "data: [DONE]\n\n"
        ));
        let mut ekran = Vec::new();
        let hist = vec![json!({"role": "user", "content": "hej"})];
        let odp = wyslij(&url(&adres), "sk-x", "qwen4", &hist, &[], &AtomicBool::new(false), &mut ekran, false).unwrap();
        assert_eq!(odp.tekst, "Cześć, świecie!");
        assert!(odp.wywolania.is_empty());
        let ekran = String::from_utf8(ekran).unwrap();
        assert!(ekran.contains("hmm") && ekran.contains("Cześć, świecie!"));
        let zap = w.join().unwrap();
        assert!(zap.starts_with("POST /v1/chat/completions"));
        assert!(zap.to_lowercase().contains("authorization: bearer sk-x"));
        assert!(zap.contains("\"model\":\"qwen4\"") && zap.contains("\"stream\":true") && !zap.contains("\"tools\""), "zapytanie: {zap}");
    }

    #[test]
    fn wywolanie_narzedzia_skladane_z_kawalkow() {
        let (adres, w) = serwer("200 OK", "text/event-stream", concat!(
            "data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,\"id\":\"c1\",\"function\":{\"name\":\"read_file\",\"arguments\":\"{\\\"path\\\":\"}}]}}]}\n\n",
            "data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,\"function\":{\"arguments\":\"\\\"a.rs\\\"}\"}}]}}]}\n\n",
            "data: [DONE]\n\n"
        ));
        let narzedzia = narzedzia::definicje(&Dostep { pliki: true, ..Default::default() }, false);
        let odp = wyslij(&url(&adres), "", "m", &[], &narzedzia, &AtomicBool::new(false), &mut Vec::new(), false).unwrap();
        assert_eq!(odp.wywolania.len(), 1);
        assert_eq!((odp.wywolania[0].id.as_str(), odp.wywolania[0].nazwa.as_str()), ("c1", "read_file"));
        assert_eq!(odp.wywolania[0].argumenty, "{\"path\":\"a.rs\"}");
        assert!(w.join().unwrap().contains("\"tools\":["));
    }

    #[test]
    fn model_bez_narzedzi_i_brak_serwera() {
        let (adres, _w) = serwer("400 Bad Request", "application/json", "{\"error\":{\"message\":\"registry.ollama.ai/library/gemma:2b does not support tools\"}}");
        let n = narzedzia::definicje(&Dostep { pliki: true, ..Default::default() }, false);
        assert!(matches!(wyslij(&url(&adres), "", "m", &[], &n, &AtomicBool::new(false), &mut Vec::new(), false), Err(Blad::BezNarzedzi)));
        let e = wyslij("http://127.0.0.1:1/v1/chat/completions", "", "m", &[], &[], &AtomicBool::new(false), &mut Vec::new(), false).unwrap_err();
        assert!(matches!(e, Blad::Inny(ref t) if t.starts_with("Brak połączenia")), "{e:?}");
    }

    #[test]
    fn data_dzisiejsza_ma_format() {
        let d = dzisiaj();
        assert_eq!(d.len(), 10);
        assert!(d.starts_with("20"));
    }
}
