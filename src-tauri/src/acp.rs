//! Panel okienkowy: agent przez ACP (Agent Client Protocol, https://agentclientprotocol.com) - JSON-RPC 2.0, jedna
//! wiadomość JSON na linię, przez stdin / stdout procesu agenta (Claude Code przez nakładkę `claude-agent-acp`,
//! Codex przez `codex-acp`, Gemini CLI `--acp`). Backend robi transport i pliki (`fs/*`, o które prosi agent);
//! rozmowę rysuje interfejs ze zdarzeń: `{"typ":"update"|"zgoda"|"koniec_tury"|"blad"|"koniec", ...}`.

use serde_json::{Value, json};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

pub type Odpowiedz = Result<Value, Blad>;
pub type NaZdarzenie = Arc<dyn Fn(Value) + Send + Sync>;

/// Błąd JSON-RPC od agenta (kod -32000 = trzeba się zalogować) albo nasz (kod 0).
#[derive(Debug, Clone)]
pub struct Blad {
    pub kod: i64,
    pub tekst: String,
}

impl std::fmt::Display for Blad {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.tekst)
    }
}

fn nasz(tekst: impl Into<String>) -> Blad {
    Blad { kod: 0, tekst: tekst.into() }
}

pub struct Klient {
    wejscie: Mutex<ChildStdin>,
    oczekujace: Mutex<HashMap<u64, mpsc::Sender<Odpowiedz>>>,
    nastepne: AtomicU64,
    proces: Mutex<Child>,
    /// prośby agenta czekające na odpowiedź użytkownika: nasz numer -> (id JSON-RPC prośby, czy to pytania)
    prosby: Mutex<HashMap<u64, (Value, bool)>>,
    numer_prosby: AtomicU64,
    /// identyfikator rozmowy u agenta (session/new albo session/load)
    pub sesja: Mutex<String>,
    pub katalog: PathBuf,
    na_zdarzenie: NaZdarzenie,
    /// ostatnie linie stderr agenta - do komunikatu, gdy padnie
    stderr: Arc<Mutex<Vec<String>>>,
}

