//! Pliki projektu dla drzewa i podglądu: lista katalogu (z regułami .gitignore), odczyt, zapis, zmiany (git diff)
//! oraz przypisanie zmienionych plików do sesji (kropki w kolorach sesji w drzewie).

use crate::jezyk::tr;
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Większych plików nie pokazujemy jako tekst (podgląd ma być lekki; i tak nikt ich tu nie edytuje).
const MAKS_TEKST: u64 = 2 * 1024 * 1024;

#[derive(Serialize, Debug, PartialEq)]
pub struct Wpis {
    pub nazwa: String,
    pub sciezka: String,
    pub katalog: bool,
    /// dowiązanie do bazy wiedzy (znaczek w drzewie plików)
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub baza: bool,
}

/// Jeden poziom katalogu: najpierw katalogi, potem pliki, alfabetycznie. Bez .git i plików z .gitignore.
pub fn lista(katalog: &Path) -> Result<Vec<Wpis>, String> {
    // ścieżki kanoniczne - takie same jak z gita (porównywane przy kropkach „kto zmienił”); dunce: na Windowsie
    // zwykłe C:\…, nie „\\?\C:\…” (tej formy nie rozumie reszta programu: łączenie z „/”, podgląd, linki z rozmowy)
    let katalog = dunce::canonicalize(katalog).map_err(|e| e.to_string())?;
    let mut wynik: Vec<Wpis> = ignore::WalkBuilder::new(&katalog)
        .max_depth(Some(1))
        .hidden(false) // .github, .env.example itp. są ważne w projektach
        .require_git(false)
        .filter_entry(|e| e.file_name() != ".git")
        .build()
        .filter_map(Result::ok)
        .filter(|e| e.depth() == 1)
        .map(|e| Wpis {
            nazwa: e.file_name().to_string_lossy().into_owned(),
            sciezka: e.path().to_string_lossy().into_owned(),
            katalog: e.file_type().is_some_and(|t| t.is_dir()),
            baza: false,
        })
        .collect();
    wynik.sort_by(|a, b| b.katalog.cmp(&a.katalog).then_with(|| a.nazwa.to_lowercase().cmp(&b.nazwa.to_lowercase())));
    Ok(wynik)
}

#[derive(Serialize, Debug)]
pub struct Plik {
    /// Treść, jeśli to tekst nie większy niż MAKS_TEKST.
    pub tekst: Option<String>,
    pub rozmiar: u64,
    pub binarny: bool,
    /// Czas modyfikacji (ms) - podgląd odświeża się, gdy się zmieni.
    pub zmieniony: u64,
}

pub fn czas(sciezka: &Path) -> u64 {
    std::fs::metadata(sciezka)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_millis() as u64)
}

pub fn czytaj(sciezka: &Path) -> Result<Plik, String> {
    let meta = std::fs::metadata(sciezka).map_err(|e| e.to_string())?;
    let rozmiar = meta.len();
    let zmieniony = czas(sciezka);
    if rozmiar > MAKS_TEKST {
        return Ok(Plik { tekst: None, rozmiar, binarny: false, zmieniony });
    }
    let bajty = std::fs::read(sciezka).map_err(|e| e.to_string())?;
    // binarny = zero w początku pliku albo nie-UTF-8
    let binarny = bajty.iter().take(8192).any(|&b| b == 0);
    let tekst = if binarny { None } else { String::from_utf8(bajty).ok() };
    Ok(Plik { binarny: tekst.is_none(), tekst, rozmiar, zmieniony })
}

pub fn zapisz(sciezka: &Path, tekst: &str) -> Result<u64, String> {
    std::fs::write(sciezka, tekst).map_err(|e| e.to_string())?;
    Ok(czas(sciezka))
}

/// Zmiana nazwy w tym samym katalogu; nie nadpisuje istniejącego pliku. Zwraca nową ścieżkę.
pub fn zmien_nazwe(sciezka: &Path, nowa: &str) -> Result<PathBuf, String> {
    let nowa = nowa.trim();
    if nowa.is_empty() || nowa.contains(['/', '\\']) || nowa == "." || nowa == ".." {
        return Err(tr("zła nazwa", "invalid name").into());
    }
    let cel = sciezka.with_file_name(nowa);
    if cel.exists() {
        return Err(format!("{}: {nowa}", tr("już istnieje", "already exists")));
    }
    std::fs::rename(sciezka, &cel).map_err(|e| e.to_string())?;
    Ok(cel)
}

/// Do kosza systemu (da się przywrócić), nie kasowanie na stałe.
pub fn do_kosza(sciezka: &Path) -> Result<(), String> {
    trash::delete(sciezka).map_err(|e| e.to_string())
}

fn git(katalog: &Path, argumenty: &[&str]) -> Option<std::process::Output> {
    crate::bez_okna(Command::new("git").arg("-C").arg(katalog).args(argumenty)).output().ok()
}

