//! `swarmdeck-czat --acp` - czat z modelem z Ollamy / LiteLLM w PANELU OKIENKOWYM SwarmDecka: ten sam model,
//! narzędzia i piaskownica co w terminalu, ale rozmowa idzie protokołem ACP (Agent Client Protocol, JSON-RPC po
//! stdio - jak nakładka Claude Code). Odpowiedź i „myślenie” płyną kawałkami, każde narzędzie to karta kroku (zapis /
//! zmiana pliku z różnicami), zgoda na zapis i polecenie to prośba `session/request_permission` (przyciski w oknie).
//! Model wybierany w oknie (configOptions „model” - lista z serwera). Rozmowa zapisywana w pliku (katalog
//! z ZM_HISTORIA), więc po ponownym uruchomieniu SwarmDecka wraca (session/load).
//!
//! Wątki: główny tylko czyta wejście - odpowiedzi klienta na nasze prośby rozdziela czekającym, `session/cancel`
//! ustawia przerwanie; resztę (initialize, session/new, session/prompt...) robi po kolei wątek roboczy. Dzięki temu
//! tura czekająca na zgodę nie blokuje odbioru tej zgody.

use crate::narzedzia::{self, Decyzja, Interfejs, Kontekst};
use crate::{Blad, MAKS_KROKOW, ZM_ADRES, ZM_KLUCZ, ZM_MODEL, ZM_RODZAJ, adres_bazowy, piaskownica, strumien, tr, wczytaj_dostep};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, mpsc};

/// Katalog na zapisane rozmowy (po jednym pliku JSON na rozmowę) - ustawia SwarmDeck.
pub const ZM_HISTORIA: &str = "SWARMDECK_CZAT_HISTORIA";

/// Wyjście do klienta i prośby czekające na jego odpowiedź.
struct Lacze {
    wyjscie: Mutex<std::io::Stdout>,
    oczekujace: Mutex<HashMap<u64, mpsc::Sender<Value>>>,
    nastepny: AtomicU64,
    sesja: Mutex<String>,
    /// karta kroku, o który chodzi w prośbie o zgodę
    krok: Mutex<String>,
    przerwij: Arc<AtomicBool>,
}

impl Lacze {
    fn wyslij(&self, v: Value) {
        let mut w = self.wyjscie.lock().unwrap_or_else(|e| e.into_inner());
        let _ = writeln!(w, "{v}");
        let _ = w.flush();
    }

    fn aktualizacja(&self, u: Value) {
        let sesja = self.sesja.lock().map(|s| s.clone()).unwrap_or_default();
        self.wyslij(json!({ "jsonrpc": "2.0", "method": "session/update", "params": { "sessionId": sesja, "update": u } }));
    }

    fn tekst(&self, mysl: bool, t: &str) {
        let rodzaj = if mysl { "agent_thought_chunk" } else { "agent_message_chunk" };
        self.aktualizacja(json!({ "sessionUpdate": rodzaj, "content": { "type": "text", "text": t } }));
    }

    /// Prośba do klienta; czeka na odpowiedź (`result` albo null przy błędzie / zamknięciu).
    fn zapytaj(&self, metoda: &str, params: Value) -> Value {
        let id = self.nastepny.fetch_add(1, Ordering::SeqCst);
        let (tx, rx) = mpsc::channel();
        self.oczekujace.lock().unwrap_or_else(|e| e.into_inner()).insert(id, tx);
        self.wyslij(json!({ "jsonrpc": "2.0", "id": id, "method": metoda, "params": params }));
        rx.recv().unwrap_or(Value::Null)
    }
}

/// Narzędzia w oknie: kroki są kartami (wysyła je tura), zgoda - przyciskami.
struct Okno(Arc<Lacze>);

impl Interfejs for Okno {
    fn krok(&self, _opis: &str) {}