impl Klient {
    /// Uruchamia agenta i wątki czytające jego wyjście. `program` - pełna ścieżka (Windows: też .cmd z npm).
    pub fn uruchom(program: &Path, argumenty: &[String], katalog: &Path, zmienne: &[(String, String)], na_zdarzenie: NaZdarzenie) -> Result<Arc<Klient>, String> {
        let mut c = Command::new(program);
        c.args(argumenty).current_dir(katalog).envs(zmienne.iter().map(|(k, v)| (k, v)));
        c.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW - bez migającego okna konsoli
        }
        let mut proces = c.spawn().map_err(|e| format!("{}: {e}", program.display()))?;
        let wejscie = proces.stdin.take().ok_or("stdin")?;
        let wyjscie = proces.stdout.take().ok_or("stdout")?;
        let bledy = proces.stderr.take().ok_or("stderr")?;
        let klient = Arc::new(Klient {
            wejscie: Mutex::new(wejscie),
            oczekujace: Mutex::new(HashMap::new()),
            nastepne: AtomicU64::new(1),
            proces: Mutex::new(proces),
            prosby: Mutex::new(HashMap::new()),
            numer_prosby: AtomicU64::new(1),
            sesja: Mutex::new(String::new()),
            katalog: katalog.to_path_buf(),
            na_zdarzenie,
            stderr: Arc::new(Mutex::new(vec![])),
        });
        let k = klient.clone();
        std::thread::spawn(move || {
            for linia in BufReader::new(wyjscie).lines() {
                let Ok(linia) = linia else { break };
                if let Ok(v) = serde_json::from_str::<Value>(linia.trim()) {
                    k.obsluz(v);
                }
            }
            // agent zakończył działanie - czekające zapytania dostają błąd, interfejs - zdarzenie z powodem
            let blad = k.stderr.lock().unwrap().join("\n");
            for (_, tx) in k.oczekujace.lock().unwrap().drain() {
                let _ = tx.send(Err(nasz(if blad.is_empty() { "agent zakończył działanie".to_string() } else { blad.clone() })));
            }
            (k.na_zdarzenie)(json!({ "typ": "koniec", "blad": blad }));
        });
        let ostatnie = klient.stderr.clone();
        std::thread::spawn(move || {
            let mut tekst = String::new();
            let mut bledy = bledy;
            let mut bufor = [0u8; 4096];
            while let Ok(n) = bledy.read(&mut bufor) {
                if n == 0 {
                    break;
                }
                tekst.push_str(&String::from_utf8_lossy(&bufor[..n]));
                while let Some(i) = tekst.find('\n') {
                    let l: String = tekst.drain(..=i).collect();
                    let mut o = ostatnie.lock().unwrap();
                    o.push(l.trim_end().to_string());
                    let nadmiar = o.len().saturating_sub(8);
                    o.drain(..nadmiar);
                }
            }
        });
        Ok(klient)
    }

    fn pisz(&self, v: &Value) {
        let mut w = self.wejscie.lock().unwrap();
        let _ = writeln!(w, "{v}");
        let _ = w.flush();
    }

    /// Zapytanie do agenta; odpowiedź przyjdzie kanałem (session/prompt trwa całą turę).
    pub fn zadanie(&self, metoda: &str, params: Value) -> mpsc::Receiver<Odpowiedz> {
        let id = self.nastepne.fetch_add(1, Ordering::Relaxed);
        let (tx, rx) = mpsc::channel();
        self.oczekujace.lock().unwrap().insert(id, tx);
        self.pisz(&json!({ "jsonrpc": "2.0", "id": id, "method": metoda, "params": params }));
        rx
    }

    pub fn zadanie_czekaj(&self, metoda: &str, params: Value, limit: Duration) -> Odpowiedz {
        self.zadanie(metoda, params).recv_timeout(limit).unwrap_or_else(|_| Err(nasz(format!("{metoda}: brak odpowiedzi agenta"))))
    }

    pub fn powiadom(&self, metoda: &str, params: Value) {
        self.pisz(&json!({ "jsonrpc": "2.0", "method": metoda, "params": params }));
    }

    fn odpowiedz(&self, id: Value, wynik: Result<Value, (i64, String)>) {
        self.pisz(&match wynik {
            Ok(r) => json!({ "jsonrpc": "2.0", "id": id, "result": r }),
            Err((kod, tekst)) => json!({ "jsonrpc": "2.0", "id": id, "error": { "code": kod, "message": tekst } }),
        });
    }

    /// Jedna wiadomość od agenta: odpowiedź na nasze zapytanie, jego zapytanie do nas albo powiadomienie.
    fn obsluz(&self, v: Value) {
        let Some(metoda) = v.get("method").and_then(Value::as_str) else {
            // odpowiedź na nasze zapytanie
            if let Some(tx) = v.get("id").and_then(Value::as_u64).and_then(|id| self.oczekujace.lock().unwrap().remove(&id)) {
                let wynik = match v.get("error") {
                    Some(e) => Err(Blad { kod: e["code"].as_i64().unwrap_or(0), tekst: e["message"].as_str().unwrap_or("błąd agenta").to_string() }),
                    None => Ok(v.get("result").cloned().unwrap_or(Value::Null)),
                };
                let _ = tx.send(wynik);
            }
            return;
        };
        let params = v.get("params").cloned().unwrap_or(Value::Null);
        let Some(id) = v.get("id").cloned() else {
            match metoda {
                "session/update" => (self.na_zdarzenie)(json!({ "typ": "update", "update": params["update"] })),
                // limity planu konta (nakładka Claude: zużycie okien 5 h / tydzień) - do kafla na Pulpicie
                "quota/status_update" => (self.na_zdarzenie)(json!({ "typ": "limity", "status": params })),
                // stan logowania agenta (zalogowany / nie / nie wiadomo) - pasek „Zaloguj” w oknie
                "auth/status_update" => (self.na_zdarzenie)(json!({ "typ": "logowanie", "status": if params["status"].is_object() { params["status"].clone() } else { params.clone() } })),
                _ => {}
            }
            return;
        };
        match metoda {
            "session/request_permission" => {
                let numer = self.numer_prosby.fetch_add(1, Ordering::Relaxed);
                self.prosby.lock().unwrap().insert(numer, (id, false));
                (self.na_zdarzenie)(json!({ "typ": "zgoda", "numer": numer, "params": params }));
            }
            // pytania do użytkownika jako formularz (Claude Code: narzędzie AskUserQuestion) - tylko tryb „form”
            "elicitation/create" if params["mode"].as_str().unwrap_or("form") == "form" => {
                let numer = self.numer_prosby.fetch_add(1, Ordering::Relaxed);
                self.prosby.lock().unwrap().insert(numer, (id, true));
                (self.na_zdarzenie)(json!({ "typ": "pytania", "numer": numer, "params": params }));
            }
            "fs/read_text_file" => self.odpowiedz(id, czytaj_plik(&params).map(|t| json!({ "content": t })).map_err(|e| (-32603, e))),
            "fs/write_text_file" => self.odpowiedz(id, zapisz_plik(&params).map(|_| json!({})).map_err(|e| (-32603, e))),
            _ => self.odpowiedz(id, Err((-32601, format!("nieobsługiwane: {metoda}")))),
        }
    }

    /// Odpowiedź użytkownika na prośbę o zgodę: wybrana opcja albo None = anulowane.
    pub fn zgoda(&self, numer: u64, opcja: Option<&str>) {
        let wynik = match opcja {
            Some(o) => json!({ "outcome": { "outcome": "selected", "optionId": o } }),
            None => json!({ "outcome": { "outcome": "cancelled" } }),
        };
        self.odpowiedz_prosbie(numer, wynik);
    }

    /// Odpowiedź na pytania (elicitation): `{"action":"accept","content":{...}}`, `decline` albo `cancel`.
    pub fn odpowiedz_prosbie(&self, numer: u64, wynik: Value) {
        if let Some((id, _)) = self.prosby.lock().unwrap().remove(&numer) {
            self.odpowiedz(id, Ok(wynik));
        }
    }

    /// Przerwanie tury: session/cancel + odpowiedź „anulowane” na każdą czekającą prośbę (wymaga tego protokół).
    pub fn anuluj(&self) {
        let sesja = self.sesja.lock().unwrap().clone();
        self.powiadom("session/cancel", json!({ "sessionId": sesja }));
        let prosby: Vec<(u64, bool)> = self.prosby.lock().unwrap().iter().map(|(n, (_, p))| (*n, *p)).collect();
        for (n, pytania) in prosby {
            if pytania {
                self.odpowiedz_prosbie(n, json!({ "action": "cancel" }));
            } else {
                self.zgoda(n, None);
            }
        }
    }

    pub fn zdarzenie(&self, v: Value) {
        (self.na_zdarzenie)(v);
    }

    pub fn zakoncz(&self) {
        let _ = self.proces.lock().unwrap().kill();
    }
}

