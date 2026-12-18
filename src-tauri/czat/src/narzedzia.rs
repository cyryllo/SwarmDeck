//! Narzędzia lokalnego modelu (jak w LamaDecku): pliki katalogu roboczego, polecenia w piaskownicy, internet.
//! Włączane przełącznikami (plik dostępu ustawiany przez SwarmDeck - zmiana działa od następnego kroku modelu).
//! Ochrona jest w programie, nie w modelu: zapis i każde polecenie tylko za zgodą użytkownika, ścieżki tylko
//! wewnątrz katalogu roboczego, polecenia tylko w piaskownicy.

use crate::{SZARY, ZOLTY, ZWYKLY, piaskownica, tr, www};
use serde::Deserialize;
use serde_json::{Value, json};
use std::io::{BufRead, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::AtomicBool;

const MAKS_ZNAKOW_ODCZYTU: usize = 40_000;
const MAKS_POZYCJI_LISTY: usize = 300;
const MAKS_TRAFIEN: usize = 100;
const MAKS_PLIK_DO_SZUKANIA: u64 = 2 * 1024 * 1024;
const ZNAKOW_WYNIKU_DLA_MODELU: usize = 20_000;

/// Przełączniki dostępu modelu (plik JSON od SwarmDecka, czytany przed każdym krokiem).
#[derive(Deserialize, Default, Clone, Debug)]
#[serde(default)]
pub struct Dostep {
    pub pliki: bool,
    pub terminal: bool,
    pub internet: bool,
    /// Wyszukiwarka z Ustawień SwarmDecka: „searxng” (adres) albo „ollama” (klucz API konta Ollama).
    pub wyszukiwarka: String,
    pub searxng: String,
    pub ollama_klucz: String,
}

pub struct Kontekst {
    /// Katalog roboczy (kanoniczny).
    pub katalog: PathBuf,
    /// Użytkownik zgodził się na zapisy plików do końca sesji („3 = tak, do końca sesji”).
    pub zapis_bez_pytania: bool,
}

fn funkcja(nazwa: &str, opis: &str, parametry: Value) -> Value {
    json!({"type": "function", "function": {"name": nazwa, "description": opis, "parameters": parametry}})
}

/// Definicje narzędzi dla modelu (API zgodne z OpenAI) wg włączonych przełączników.
pub fn definicje(d: &Dostep, terminal_dziala: bool) -> Vec<Value> {
    let mut n = vec![];
    if d.pliki {
        n.push(funkcja("list_files", "List files and folders in the working folder (recursively). Folders end with '/'. Ignored (.gitignore) and hidden build folders are skipped.",
            json!({"type": "object", "properties": {"path": {"type": "string", "description": "Folder relative to the working folder, '.' for its root"}}})));
        n.push(funkcja("read_file", "Read a text file from the working folder. Lines are numbered. Long files are cut - then read further parts with start_line.",
            json!({"type": "object", "required": ["path"], "properties": {
                "path": {"type": "string", "description": "File path relative to the working folder"},
                "start_line": {"type": "integer", "description": "First line to read (from 1), optional"},
                "end_line": {"type": "integer", "description": "Last line to read, optional"}}})));
        n.push(funkcja("search_files", "Search for a text (case-insensitive) in the text files of the working folder. Returns matching lines as path:line: text.",
            json!({"type": "object", "required": ["text"], "properties": {
                "text": {"type": "string", "description": "Text to look for"},
                "file_pattern": {"type": "string", "description": "Optional file name pattern, e.g. '*.py'"}}})));
        n.push(funkcja("write_file", "Create a new file or replace the whole content of a file in the working folder. The user must approve every write. For small changes in an existing file use edit_file.",
            json!({"type": "object", "required": ["path", "content"], "properties": {
                "path": {"type": "string", "description": "File path relative to the working folder"},
                "content": {"type": "string", "description": "The complete new content of the file"}}})));
        n.push(funkcja("edit_file", "Replace one exact fragment of an existing file with new text. old_text must appear in the file exactly once - read the file first. The user must approve every edit.",
            json!({"type": "object", "required": ["path", "old_text", "new_text"], "properties": {
                "path": {"type": "string", "description": "File path relative to the working folder"},
                "old_text": {"type": "string", "description": "Exact text to replace, copied from the file"},
                "new_text": {"type": "string", "description": "Text to put in its place"}}})));
    }
    if d.terminal && terminal_dziala {
        n.push(funkcja("run_command", "Run a shell command (bash) in the working folder - e.g. run the tests, build the project, check git status or diff. The user must approve every command. It runs in a sandbox: only the working folder is writable, the rest of the home folder is hidden, there is internet access only if the user turned it on, and the time limit is 2 minutes - so don't start servers or watchers that never end. Returns the exit code and the output.",
            json!({"type": "object", "required": ["command"], "properties": {
                "command": {"type": "string", "description": "The command to run, e.g. 'npm test'"},
                "purpose": {"type": "string", "description": "One short sentence for the user: why you run it"}}})));
    }
    if d.internet {
        n.push(funkcja("web_search", "Search the web. Use it whenever the answer depends on current or specific information: news, the latest versions, prices, documentation, recent events. Don't use it for timeless general knowledge or coding help. Returns numbered results - cite them as [1], [2].",
            json!({"type": "object", "required": ["query"], "properties": {"query": {"type": "string", "description": "A short, specific search query"}}})));
        n.push(funkcja("fetch_page", "Read the text of a web page (http/https address), e.g. a search result or documentation.",
            json!({"type": "object", "required": ["url"], "properties": {"url": {"type": "string", "description": "The page address"}}})));
    }
    n
}

/// Wiadomość systemowa: data, katalog roboczy, co model może.
pub fn polecenie_systemowe(d: &Dostep, ctx: &Kontekst, terminal_dziala: bool) -> String {
    let mut s = if W_OKNIE.load(std::sync::atomic::Ordering::Relaxed) {
        format!(
            "You are a helpful assistant running in a window panel of SwarmDeck. Today's date: {}. Reply in the language \
             the user writes in. Your answers are rendered as Markdown (headings, lists, tables, code blocks).",
            crate::dzisiaj()
        )
    } else {
        format!(
            "You are a helpful assistant running in a terminal panel of SwarmDeck. Today's date: {}. Reply in the language \
             the user writes in. Your answers are shown as plain text in a terminal - keep formatting simple.",
            crate::dzisiaj()
        )
    };
    if d.pliki || d.terminal {
        s += &format!(" The working folder is {}.", ctx.katalog.display());
    }
    if d.pliki {
        s += " You can list, read and search its files with tools; writing and editing need the user's approval - read a file before you change it.";
    }
    if d.terminal && terminal_dziala {
        s += " You can run shell commands in it with run_command (sandboxed, every command needs the user's approval).";
    }
    if d.internet {
        s += " Your training data is older than today, so your knowledge of anything recent may be outdated: for news, \
              the latest versions, prices or current documentation use web_search first and cite the sources.";
    }
    s
}

/// Ścieżka wewnątrz katalogu roboczego (bez wychodzenia „..” na zewnątrz i bez ścieżek bezwzględnych spoza niego).
fn sciezka(ctx: &Kontekst, wzgledna: &str) -> Result<PathBuf, String> {
    let p = Path::new(wzgledna.trim());
    let p = if p.is_absolute() { p.strip_prefix(&ctx.katalog).map_err(|_| "path outside the working folder".to_string())?.to_path_buf() } else { p.to_path_buf() };
    let mut wynik = ctx.katalog.clone();
    for c in p.components() {
        match c {
            Component::Normal(n) => wynik.push(n),
            Component::CurDir => {}
            Component::ParentDir => {
                if !wynik.pop() || !wynik.starts_with(&ctx.katalog) {
                    return Err("path outside the working folder".into());
                }
            }
            _ => return Err("path outside the working folder".into()),
        }
    }
    // dowiązanie prowadzące poza katalog roboczy też odpada
    if let Ok(k) = dunce::canonicalize(&wynik) {
        if !k.starts_with(&ctx.katalog) {
            return Err("path outside the working folder".into());
        }
    }
    Ok(wynik)
}

fn wzgledna(ctx: &Kontekst, p: &Path) -> String {
    p.strip_prefix(&ctx.katalog).unwrap_or(p).to_string_lossy().into_owned()
}

fn chodzik(katalog: &Path) -> ignore::Walk {
    ignore::WalkBuilder::new(katalog).hidden(false).require_git(false).filter_entry(|e| e.file_name() != ".git").build()
}

#[derive(PartialEq, Debug)]
pub enum Decyzja {
    Tak,
    TakDoKonca,
    Nie,
}

/// Jak narzędzia rozmawiają z użytkownikiem: w terminalu (wypisują kroki, pytają o zgodę na klawiaturze) albo
/// w panelu okienkowym (`--acp`: kroki są kartami ACP, zgoda - prośbą `session/request_permission`).
pub trait Interfejs: Send + Sync {
    /// Krótki opis kroku („● Czytam plik”).
    fn krok(&self, opis: &str);
    /// Zgoda użytkownika na zapis / polecenie; `linie` - co dokładnie się stanie.
    fn zgoda(&self, linie: &[String], z_opcja_sesji: bool) -> Decyzja;
    /// Polecenie w piaskownicy zaczęło (true) albo skończyło (false) działać.
    fn polecenie_dziala(&self, _dziala: bool) {}
    /// Ostatnie linie wyjścia polecenia (do podglądu - model dostaje całość osobno).
    fn wyjscie_polecenia(&self, _linie: &[&str]) {}
    /// Błąd narzędzia (model i tak go dostaje jako tekst).
    fn blad(&self, _e: &str) {}
}

/// Terminal panelu - zachowanie zwykłego `swarmdeck-czat`.
pub struct Terminal;

impl Interfejs for Terminal {
    fn krok(&self, opis: &str) {
        println!("{SZARY}● {opis}{ZWYKLY}");
    }
    fn zgoda(&self, linie: &[String], z_opcja_sesji: bool) -> Decyzja {
        zgoda_w_terminalu(linie, z_opcja_sesji)
    }
    fn polecenie_dziala(&self, dziala: bool) {
        // linia „pracuje” na dole ekranu - SwarmDeck widzi pracę, choć polecenie może długo milczeć
        if dziala {
            print!("{SZARY}⏳ {}{ZWYKLY}", tr("polecenie działa… (Ctrl+C przerywa)", "command running… (Ctrl+C stops it)"));
        } else {
            print!("\r\x1b[K");
        }
        let _ = std::io::stdout().flush();
    }
    fn wyjscie_polecenia(&self, linie: &[&str]) {
        for l in linie {
            println!("{SZARY}  │ {}{ZWYKLY}", l.chars().take(160).collect::<String>());
        }
    }
    fn blad(&self, e: &str) {
        println!("{SZARY}  {e}{ZWYKLY}");
    }
}

static INTERFEJS: std::sync::OnceLock<Box<dyn Interfejs>> = std::sync::OnceLock::new();
/// Czat w panelu okienkowym - odpowiedzi renderowane jako Markdown (polecenie systemowe mówi o tym modelowi).
static W_OKNIE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Ustawia interfejs na cały program (raz, na starcie trybu `--acp` - panel okienkowy); domyślnie terminal.
pub fn ustaw_interfejs(i: Box<dyn Interfejs>) {
    W_OKNIE.store(true, std::sync::atomic::Ordering::Relaxed);
    let _ = INTERFEJS.set(i);
}

fn ui() -> &'static dyn Interfejs {
    INTERFEJS.get_or_init(|| Box::new(Terminal)).as_ref()
}