/// Korzeń repozytorium git, w którym leży `sciezka` (plik albo katalog).
pub fn korzen_repo(sciezka: &Path) -> Option<PathBuf> {
    let k = if sciezka.is_dir() { sciezka } else { sciezka.parent()? };
    let w = git(k, &["rev-parse", "--show-toplevel"])?;
    // git na Windowsie podaje „C:/Users/…” - kanonicznie, żeby pasowało do ścieżek z drzewa plików
    w.status.success().then(|| {
        let p = PathBuf::from(String::from_utf8_lossy(&w.stdout).trim());
        dunce::canonicalize(&p).unwrap_or(p)
    })
}

/// Zmiany pliku względem ostatniego commita (unified diff). Nowy plik (nieśledzony) = cały jako dodany.
pub fn zmiany(sciezka: &Path) -> Result<String, String> {
    let k = sciezka.parent().ok_or("?")?;
    korzen_repo(sciezka).ok_or_else(|| tr("plik nie jest w repozytorium git", "the file is not in a git repository").to_string())?;
    let plik = sciezka.to_string_lossy();
    let w = git(k, &["diff", "--no-color", "HEAD", "--", &plik]).ok_or("git?")?;
    let diff = String::from_utf8_lossy(&w.stdout).into_owned();
    if !diff.trim().is_empty() {
        return Ok(diff);
    }
    let sledzony = git(k, &["ls-files", "--error-unmatch", "--", &plik]).is_some_and(|w| w.status.success());
    if !sledzony {
        let w = git(k, &["diff", "--no-color", "--no-index", "--", "/dev/null", &plik]).ok_or("git?")?;
        return Ok(String::from_utf8_lossy(&w.stdout).into_owned());
    }
    Ok(String::new())
}

/// Zmienione pliki repozytorium (git status, z nieśledzonymi), bez usuniętych.
pub fn zmienione_w_repo(korzen: &Path) -> Vec<PathBuf> {
    let Some(w) = git(korzen, &["status", "--porcelain=v1", "-z", "--untracked-files=all"]) else { return vec![] };
    let tekst = String::from_utf8_lossy(&w.stdout);
    let mut wynik = vec![];
    let mut czesci = tekst.split('\0');
    while let Some(wpis) = czesci.next() {
        if wpis.len() < 4 {
            continue;
        }
        let (stan, sciezka) = wpis.split_at(3);
        if stan.starts_with('R') || stan.starts_with('C') {
            czesci.next(); // stara nazwa przy zmianie nazwy
        }
        if stan.contains('D') {
            continue;
        }
        // po składnikach - na Windowsie „src/a.rs” z gita staje się „src\a.rs”
        wynik.push(korzen.join(Path::new(sciezka).components().collect::<PathBuf>()));
    }
    wynik
}

/// Okres, w którym sesja pracowała (od, do; do = None - pracuje nadal).
pub type Okres = (SystemTime, Option<SystemTime>);

/// Zapas czasu: zapis pliku tuż przed/po wykryciu stanu „pracuje” też liczymy jako pracę tej sesji.
const ZAPAS: Duration = Duration::from_secs(3);

fn w_okresie(t: SystemTime, okresy: &[Okres], teraz: SystemTime) -> bool {
    okresy.iter().any(|(od, do_)| {
        let od = od.checked_sub(ZAPAS).unwrap_or(*od);
        let do_ = do_.unwrap_or(teraz) + ZAPAS;
        t >= od && t <= do_
    })
}

/// Kto zmienił plik: sesje, które pracowały w chwili jego ostatniej zmiany. Jedna = pewne; kilka naraz
/// w tym samym repo = niepewne (nie wiadomo która).
#[derive(Default, Clone, Debug)]
pub struct KtoZmienil {
    pub pewne: HashSet<String>,
    pub niepewne: HashSet<String>,
    /// Zgłoszone przez samego agenta (hook) - pewne także poza gitem.
    pub z_hooka: bool,
}

/// Dopisuje do `pamiec` autorów zmian plików z `zmienione` (pamięć zbiera historię - plik zmieniony najpierw
/// przez A, potem przez B ma obie sesje, choć czas modyfikacji pokazuje tylko ostatnią zmianę).
pub fn przypisz(pamiec: &mut HashMap<PathBuf, KtoZmienil>, zmienione: &[PathBuf], sesje: &[(String, Vec<Okres>)], teraz: SystemTime) {
    for plik in zmienione {
        let Ok(t) = std::fs::metadata(plik).and_then(|m| m.modified()) else { continue };
        let autorzy: Vec<&String> = sesje.iter().filter(|(_, o)| w_okresie(t, o, teraz)).map(|(id, _)| id).collect();
        if autorzy.is_empty() {
            continue;
        }
        let wpis = pamiec.entry(plik.clone()).or_default();
        if autorzy.len() == 1 {
            wpis.pewne.insert(autorzy[0].clone());
        } else {
            wpis.niepewne.extend(autorzy.into_iter().cloned());
        }
    }
}

#[cfg(test)]
mod testy {
    use super::*;