impl Drop for Klient {
    fn drop(&mut self) {
        let _ = self.proces.lock().unwrap().kill();
    }
}

/// fs/read_text_file: `line` (od 1) i `limit` - wycinek linii.
fn czytaj_plik(p: &Value) -> Result<String, String> {
    let sciezka = p["path"].as_str().ok_or("path")?;
    let tekst = std::fs::read_to_string(sciezka).map_err(|e| format!("{sciezka}: {e}"))?;
    let od = p["line"].as_u64().unwrap_or(1).max(1) as usize - 1;
    let ile = p["limit"].as_u64().map(|l| l as usize);
    if od == 0 && ile.is_none() {
        return Ok(tekst);
    }
    let linie = tekst.split_inclusive('\n').skip(od);
    Ok(match ile {
        Some(n) => linie.take(n).collect(),
        None => linie.collect(),
    })
}

/// fs/write_text_file: tworzy plik (i katalogi), jeśli go nie ma.
fn zapisz_plik(p: &Value) -> Result<(), String> {
    let sciezka = Path::new(p["path"].as_str().ok_or("path")?);
    if let Some(k) = sciezka.parent() {
        std::fs::create_dir_all(k).map_err(|e| e.to_string())?;
    }
    std::fs::write(sciezka, p["content"].as_str().unwrap_or("")).map_err(|e| format!("{}: {e}", sciezka.display()))
}

/// Start rozmowy: initialize, potem wczytanie poprzedniej rozmowy (jeśli agent umie) albo nowa.
/// Zwraca opis dla interfejsu: sessionId, modes, agentInfo, wczytana.
pub fn rozpocznij(k: &Klient, wersja: &str, poprzednia: Option<&str>) -> Result<Value, Blad> {
    let init = k.zadanie_czekaj(
        "initialize",
        json!({
            "protocolVersion": 1,
            // elicitation.form - umiemy pokazać pytania (formularz); bez tego Claude Code nie dostaje AskUserQuestion
            // session.notices - komunikaty agenta (ostrzeżenia, informacje) jako osobne karty, nie tekst w odpowiedzi;
            // session.compaction - kompaktowanie rozmowy jako karta (bez tego nakładka Claude wysyła streszczenie
            // jako wiadomość użytkownika i w oknie pojawiał się wielki dymek „od Ciebie”)
            "clientCapabilities": { "fs": { "readTextFile": true, "writeTextFile": true }, "terminal": false, "elicitation": { "form": {} },
                "session": { "notices": {}, "compaction": {} } },
            "clientInfo": { "name": "swarmdeck", "title": "SwarmDeck", "version": wersja },
        }),
        Duration::from_secs(60),
    )?;
    let cwd = k.katalog.to_string_lossy().to_string();
    let laduje = init["agentCapabilities"]["loadSession"].as_bool().unwrap_or(false);
    // agent przyjmuje obrazy w wiadomości (wklejone zrzuty ekranu)
    let obrazy = init["agentCapabilities"]["promptCapabilities"]["image"].as_bool().unwrap_or(false);
    // agent umie wypisać wcześniejsze rozmowy (session/list) - przycisk „Historia” w oknie
    let historia = init["agentCapabilities"]["sessionCapabilities"]["list"].is_object();
    // agent podaje stan logowania (auth/status) - pytamy po starcie (odswiez_logowanie)
    let logowanie = init["agentCapabilities"]["auth"]["status"].is_object();
    if let (Some(s), true) = (poprzednia, laduje) {
        // historia rozmowy przychodzi jako session/update przed odpowiedzią
        if let Ok(r) = k.zadanie_czekaj("session/load", json!({ "sessionId": s, "cwd": cwd, "mcpServers": [] }), Duration::from_secs(120)) {
            *k.sesja.lock().unwrap() = s.to_string();
            return Ok(json!({ "sessionId": s, "modes": r["modes"], "configOptions": r["configOptions"], "agentInfo": init["agentInfo"], "obrazy": obrazy, "historia": historia, "logowanie": logowanie, "wczytana": true }));
        }
    }
    let r = k.zadanie_czekaj("session/new", json!({ "cwd": cwd, "mcpServers": [] }), Duration::from_secs(120))?;
    let s = r["sessionId"].as_str().ok_or_else(|| nasz("brak sessionId"))?.to_string();
    *k.sesja.lock().unwrap() = s.clone();
    Ok(json!({ "sessionId": s, "modes": r["modes"], "configOptions": r["configOptions"], "agentInfo": init["agentInfo"], "obrazy": obrazy, "historia": historia, "logowanie": logowanie, "wczytana": false }))
}

