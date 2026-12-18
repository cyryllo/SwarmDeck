//! Baza wiedzy (tylko Linux - dowiązania): pliki wiedzy projektów, których nie ma w gicie (CLAUDE.md, NOTATKI.md,
//! TODO.md, pamięć Claude...), leżą w jednym folderze - zsynchronizowanym (Nextcloud, Syncthing) albo na NAS-ie -
//! a w projekcie zostają dowiązania (symlinki). Agenci widzą zwykłe pliki. Projekt w bazie rozpoznajemy po adresie
//! repozytorium (`origin`), nie po ścieżce - na innym komputerze projekt może leżeć gdzie indziej.
//!
//! Układ bazy: `INDEX.md` (spis - część między znacznikami uzupełnia SwarmDeck, reszta jest użytkownika),
//! `WSPOLNE.md` (wspólne instrukcje - dowiązania z ~/.claude/CLAUDE.md itd.), `projekty.json` (nazwa -> repozytorium,
//! pliki), `<nazwa>/...` (pliki projektu; pamięć Claude w `<nazwa>/pamiec-claude/`), `.kosz/` (odrzucone wersje).
//!
//! NAS: dowiązania wskazują na LOKALNĄ kopię bazy, którą SwarmDeck synchronizuje z NAS-em (bez sieci agent nie traci
//! plików). Konflikt (oba komputery zmieniły plik od ostatniej synchronizacji) = wersja z NAS-a zostaje pod swoją
//! nazwą, lokalna obok jako „plik (konflikt komputer data).md” - tak samo jak kopie konfliktów Nextclouda.

use crate::jezyk::tr;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Pamięć Claude (~/.claude/projects/<projekt>/memory) - w ustawieniach i w projekty.json jako ten „plik”.
pub const PAMIEC: &str = "pamiec-claude";
const KOSZ: &str = ".kosz";
const POCZATEK: &str = "<!-- swarmdeck:poczatek";
const KONIEC: &str = "<!-- swarmdeck:koniec -->";

/// Jedna operacja na bazie naraz (łączenie, synchronizacja z NAS-em, wspólne instrukcje).
static ZAMEK: Mutex<()> = Mutex::new(());

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
#[serde(default)]
pub struct Ustawienia {
    /// "folder" (Nextcloud, Syncthing - folder już synchronizowany) albo "nas" (lokalna kopia + synchronizacja)
    pub tryb: String,
    /// folder bazy; dla NAS-a - folder na zamontowanym zasobie
    pub folder: String,
    /// pliki z katalogu projektu przenoszone do bazy (gdy są)
    pub pliki: Vec<String>,
    /// także pamięć Claude projektu
    pub pamiec: bool,
    /// agenci, których globalne instrukcje są dowiązaniem do WSPOLNE.md: "claude", "codex", "gemini"
    pub wspolne: Vec<String>,
    /// na tym komputerze nie łączyć samemu: katalog projektu albo „katalog::plik”
    pub pominiete: Vec<String>,
}

impl Default for Ustawienia {
    fn default() -> Self {
        Self {
            tryb: "folder".into(),
            folder: String::new(),
            pliki: ["CLAUDE.md", "NOTATKI.md", "TODO.md", "AGENTS.md", "GEMINI.md"].map(String::from).to_vec(),
            pamiec: true,
            wspolne: Vec::new(),
            pominiete: Vec::new(),
        }
    }
}

/// Miejsca na tym komputerze (podawane z zewnątrz - testy używają katalogów tymczasowych).
pub struct Miejsca {
    pub dom: PathBuf,
    /// katalog danych programu - tu lokalna kopia bazy z NAS-a i stan synchronizacji
    pub dane: PathBuf,
    /// katalog ustawień Claude Code (~/.claude albo CLAUDE_CONFIG_DIR)
    pub claude: PathBuf,
    /// katalog Codexa (~/.codex albo CODEX_HOME)
    pub codex: PathBuf,
    pub gemini: PathBuf,
}

impl Miejsca {
    pub fn z_systemu(dom: PathBuf, dane: PathBuf) -> Self {
        let env = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
        Self {
            claude: env("CLAUDE_CONFIG_DIR").unwrap_or_else(|| dom.join(".claude")),
            codex: env("CODEX_HOME").unwrap_or_else(|| dom.join(".codex")),
            gemini: dom.join(".gemini"),
            dom,
            dane,
        }
    }
}

pub fn dostepna() -> bool {
    cfg!(unix)
}

fn rozwin(s: &str, dom: &Path) -> PathBuf {
    match s.trim().strip_prefix("~") {
        Some(r) if r.is_empty() || r.starts_with('/') => dom.join(r.trim_start_matches('/')),
        _ => PathBuf::from(s.trim()),
    }
}

/// Folder, na który wskazują dowiązania: sam folder bazy albo (NAS) jego lokalna kopia.
pub fn baza(u: &Ustawienia, m: &Miejsca) -> Option<PathBuf> {
    if u.folder.trim().is_empty() {
        return None;
    }
    Some(if u.tryb == "nas" { m.dane.join("baza-wiedzy") } else { rozwin(&u.folder, &m.dom) })
}

fn nas(u: &Ustawienia, m: &Miejsca) -> Option<PathBuf> {
    (u.tryb == "nas" && !u.folder.trim().is_empty()).then(|| rozwin(&u.folder, &m.dom))
}

/// Nazwa pliku z ustawień / z projekty.json: tylko ścieżka względna bez „..” (projekty.json leży we wspólnym
/// folderze - nie może kazać nam ruszać plików poza projektem).
fn bezpieczna(plik: &str) -> bool {
    let p = Path::new(plik);
    !plik.is_empty() && p.is_relative() && p.components().all(|c| matches!(c, std::path::Component::Normal(_)))
}

// ---------- repozytorium ----------

/// Katalog repozytorium (z .git) zawierający `katalog`; bez gita - sam katalog.
pub fn korzen(katalog: &Path) -> PathBuf {
    let mut k = Some(katalog);
    while let Some(d) = k {
        if d.join(".git").exists() {
            return d.to_path_buf();
        }
        k = d.parent();
    }
    katalog.to_path_buf()
}

fn plik_configu(korzen: &Path) -> Option<PathBuf> {
    let git = korzen.join(".git");
    if git.is_dir() {
        return Some(git.join("config"));
    }
    // worktree / submoduł: „gitdir: ścieżka”, a config we wspólnym katalogu (commondir)
    let tresc = std::fs::read_to_string(&git).ok()?;
    let gitdir = tresc.trim().strip_prefix("gitdir:")?.trim();
    let gitdir = if Path::new(gitdir).is_absolute() { PathBuf::from(gitdir) } else { korzen.join(gitdir) };
    match std::fs::read_to_string(gitdir.join("commondir")) {
        Ok(c) => Some(gitdir.join(c.trim()).join("config")),
        Err(_) => Some(gitdir.join("config")),
    }
}

/// Adres `origin` z configu gita.
fn origin(config: &str) -> Option<String> {
    let mut w_origin = false;
    for linia in config.lines() {
        let l = linia.trim();
        if l.starts_with('[') {
            w_origin = l.replace(' ', "") == "[remote\"origin\"]";
        } else if w_origin {
            if let Some((k, v)) = l.split_once('=') {
                if k.trim() == "url" {
                    return Some(v.trim().to_string());
                }
            }
        }
    }
    None
}

/// „właściciel/repozytorium” z adresu (git@github.com:a/b.git, https://host/a/b, ssh://...) - ten sam na każdym
/// komputerze, niezależnie od sposobu klonowania.
pub fn znormalizuj(url: &str) -> String {
    let u = url.trim().trim_end_matches('/');
    let u = u.strip_suffix(".git").unwrap_or(u);
    let czesci: Vec<&str> = u.split(['/', ':']).filter(|s| !s.is_empty()).collect();
    czesci[czesci.len().saturating_sub(2)..].join("/")
}