/// Zgoda przez bieżący interfejs (terminal albo panel okienkowy).
pub fn zgoda(linie: &[String], z_opcja_sesji: bool) -> Decyzja {
    ui().zgoda(linie, z_opcja_sesji)
}

/// Pyta użytkownika w terminalu. Odpowiedzi: 1/t/y = tak, 3 = tak do końca sesji (tylko zapis), reszta = nie.
/// Pytanie znika po odpowiedzi (inaczej SwarmDeck dalej widziałby „czeka” na dole ekranu).
/// Tekst „Zezwolić? 1 = tak” / „Allow? 1 = yes” rozpoznaje profil agenta jako stan „czeka”.
fn zgoda_w_terminalu(linie: &[String], z_opcja_sesji: bool) -> Decyzja {
    let mut out = std::io::stdout();
    for l in linie {
        let _ = writeln!(out, "{ZOLTY}{l}{ZWYKLY}");
    }
    let opcje = if z_opcja_sesji {
        tr("Zezwolić? 1 = tak, 2 = nie, 3 = tak, do końca sesji", "Allow? 1 = yes, 2 = no, 3 = yes, until the session ends")
    } else {
        tr("Zezwolić? 1 = tak, 2 = nie", "Allow? 1 = yes, 2 = no")
    };
    let _ = write!(out, "{ZOLTY}{opcje}{ZWYKLY} ");
    let _ = out.flush();
    let mut odp = String::new();
    let _ = std::io::stdin().lock().read_line(&mut odp);
    let decyzja = match odp.trim().to_lowercase().as_str() {
        "1" | "t" | "tak" | "y" | "yes" => Decyzja::Tak,
        "3" if z_opcja_sesji => Decyzja::TakDoKonca,
        _ => Decyzja::Nie,
    };
    // w górę o pytanie + wiersz odpowiedzi, wyczyść do końca ekranu
    let _ = write!(out, "\x1b[{}A\r\x1b[J", linie.len() + 1);
    let _ = writeln!(out, "{SZARY}{}{ZWYKLY}", if decyzja == Decyzja::Nie { tr("✗ odrzucone", "✗ denied") } else { tr("✔ zgoda", "✔ allowed") });
    let _ = out.flush();
    decyzja
}