/// Stan logowania agenta (auth/status) w tle - wynik jako zdarzenie „logowanie”; agent może chwilę sprawdzać.
pub fn odswiez_logowanie(k: &Arc<Klient>) {
    let k = k.clone();
    std::thread::spawn(move || {
        if let Ok(r) = k.zadanie_czekaj("auth/status", json!({}), Duration::from_secs(20)) {
            let status = if r["status"].is_object() { r["status"].clone() } else { r };
            k.zdarzenie(json!({ "typ": "logowanie", "status": status }));
        }
    });
}

/// Wcześniejsze rozmowy agenta w katalogu projektu (session/list, kolejne strony - do 5), najnowsze pierwsze:
/// [{sessionId, title, updatedAt}].
pub fn lista_rozmow(k: &Klient) -> Result<Vec<Value>, Blad> {
    let cwd = k.katalog.to_string_lossy().to_string();
    let kanoniczny = dunce::canonicalize(&k.katalog).ok();
    let mut wynik: Vec<Value> = vec![];
    let mut kursor: Option<String> = None;
    for _ in 0..5 {
        let mut params = json!({ "cwd": cwd });
        if let Some(c) = &kursor {
            params["cursor"] = json!(c);
        }
        let r = k.zadanie_czekaj("session/list", params, Duration::from_secs(30))?;
        // agent może zwrócić też rozmowy z innych katalogów - zostawiamy tylko ten projekt. Porównanie także po
        // rozwinięciu dowiązań: agent może podać ścieżkę kanoniczną (macOS: /var -> /private/var; projekt
        // otwarty przez dowiązanie), a wtedy zwykłe porównanie dałoby pustą historię
        let ten_projekt = |c: &str| c == cwd || dunce::canonicalize(c).is_ok_and(|c| Some(c) == kanoniczny);
        wynik.extend(r["sessions"].as_array().into_iter().flatten().filter(|s| s["cwd"].as_str().is_none_or(ten_projekt)).cloned());
        kursor = r["nextCursor"].as_str().map(String::from);
        if kursor.is_none() {
            break;
        }
    }
    wynik.sort_by(|a, b| b["updatedAt"].as_str().unwrap_or("").cmp(a["updatedAt"].as_str().unwrap_or("")));
    Ok(wynik)
}

/// Wysyła wiadomość użytkownika; koniec tury (albo błąd) przychodzi jako zdarzenie - prompt trwa całą turę.
/// Po turze - świeże limity planu (jeśli agent je podaje).
pub fn wyslij(k: &Arc<Klient>, tresc: Value) {
    let sesja = k.sesja.lock().unwrap().clone();
    let rx = k.zadanie("session/prompt", json!({ "sessionId": sesja, "prompt": tresc }));
    let k = k.clone();
    std::thread::spawn(move || {
        match rx.recv() {
            Ok(Ok(r)) => k.zdarzenie(json!({ "typ": "koniec_tury", "stopReason": r["stopReason"] })),
            Ok(Err(e)) => k.zdarzenie(json!({ "typ": "blad", "tekst": e.tekst })),
            Err(_) => return,
        }
        odswiez_limity(&k);
    });
}

/// Pytanie o limity planu (`quota/status`, nakładka Claude) - wynik jako zdarzenie „limity”. Agent bez tej metody
/// odpowie błędem - wtedy nic.
pub fn odswiez_limity(k: &Arc<Klient>) {
    let rx = k.zadanie("quota/status", json!({}));
    let k = k.clone();
    std::thread::spawn(move || {
        if let Ok(Ok(status)) = rx.recv_timeout(Duration::from_secs(15)) {
            k.zdarzenie(json!({ "typ": "limity", "status": status }));
        }
    });
}

/// Status limitów z ACP (`{pools: [{meters: [{meterId, usedPercent, resetsAt}]}]}`) -> format paska stanu Claude
/// (`{five_hour: {used_percentage, resets_at}, seven_day: ...}`), który zna kafel limitów.
pub fn limity_z_acp(status: &Value) -> Value {
    let mut wynik = serde_json::Map::new();
    let pule = status.get("pools").or_else(|| status.get("status").and_then(|s| s.get("pools")));
    for pula in pule.and_then(Value::as_array).into_iter().flatten() {
        if pula["poolId"].as_str().is_some_and(|p| p != "plan") {
            continue;
        }
        for licznik in pula["meters"].as_array().into_iter().flatten() {
            let Some(okno @ ("five_hour" | "seven_day")) = licznik["meterId"].as_str() else { continue };
            let Some(procent) = licznik["usedPercent"].as_f64() else { continue };
            let odnowienie = licznik["resetsAt"].as_str().and_then(sekundy_iso).unwrap_or(0);
            wynik.insert(okno.into(), json!({ "used_percentage": procent, "resets_at": odnowienie }));
        }
    }
    Value::Object(wynik)
}