pub fn repo(korzen: &Path) -> Option<String> {
    let c = std::fs::read_to_string(plik_configu(korzen)?).ok()?;
    Some(znormalizuj(&origin(&c)?)).filter(|r| !r.is_empty())
}

/// git w katalogu projektu: Some(sukces) albo None (brak gita / nie repozytorium).
fn git(korzen: &Path, args: &[&str]) -> Option<bool> {
    if !korzen.join(".git").exists() {
        return None;
    }
    let mut c = std::process::Command::new("git");
    c.args(args).current_dir(korzen).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    c.status().ok().map(|s| s.success())
}

// ---------- projekty.json, INDEX.md, WSPOLNE.md ----------

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct ProjektWpis {
    pub nazwa: String,
    /// „właściciel/repozytorium”; puste = projekt bez gita (rozpoznawany po nazwie katalogu)
    pub repo: String,
    pub pliki: Vec<String>,
}

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct Projekty {
    projekty: Vec<ProjektWpis>,
}

fn wczytaj_projekty(baza: &Path) -> Vec<ProjektWpis> {
    let p: Projekty = std::fs::read_to_string(baza.join("projekty.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    p.projekty
        .into_iter()
        .filter(|w| bezpieczna(&w.nazwa) && !w.nazwa.contains('/'))
        .map(|mut w| {
            w.pliki.retain(|f| bezpieczna(f));
            w
        })
        .collect()
}

fn zapisz_projekty(baza: &Path, lista: &[ProjektWpis]) -> std::io::Result<()> {
    let mut l = lista.to_vec();
    l.sort_by_key(|w| w.nazwa.to_lowercase());
    std::fs::write(baza.join("projekty.json"), serde_json::to_string_pretty(&Projekty { projekty: l }).unwrap_or_default() + "\n")
}

/// Wpis projektu w bazie dla katalogu na tym komputerze: po repozytorium, a bez gita - po nazwie katalogu.
fn znajdz<'a>(lista: &'a [ProjektWpis], repo: Option<&str>, korzen: &Path) -> Option<&'a ProjektWpis> {
    match repo {
        Some(r) => lista.iter().find(|w| w.repo.eq_ignore_ascii_case(r)),
        None => {
            let n = korzen.file_name()?.to_string_lossy();
            lista.iter().find(|w| w.repo.is_empty() && w.nazwa == n)
        }
    }
}

fn szablon_wspolnych() -> &'static str {
    tr(
        "# Wspólne instrukcje\n\nZasady dla wszystkich projektów i agentów (Claude Code, Codex, Gemini...). Ten plik jest w bazie wiedzy\nSwarmDecka - agenci czytają go jako swoje globalne instrukcje.\n",
        "# Shared instructions\n\nRules for every project and agent (Claude Code, Codex, Gemini...). This file lives in the SwarmDeck knowledge\nbase - agents read it as their global instructions.\n",
    )
}

/// Nowa baza: INDEX.md, WSPOLNE.md i projekty.json, jeśli ich nie ma (istniejących nie rusza).
pub fn przygotuj(baza: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(baza)?;
    let index = baza.join("INDEX.md");
    if !index.exists() {
        let wstep = tr(
            "# Baza wiedzy\n\nPliki wiedzy projektów spoza gita (instrukcje agentów, notatki, TODO, pamięć Claude) - jeden folder na projekt.\nWspólne instrukcje dla wszystkich projektów: [WSPOLNE.md](WSPOLNE.md). Spis niżej uzupełnia SwarmDeck; resztę pliku możesz pisać sam.\n\n",
            "# Knowledge base\n\nProject knowledge files kept out of git (agent instructions, notes, TODO, Claude memory) - one folder per project.\nShared instructions for every project: [WSPOLNE.md](WSPOLNE.md). SwarmDeck keeps the list below up to date; the rest of the file is yours.\n\n",
        );
        std::fs::write(&index, format!("{wstep}{}", blok_indeksu(&[])))?;
    }
    let wspolne = baza.join("WSPOLNE.md");
    if !wspolne.exists() {
        std::fs::write(&wspolne, szablon_wspolnych())?;
    }
    if !baza.join("projekty.json").exists() {
        zapisz_projekty(baza, &[])?;
    }
    Ok(())
}

fn blok_indeksu(lista: &[ProjektWpis]) -> String {
    let mut s = format!("{POCZATEK} - {} -->\n", tr("tę część uzupełnia SwarmDeck", "SwarmDeck keeps this part up to date"));
    s += &format!("| {} | {} | {} |\n|---|---|---|\n", tr("Projekt", "Project"), tr("Repozytorium", "Repository"), tr("Pliki", "Files"));
    let mut l = lista.to_vec();
    l.sort_by_key(|w| w.nazwa.to_lowercase());
    for w in l {
        let pliki: Vec<String> = w.pliki.iter().map(|f| if f == PAMIEC { tr("pamięć Claude", "Claude memory").to_string() } else { format!("[{f}]({}/{f})", w.nazwa) }).collect();
        s += &format!("| [{n}]({n}/) | {} | {} |\n", if w.repo.is_empty() { "-" } else { &w.repo }, pliki.join(", "), n = w.nazwa);
    }
    s + KONIEC + "\n"
}

/// Podmienia w INDEX.md tylko część między znacznikami (reszta należy do użytkownika); bez znaczników - dopisuje.
fn aktualizuj_index(baza: &Path, lista: &[ProjektWpis]) -> std::io::Result<()> {
    let p = baza.join("INDEX.md");
    let stary = std::fs::read_to_string(&p).unwrap_or_default();
    let blok = blok_indeksu(lista);
    let nowy = match (stary.find(POCZATEK), stary.find(KONIEC)) {
        (Some(a), Some(b)) if b > a => format!("{}{}{}", &stary[..a], blok, stary[b + KONIEC.len()..].trim_start_matches('\n')),
        _ => format!("{}{}{}", stary, if stary.is_empty() || stary.ends_with("\n\n") { "" } else if stary.ends_with('\n') { "\n" } else { "\n\n" }, blok),
    };
    if nowy != stary {
        std::fs::write(p, nowy)?;
    }
    Ok(())
}

// ---------- pliki ----------

/// Katalog pamięci Claude dla katalogu sesji (Claude koduje ścieżkę: każdy znak spoza [A-Za-z0-9] -> „-”).
pub fn katalog_pamieci(claude: &Path, katalog: &Path) -> PathBuf {
    let k: String = katalog.to_string_lossy().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    claude.join("projects").join(k).join("memory")
}

fn lokalna(m: &Miejsca, korzen: &Path, katalog: &Path, plik: &str) -> PathBuf {
    if plik == PAMIEC { katalog_pamieci(&m.claude, katalog) } else { korzen.join(plik) }
}

fn dowiazanie_do(lok: &Path, cel: &Path) -> bool {
    std::fs::read_link(lok).is_ok_and(|t| t == cel || (dunce::canonicalize(&t).is_ok() && dunce::canonicalize(&t).ok() == dunce::canonicalize(cel).ok()))
}

/// Plik (albo katalog) jest dowiązaniem do czegoś w bazie.
pub fn w_bazie(sciezka: &Path, baza: &Path) -> bool {
    let Ok(t) = std::fs::read_link(sciezka) else { return false };
    let t = if t.is_absolute() { t } else { sciezka.parent().unwrap_or(Path::new("/")).join(t) };
    let b = dunce::canonicalize(baza).unwrap_or_else(|_| baza.to_path_buf());
    t.starts_with(baza) || dunce::canonicalize(t).is_ok_and(|c| c.starts_with(&b))
}