    fn zgoda(&self, _linie: &[String], z_opcja_sesji: bool) -> Decyzja {
        let mut opcje = vec![json!({ "optionId": "allow", "name": tr("Zezwól", "Allow"), "kind": "allow_once" })];
        if z_opcja_sesji {
            opcje.push(json!({ "optionId": "allow_always", "name": tr("Zawsze w tej sesji", "Always in this session"), "kind": "allow_always" }));
        }
        opcje.push(json!({ "optionId": "reject", "name": tr("Odrzuć", "Deny"), "kind": "reject_once" }));
        let krok = self.0.krok.lock().map(|k| k.clone()).unwrap_or_default();
        let sesja = self.0.sesja.lock().map(|s| s.clone()).unwrap_or_default();
        let r = self.0.zapytaj("session/request_permission", json!({ "sessionId": sesja, "toolCall": { "toolCallId": krok }, "options": opcje }));
        let wynik = &r["outcome"];
        if wynik["outcome"] != "selected" {
            // anulowane (Przerwij) - koniec tury
            self.0.przerwij.store(true, Ordering::SeqCst);
            return Decyzja::Nie;
        }
        match wynik["optionId"].as_str() {
            Some("allow") => Decyzja::Tak,
            Some("allow_always") => Decyzja::TakDoKonca,
            _ => Decyzja::Nie,
        }
    }
}

/// Rozmowa: historia w formacie OpenAI (bez polecenia systemowego - to składamy przed każdym krokiem).
struct Rozmowa {
    id: String,
    ctx: Kontekst,
    historia: Vec<Value>,
    model: String,
    bez_narzedzi: bool,
}

pub fn uruchom() -> i32 {
    let zm = |k: &str| std::env::var(k).unwrap_or_default();
    let (adres, klucz) = (zm(ZM_ADRES), zm(ZM_KLUCZ));
    if adres.is_empty() || zm(ZM_MODEL).is_empty() {
        eprintln!("{} ({ZM_ADRES}, {ZM_MODEL}).", tr("Brak adresu albo modelu", "No address or model"));
        return 2;
    }
    let lacze = Arc::new(Lacze {
        wyjscie: Mutex::new(std::io::stdout()),
        oczekujace: Mutex::new(HashMap::new()),
        nastepny: AtomicU64::new(1),
        sesja: Mutex::new(String::new()),
        krok: Mutex::new(String::new()),
        przerwij: Arc::new(AtomicBool::new(false)),
    });
    narzedzia::ustaw_interfejs(Box::new(Okno(lacze.clone())));
    let (tx, rx) = mpsc::channel::<Value>();
    let l = lacze.clone();
    let robotnik = std::thread::spawn(move || {
        let mut rozmowa: Option<Rozmowa> = None;
        for v in rx {
            let id = v["id"].clone();
            let wynik = obsluz(&l, &mut rozmowa, &adres, &klucz, v["method"].as_str().unwrap_or(""), &v["params"]);
            if id.is_null() {
                continue; // powiadomienie - bez odpowiedzi
            }
            l.wyslij(match wynik {
                Ok(r) => json!({ "jsonrpc": "2.0", "id": id, "result": r }),
                Err((kod, tekst)) => json!({ "jsonrpc": "2.0", "id": id, "error": { "code": kod, "message": tekst } }),
            });
        }
    });
    for linia in std::io::stdin().lock().lines() {
        let Ok(linia) = linia else { break };
        let Ok(v) = serde_json::from_str::<Value>(linia.trim()) else { continue };
        match v["method"].as_str() {
            // odpowiedź klienta na naszą prośbę (zgoda)
            None => {
                if let Some(nr) = v["id"].as_u64()
                    && let Some(tx) = lacze.oczekujace.lock().unwrap_or_else(|e| e.into_inner()).remove(&nr)
                {
                    let _ = tx.send(v.get("result").cloned().unwrap_or(Value::Null));
                }
            }
            Some("session/cancel") => lacze.przerwij.store(true, Ordering::SeqCst),
            Some(_) => {
                let _ = tx.send(v);
            }
        }
    }
    // koniec wejścia: czekające prośby dostają pustą odpowiedź, wątek roboczy kończy po ostatnim zadaniu
    lacze.przerwij.store(true, Ordering::SeqCst);
    lacze.oczekujace.lock().unwrap_or_else(|e| e.into_inner()).clear();
    drop(tx);
    let _ = robotnik.join();
    0
}