/// Limity Codexa z `quota/status` nakładki codex-acp: pula „codex” (plan ChatGPT), liczniki primary / secondary
/// z długością okna (ISO 8601, np. PT5H, P7D, P30D). Pule kredytów i modeli pomijamy. Pusta lista = brak danych.
pub fn limity_codexa_z_acp(status: &Value) -> Vec<crate::limity::OknoCodexa> {
    let pule = status.get("pools").or_else(|| status.get("status").and_then(|s| s.get("pools")));
    let mut okna: Vec<crate::limity::OknoCodexa> = pule
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|p| p["poolId"] == "codex")
        .flat_map(|p| p["meters"].as_array().cloned().unwrap_or_default())
        .filter_map(|m| {
            Some(crate::limity::OknoCodexa {
                procent: m["usedPercent"].as_f64()?.clamp(0.0, 100.0),
                odnowienie: m["resetsAt"].as_str().and_then(sekundy_iso).unwrap_or(0),
                minuty: m["window"].as_str().map(minuty_okna).unwrap_or(0),
            })
        })
        .collect();
    // od najkrótszego (5 h przed tygodniem)
    okna.sort_by_key(|o| if o.minuty == 0 { u64::MAX } else { o.minuty });
    okna
}

/// Długość okna ISO 8601 („PT5H”, „P7D”, „P30D”, „PT90M”, „P1M”) -> minuty; nieznana = 0.
fn minuty_okna(t: &str) -> u64 {
    let Some(reszta) = t.strip_prefix('P') else { return 0 };
    let (data, czas) = reszta.split_once('T').unwrap_or((reszta, ""));
    let mut suma = 0u64;
    let mut liczba = String::new();
    for (czesc, w_czasie) in [(data, false), (czas, true)] {
        for z in czesc.chars() {
            if z.is_ascii_digit() {
                liczba.push(z);
                continue;
            }
            let n: u64 = std::mem::take(&mut liczba).parse().unwrap_or(0);
            suma += n * match (z, w_czasie) {
                ('Y', false) => 525_600,
                ('M', false) => 43_200,
                ('W', false) => 10_080,
                ('D', false) => 1_440,
                ('H', true) => 60,
                ('M', true) => 1,
                _ => 0,
            };
        }
    }
    suma
}

/// „2026-12-11T15:00:00Z” / „…+01:00” -> sekundy od 1970 (bez dodatkowych bibliotek).
fn sekundy_iso(t: &str) -> Option<u64> {
    let (data, reszta) = t.split_once('T')?;
    let mut d = data.split('-').map(|x| x.parse::<i64>().ok());
    let (r, m, dz) = (d.next()??, d.next()??, d.next()??);
    let (godz, strefa) = match reszta.find(['Z', '+', '-']) {
        Some(i) => (&reszta[..i], &reszta[i..]),
        None => (reszta, "Z"),
    };
    let mut g = godz.split(':').map(|x| x.split('.').next().unwrap_or("0").parse::<i64>().ok());
    let (h, mi, s) = (g.next()??, g.next().flatten().unwrap_or(0), g.next().flatten().unwrap_or(0));
    let przesuniecie = if strefa == "Z" || strefa.is_empty() {
        0
    } else {
        let znak = if strefa.starts_with('-') { -1 } else { 1 };
        let mut p = strefa[1..].split(':').map(|x| x.parse::<i64>().unwrap_or(0));
        znak * (p.next().unwrap_or(0) * 3600 + p.next().unwrap_or(0) * 60)
    };
    // dni od 1970-01-01 (algorytm „days from civil”)
    let (rr, mm) = if m <= 2 { (r - 1, m + 9) } else { (r, m - 3) };
    let era = rr.div_euclid(400);
    let rok_ery = rr - era * 400;
    let dzien_roku = (153 * mm + 2) / 5 + dz - 1;
    let dzien_ery = rok_ery * 365 + rok_ery / 4 - rok_ery / 100 + dzien_roku;
    let dni = era * 146_097 + dzien_ery - 719_468;
    u64::try_from(dni * 86_400 + h * 3600 + mi * 60 + s - przesuniecie).ok()
}

#[cfg(test)]
mod testy {
    use super::*;

    #[test]
    fn limity_z_statusu_acp() {
        let status = json!({ "pools": [
            { "poolId": "plan", "meters": [
                { "meterId": "five_hour", "usedPercent": 42.5, "resetsAt": "2026-12-11T15:00:00Z" },
                { "meterId": "seven_day", "usedPercent": 18, "resetsAt": "2026-12-14T09:30:00+01:00" },
            ] },
            { "poolId": "seven_day_opus", "meters": [{ "meterId": "seven_day", "usedPercent": 99 }] },
        ] });
        let l = limity_z_acp(&status);
        assert_eq!(l["five_hour"]["used_percentage"], 42.5);
        assert_eq!(l["five_hour"]["resets_at"], 1_797_001_200u64);
        assert_eq!(l["seven_day"]["used_percentage"], 18.0, "tygodniowy z planu, nie z puli modelu");
        assert_eq!(l["seven_day"]["resets_at"], 1_797_237_000u64);
        assert!(limity_z_acp(&json!({ "pools": [] })).as_object().unwrap().is_empty());
        // tak podaje nakładka Claude (sprawdzone 2026-12-11): ISO z milisekundami
        assert_eq!(sekundy_iso("2026-12-11T02:00:00.000Z"), Some(1_796_954_400));
    }