fn krok(opis: impl std::fmt::Display) {
    ui().krok(&opis.to_string());
}

/// Skraca długi wynik: początek i koniec (tam zwykle są błędy).
fn skroc(t: &str, maks: usize) -> String {
    if t.chars().count() <= maks {
        return t.to_string();
    }
    let pol = maks / 2;
    let poczatek: String = t.chars().take(pol).collect();
    let koniec: String = t.chars().rev().take(pol).collect::<Vec<_>>().into_iter().rev().collect();
    format!("{poczatek}\n[... shortened ...]\n{koniec}")
}

/// Wykonuje narzędzie; zwraca tekst dla modelu (błąd też jako tekst - model może spróbować inaczej).
pub fn wykonaj(nazwa: &str, a: &Value, d: &Dostep, ctx: &mut Kontekst, przerwij: &AtomicBool) -> String {
    let s = |k: &str| a[k].as_str().unwrap_or("").to_string();
    let wynik = match nazwa {
        "list_files" if d.pliki => lista(ctx, &s("path")),
        "read_file" if d.pliki => czytaj(ctx, &s("path"), a["start_line"].as_u64(), a["end_line"].as_u64()),
        "search_files" if d.pliki => szukaj(ctx, &s("text"), &s("file_pattern")),
        "write_file" if d.pliki => zapisz(ctx, &s("path"), &s("content")),
        "edit_file" if d.pliki => edytuj(ctx, &s("path"), &s("old_text"), &s("new_text")),
        "run_command" if d.terminal => polecenie(ctx, &s("command"), &s("purpose"), d.internet, przerwij),
        "web_search" if d.internet => {
            krok(format!("{} „{}”", tr("Szukam w internecie:", "Searching the web:"), s("query")));
            if d.wyszukiwarka == "ollama" {
                www::szukaj_ollama(&d.ollama_klucz, &s("query"))
            } else {
                www::szukaj(if d.searxng.is_empty() { "http://127.0.0.1:8888" } else { &d.searxng }, &s("query"))
            }
        }
        "fetch_page" if d.internet => {
            krok(format!("{} {}", tr("Czytam stronę:", "Reading page:"), s("url")));
            www::pobierz(&s("url"))
        }
        _ => Err(format!("tool {nazwa} is not available now (the user turned it off)")),
    };
    match wynik {
        Ok(t) => t,
        Err(e) => {
            ui().blad(&e);
            format!("Error: {e}")
        }
    }
}