fn obsluz(l: &Lacze, rozmowa: &mut Option<Rozmowa>, adres: &str, klucz: &str, metoda: &str, p: &Value) -> Result<Value, (i64, String)> {
    match metoda {
        "initialize" => {
            let nazwa = if std::env::var(ZM_RODZAJ).is_ok_and(|r| r == "litellm") { "LiteLLM" } else { "Ollama" };
            Ok(json!({
                "protocolVersion": 1,
                "agentCapabilities": { "loadSession": true, "promptCapabilities": { "image": true, "audio": false, "embeddedContext": false }, "sessionCapabilities": { "list": {} } },
                "agentInfo": { "name": "swarmdeck-czat", "title": nazwa, "version": env!("CARGO_PKG_VERSION") },
                "authMethods": [],
            }))
        }
        "session/new" | "session/load" => {
            let katalog = PathBuf::from(p["cwd"].as_str().unwrap_or("."));
            let katalog = dunce::canonicalize(&katalog).unwrap_or(katalog);
            let mut r = Rozmowa {
                id: format!("czat-{}-{}", crate::teraz_ms(), std::process::id()),
                ctx: Kontekst { katalog, zapis_bez_pytania: false },
                historia: vec![],
                model: std::env::var(ZM_MODEL).unwrap_or_default(),
                bez_narzedzi: false,
            };
            if metoda == "session/load" {
                let id = p["sessionId"].as_str().unwrap_or_default().to_string();
                let zapis = plik_rozmowy(&id).and_then(|f| std::fs::read_to_string(f).ok()).and_then(|t| serde_json::from_str::<Value>(&t).ok());
                let Some(zapis) = zapis else { return Err((-32002, tr("Nie ma zapisanej rozmowy", "No saved conversation").into())) };
                r.id = id;
                r.historia = zapis["wiadomosci"].as_array().cloned().unwrap_or_default();
                if let Some(m) = zapis["model"].as_str().filter(|m| !m.is_empty()) {
                    r.model = m.to_string();
                }
                *l.sesja.lock().unwrap_or_else(|e| e.into_inner()) = r.id.clone();
                odtworz(l, &r);
            }
            *l.sesja.lock().unwrap_or_else(|e| e.into_inner()) = r.id.clone();
            l.aktualizacja(json!({ "sessionUpdate": "available_commands_update", "availableCommands": [
                { "name": "nowa", "description": tr("Nowa rozmowa (model zapomina poprzednią)", "New conversation (the model forgets the previous one)") },
            ] }));
            let opcje = opcje_modelu(adres, klucz, &r.model);
            let id = r.id.clone();
            *rozmowa = Some(r);
            Ok(if metoda == "session/new" { json!({ "sessionId": id, "configOptions": opcje }) } else { json!({ "configOptions": opcje }) })
        }
        "session/list" => {
            let cwd = PathBuf::from(p["cwd"].as_str().unwrap_or("."));
            Ok(json!({ "sessions": lista_rozmow(&dunce::canonicalize(&cwd).unwrap_or(cwd)) }))
        }
        "session/set_config_option" => {
            let r = rozmowa.as_mut().ok_or((-32602, "no session".to_string()))?;
            if p["configId"] == "model"
                && let Some(m) = p["value"].as_str()
            {
                r.model = m.to_string();
                zapisz_rozmowe(r);
            }
            Ok(json!({ "configOptions": opcje_modelu(adres, klucz, &r.model) }))
        }
        "session/prompt" => {
            let r = rozmowa.as_mut().ok_or((-32602, "no session".to_string()))?;
            tura(l, r, adres, klucz, &p["prompt"]).map(|powod| json!({ "stopReason": powod })).map_err(|e| (-32603, e))
        }
        _ => Err((-32601, format!("method not found: {metoda}"))),
    }
}

fn plik_rozmowy(id: &str) -> Option<PathBuf> {
    // nazwa pliku tylko z bezpiecznych znaków (id przychodzi od klienta)
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
        return None;
    }
    std::env::var_os(ZM_HISTORIA).map(|k| PathBuf::from(k).join(format!("{id}.json")))
}

fn zapisz_rozmowe(r: &Rozmowa) {
    let Some(plik) = plik_rozmowy(&r.id) else { return };
    if let Some(k) = plik.parent() {
        let _ = std::fs::create_dir_all(k);
    }
    let _ = std::fs::write(plik, json!({ "model": r.model, "katalog": r.ctx.katalog, "wiadomosci": r.historia }).to_string());
}