    #[test]
    fn limity_codexa_z_statusu_acp() {
        // tak odpowiada codex-acp 2.14.1 na darmowym koncie ChatGPT (sprawdzone 2026-12-12)
        let darmowe = json!({ "pools": [
            { "poolId": "codex", "state": "available", "meters": [
                { "meterId": "primary", "usedPercent": 0, "window": "P30D", "resetsAt": "2027-01-11T15:34:09.000Z" }] },
            { "poolId": "credits", "label": "Credits", "state": "exhausted", "meters": [] },
        ] });
        let o = limity_codexa_z_acp(&darmowe);
        assert_eq!(o.len(), 1);
        assert_eq!((o[0].procent, o[0].minuty), (0.0, 30 * 1440));
        assert_eq!(o[0].odnowienie, sekundy_iso("2027-01-11T15:34:09Z").unwrap());
        // plan płatny: 5 h + tydzień, ułożone od najkrótszego
        let platne = json!({ "pools": [{ "poolId": "codex", "meters": [
            { "meterId": "secondary", "usedPercent": 40.5, "window": "P7D" },
            { "meterId": "primary", "usedPercent": 130, "window": "PT5H" }] }] });
        let o = limity_codexa_z_acp(&platne);
        assert_eq!(o.iter().map(|x| (x.minuty, x.procent)).collect::<Vec<_>>(), vec![(300, 100.0), (10_080, 40.5)]);
        assert!(limity_codexa_z_acp(&json!({ "pools": [{ "poolId": "credits", "meters": [] }] })).is_empty());
        assert_eq!((minuty_okna("PT90M"), minuty_okna("P1DT2H"), minuty_okna("x")), (90, 1560, 0));
    }

    /// Na żywo z zalogowanym Codexem (codex-acp w PATH): start sesji i limity konta. Nie wysyła wiadomości do modelu.
    /// `cargo test -p swarmdeck limity_prawdziwego_codexa -- --ignored`
    #[test]
    #[ignore]
    fn limity_prawdziwego_codexa() {
        let program = which_codex_acp().expect("brak codex-acp w PATH");
        let katalog = std::env::temp_dir().join(format!("swarmdeck-codex-{}", std::process::id()));
        std::fs::create_dir_all(&katalog).unwrap();
        let (tx, rx) = mpsc::channel::<Value>();
        let tx = Mutex::new(tx);
        let k = Klient::uruchom(&program, &[], &katalog, &[], Arc::new(move |v| {
            let _ = tx.lock().unwrap().send(v);
        }))
        .unwrap();
        rozpocznij(&k, "test", None).expect("start sesji Codexa (zalogowany?)");
        odswiez_limity(&k);
        let okna = loop {
            let v = rx.recv_timeout(Duration::from_secs(30)).expect("brak limitów od Codexa");
            if v["typ"] == "limity" {
                break limity_codexa_z_acp(&v["status"]);
            }
        };
        println!("limity Codexa: {okna:?}");
        assert!(!okna.is_empty() && okna.iter().all(|o| o.minuty > 0 && o.odnowienie > 0));
        k.zakoncz();
        let _ = std::fs::remove_dir_all(&katalog);
    }

    fn which_codex_acp() -> Option<std::path::PathBuf> {
        std::env::var_os("PATH").and_then(|p| std::env::split_paths(&p).map(|d| d.join("codex-acp")).find(|p| p.is_file()))
    }

    #[test]
    fn wycinek_pliku_linia_i_limit() {
        let k = std::env::temp_dir().join(format!("swarmdeck-acp-{}.txt", std::process::id()));
        std::fs::write(&k, "a\nb\nc\nd\n").unwrap();
        let p = |v: Value| czytaj_plik(&v).unwrap();
        let s = k.to_string_lossy().to_string();
        assert_eq!(p(json!({ "path": s })), "a\nb\nc\nd\n");
        assert_eq!(p(json!({ "path": s, "line": 2, "limit": 2 })), "b\nc\n");
        assert_eq!(p(json!({ "path": s, "line": 3 })), "c\nd\n");
        let _ = std::fs::remove_file(&k);
    }