#[cfg(unix)]
fn dowiaz(cel: &Path, lok: &Path) -> std::io::Result<()> {
    if let Some(r) = lok.parent() {
        std::fs::create_dir_all(r)?;
    }
    std::os::unix::fs::symlink(cel, lok)
}

#[cfg(not(unix))]
fn dowiaz(_cel: &Path, _lok: &Path) -> std::io::Result<()> {
    Err(std::io::Error::other(tr("Baza wiedzy działa tylko na Linuksie", "The knowledge base works on Linux only")))
}

fn kopiuj(z: &Path, cel: &Path) -> std::io::Result<()> {
    if let Some(r) = cel.parent() {
        std::fs::create_dir_all(r)?;
    }
    if z.is_dir() {
        std::fs::create_dir_all(cel)?;
        for w in std::fs::read_dir(z)? {
            let w = w?;
            kopiuj(&w.path(), &cel.join(w.file_name()))?;
        }
        Ok(())
    } else {
        std::fs::copy(z, cel).map(|_| ())
    }
}

/// Przeniesienie także między systemami plików (dysk -> Nextcloud / NAS): rename, a gdy się nie da - kopia i usunięcie.
fn przenies(z: &Path, cel: &Path) -> std::io::Result<()> {
    if let Some(r) = cel.parent() {
        std::fs::create_dir_all(r)?;
    }
    if std::fs::rename(z, cel).is_ok() {
        return Ok(());
    }
    kopiuj(z, cel)?;
    if z.is_dir() { std::fs::remove_dir_all(z) } else { std::fs::remove_file(z) }
}

fn teraz() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// Data i godzina (UTC) z sekund - bez dodatkowej biblioteki (algorytm „civil from days”).
fn data(sek: u64) -> (i64, u32, u32, u64, u64, u64) {
    let dni = (sek / 86_400) as i64;
    let z = dni + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let mies = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let rok = yoe + era * 400 + i64::from(mies <= 2);
    let s = sek % 86_400;
    (rok, mies, d, s / 3600, s % 3600 / 60, s % 60)
}

fn znacznik_czasu() -> String {
    let (r, mi, d, g, m, s) = data(teraz());
    format!("{r}{mi:02}{d:02}-{g:02}{m:02}{s:02}")
}

/// Odrzucona wersja do `.kosz/` bazy (z tą samą ścieżką względną i znacznikiem czasu) - nic nie ginie.
fn do_kosza(baza: &Path, z: &Path, wzgledna: &str) -> std::io::Result<PathBuf> {
    let cel = baza.join(KOSZ).join(format!("{wzgledna}.{}", znacznik_czasu()));
    przenies(z, &cel)?;
    Ok(cel)
}

fn komputer() -> String {
    std::fs::read_to_string("/proc/sys/kernel/hostname").or_else(|_| std::fs::read_to_string("/etc/hostname")).map(|s| s.trim().to_string()).ok().filter(|s| !s.is_empty()).unwrap_or_else(|| "komputer".into())
}

/// „NOTATKI.md” -> „NOTATKI (konflikt laptop 2026-12-11 140200).md” (w tym samym katalogu).
fn nazwa_konfliktu(wzgledna: &str) -> String {
    let (r, mi, d, g, m, s) = data(teraz());
    let znacznik = format!("({} {} {r}-{mi:02}-{d:02} {g:02}{m:02}{s:02})", tr("konflikt", "conflict"), komputer());
    let p = Path::new(wzgledna);
    let nazwa = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let nowa = match nazwa.rfind('.') {
        Some(i) if i > 0 => format!("{} {znacznik}{}", &nazwa[..i], &nazwa[i..]),
        _ => format!("{nazwa} {znacznik}"),
    };
    match p.parent().filter(|r| !r.as_os_str().is_empty()) {
        Some(r) => r.join(nowa).to_string_lossy().into_owned(),
        None => nowa,
    }
}

/// Nazwa oryginału dla kopii konfliktu (Nextcloud „(conflicted copy …)”, Syncthing „.sync-conflict-…”, nasza
/// „(konflikt …)”); None = to nie jest kopia konfliktu.
pub fn oryginal_konfliktu(nazwa: &str) -> Option<String> {
    let wzorce = [r"^(.*?) ?\((?:conflicted copy|konflikt|conflict)\b[^)]*\)(.*)$", r"^(.*?)\.sync-conflict-[^.]*(.*)$"];
    wzorce.iter().find_map(|w| {
        let r = regex::Regex::new(w).ok()?;
        let c = r.captures(nazwa)?;
        Some(format!("{}{}", &c[1], &c[2]))
    })
}

fn rowne(a: &Path, b: &Path) -> bool {
    match (a.is_dir(), b.is_dir()) {
        (true, true) => {
            let la = pliki_drzewa(a);
            la == pliki_drzewa(b) && la.iter().all(|f| rowne(&a.join(f), &b.join(f)))
        }
        (false, false) => matches!((std::fs::read(a), std::fs::read(b)), (Ok(x), Ok(y)) if x == y),
        _ => false,
    }
}

/// Względne ścieżki plików w drzewie katalogu (bez katalogów; dowiązań nie odwiedzamy).
fn pliki_drzewa(k: &Path) -> BTreeSet<String> {
    fn idz(k: &Path, przed: &str, wynik: &mut BTreeSet<String>, glebokosc: usize) {
        let Ok(rd) = std::fs::read_dir(k) else { return };
        for w in rd.flatten() {
            let n = w.file_name().to_string_lossy().into_owned();
            let wzgl = if przed.is_empty() { n.clone() } else { format!("{przed}/{n}") };
            match w.file_type() {
                Ok(t) if t.is_dir() && glebokosc < 12 => idz(&w.path(), &wzgl, wynik, glebokosc + 1),
                Ok(t) if t.is_file() => {
                    wynik.insert(wzgl);
                }
                _ => {}
            }
        }
    }
    let mut w = BTreeSet::new();
    idz(k, "", &mut w, 0);
    w
}

// ---------- plan i łączenie projektu ----------

#[derive(Serialize, Debug, Clone)]
pub struct Pozycja {
    pub plik: String,
    /// polaczony | przenies | dowiaz | takie_same | rozne | scal (katalogi - połączę oba) | w_gicie | brak | zajety
    pub co: String,
    /// trzeba dopisać do .gitignore (inaczej dowiązanie trafiłoby do repozytorium)
    pub gitignore: bool,
    /// użytkownik kazał pomijać ten plik na tym komputerze
    pub pominiety: bool,
    /// liczba plików (pamięć Claude)
    pub ile: usize,
    pub lokalna: String,
    pub w_bazie: String,
}

#[derive(Serialize, Debug)]
pub struct Plan {
    pub korzen: String,
    pub repo: Option<String>,
    /// nazwa folderu w bazie (istniejąca albo proponowana)
    pub nazwa: String,
    /// projekt już jest w bazie (np. połączony na innym komputerze)
    pub w_bazie: bool,
    pub folder: String,
    /// cały projekt pominięty na tym komputerze
    pub pominiety: bool,
    pub pozycje: Vec<Pozycja>,
}

fn klucz_pominiecia(korzen: &Path, plik: &str) -> String {
    format!("{}::{plik}", korzen.to_string_lossy())
}