fn lista(ctx: &Kontekst, sciezka_wzgledna: &str) -> Result<String, String> {
    let k = sciezka(ctx, if sciezka_wzgledna.is_empty() { "." } else { sciezka_wzgledna })?;
    krok(format!("{} {}", tr("Lista plików:", "Listing files:"), if sciezka_wzgledna.is_empty() { "." } else { sciezka_wzgledna }));
    let mut wpisy = vec![];
    for e in chodzik(&k).filter_map(Result::ok).filter(|e| e.depth() > 0) {
        if wpisy.len() >= MAKS_POZYCJI_LISTY {
            wpisy.push(format!("[... more than {MAKS_POZYCJI_LISTY} entries, list a subfolder]"));
            break;
        }
        let w = wzgledna(ctx, e.path());
        wpisy.push(if e.file_type().is_some_and(|t| t.is_dir()) { format!("{w}/") } else { w });
    }
    Ok(if wpisy.is_empty() { "(empty folder)".into() } else { wpisy.join("\n") })
}

fn czytaj(ctx: &Kontekst, p: &str, od: Option<u64>, do_: Option<u64>) -> Result<String, String> {
    let sc = sciezka(ctx, p)?;
    krok(format!("{} {p}", tr("Czytam", "Reading")));
    let tekst = std::fs::read_to_string(&sc).map_err(|e| format!("cannot read {p}: {e}"))?;
    let od = od.unwrap_or(1).max(1) as usize;
    let mut wynik = String::new();
    for (i, l) in tekst.lines().enumerate().skip(od - 1) {
        if do_.is_some_and(|d| i as u64 >= d) {
            break;
        }
        if wynik.len() > MAKS_ZNAKOW_ODCZYTU {
            wynik += &format!("[... cut at line {} - read further with start_line]\n", i + 1);
            break;
        }
        wynik += &format!("{:>5}  {l}\n", i + 1);
    }
    Ok(if wynik.is_empty() { "(empty file or no such lines)".into() } else { wynik })
}