    fn katalog_testowy(nazwa: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("swarmdeck-pliki-{nazwa}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn lista_bez_gitignore_katalogi_najpierw() {
        let d = katalog_testowy("lista");
        assert!(Command::new("git").arg("-C").arg(&d).arg("init").arg("-q").status().unwrap().success());
        std::fs::write(d.join(".gitignore"), "target/\n*.log\n").unwrap();
        for k in ["src", "target", "Docs"] {
            std::fs::create_dir(d.join(k)).unwrap();
        }
        for p in ["b.rs", "a.md", "x.log", ".env.example"] {
            std::fs::write(d.join(p), "x").unwrap();
        }
        let nazwy: Vec<String> = lista(&d).unwrap().into_iter().map(|w| w.nazwa).collect();
        assert_eq!(nazwy, ["Docs", "src", ".env.example", ".gitignore", "a.md", "b.rs"]);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn zmiana_nazwy_bez_nadpisywania() {
        let d = katalog_testowy("nazwa");
        std::fs::write(d.join("a.txt"), "a").unwrap();
        std::fs::write(d.join("b.txt"), "b").unwrap();
        assert!(zmien_nazwe(&d.join("a.txt"), "b.txt").is_err(), "nie nadpisuje");
        assert!(zmien_nazwe(&d.join("a.txt"), "../x.txt").is_err(), "nie wychodzi z katalogu");
        let nowa = zmien_nazwe(&d.join("a.txt"), "c.txt").unwrap();
        assert_eq!(std::fs::read_to_string(nowa).unwrap(), "a");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn czytaj_tekst_binarny_i_zapisz() {
        let d = katalog_testowy("czytaj");
        std::fs::write(d.join("t.txt"), "zażółć").unwrap();
        std::fs::write(d.join("b.bin"), [0u8, 1, 2]).unwrap();
        assert_eq!(czytaj(&d.join("t.txt")).unwrap().tekst.as_deref(), Some("zażółć"));
        assert!(czytaj(&d.join("b.bin")).unwrap().binarny);
        assert!(zapisz(&d.join("t.txt"), "nowe").unwrap() > 0);
        assert_eq!(std::fs::read_to_string(d.join("t.txt")).unwrap(), "nowe");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn zmiany_i_zmienione_pliki_z_gita() {
        let d = katalog_testowy("git");
        let g = |a: &[&str]| assert!(Command::new("git").arg("-C").arg(&d).args(a).status().unwrap().success());
        g(&["init", "-q"]);
        g(&["config", "user.email", "t@t"]);
        g(&["config", "user.name", "t"]);
        std::fs::write(d.join("a.txt"), "jeden\n").unwrap();
        g(&["add", "."]);
        g(&["commit", "-qm", "start"]);
        std::fs::write(d.join("a.txt"), "dwa\n").unwrap();
        std::fs::write(d.join("nowy.txt"), "nowy\n").unwrap();
        let diff = zmiany(&d.join("a.txt")).unwrap();
        assert!(diff.contains("-jeden") && diff.contains("+dwa"), "{diff}");
        assert!(zmiany(&d.join("nowy.txt")).unwrap().contains("+nowy"));
        let korzen = korzen_repo(&d).unwrap();
        let mut z: Vec<String> = zmienione_w_repo(&korzen).iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect();
        z.sort();
        assert_eq!(z, ["a.txt", "nowy.txt"]);
        // ścieżki z gita = ścieżki z drzewa plików (kropki „kto zmienił”); na Windowsie bez „\\?\” (zgłoszenie #3)
        let drzewo: Vec<String> = lista(&d).unwrap().into_iter().map(|w| w.sciezka).collect();
        assert!(drzewo.iter().all(|s| !s.starts_with(r"\\?\")), "{drzewo:?}");
        for p in zmienione_w_repo(&korzen) {
            assert!(drzewo.contains(&p.to_string_lossy().into_owned()), "{p:?} nie ma w {drzewo:?}");
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn przypisanie_pewne_niepewne_i_historia() {
        let d = katalog_testowy("przypisz");
        let plik = d.join("a.txt");
        std::fs::write(&plik, "x").unwrap();
        let t = std::fs::metadata(&plik).unwrap().modified().unwrap();
        let teraz = t + Duration::from_secs(1);
        let godzine_temu = t - Duration::from_secs(3600);
        let mut pamiec = HashMap::new();
        // pracuje tylko A - pewne
        przypisz(&mut pamiec, &[plik.clone()], &[("A".into(), vec![(t, None)]), ("B".into(), vec![(godzine_temu, Some(godzine_temu))])], teraz);
        assert_eq!(pamiec[&plik].pewne, HashSet::from(["A".to_string()]));
        // później plik zmienia B (pracowało samo) - w pamięci obie sesje = konflikt
        przypisz(&mut pamiec, &[plik.clone()], &[("B".into(), vec![(t, Some(t))])], teraz);
        assert_eq!(pamiec[&plik].pewne.len(), 2);
        // dwie pracujące naraz - niepewne
        let mut p2 = HashMap::new();
        przypisz(&mut p2, &[plik.clone()], &[("A".into(), vec![(t, None)]), ("C".into(), vec![(t, None)])], teraz);
        assert!(p2[&plik].pewne.is_empty() && p2[&plik].niepewne.len() == 2);
        let _ = std::fs::remove_dir_all(&d);
    }
}