/// Zapisane rozmowy w katalogu projektu: tytuł = początek pierwszego pytania, czas = ostatni zapis; najnowsze pierwsze.
fn lista_rozmow(katalog: &Path) -> Vec<Value> {
    let Some(dir) = std::env::var_os(ZM_HISTORIA) else { return vec![] };
    let mut wynik: Vec<(u64, Value)> = vec![];
    for w in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let sciezka = w.path();
        let (Some(id), Some("json")) = (sciezka.file_stem().and_then(|s| s.to_str()), sciezka.extension().and_then(|e| e.to_str())) else { continue };
        let Some(v) = std::fs::read_to_string(&sciezka).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()) else { continue };
        if v["katalog"].as_str().map(Path::new) != Some(katalog) {
            continue;
        }
        let Some(pierwsze) = v["wiadomosci"].as_array().and_then(|l| l.iter().find(|m| m["role"] == "user")) else { continue };
        let tytul = tytul(&tekst_wiadomosci(&pierwsze["content"]));
        let kiedy = w.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
        wynik.push((kiedy, json!({ "sessionId": id, "cwd": katalog, "title": tytul, "updatedAt": crate::iso(kiedy) })));
    }
    wynik.sort_by(|a, b| b.0.cmp(&a.0));
    wynik.into_iter().map(|(_, v)| v).collect()
}

/// Lista modeli z serwera (OpenAI: GET /v1/models) jako wybór „Model” w oknie; bez listy - tylko bieżący.
fn opcje_modelu(adres: &str, klucz: &str, biezacy: &str) -> Value {
    let mut modele = lista_modeli(adres, klucz).unwrap_or_default();
    if !modele.iter().any(|m| m == biezacy) {
        modele.insert(0, biezacy.to_string());
    }
    json!([{ "id": "model", "name": "Model", "category": "model", "type": "select", "currentValue": biezacy,
        "options": modele.iter().map(|m| json!({ "value": m, "name": m })).collect::<Vec<_>>() }])
}

fn lista_modeli(adres: &str, klucz: &str) -> Option<Vec<String>> {
    let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(std::time::Duration::from_secs(4))).build().into();
    let mut z = agent.get(&format!("{}/v1/models", adres_bazowy(adres)));
    if !klucz.is_empty() {
        z = z.header("Authorization", &format!("Bearer {klucz}"));
    }
    let v: Value = z.call().ok()?.body_mut().read_json().ok()?;
    // modele do osadzeń (embed) nie rozmawiają - nie ma ich co wybierać
    let mut m: Vec<String> = v["data"].as_array()?.iter().filter_map(|x| x["id"].as_str().map(String::from)).filter(|m| !m.to_lowercase().contains("embed")).collect();
    m.sort();
    Some(m)
}

/// Wczytana rozmowa na ekran: pytania, odpowiedzi i karty kroków (bez wyników - te zna tylko model).
fn odtworz(l: &Lacze, r: &Rozmowa) {
    if let Some(pierwsze) = r.historia.iter().find(|m| m["role"] == "user") {
        l.aktualizacja(json!({ "sessionUpdate": "session_info_update", "title": tytul(&tekst_wiadomosci(&pierwsze["content"])) }));
    }
    for w in &r.historia {
        match w["role"].as_str() {
            Some("user") => {
                let t = tekst_wiadomosci(&w["content"]);
                if !t.is_empty() {
                    l.aktualizacja(json!({ "sessionUpdate": "user_message_chunk", "content": { "type": "text", "text": t } }));
                }
            }
            Some("assistant") => {
                if let Some(t) = w["content"].as_str().filter(|t| !t.is_empty()) {
                    l.tekst(false, t);
                }
                for (i, c) in w["tool_calls"].as_array().into_iter().flatten().enumerate() {
                    let a: Value = serde_json::from_str(c["function"]["arguments"].as_str().unwrap_or("{}")).unwrap_or(json!({}));
                    let mut k = karta(c["function"]["name"].as_str().unwrap_or(""), &a, &r.ctx, false);
                    k["sessionUpdate"] = json!("tool_call");
                    k["toolCallId"] = json!(c["id"].as_str().map(String::from).unwrap_or_else(|| format!("stary-{i}")));
                    k["status"] = json!("completed");
                    l.aktualizacja(k);
                }
            }
            _ => {}
        }
    }
}

/// Tytuł rozmowy z pierwszego pytania: pierwsza linia, najwyżej 70 znaków.
fn tytul(pytanie: &str) -> String {
    pytanie.trim().lines().next().unwrap_or("").chars().take(70).collect()
}

fn tekst_wiadomosci(c: &Value) -> String {
    match c {
        Value::String(s) => s.clone(),
        Value::Array(czesci) => czesci.iter().filter_map(|x| x["text"].as_str()).collect::<Vec<_>>().join("\n"),
        _ => String::new(),
    }
}