/// Co się stanie z każdym plikiem przy łączeniu katalogu `katalog` z bazą (nic nie zmienia).
pub fn plan(u: &Ustawienia, m: &Miejsca, katalog: &Path, nazwa: Option<&str>) -> Result<Plan, String> {
    let baza = baza(u, m).ok_or(tr("Najpierw wybierz folder bazy wiedzy w Ustawieniach", "Choose the knowledge base folder in Settings first"))?;
    let korzen = korzen(katalog);
    let repo = repo(&korzen);
    let lista = wczytaj_projekty(&baza);
    let wpis = znajdz(&lista, repo.as_deref(), &korzen);
    let domyslna = repo.as_deref().and_then(|r| r.rsplit('/').next()).map(String::from).or_else(|| korzen.file_name().map(|n| n.to_string_lossy().into_owned())).unwrap_or_default();
    let nazwa = nazwa.map(String::from).filter(|n| !n.trim().is_empty()).or_else(|| wpis.map(|w| w.nazwa.clone())).unwrap_or(domyslna);
    if !bezpieczna(&nazwa) || nazwa.contains('/') || nazwa.starts_with('.') {
        return Err(tr("Nieprawidłowa nazwa w bazie", "Invalid name in the knowledge base").into());
    }
    let folder = baza.join(&nazwa);
    // pliki: z ustawień + te, które projekt ma już w bazie (połączone na innym komputerze)
    let mut pliki: Vec<String> = u.pliki.iter().filter(|f| bezpieczna(f)).cloned().collect();
    if u.pamiec {
        pliki.push(PAMIEC.into());
    }
    for f in wpis.map(|w| w.pliki.clone()).unwrap_or_default() {
        if !pliki.contains(&f) {
            pliki.push(f);
        }
    }
    let pominiety = u.pominiete.iter().any(|p| Path::new(p) == korzen);
    let pozycje = pliki
        .into_iter()
        .map(|plik| {
            let lok = lokalna(m, &korzen, katalog, &plik);
            let cel = folder.join(&plik);
            let jest_lok = std::fs::symlink_metadata(&lok).is_ok();
            let co = if dowiazanie_do(&lok, &cel) {
                "polaczony"
            } else if plik != PAMIEC && git(&korzen, &["ls-files", "--error-unmatch", "--", &plik]) == Some(true) {
                "w_gicie"
            } else if jest_lok && std::fs::symlink_metadata(&lok).is_ok_and(|x| x.file_type().is_symlink()) {
                "zajety" // dowiązanie gdzie indziej - nie ruszamy
            } else if jest_lok && cel.exists() {
                if rowne(&lok, &cel) { "takie_same" } else if lok.is_dir() { "scal" } else { "rozne" }
            } else if jest_lok {
                "przenies"
            } else if cel.exists() {
                "dowiaz"
            } else {
                "brak"
            };
            let gitignore = plik != PAMIEC
                && matches!(co, "przenies" | "dowiaz" | "takie_same" | "rozne")
                && git(&korzen, &["check-ignore", "-q", "--", &plik]) == Some(false);
            Pozycja {
                ile: if plik == PAMIEC { pliki_drzewa(if jest_lok { &lok } else { &cel }).len() } else { 0 },
                pominiety: pominiety || u.pominiete.contains(&klucz_pominiecia(&korzen, &plik)),
                co: co.into(),
                gitignore,
                lokalna: lok.to_string_lossy().into_owned(),
                w_bazie: cel.to_string_lossy().into_owned(),
                plik,
            }
        })
        .collect();
    Ok(Plan {
        korzen: korzen.to_string_lossy().into_owned(),
        repo,
        w_bazie: wpis.is_some(),
        folder: folder.to_string_lossy().into_owned(),
        pominiety,
        nazwa,
        pozycje,
    })
}

#[derive(Serialize, Debug, Default)]
pub struct WynikLaczenia {
    pub polaczone: Vec<String>,
    /// pliki odłożone do .kosz/ bazy albo zapisane obok jako kopia konfliktu
    pub odlozone: Vec<String>,
    pub bledy: Vec<String>,
}

fn dopisz_gitignore(korzen: &Path, plik: &str) -> std::io::Result<()> {
    let p = korzen.join(".gitignore");
    let mut t = std::fs::read_to_string(&p).unwrap_or_default();
    if !t.is_empty() && !t.ends_with('\n') {
        t.push('\n');
    }
    t += &format!("/{plik}\n");
    std::fs::write(p, t)
}

/// Łączy wybrane pliki projektu z bazą. `decyzje`: dla „rozne” - "baza" (weź z bazy) albo "lokalny" (zachowaj
/// lokalny); bez decyzji plik zostaje, jak był.
pub fn polacz(u: &Ustawienia, m: &Miejsca, katalog: &Path, nazwa: Option<&str>, pliki: &[String], decyzje: &HashMap<String, String>) -> Result<WynikLaczenia, String> {
    let _z = ZAMEK.lock().unwrap_or_else(|e| e.into_inner());
    let plan = plan(u, m, katalog, nazwa)?;
    let baza = baza(u, m).ok_or("?")?;
    przygotuj(&baza).map_err(|e| e.to_string())?;
    let mut lista = wczytaj_projekty(&baza);
    let korzen = PathBuf::from(&plan.korzen);
    if let Some(inny) = lista.iter().find(|w| w.nazwa == plan.nazwa) {
        let ten = match &plan.repo {
            Some(r) => inny.repo.eq_ignore_ascii_case(r),
            None => inny.repo.is_empty(),
        };
        if !ten {
            return Err(tr("Ta nazwa jest już zajęta przez inny projekt w bazie", "This name is already used by another project in the knowledge base").into());
        }
    }
    let folder = PathBuf::from(&plan.folder);
    let mut wynik = WynikLaczenia::default();
    for p in plan.pozycje.iter().filter(|p| pliki.contains(&p.plik)) {
        let (lok, cel) = (PathBuf::from(&p.lokalna), PathBuf::from(&p.w_bazie));
        let wzgledna = format!("{}/{}", plan.nazwa, p.plik);
        let krok = || -> std::io::Result<bool> {
            match p.co.as_str() {
                "przenies" => {
                    przenies(&lok, &cel)?;
                    dowiaz(&cel, &lok)?;
                }
                "dowiaz" => dowiaz(&cel, &lok)?,
                "takie_same" => {
                    if lok.is_dir() { std::fs::remove_dir_all(&lok)? } else { std::fs::remove_file(&lok)? }
                    dowiaz(&cel, &lok)?;
                }
                "rozne" => match decyzje.get(&p.plik).map(String::as_str) {
                    Some("baza") => {
                        do_kosza(&baza, &lok, &wzgledna)?;
                        dowiaz(&cel, &lok)?;
                    }
                    Some("lokalny") => {
                        do_kosza(&baza, &cel, &wzgledna)?;
                        przenies(&lok, &cel)?;
                        dowiaz(&cel, &lok)?;
                    }
                    _ => return Ok(false),
                },
                "scal" => {
                    // katalogi (pamięć Claude): pliki tylko lokalne dochodzą do bazy, inne wersje - obok jako konflikt
                    for f in pliki_drzewa(&lok) {
                        let (a, b) = (lok.join(&f), cel.join(&f));
                        if !b.exists() {
                            kopiuj(&a, &b)?;
                        } else if !rowne(&a, &b) {
                            kopiuj(&a, &cel.join(nazwa_konfliktu(&f)))?;
                        }
                    }
                    do_kosza(&baza, &lok, &wzgledna)?;
                    dowiaz(&cel, &lok)?;
                }
                _ => return Ok(false),
            }
            Ok(true)
        };
        match krok() {
            Ok(true) => {
                if p.gitignore {
                    if let Err(e) = dopisz_gitignore(&korzen, &p.plik) {
                        wynik.bledy.push(format!(".gitignore: {e}"));
                    }
                }
                if matches!(p.co.as_str(), "rozne" | "scal") {
                    wynik.odlozone.push(p.plik.clone());
                }
                wynik.polaczone.push(p.plik.clone());
            }
            Ok(false) => {}
            Err(e) => wynik.bledy.push(format!("{}: {e}", p.plik)),
        }
    }
    // wpis w projekty.json: wszystkie połączone pliki (także te sprzed tej operacji)
    let polaczone: Vec<String> = plan.pozycje.iter().filter(|p| p.co == "polaczony" || wynik.polaczone.contains(&p.plik)).map(|p| p.plik.clone()).collect();
    if !polaczone.is_empty() {
        std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
        let repo = plan.repo.clone().unwrap_or_default();
        match lista.iter_mut().find(|w| w.nazwa == plan.nazwa) {
            Some(w) => {
                for f in polaczone {
                    if !w.pliki.contains(&f) {
                        w.pliki.push(f);
                    }
                }
            }
            None => lista.push(ProjektWpis { nazwa: plan.nazwa.clone(), repo, pliki: polaczone }),
        }
        zapisz_projekty(&baza, &lista).map_err(|e| e.to_string())?;
        aktualizuj_index(&baza, &lista).map_err(|e| e.to_string())?;
    }
    Ok(wynik)
}