fn pasuje(wzor: &str, nazwa: &str) -> bool {
    // prosty wzorzec nazwy: * i ?
    fn m(w: &[char], n: &[char]) -> bool {
        match (w.first(), n.first()) {
            (None, None) => true,
            (Some('*'), _) => m(&w[1..], n) || (!n.is_empty() && m(w, &n[1..])),
            (Some('?'), Some(_)) => m(&w[1..], &n[1..]),
            (Some(a), Some(b)) => a.eq_ignore_ascii_case(b) && m(&w[1..], &n[1..]),
            _ => false,
        }
    }
    m(&wzor.chars().collect::<Vec<_>>(), &nazwa.chars().collect::<Vec<_>>())
}

fn szukaj(ctx: &Kontekst, tekst: &str, wzor: &str) -> Result<String, String> {
    if tekst.is_empty() {
        return Err("empty search text".into());
    }
    krok(format!("{} „{tekst}”", tr("Szukam w plikach:", "Searching files:")));
    let szukany = tekst.to_lowercase();
    let mut trafienia = vec![];
    'pliki: for e in chodzik(&ctx.katalog).filter_map(Result::ok) {
        if !e.file_type().is_some_and(|t| t.is_file()) || e.metadata().map_or(true, |m| m.len() > MAKS_PLIK_DO_SZUKANIA) {
            continue;
        }
        if !wzor.is_empty() && !pasuje(wzor, &e.file_name().to_string_lossy()) {
            continue;
        }
        let Ok(tresc) = std::fs::read_to_string(e.path()) else { continue };
        for (i, l) in tresc.lines().enumerate() {
            if l.to_lowercase().contains(&szukany) {
                trafienia.push(format!("{}:{}: {}", wzgledna(ctx, e.path()), i + 1, l.trim().chars().take(200).collect::<String>()));
                if trafienia.len() >= MAKS_TRAFIEN {
                    trafienia.push(format!("[... more than {MAKS_TRAFIEN} matches]"));
                    break 'pliki;
                }
            }
        }
    }
    Ok(if trafienia.is_empty() { "No matches.".into() } else { trafienia.join("\n") })
}