/// Wiadomość użytkownika z bloków ACP: tekst, odnośniki do plików (model przeczyta je narzędziem), obrazy.
fn wiadomosc_uzytkownika(prompt: &Value, ctx: &Kontekst) -> (Value, String) {
    let mut tekst = String::new();
    let mut obrazy = vec![];
    for b in prompt.as_array().into_iter().flatten() {
        match b["type"].as_str() {
            Some("text") => tekst += b["text"].as_str().unwrap_or(""),
            Some("resource_link") => {
                let uri = b["uri"].as_str().unwrap_or("");
                let sciezka = uri.strip_prefix("file://").map(|p| p.replace("%20", " ")).unwrap_or_else(|| uri.to_string());
                let wzgl = Path::new(&sciezka).strip_prefix(&ctx.katalog).map(|p| p.to_string_lossy().into_owned()).unwrap_or(sciezka);
                tekst += &format!("\n[{}: {wzgl}]", tr("załączony plik - przeczytaj go narzędziem read_file", "attached file - read it with read_file"));
            }
            Some("image") => obrazy.push(json!({ "type": "image_url", "image_url": { "url": format!("data:{};base64,{}", b["mimeType"].as_str().unwrap_or("image/png"), b["data"].as_str().unwrap_or("")) } })),
            _ => {}
        }
    }
    let tresc = if obrazy.is_empty() {
        json!(tekst)
    } else {
        let mut czesci = vec![json!({ "type": "text", "text": tekst })];
        czesci.extend(obrazy);
        Value::Array(czesci)
    };
    (json!({ "role": "user", "content": tresc }), tekst)
}

/// Jedna tura: model odpowiada, narzędzia jako karty kroków, aż model skończy. Zwraca stopReason.
fn tura(l: &Lacze, r: &mut Rozmowa, adres: &str, klucz: &str, prompt: &Value) -> Result<&'static str, String> {
    l.przerwij.store(false, Ordering::SeqCst);
    let (wiadomosc, tekst) = wiadomosc_uzytkownika(prompt, &r.ctx);
    if matches!(tekst.trim(), "/nowa" | "/new") {
        r.historia.clear();
        r.ctx.zapis_bez_pytania = false;
        zapisz_rozmowe(r);
        l.tekst(false, tr("(nowa rozmowa - model zaczyna od zera)", "(new conversation - the model starts fresh)"));
        return Ok("end_turn");
    }
    let url = format!("{}/v1/chat/completions", adres_bazowy(adres));
    let terminal_dziala = piaskownica::niedostepna().is_none();
    let poczatek = r.historia.len();
    // pierwsze pytanie rozmowy = jej tytuł (nazwa sesji w SwarmDecku, lista „Historia”)
    if !r.historia.iter().any(|m| m["role"] == "user") {
        l.aktualizacja(json!({ "sessionUpdate": "session_info_update", "title": tytul(&tekst) }));
    }
    r.historia.push(wiadomosc);
    let mut licznik = 0usize;
    for _ in 0..MAKS_KROKOW {
        let dostep = wczytaj_dostep(); // przełączniki mogły się zmienić w trakcie
        let narzedzia_modelu = if r.bez_narzedzi { vec![] } else { narzedzia::definicje(&dostep, terminal_dziala) };
        let mut wiadomosci = vec![json!({ "role": "system", "content": narzedzia::polecenie_systemowe(&dostep, &r.ctx, terminal_dziala && !r.bez_narzedzi) })];
        wiadomosci.extend(r.historia.iter().cloned());
        let odp = match strumien(&url, klucz, &r.model, &wiadomosci, &narzedzia_modelu, &l.przerwij, &mut |mysl, t| l.tekst(mysl, t)) {
            Err(Blad::BezNarzedzi) => {
                r.bez_narzedzi = true;
                l.tekst(true, tr("(ten model nie obsługuje narzędzi - odpowiada bez plików, terminala i internetu)\n", "(this model doesn't support tools - it answers without files, terminal and internet)\n"));
                continue;
            }
            Err(Blad::Inny(e)) => {
                r.historia.truncate(poczatek); // nieudane pytanie nie zostaje w rozmowie
                return Err(e);
            }
            Ok(o) => o,
        };
        let mut w = json!({ "role": "assistant", "content": odp.tekst });
        if !odp.wywolania.is_empty() {
            w["tool_calls"] = Value::Array(odp.wywolania.iter().map(|c| json!({ "id": c.id, "type": "function", "function": { "name": c.nazwa, "arguments": c.argumenty } })).collect());
        }
        r.historia.push(w);
        if odp.wywolania.is_empty() || odp.przerwano || l.przerwij.load(Ordering::SeqCst) {
            break;
        }
        for c in odp.wywolania {
            let argumenty: Value = serde_json::from_str(&c.argumenty).unwrap_or(json!({}));
            licznik += 1;
            // id karty unikalne w całej rozmowie (id od modelu bywa „call_0” w każdej turze)
            let id_karty = format!("{}-{}-{licznik}", r.historia.len(), c.id);
            let mut k = karta(&c.nazwa, &argumenty, &r.ctx, true);
            k["sessionUpdate"] = json!("tool_call");
            k["toolCallId"] = json!(id_karty);
            k["status"] = json!("in_progress");
            l.aktualizacja(k);
            *l.krok.lock().unwrap_or_else(|e| e.into_inner()) = id_karty.clone();
            let wynik = narzedzia::wykonaj(&c.nazwa, &argumenty, &dostep, &mut r.ctx, &l.przerwij);
            let blad = wynik.starts_with("Error:");
            let mut u = json!({ "sessionUpdate": "tool_call_update", "toolCallId": id_karty, "status": if blad { "failed" } else { "completed" } });
            // wynik pod kartą: polecenia, wyszukiwania i błędy (treść czytanego pliku jest w podglądzie)
            if blad || matches!(c.nazwa.as_str(), "run_command" | "search_files" | "list_files" | "web_search" | "fetch_page") {
                u["content"] = json!([{ "type": "content", "content": { "type": "text", "text": skroc(&wynik, 4000) } }]);
            }
            l.aktualizacja(u);
            r.historia.push(json!({ "role": "tool", "tool_call_id": c.id, "content": wynik }));
        }
        if l.przerwij.load(Ordering::SeqCst) {
            break;
        }
    }
    zapisz_rozmowe(r);
    Ok(if l.przerwij.load(Ordering::SeqCst) { "cancelled" } else { "end_turn" })
}