/// Odłączenie: dowiązania zamieniają się z powrotem w zwykłe pliki (kopie z bazy). Baza zostaje bez zmian -
/// inne komputery dalej z niej korzystają. Projekt trafia na listę pominiętych (bez samego łączenia).
pub fn odlacz(u: &Ustawienia, m: &Miejsca, katalog: &Path) -> Result<Vec<String>, String> {
    let _z = ZAMEK.lock().unwrap_or_else(|e| e.into_inner());
    let plan = plan(u, m, katalog, None)?;
    let mut wynik = Vec::new();
    for p in plan.pozycje.iter().filter(|p| p.co == "polaczony") {
        let (lok, cel) = (PathBuf::from(&p.lokalna), PathBuf::from(&p.w_bazie));
        std::fs::remove_file(&lok).map_err(|e| format!("{}: {e}", p.plik))?;
        kopiuj(&cel, &lok).map_err(|e| format!("{}: {e}", p.plik))?;
        wynik.push(p.plik.clone());
    }
    Ok(wynik)
}

/// „Nie łącz samo” na tym komputerze: cały projekt (plik = None) albo jeden plik.
pub fn pomin(u: &mut Ustawienia, katalog: &Path, plik: Option<&str>) {
    let k = korzen(katalog);
    let klucz = match plik {
        Some(f) => klucz_pominiecia(&k, f),
        None => k.to_string_lossy().into_owned(),
    };
    if !u.pominiete.contains(&klucz) {
        u.pominiete.push(klucz);
    }
}

/// Po ręcznym połączeniu projekt znowu łączy się sam (zdejmujemy jego pominięcia).
pub fn nie_pomijaj(u: &mut Ustawienia, katalog: &Path) {
    let k = korzen(katalog).to_string_lossy().into_owned();
    let z_plikiem = format!("{k}::");
    u.pominiete.retain(|p| *p != k && !p.starts_with(&z_plikiem));
}

// ---------- stan projektu (nagłówek sesji, drzewo plików) ----------

#[derive(Serialize, Debug, Default)]
pub struct StanProjektu {
    pub korzen: String,
    pub nazwa: Option<String>,
    pub folder: Option<String>,
    /// połączone pliki (dowiązania do bazy)
    pub pliki: Vec<String>,
    /// projekt jest w bazie, ale na tym komputerze nie wszystko połączone (do samego łączenia / pytania)
    pub do_polaczenia: bool,
    /// kopie konfliktów w folderze projektu w bazie
    pub konflikty: usize,
}

/// Szybki stan (bez uruchamiania gita) - wołany przy każdej sesji.
pub fn stan(u: &Ustawienia, m: &Miejsca, katalog: &Path) -> StanProjektu {
    let korzen = korzen(katalog);
    let mut s = StanProjektu { korzen: korzen.to_string_lossy().into_owned(), ..Default::default() };
    let Some(baza) = baza(u, m) else { return s };
    let lista = wczytaj_projekty(&baza);
    let Some(w) = znajdz(&lista, repo(&korzen).as_deref(), &korzen) else { return s };
    let folder = baza.join(&w.nazwa);
    for f in &w.pliki {
        let lok = lokalna(m, &korzen, katalog, f);
        if dowiazanie_do(&lok, &folder.join(f)) {
            s.pliki.push(f.clone());
        } else if folder.join(f).exists() && !u.pominiete.contains(&klucz_pominiecia(&korzen, f)) {
            s.do_polaczenia = true;
        }
    }
    if u.pominiete.iter().any(|p| Path::new(p) == korzen) {
        s.do_polaczenia = false;
    }
    s.konflikty = pliki_drzewa(&folder).iter().filter(|f| oryginal_konfliktu(Path::new(f).file_name().map(|n| n.to_string_lossy()).as_deref().unwrap_or("")).is_some()).count();
    s.nazwa = Some(w.nazwa.clone());
    s.folder = Some(folder.to_string_lossy().into_owned());
    s
}

// ---------- lista projektów i konflikty (Ustawienia) ----------

#[derive(Serialize, Debug)]
pub struct ProjektBazy {
    pub nazwa: String,
    pub repo: String,
    pub pliki: usize,
    /// katalog na tym komputerze (z ostatnich katalogów i otwartych sesji)
    pub lokalnie: Option<String>,
    /// ile plików projektu jest połączonych na tym komputerze
    pub polaczone: usize,
}

pub fn projekty(u: &Ustawienia, m: &Miejsca, katalogi: &[String]) -> Vec<ProjektBazy> {
    let Some(baza) = baza(u, m) else { return Vec::new() };
    let lista = wczytaj_projekty(&baza);
    let mut lokalne: HashMap<String, PathBuf> = HashMap::new(); // nazwa w bazie -> katalog
    for k in katalogi {
        let kat = PathBuf::from(k);
        let korzen = korzen(&kat);
        if let Some(w) = znajdz(&lista, repo(&korzen).as_deref(), &korzen) {
            lokalne.entry(w.nazwa.clone()).or_insert(kat);
        }
    }
    let mut wynik: Vec<ProjektBazy> = lista
        .iter()
        .map(|w| {
            let kat = lokalne.get(&w.nazwa);
            let polaczone = kat.map(|k| stan(u, m, k).pliki.len()).unwrap_or(0);
            ProjektBazy { nazwa: w.nazwa.clone(), repo: w.repo.clone(), pliki: w.pliki.len(), lokalnie: kat.map(|k| k.to_string_lossy().into_owned()), polaczone }
        })
        .collect();
    wynik.sort_by_key(|p| p.nazwa.to_lowercase());
    wynik
}

#[derive(Serialize, Debug, PartialEq)]
pub struct Konflikt {
    /// ścieżki bezwzględne: kopia konfliktu i plik, którego dotyczy
    pub kopia: String,
    pub oryginal: String,
    /// względna w bazie (do wyświetlenia)
    pub nazwa: String,
}

pub fn konflikty(u: &Ustawienia, m: &Miejsca) -> Vec<Konflikt> {
    let Some(baza) = baza(u, m) else { return Vec::new() };
    pliki_drzewa(&baza)
        .into_iter()
        .filter(|f| !f.starts_with(&format!("{KOSZ}/")))
        .filter_map(|f| {
            let p = Path::new(&f);
            let oryg = oryginal_konfliktu(&p.file_name()?.to_string_lossy())?;
            let oryg = p.parent().map(|r| r.join(&oryg)).unwrap_or_else(|| PathBuf::from(&oryg));
            Some(Konflikt { kopia: baza.join(&f).to_string_lossy().into_owned(), oryginal: baza.join(oryg).to_string_lossy().into_owned(), nazwa: f })
        })
        .collect()
}