fn zgoda_na_zapis(ctx: &mut Kontekst, linie: Vec<String>) -> bool {
    if ctx.zapis_bez_pytania {
        return true;
    }
    match zgoda(&linie, true) {
        Decyzja::Tak => true,
        Decyzja::TakDoKonca => {
            ctx.zapis_bez_pytania = true;
            true
        }
        Decyzja::Nie => false,
    }
}

fn zapisz(ctx: &mut Kontekst, p: &str, tresc: &str) -> Result<String, String> {
    let sc = sciezka(ctx, p)?;
    let istnieje = sc.exists();
    let opis = if istnieje { tr("Model chce nadpisać plik", "The model wants to overwrite the file") } else { tr("Model chce utworzyć plik", "The model wants to create the file") };
    if !zgoda_na_zapis(ctx, vec![format!("{opis} {p} ({} {})", tresc.lines().count(), tr("linii", "lines"))]) {
        return Err("the user denied writing the file".into());
    }
    if let Some(k) = sc.parent() {
        std::fs::create_dir_all(k).map_err(|e| e.to_string())?;
    }
    std::fs::write(&sc, tresc).map_err(|e| e.to_string())?;
    krok(format!("{} {p}", tr("Zapisano", "Saved")));
    Ok(format!("Saved {p} ({} bytes).", tresc.len()))
}

fn edytuj(ctx: &mut Kontekst, p: &str, stary: &str, nowy: &str) -> Result<String, String> {
    let sc = sciezka(ctx, p)?;
    let tresc = std::fs::read_to_string(&sc).map_err(|e| format!("cannot read {p}: {e}"))?;
    match tresc.matches(stary).count() {
        0 => return Err(format!("old_text not found in {p} - read the file and copy the text exactly")),
        1 => {}
        n => return Err(format!("old_text appears {n} times in {p} - give a longer, unique fragment")),
    }
    let podglad = |t: &str, znak: char| t.lines().take(4).map(|l| format!("  {znak} {l}")).collect::<Vec<_>>();
    let mut linie = vec![format!("{} {p}:", tr("Model chce zmienić plik", "The model wants to change the file"))];
    linie.extend(podglad(stary, '-'));
    linie.extend(podglad(nowy, '+'));
    if !zgoda_na_zapis(ctx, linie) {
        return Err("the user denied the edit".into());
    }
    std::fs::write(&sc, tresc.replacen(stary, nowy, 1)).map_err(|e| e.to_string())?;
    krok(format!("{} {p}", tr("Zmieniono", "Changed")));
    Ok(format!("Changed {p}."))
}

fn polecenie(ctx: &Kontekst, cmd: &str, cel: &str, siec: bool, przerwij: &AtomicBool) -> Result<String, String> {
    // katalog domowy albo / jako katalog roboczy = cały dom do zapisu - za szeroko
    let dom = std::env::var_os("HOME").map(PathBuf::from);
    if ctx.katalog == Path::new("/") || dom.as_deref() == Some(ctx.katalog.as_path()) {
        return Err("commands need a project folder as the working folder, not the home folder - ask the user to start the session in a project folder".into());
    }
    let mut linie = vec![tr("Model chce uruchomić polecenie (w piaskownicy):", "The model wants to run a command (in the sandbox):").to_string(), format!("  $ {cmd}")];
    if !cel.is_empty() {
        linie.push(format!("  ({cel})"));
    }
    // na polecenia bez „do końca sesji” - poleceń nie da się cofnąć (jak w LamaDecku)
    if zgoda(&linie, false) != Decyzja::Tak {
        return Err("the user denied the command".into());
    }
    ui().polecenie_dziala(true);
    let w = piaskownica::uruchom(&ctx.katalog, cmd, siec, przerwij);
    ui().polecenie_dziala(false);
    let w = w?;
    let stan = if w.limit {
        format!("time limit ({} s) - stopped", piaskownica::LIMIT.as_secs())
    } else if w.przerwano {
        "stopped by the user".into()
    } else {
        format!("exit code {}", w.kod.map_or("?".into(), |k| k.to_string()))
    };
    // dla użytkownika w jego języku (model dostaje opis po angielsku)
    let stan_widoczny = if w.limit {
        format!("{} ({} s)", tr("przerwane - limit czasu", "stopped - time limit"), piaskownica::LIMIT.as_secs())
    } else if w.przerwano {
        tr("przerwane", "stopped").to_string()
    } else {
        format!("{} {}", tr("kod wyjścia", "exit code"), w.kod.map_or("?".into(), |k| k.to_string()))
    };
    krok(format!("$ {cmd}  → {stan_widoczny} ({:.1} s)", w.czas.as_secs_f32()));
    ui().wyjscie_polecenia(&w.wyjscie.lines().rev().take(6).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>());
    Ok(format!("{stan}\n{}", skroc(&w.wyjscie, ZNAKOW_WYNIKU_DLA_MODELU)))
}