    /// Cała tura z udawanym agentem ACP (`swarmdeck-czat --udawany-acp`): start, wiadomość, prośba o zgodę,
    /// zgoda, zapis pliku przez fs/write_text_file, koniec tury.
    #[test]
    fn tura_z_udawanym_agentem() {
        let czat = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/debug").join(if cfg!(windows) { "swarmdeck-czat.exe" } else { "swarmdeck-czat" });
        assert!(czat.exists(), "najpierw: cargo build -p swarmdeck-czat");
        let katalog = std::env::temp_dir().join(format!("swarmdeck-acp-tura-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&katalog);
        std::fs::create_dir_all(&katalog).unwrap();
        std::fs::write(katalog.join("README.md"), "# Projekt\n").unwrap();
        let (tx, rx) = mpsc::channel::<Value>();
        let tx = Mutex::new(tx);
        let k = Klient::uruchom(&czat, &["--udawany-acp".into()], &katalog, &[], Arc::new(move |v| {
            let _ = tx.lock().unwrap().send(v);
        }))
        .unwrap();
        let start = rozpocznij(&k, "test", None).unwrap();
        assert!(start["sessionId"].as_str().is_some_and(|s| !s.is_empty()));
        assert_eq!(start["modes"]["availableModes"].as_array().map(Vec::len), Some(3));
        wyslij(&k, json!([{ "type": "text", "text": "dodaj plik" }]));
        let mut rodzaje = vec![];
        let czekaj = |rodzaje: &mut Vec<String>, typ: &str| -> Value {
            loop {
                let v = rx.recv_timeout(Duration::from_secs(10)).expect("brak zdarzenia");
                let opis = v["update"]["sessionUpdate"].as_str().unwrap_or(v["typ"].as_str().unwrap_or("")).to_string();
                rodzaje.push(opis);
                if v["typ"] == typ {
                    return v;
                }
            }
        };
        let z = czekaj(&mut rodzaje, "zgoda");
        assert!(rodzaje.contains(&"tool_call".to_string()) && rodzaje.contains(&"plan".to_string()), "{rodzaje:?}");
        assert!(rodzaje.contains(&"session_info_update".to_string()) && rodzaje.contains(&"notice".to_string()), "tytuł i komunikat: {rodzaje:?}");
        assert_eq!(start["logowanie"], true);
        let opcja = z["params"]["options"][0]["optionId"].as_str().unwrap().to_string();
        k.zgoda(z["numer"].as_u64().unwrap(), Some(&opcja));
        let koniec = czekaj(&mut rodzaje, "koniec_tury");
        assert_eq!(koniec["stopReason"], "end_turn");
        assert!(katalog.join("RABAT.md").exists(), "agent zapisał plik przez fs/write_text_file");
        // /compact: klient zgłasza session.compaction, więc streszczenie przychodzi jako karta, nie wiadomość użytkownika
        rodzaje.clear();
        wyslij(&k, json!([{ "type": "text", "text": "/compact" }]));
        czekaj(&mut rodzaje, "koniec_tury");
        assert!(rodzaje.contains(&"compaction_update".to_string()), "{rodzaje:?}");
        assert!(!rodzaje.contains(&"user_message_chunk".to_string()), "{rodzaje:?}");
        k.zakoncz();
        let _ = std::fs::remove_dir_all(&katalog);
    }

    /// Udawany serwer zgodny z OpenAI dla czatu lokalnego: lista modeli, pierwsza odpowiedź = wywołanie narzędzia
    /// write_file, każda następna = zwykły tekst. Działa do końca testu.
    fn serwer_modelu() -> String {
        use std::net::TcpListener;
        let s = TcpListener::bind("127.0.0.1:0").unwrap();
        let adres = format!("http://{}", s.local_addr().unwrap());
        std::thread::spawn(move || {
            let mut rozmow = 0;
            for pol in s.incoming() {
                let Ok(mut pol) = pol else { continue };
                pol.set_read_timeout(Some(Duration::from_millis(300))).unwrap();
                let mut zap = vec![0u8; 1 << 20];
                let mut n = 0;
                // nagłówki + treść (Content-Length)
                loop {
                    match pol.read(&mut zap[n..]) {
                        Ok(0) | Err(_) => break,
                        Ok(k) => n += k,
                    }
                    let t = String::from_utf8_lossy(&zap[..n]);
                    if let Some(kon) = t.find("\r\n\r\n") {
                        let dl = t.lines().find_map(|l| l.to_lowercase().strip_prefix("content-length:").map(|v| v.trim().parse::<usize>().unwrap_or(0))).unwrap_or(0);
                        if n >= kon + 4 + dl {
                            break;
                        }
                    }
                }
                let zapytanie = String::from_utf8_lossy(&zap[..n]).into_owned();
                let (typ, tresc) = if zapytanie.starts_with("GET /v1/models") {
                    ("application/json", r#"{"data":[{"id":"m2"},{"id":"m1"}]}"#.to_string())
                } else {
                    rozmow += 1;
                    let delta = if rozmow == 1 {
                        r#"{"tool_calls":[{"index":0,"id":"call_0","function":{"name":"write_file","arguments":"{\"path\":\"WYNIK.md\",\"content\":\"ok\\n\"}"}}]}"#.to_string()
                    } else {
                        r#"{"content":"Zapisałem WYNIK.md."}"#.to_string()
                    };
                    ("text/event-stream", format!("data: {{\"choices\":[{{\"delta\":{delta}}}]}}\n\ndata: [DONE]\n\n"))
                };
                let _ = write!(pol, "HTTP/1.1 200 OK\r\nContent-Type: {typ}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{tresc}", tresc.len());
            }
        });
        adres
    }

    /// Czat z lokalnym modelem w oknie (`swarmdeck-czat --acp`): model woła write_file -> karta z różnicami
    /// i prośba o zgodę -> po zgodzie plik zapisany, odpowiedź, koniec tury; rozmowa wraca po ponownym starcie.
    #[test]
    fn czat_lokalny_w_oknie() {
        let czat = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/debug").join(if cfg!(windows) { "swarmdeck-czat.exe" } else { "swarmdeck-czat" });
        assert!(czat.exists(), "najpierw: cargo build -p swarmdeck-czat");
        let prawdziwy = std::env::temp_dir().join(format!("swarmdeck-acp-czat-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&prawdziwy);
        std::fs::create_dir_all(prawdziwy.join(".historia")).unwrap();
        // projekt otwarty przez dowiązanie (jak katalogi tymczasowe na macOS: /var -> /private/var) - agent podaje
        // ścieżkę kanoniczną, a historia rozmów i tak ma ją znaleźć
        #[cfg(unix)]
        let katalog = {
            let d = prawdziwy.with_extension("link");
            let _ = std::fs::remove_file(&d);
            std::os::unix::fs::symlink(&prawdziwy, &d).unwrap();
            d
        };
        #[cfg(not(unix))]
        let katalog = prawdziwy.clone();
        std::fs::write(katalog.join(".dostep.json"), r#"{"pliki":true}"#).unwrap();
        let zm = |k: &str, v: String| (k.to_string(), v);
        let zmienne = vec![
            zm(swarmdeck_czat::ZM_ADRES, serwer_modelu()),
            zm(swarmdeck_czat::ZM_MODEL, "m1".into()),
            zm(swarmdeck_czat::ZM_DOSTEP, katalog.join(".dostep.json").to_string_lossy().into_owned()),
            zm(swarmdeck_czat::acp::ZM_HISTORIA, katalog.join(".historia").to_string_lossy().into_owned()),
        ];
        let (tx, rx) = mpsc::channel::<Value>();
        let tx = Arc::new(Mutex::new(tx));
        let t2 = tx.clone();
        let k = Klient::uruchom(&czat, &["--acp".into()], &katalog, &zmienne, Arc::new(move |v| {
            let _ = t2.lock().unwrap().send(v);
        }))
        .unwrap();
        let start = rozpocznij(&k, "test", None).unwrap();
        let sesja = start["sessionId"].as_str().unwrap().to_string();
        let modele: Vec<&str> = start["configOptions"][0]["options"].as_array().unwrap().iter().filter_map(|o| o["value"].as_str()).collect();
        assert!(modele.contains(&"m1") && modele.contains(&"m2"), "{modele:?}");
        wyslij(&k, json!([{ "type": "text", "text": "zapisz wynik" }]));
        let mut zdarzenia = vec![];
        let czekaj = |zdarzenia: &mut Vec<Value>, typ: &str| -> Value {
            loop {
                let v = rx.recv_timeout(Duration::from_secs(10)).expect("brak zdarzenia");
                zdarzenia.push(v.clone());
                if v["typ"] == typ {
                    return v;
                }
            }
        };
        let z = czekaj(&mut zdarzenia, "zgoda");
        let karta = zdarzenia.iter().find(|v| v["update"]["sessionUpdate"] == "tool_call").expect("karta kroku");
        assert_eq!(karta["update"]["kind"], "edit");
        assert_eq!(karta["update"]["content"][0]["newText"], "ok\n");
        assert!(!katalog.join("WYNIK.md").exists(), "bez zgody nic nie zapisane");
        k.zgoda(z["numer"].as_u64().unwrap(), Some("allow"));
        let koniec = czekaj(&mut zdarzenia, "koniec_tury");
        assert_eq!(koniec["stopReason"], "end_turn");
        assert_eq!(std::fs::read_to_string(katalog.join("WYNIK.md")).unwrap(), "ok\n");
        assert!(zdarzenia.iter().any(|v| v["update"]["sessionUpdate"] == "tool_call_update" && v["update"]["status"] == "completed"));
        assert!(zdarzenia.iter().any(|v| v["update"]["sessionUpdate"] == "session_info_update" && v["update"]["title"] == "zapisz wynik"), "tytuł rozmowy");
        let odpowiedz: String = zdarzenia.iter().filter(|v| v["update"]["sessionUpdate"] == "agent_message_chunk").filter_map(|v| v["update"]["content"]["text"].as_str()).collect();
        assert_eq!(odpowiedz, "Zapisałem WYNIK.md.");
        // historia rozmów: ta rozmowa z tytułem z pierwszego pytania
        assert_eq!(start["historia"], true);
        let lista = lista_rozmow(&k).unwrap();
        assert_eq!(lista.len(), 1, "{lista:?}");
        assert_eq!(lista[0]["sessionId"], sesja.as_str());
        assert_eq!(lista[0]["title"], "zapisz wynik");
        assert!(lista[0]["updatedAt"].as_str().is_some_and(|c| c.starts_with("20") && c.ends_with('Z')));
        k.zakoncz();

        // ponowne uruchomienie: ta sama rozmowa wczytana (pytanie, karta, odpowiedź)
        let t3 = tx.clone();
        let k = Klient::uruchom(&czat, &["--acp".into()], &katalog, &zmienne, Arc::new(move |v| {
            let _ = t3.lock().unwrap().send(v);
        }))
        .unwrap();
        while rx.try_recv().is_ok() {}
        let wynik = rozpocznij(&k, "test", Some(&sesja)).unwrap();
        assert_eq!(wynik["sessionId"], sesja.as_str());
        let mut odtworzone = vec![];
        while let Ok(v) = rx.recv_timeout(Duration::from_millis(500)) {
            odtworzone.push(v["update"]["sessionUpdate"].as_str().unwrap_or("").to_string());
        }
        assert!(odtworzone.contains(&"user_message_chunk".into()) && odtworzone.contains(&"tool_call".into()) && odtworzone.contains(&"agent_message_chunk".into()), "{odtworzone:?}");
        k.zakoncz();
        let _ = std::fs::remove_file(&katalog);
        let _ = std::fs::remove_dir_all(&prawdziwy);
    }

}