/// Rozstrzygnięcie konfliktu: "obecny" - kopia konfliktu do kosza; "kopia" - obecny do kosza, kopia na jego miejsce.
pub fn rozwiaz(u: &Ustawienia, m: &Miejsca, kopia: &str, zachowaj: &str) -> Result<(), String> {
    let _z = ZAMEK.lock().unwrap_or_else(|e| e.into_inner());
    let baza = baza(u, m).ok_or("?")?;
    let k = konflikty(u, m).into_iter().find(|k| k.kopia == kopia).ok_or(tr("Nie ma już tego konfliktu", "This conflict is gone"))?;
    let wzgl = |p: &str| Path::new(p).strip_prefix(&baza).map(|r| r.to_string_lossy().into_owned()).unwrap_or_default();
    if zachowaj == "kopia" {
        if Path::new(&k.oryginal).exists() {
            do_kosza(&baza, Path::new(&k.oryginal), &wzgl(&k.oryginal)).map_err(|e| e.to_string())?;
        }
        std::fs::rename(&k.kopia, &k.oryginal).map_err(|e| e.to_string())
    } else {
        do_kosza(&baza, Path::new(&k.kopia), &wzgl(&k.kopia)).map(|_| ()).map_err(|e| e.to_string())
    }
}

// ---------- wspólne instrukcje ----------