fn skroc(t: &str, maks: usize) -> String {
    if t.chars().count() <= maks { t.to_string() } else { format!("{}\n…", t.chars().take(maks).collect::<String>()) }
}

/// Karta kroku ACP dla wywołania narzędzia: tytuł (ze ścieżką - w oknie to link do podglądu), rodzaj, miejsce
/// i - dla zapisu / zmiany pliku - różnice (`z_trescia`; przy odtwarzaniu rozmowy bez nich, plik już inny).
fn karta(nazwa: &str, a: &Value, ctx: &Kontekst, z_trescia: bool) -> Value {
    let s = |k: &str| a[k].as_str().unwrap_or("").to_string();
    let pelna = |p: &str| ctx.katalog.join(p).to_string_lossy().into_owned();
    let miejsce = |p: &str| json!([{ "path": pelna(p) }]);
    // z linią (od 1) - klik w kartę otwiera plik w tym miejscu
    let miejsce_w_linii = |p: &str, linia: Option<u64>| match linia {
        Some(l) if l > 0 => json!([{ "path": pelna(p), "line": l }]),
        _ => miejsce(p),
    };
    let (tytul, rodzaj, miejsca, tresc) = match nazwa {
        "list_files" => {
            let p = if s("path").is_empty() { ".".to_string() } else { s("path") };
            (format!("{} {p}", tr("Lista plików", "List files")), "search", json!([]), Value::Null)
        }
        "read_file" => (format!("{} {}", tr("Czytam", "Read"), s("path")), "read", miejsce_w_linii(&s("path"), a["start_line"].as_u64()), Value::Null),
        "search_files" => (format!("{} „{}”", tr("Szukam w plikach", "Search files"), s("text")), "search", json!([]), Value::Null),
        "write_file" => {
            let stary = std::fs::read_to_string(pelna(&s("path"))).ok();
            let diff = json!([{ "type": "diff", "path": pelna(&s("path")), "oldText": stary, "newText": s("content") }]);
            (format!("{} {}", tr("Zapis", "Write"), s("path")), "edit", miejsce(&s("path")), if z_trescia { diff } else { Value::Null })
        }
        "edit_file" => {
            let (p, stary, nowy) = (s("path"), s("old_text"), s("new_text"));
            // cały plik przed i po zmianie (różnice z kontekstem); gdy się nie da - same fragmenty
            let tresc_pliku = std::fs::read_to_string(pelna(&p)).ok();
            let diff = match &tresc_pliku {
                Some(t) if t.matches(&stary).count() == 1 => json!([{ "type": "diff", "path": pelna(&p), "oldText": t, "newText": t.replacen(&stary, &nowy, 1) }]),
                _ => json!([{ "type": "diff", "path": pelna(&p), "oldText": stary, "newText": nowy }]),
            };
            // linia, w której zaczyna się zmieniany fragment
            let linia = tresc_pliku.as_deref().and_then(|t| t.find(&stary).filter(|_| !stary.is_empty())).map(|i| tresc_pliku.as_deref().unwrap_or("")[..i].matches('\n').count() as u64 + 1);
            (format!("{} {p}", tr("Zmiana", "Edit")), "edit", miejsce_w_linii(&p, linia), if z_trescia { diff } else { Value::Null })
        }
        "run_command" => (format!("$ {}", s("command")), "execute", json!([]), Value::Null),
        "web_search" => (format!("{} „{}”", tr("Szukam w internecie", "Web search"), s("query")), "fetch", json!([]), Value::Null),
        "fetch_page" => (format!("{} {}", tr("Czytam stronę", "Read page"), s("url")), "fetch", json!([]), Value::Null),
        _ => (nazwa.to_string(), "other", json!([]), Value::Null),
    };
    let mut k = json!({ "title": tytul, "kind": rodzaj, "locations": miejsca });
    if !tresc.is_null() {
        k["content"] = tresc;
    }
    k
}