#[cfg(test)]
mod testy {
    use super::*;

    fn ctx(nazwa: &str) -> (Kontekst, PathBuf) {
        // osobny katalog na test - testy idą równolegle
        let d = std::env::temp_dir().join(format!("swarmdeck-narzedzia-{nazwa}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("src")).unwrap();
        std::fs::write(d.join("src/a.rs"), "fn main() {\n    println!(\"Witaj\");\n}\n").unwrap();
        std::fs::write(d.join("README.md"), "# Projekt\nwitaj świecie\n").unwrap();
        (Kontekst { katalog: dunce::canonicalize(&d).unwrap(), zapis_bez_pytania: true }, d)
    }

    #[test]
    fn sciezki_nie_wychodza_poza_katalog() {
        let (c, d) = ctx("sciezki");
        assert!(sciezka(&c, "src/a.rs").is_ok());
        assert!(sciezka(&c, "src/../README.md").is_ok());
        assert!(sciezka(&c, "../poza").is_err());
        assert!(sciezka(&c, "/etc/passwd").is_err());
        assert!(sciezka(&c, &format!("{}/src/a.rs", c.katalog.display())).is_ok());
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn lista_czytanie_szukanie_zapis_edycja() {
        let (mut c, d) = ctx("operacje");
        let l = lista(&c, ".").unwrap();
        assert!(l.contains("src/") && l.contains("src/a.rs") && l.contains("README.md"), "{l}");
        let t = czytaj(&c, "src/a.rs", Some(2), Some(2)).unwrap();
        assert_eq!(t.trim(), "2      println!(\"Witaj\");");
        let s = szukaj(&c, "WITAJ", "*.md").unwrap();
        assert_eq!(s, "README.md:2: witaj świecie");
        zapisz(&mut c, "nowy/plik.txt", "abc").unwrap();
        assert_eq!(std::fs::read_to_string(d.join("nowy/plik.txt")).unwrap(), "abc");
        edytuj(&mut c, "src/a.rs", "Witaj", "Cześć").unwrap();
        assert!(std::fs::read_to_string(d.join("src/a.rs")).unwrap().contains("Cześć"));
        assert!(edytuj(&mut c, "src/a.rs", "nie ma tego", "x").unwrap_err().contains("not found"));
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn narzedzia_wg_przelacznikow() {
        let nazwy = |d: &Dostep, t: bool| definicje(d, t).iter().map(|n| n["function"]["name"].as_str().unwrap().to_string()).collect::<Vec<_>>();
        assert!(nazwy(&Dostep::default(), true).is_empty());
        let wszystko = Dostep { pliki: true, terminal: true, internet: true, ..Default::default() };
        assert_eq!(nazwy(&wszystko, true).len(), 8); // 5 plikowych + polecenie + 2 internetowe
        assert!(!nazwy(&wszystko, false).contains(&"run_command".to_string()), "bez piaskownicy nie ma poleceń");
        assert!(pasuje("*.py", "test.PY") && !pasuje("*.py", "a.rs") && pasuje("a?c", "abc"));
    }
}