fn wspolne_agentow(m: &Miejsca) -> [(&'static str, PathBuf); 3] {
    [("claude", m.claude.join("CLAUDE.md")), ("codex", m.codex.join("AGENTS.md")), ("gemini", m.gemini.join("GEMINI.md"))]
}

/// Globalne instrukcje włączonych agentów -> dowiązania do WSPOLNE.md; wyłączonych - z powrotem zwykły plik (kopia).
/// Istniejące instrukcje agenta nie giną: pierwsze trafiają do WSPOLNE.md, kolejne (inne) są dopisywane na końcu.
pub fn ustaw_wspolne(u: &Ustawienia, m: &Miejsca) -> Result<Vec<String>, String> {
    let _z = ZAMEK.lock().unwrap_or_else(|e| e.into_inner());
    let Some(baza) = baza(u, m) else { return Ok(Vec::new()) };
    przygotuj(&baza).map_err(|e| e.to_string())?;
    let cel = baza.join("WSPOLNE.md");
    let mut uwagi = Vec::new();
    for (agent, lok) in wspolne_agentow(m) {
        let wlaczony = u.wspolne.iter().any(|a| a == agent);
        let polaczony = dowiazanie_do(&lok, &cel);
        if wlaczony && !polaczony {
            if std::fs::symlink_metadata(&lok).is_ok_and(|x| x.file_type().is_symlink()) {
                uwagi.push(format!("{}: {}", lok.display(), tr("to już dowiązanie gdzie indziej - pomijam", "already a link elsewhere - skipped")));
                continue;
            }
            if lok.is_file() {
                let jego = std::fs::read_to_string(&lok).unwrap_or_default();
                let wspolne = std::fs::read_to_string(&cel).unwrap_or_default();
                if jego.trim() != wspolne.trim() && !jego.trim().is_empty() {
                    let nowe = if wspolne.trim().is_empty() || wspolne == szablon_wspolnych() {
                        jego.clone()
                    } else {
                        format!("{}\n\n## {} {}\n\n{}\n", wspolne.trim_end(), tr("Z", "From"), lok.display(), jego.trim())
                    };
                    std::fs::write(&cel, nowe).map_err(|e| e.to_string())?;
                    uwagi.push(format!("{} → WSPOLNE.md", lok.display()));
                }
                do_kosza(&baza, &lok, &format!("wspolne-{agent}.md")).map_err(|e| e.to_string())?;
            }
            dowiaz(&cel, &lok).map_err(|e| e.to_string())?;
        } else if !wlaczony && polaczony {
            std::fs::remove_file(&lok).map_err(|e| e.to_string())?;
            kopiuj(&cel, &lok).map_err(|e| e.to_string())?;
        }
    }
    Ok(uwagi)
}

/// Które globalne instrukcje są teraz dowiązaniem do WSPOLNE.md (stan na tym komputerze).
pub fn wspolne_polaczone(u: &Ustawienia, m: &Miejsca) -> Vec<String> {
    let Some(baza) = baza(u, m) else { return Vec::new() };
    let cel = baza.join("WSPOLNE.md");
    wspolne_agentow(m).into_iter().filter(|(_, lok)| dowiazanie_do(lok, &cel)).map(|(a, _)| a.to_string()).collect()
}

// ---------- synchronizacja z NAS-em ----------

#[derive(Serialize, Clone, Debug, Default)]
pub struct StanSynchronizacji {
    pub nas: bool,
    pub dostepny: bool,
    /// ostatnia udana synchronizacja (sekundy od 1970)
    pub czas: u64,
    /// pliki zmienione lokalnie, jeszcze niewysłane (gdy NAS niedostępny)
    pub oczekujace: Vec<String>,
    pub wyslane: usize,
    pub pobrane: usize,
    pub konflikty: Vec<String>,
    pub blad: Option<String>,
}

static OSTATNIA: Mutex<Option<StanSynchronizacji>> = Mutex::new(None);

pub fn ostatnia_synchronizacja() -> Option<StanSynchronizacji> {
    OSTATNIA.lock().ok()?.clone()
}

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct StanPlikow {
    /// ścieżka względna -> skrót treści z ostatniej synchronizacji
    pliki: BTreeMap<String, String>,
    czas: u64,
}

/// FNV-1a 64 - stały między wersjami Rusta (DefaultHasher nie jest).
fn skrot(dane: &[u8]) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in dane {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{h:016x}")
}

fn skroty(k: &Path) -> BTreeMap<String, String> {
    pliki_drzewa(k)
        .into_iter()
        .filter(|f| !f.starts_with(&format!("{KOSZ}/")))
        .filter_map(|f| Some((skrot(&std::fs::read(k.join(&f)).ok()?), f)))
        .map(|(h, f)| (f, h))
        .collect()
}

/// Dwustronna synchronizacja lokalnej kopii z folderem na NAS-ie. Względem stanu z ostatniej synchronizacji:
/// zmiana z jednej strony - idzie na drugą; usunięcie - drugą stronę do kosza; zmiana z obu - konflikt.
pub fn synchronizuj(u: &Ustawienia, m: &Miejsca) -> StanSynchronizacji {
    let _z = ZAMEK.lock().unwrap_or_else(|e| e.into_inner());
    let wynik = synchronizuj_bez_zamka(u, m);
    if let Ok(mut o) = OSTATNIA.lock() {
        *o = Some(wynik.clone());
    }
    wynik
}

fn synchronizuj_bez_zamka(u: &Ustawienia, m: &Miejsca) -> StanSynchronizacji {
    let (Some(lok), Some(zdal)) = (baza(u, m), nas(u, m)) else { return StanSynchronizacji::default() };
    let plik_stanu = m.dane.join("baza-wiedzy-stan.json");
    let mut stan: StanPlikow = std::fs::read_to_string(&plik_stanu).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    let mut w = StanSynchronizacji { nas: true, czas: stan.czas, ..Default::default() };
    let _ = std::fs::create_dir_all(&lok);
    let l = skroty(&lok);
    // NAS niezamontowany: folderu nie ma albo jest pusty, choć coś już synchronizowaliśmy (pusty punkt montowania
    // nie może wyglądać jak „wszystko usunięto”)
    let dostepny = zdal.is_dir() && (stan.pliki.is_empty() || std::fs::read_dir(&zdal).is_ok_and(|mut r| r.next().is_some()));
    if !dostepny {
        w.oczekujace = l.iter().filter(|(f, h)| stan.pliki.get(*f) != Some(h)).map(|(f, _)| f.clone()).collect();
        return w;
    }
    w.dostepny = true;
    let z = skroty(&zdal);
    let wszystkie: BTreeSet<String> = l.keys().chain(z.keys()).chain(stan.pliki.keys()).cloned().collect();
    let mut bledy = Vec::new();
    for f in wszystkie {
        let (hl, hz, znany) = (l.get(&f), z.get(&f), stan.pliki.get(&f).cloned());
        let (pl, pz) = (lok.join(&f), zdal.join(&f));
        let r: std::io::Result<()> = (|| {
            match (hl, hz) {
                (Some(a), Some(b)) if a == b => {
                    stan.pliki.insert(f.clone(), a.clone());
                }
                (Some(a), Some(b)) => {
                    if znany.as_ref() == Some(b) {
                        kopiuj(&pl, &pz)?;
                        w.wyslane += 1;
                        stan.pliki.insert(f.clone(), a.clone());
                    } else if znany.as_ref() == Some(a) {
                        kopiuj(&pz, &pl)?;
                        w.pobrane += 1;
                        stan.pliki.insert(f.clone(), b.clone());
                    } else {
                        // oba komputery zmieniły plik: wersja z NAS-a zostaje, lokalna obok jako kopia konfliktu
                        let k = nazwa_konfliktu(&f);
                        kopiuj(&pl, &lok.join(&k))?;
                        kopiuj(&pl, &zdal.join(&k))?;
                        kopiuj(&pz, &pl)?;
                        stan.pliki.insert(f.clone(), b.clone());
                        stan.pliki.insert(k.clone(), a.clone());
                        w.konflikty.push(f.clone());
                    }
                }
                (Some(a), None) => {
                    if znany.as_ref() == Some(a) {
                        do_kosza(&lok, &pl, &f)?; // usunięty na NAS-ie (innym komputerem)
                        stan.pliki.remove(&f);
                    } else {
                        kopiuj(&pl, &pz)?;
                        w.wyslane += 1;
                        stan.pliki.insert(f.clone(), a.clone());
                    }
                }
                (None, Some(b)) => {
                    if znany.as_ref() == Some(b) {
                        do_kosza(&zdal, &pz, &f)?; // usunięty tutaj
                        stan.pliki.remove(&f);
                    } else {
                        kopiuj(&pz, &pl)?;
                        w.pobrane += 1;
                        stan.pliki.insert(f.clone(), b.clone());
                    }
                }
                (None, None) => {
                    stan.pliki.remove(&f);
                }
            }
            Ok(())
        })();
        if let Err(e) = r {
            bledy.push(format!("{f}: {e}"));
        }
    }
    if bledy.is_empty() {
        stan.czas = teraz();
        w.czas = stan.czas;
    } else {
        w.blad = Some(bledy.join("; "));
    }
    let _ = std::fs::write(&plik_stanu, serde_json::to_string(&stan).unwrap_or_default());
    w
}

#[cfg(all(test, unix))]
mod testy {
    use super::*;

    struct Tmp(PathBuf);
    impl Drop for Tmp {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    fn tmp(nazwa: &str) -> Tmp {
        let d = std::env::temp_dir().join(format!("swarmdeck-wiedza-{nazwa}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        Tmp(d)
    }
    fn miejsca(d: &Path) -> Miejsca {
        Miejsca { dom: d.join("dom"), dane: d.join("dane"), claude: d.join("dom/.claude"), codex: d.join("dom/.codex"), gemini: d.join("dom/.gemini") }
    }
    fn projekt(d: &Path, nazwa: &str, repo: &str) -> PathBuf {
        let p = d.join(nazwa);
        std::fs::create_dir_all(p.join(".git")).unwrap();
        std::fs::write(p.join(".git/config"), format!("[core]\n\tbare = false\n[remote \"origin\"]\n\turl = {repo}\n\tfetch = +refs/heads/*:refs/remotes/origin/*\n")).unwrap();
        p
    }

    #[test]
    fn adres_repozytorium() {
        assert_eq!(znormalizuj("git@github.com:cyryllo/SwarmDeck.git"), "cyryllo/SwarmDeck");
        assert_eq!(znormalizuj("https://github.com/cyryllo/SwarmDeck/"), "cyryllo/SwarmDeck");
        assert_eq!(znormalizuj("ssh://git@nas:2222/dom/projekt.git"), "dom/projekt");
        let d = tmp("repo");
        let p = projekt(&d.0, "x", "git@github.com:a/b.git");
        std::fs::create_dir_all(p.join("src/glebiej")).unwrap();
        assert_eq!(korzen(&p.join("src/glebiej")), p);
        assert_eq!(repo(&p).as_deref(), Some("a/b"));
    }

    #[test]
    fn nazwy_konfliktow() {
        assert_eq!(oryginal_konfliktu("NOTATKI (conflicted copy 2026-12-11 120000).md").as_deref(), Some("NOTATKI.md"));
        assert_eq!(oryginal_konfliktu("NOTATKI.sync-conflict-20261211-120000-ABCDEFG.md").as_deref(), Some("NOTATKI.md"));
        assert_eq!(oryginal_konfliktu(&nazwa_konfliktu("TODO.md")).as_deref(), Some("TODO.md"));
        assert_eq!(oryginal_konfliktu("NOTATKI.md"), None);
        assert!(nazwa_konfliktu("pamiec-claude/MEMORY.md").starts_with("pamiec-claude/MEMORY ("));
        assert_eq!(data(1_797_001_200).0, 2026);
        assert_eq!((data(1_797_001_200).1, data(1_797_001_200).2), (12, 11));
    }

    #[test]
    fn laczenie_odlaczanie_i_drugi_komputer() {
        let d = tmp("laczenie");
        let m = miejsca(&d.0);
        let u = Ustawienia { folder: d.0.join("baza").to_string_lossy().into_owned(), ..Default::default() };
        let p = projekt(&d.0, "SwarmDeck", "git@github.com:cyryllo/SwarmDeck.git");
        std::fs::write(p.join("CLAUDE.md"), "instrukcje").unwrap();
        std::fs::write(p.join("NOTATKI.md"), "notatki").unwrap();
        let pam = katalog_pamieci(&m.claude, &p);
        std::fs::create_dir_all(&pam).unwrap();
        std::fs::write(pam.join("MEMORY.md"), "- pamięć").unwrap();

        let plan1 = plan(&u, &m, &p, None).unwrap();
        assert_eq!(plan1.nazwa, "SwarmDeck");
        assert!(!plan1.w_bazie);
        let co = |pl: &Plan, f: &str| pl.pozycje.iter().find(|x| x.plik == f).unwrap().co.clone();
        assert_eq!(co(&plan1, "CLAUDE.md"), "przenies");
        assert_eq!(co(&plan1, "TODO.md"), "brak");
        assert_eq!(co(&plan1, PAMIEC), "przenies");

        let w = polacz(&u, &m, &p, None, &["CLAUDE.md".into(), "NOTATKI.md".into(), PAMIEC.into()], &HashMap::new()).unwrap();
        assert_eq!(w.polaczone.len(), 3, "{w:?}");
        let baza = d.0.join("baza");
        assert_eq!(std::fs::read_to_string(baza.join("SwarmDeck/CLAUDE.md")).unwrap(), "instrukcje");
        assert!(std::fs::symlink_metadata(p.join("CLAUDE.md")).unwrap().file_type().is_symlink());
        assert_eq!(std::fs::read_to_string(p.join("CLAUDE.md")).unwrap(), "instrukcje"); // agent czyta przez dowiązanie
        assert_eq!(std::fs::read_to_string(pam.join("MEMORY.md")).unwrap(), "- pamięć");
        assert!(w_bazie(&p.join("NOTATKI.md"), &baza));
        let index = std::fs::read_to_string(baza.join("INDEX.md")).unwrap();
        assert!(index.contains("cyryllo/SwarmDeck") && baza.join("WSPOLNE.md").exists());
        let s = stan(&u, &m, &p);
        assert_eq!(s.pliki.len(), 3);
        assert!(!s.do_polaczenia);

        // drugi komputer: ten sam projekt w innym miejscu, inny CLAUDE.md, NOTATKI.md takie same, brak pamięci
        let d2 = tmp("drugi");
        let m2 = miejsca(&d2.0);
        let p2 = projekt(&d2.0, "kod-swarm", "https://github.com/cyryllo/SwarmDeck");
        std::fs::write(p2.join("CLAUDE.md"), "stara wersja").unwrap();
        std::fs::write(p2.join("NOTATKI.md"), "notatki").unwrap();
        assert!(stan(&u, &m2, &p2).do_polaczenia);
        let plan2 = plan(&u, &m2, &p2, None).unwrap();
        assert!(plan2.w_bazie);
        assert_eq!(plan2.nazwa, "SwarmDeck");
        assert_eq!(co(&plan2, "CLAUDE.md"), "rozne");
        assert_eq!(co(&plan2, "NOTATKI.md"), "takie_same");
        assert_eq!(co(&plan2, PAMIEC), "dowiaz");
        let mut decyzje = HashMap::new();
        decyzje.insert("CLAUDE.md".to_string(), "baza".to_string());
        polacz(&u, &m2, &p2, None, &["CLAUDE.md".into(), "NOTATKI.md".into(), PAMIEC.into()], &decyzje).unwrap();
        assert_eq!(std::fs::read_to_string(p2.join("CLAUDE.md")).unwrap(), "instrukcje");
        assert!(pliki_drzewa(&baza.join(KOSZ)).iter().any(|f| f.starts_with("SwarmDeck/CLAUDE.md.")), "stara wersja w koszu");
        assert_eq!(std::fs::read_to_string(katalog_pamieci(&m2.claude, &p2).join("MEMORY.md")).unwrap(), "- pamięć");

        // odłączenie: zwykłe pliki z treścią z bazy, baza bez zmian
        let od = odlacz(&u, &m, &p).unwrap();
        assert_eq!(od.len(), 3);
        assert!(!std::fs::symlink_metadata(p.join("CLAUDE.md")).unwrap().file_type().is_symlink());
        assert_eq!(std::fs::read_to_string(p.join("CLAUDE.md")).unwrap(), "instrukcje");
        assert!(baza.join("SwarmDeck/CLAUDE.md").exists());

        // projekty.json ze wspólnego folderu nie może kazać ruszać plików spoza projektu
        std::fs::write(baza.join("projekty.json"), r#"{"projekty":[{"nazwa":"SwarmDeck","repo":"cyryllo/SwarmDeck","pliki":["../../.bashrc","CLAUDE.md"]}]}"#).unwrap();
        assert!(plan(&u, &m, &p, None).unwrap().pozycje.iter().all(|x| !x.plik.contains("..")));
    }

    #[test]
    fn index_zachowuje_tekst_uzytkownika() {
        let d = tmp("index");
        przygotuj(&d.0).unwrap();
        let p = d.0.join("INDEX.md");
        let t = std::fs::read_to_string(&p).unwrap() + "\n## Moje\nwłasny tekst\n";
        std::fs::write(&p, t).unwrap();
        aktualizuj_index(&d.0, &[ProjektWpis { nazwa: "A".into(), repo: "x/a".into(), pliki: vec!["CLAUDE.md".into()] }]).unwrap();
        let t = std::fs::read_to_string(&p).unwrap();
        assert!(t.contains("x/a") && t.contains("własny tekst") && t.matches(KONIEC).count() == 1);
    }

    #[test]
    fn wspolne_instrukcje() {
        let d = tmp("wspolne");
        let m = miejsca(&d.0);
        std::fs::create_dir_all(&m.claude).unwrap();
        std::fs::write(m.claude.join("CLAUDE.md"), "pisz po polsku").unwrap();
        std::fs::create_dir_all(&m.codex).unwrap();
        std::fs::write(m.codex.join("AGENTS.md"), "commity po angielsku").unwrap();
        let mut u = Ustawienia { folder: d.0.join("baza").to_string_lossy().into_owned(), wspolne: vec!["claude".into(), "codex".into()], ..Default::default() };
        ustaw_wspolne(&u, &m).unwrap();
        let w = std::fs::read_to_string(d.0.join("baza/WSPOLNE.md")).unwrap();
        assert!(w.contains("pisz po polsku") && w.contains("commity po angielsku"), "{w}");
        assert_eq!(std::fs::read_to_string(m.claude.join("CLAUDE.md")).unwrap(), w);
        assert_eq!(wspolne_polaczone(&u, &m), vec!["claude", "codex"]);
        u.wspolne = vec!["claude".into()];
        ustaw_wspolne(&u, &m).unwrap();
        assert!(!std::fs::symlink_metadata(m.codex.join("AGENTS.md")).unwrap().file_type().is_symlink());
        assert_eq!(std::fs::read_to_string(m.codex.join("AGENTS.md")).unwrap(), w);
    }

    #[test]
    fn synchronizacja_z_nas() {
        let d = tmp("nas");
        let nas = d.0.join("nas");
        std::fs::create_dir_all(&nas).unwrap();
        let u = Ustawienia { tryb: "nas".into(), folder: nas.to_string_lossy().into_owned(), ..Default::default() };
        let (m1, m2) = (miejsca(&d.0.join("k1")), miejsca(&d.0.join("k2")));
        let (l1, l2) = (baza(&u, &m1).unwrap(), baza(&u, &m2).unwrap());
        std::fs::create_dir_all(l1.join("P")).unwrap();
        std::fs::write(l1.join("P/CLAUDE.md"), "v1").unwrap();
        let s = synchronizuj(&u, &m1);
        assert!(s.dostepny && s.wyslane == 1, "{s:?}");
        let s = synchronizuj(&u, &m2);
        assert_eq!(s.pobrane, 1);
        assert_eq!(std::fs::read_to_string(l2.join("P/CLAUDE.md")).unwrap(), "v1");
        // zmiana na k2 -> NAS -> k1
        std::fs::write(l2.join("P/CLAUDE.md"), "v2").unwrap();
        synchronizuj(&u, &m2);
        synchronizuj(&u, &m1);
        assert_eq!(std::fs::read_to_string(l1.join("P/CLAUDE.md")).unwrap(), "v2");
        // obie strony zmienione -> konflikt: wersja z NAS-a zostaje, lokalna obok
        std::fs::write(l1.join("P/CLAUDE.md"), "z k1").unwrap();
        synchronizuj(&u, &m1);
        std::fs::write(l2.join("P/CLAUDE.md"), "z k2").unwrap();
        let s = synchronizuj(&u, &m2);
        assert_eq!(s.konflikty, vec!["P/CLAUDE.md"]);
        assert_eq!(std::fs::read_to_string(l2.join("P/CLAUDE.md")).unwrap(), "z k1");
        assert!(pliki_drzewa(&nas).iter().any(|f| oryginal_konfliktu(f.trim_start_matches("P/")).is_some()));
        // usunięcie na k1 -> na NAS-ie do kosza
        std::fs::remove_file(l1.join("P/CLAUDE.md")).unwrap();
        synchronizuj(&u, &m1);
        assert!(!nas.join("P/CLAUDE.md").exists());
        // NAS „niezamontowany” (pusty) - nic nie kasujemy lokalnie, zmiany czekają
        std::fs::remove_dir_all(&nas).unwrap();
        std::fs::create_dir_all(&nas).unwrap();
        std::fs::write(l2.join("P/TODO.md"), "nowe").unwrap();
        let s = synchronizuj(&u, &m2);
        assert!(!s.dostepny && s.oczekujace.contains(&"P/TODO.md".to_string()), "{s:?}");
        assert!(l2.join("P/CLAUDE.md").exists());
    }
}