#[cfg(test)]
mod testy {
    use super::*;

    #[test]
    fn karty_krokow() {
        let d = std::env::temp_dir().join(format!("swarmdeck-czat-acp-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("a.md"), "raz\ndwa\n").unwrap();
        let ctx = Kontekst { katalog: d.clone(), zapis_bez_pytania: false };
        let k = karta("edit_file", &json!({ "path": "a.md", "old_text": "dwa", "new_text": "trzy" }), &ctx, true);
        assert_eq!(k["kind"], "edit");
        assert!(k["title"].as_str().unwrap().ends_with("a.md"));
        assert_eq!(k["content"][0]["oldText"], "raz\ndwa\n");
        assert_eq!(k["content"][0]["newText"], "raz\ntrzy\n");
        assert_eq!(k["locations"][0]["path"], d.join("a.md").to_string_lossy().as_ref());
        assert_eq!(k["locations"][0]["line"], 2, "zmiana zaczyna się w 2. linii");
        assert_eq!(karta("read_file", &json!({ "path": "a.md", "start_line": 7 }), &ctx, true)["locations"][0]["line"], 7);
        let k = karta("write_file", &json!({ "path": "nowy.md", "content": "x" }), &ctx, true);
        assert!(k["content"][0]["oldText"].is_null(), "nowy plik - bez starej treści");
        assert!(karta("write_file", &json!({ "path": "a.md", "content": "x" }), &ctx, false).get("content").is_none());
        assert_eq!(karta("run_command", &json!({ "command": "ls" }), &ctx, true)["title"], "$ ls");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn wiadomosc_z_plikiem_i_obrazem() {
        let ctx = Kontekst { katalog: PathBuf::from("/p"), zapis_bez_pytania: false };
        let (w, t) = wiadomosc_uzytkownika(&json!([{ "type": "text", "text": "Opisz" }, { "type": "resource_link", "uri": "file:///p/src/a.rs", "name": "src/a.rs" }]), &ctx);
        assert!(t.starts_with("Opisz") && t.contains("src/a.rs") && !t.contains("/p/src"));
        assert!(w["content"].is_string());
        let (w, _) = wiadomosc_uzytkownika(&json!([{ "type": "text", "text": "Co to?" }, { "type": "image", "mimeType": "image/png", "data": "QUJD" }]), &ctx);
        assert_eq!(w["content"][1]["image_url"]["url"], "data:image/png;base64,QUJD");
        assert!(plik_rozmowy("../zly").is_none());
        assert_eq!(crate::iso(1_797_001_200), "2026-12-11T15:00:00Z");
    }
}
