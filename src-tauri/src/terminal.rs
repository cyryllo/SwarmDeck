//! Jeden terminal z procesem agenta: PTY (Linux) / ConPTY (Windows) przez portable-pty, kopia ekranu w vt100
//! (do rozpoznawania stanu - działa też dla sesji w tle, których nie ma na żadnym panelu) i rozpoznawanie stanu.
//! Bez zależności od Tauri, żeby dało się to testować samo.

use crate::jezyk::tr;
use crate::profil::Profil;
use crate::stan::{Rozpoznawanie, Stan, dolne};
use portable_pty::{Child, CommandBuilder, MasterPty, PtySize, native_pty_system};
use std::io::{Read, Write};
use std::num::NonZeroU16;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Instant, SystemTime};

fn nz(v: u16) -> NonZeroU16 {
    NonZeroU16::new(v).unwrap_or(NonZeroU16::MIN)
}

pub struct Terminal {
    pisarz: Mutex<Box<dyn Write + Send>>,
    master: Mutex<Box<dyn MasterPty + Send>>,
    proces: Mutex<Box<dyn Child + Send + Sync>>,
    ekran: Mutex<vt100::Parser>,
    rozp: Mutex<Rozpoznawanie>,
    pub katalog: PathBuf,
    wpisywane: Mutex<Wpisywane>,
    /// Okresy stanu „pracuje” (czas zegarowy - porównywany z czasem modyfikacji plików).
    okresy_pracy: Mutex<Vec<crate::pliki::Okres>>,
    /// Plik zdarzeń z hooków agenta i ile już przeczytano.
    zdarzenia: Mutex<Option<(PathBuf, u64)>>,
    /// Ostatni komunikat agenta (np. czego dotyczy prośba o zgodę) - do powiadomień i Pulpitu.
    komunikat: Mutex<Option<String>>,
    /// Sesja SSH albo terminal pomocniczy: katalog to tylko katalog startowy - bez gałęzi git i zmienionych plików.
    bez_plikow: std::sync::atomic::AtomicBool,
    /// Terminal pomocniczy (powłoka na dole widoku sesji) - nie jest sesją: bez Pulpitu i pytania przy zakończeniu.
    pomocniczy: std::sync::atomic::AtomicBool,
}

/// Co użytkownik wpisuje - żeby Pulpit pokazał ostatnie zadanie sesji („Dodaj kody rabatowe...”).
#[derive(Default)]
struct Wpisywane {
    bufor: String,
    ostatnie: String,
}

impl Wpisywane {
    fn dodaj(&mut self, dane: &str, zapamietaj: bool) {
        // wklejanie (bracketed paste) - znaczniki out, treść zostaje
        let dane = dane.replace("\x1b[200~", "").replace("\x1b[201~", "");
        if dane.starts_with('\x1b') {
            return; // strzałki, Esc i inne sekwencje klawiszy
        }
        for c in dane.chars() {
            match c {
                '\r' | '\n' => {
                    let t = self.bufor.trim();
                    if zapamietaj && !t.is_empty() {
                        self.ostatnie = t.to_string();
                    }
                    self.bufor.clear();
                }
                '\x7f' | '\x08' => {
                    self.bufor.pop();
                }
                '\x15' => self.bufor.clear(), // Ctrl+U
                c if !c.is_control() => self.bufor.push(c),
                _ => {}
            }
        }
    }
}

pub struct Uruchomienie<'a> {
    pub profil: &'a Profil,
    pub dodatkowe_argumenty: &'a [String],
    pub katalog: &'a Path,
    pub kolumny: u16,
    pub wiersze: u16,
    pub zmienne: &'a [(String, String)],
}

impl Terminal {
    /// Uruchamia proces w nowym PTY. `na_wyjscie` dostaje surowe bajty (dla xterm.js),
    /// `na_koniec` - kod wyjścia po zakończeniu procesu.
    pub fn uruchom(
        u: Uruchomienie,
        mut na_wyjscie: impl FnMut(&[u8]) + Send + 'static,
        na_koniec: impl FnOnce(Option<u32>) + Send + 'static,
    ) -> Result<Arc<Terminal>, String> {
        let reguly = u.profil.reguly()?;
        let rozmiar = PtySize { rows: u.wiersze.max(2), cols: u.kolumny.max(10), pixel_width: 0, pixel_height: 0 };
        let para = native_pty_system().openpty(rozmiar).map_err(|e| format!("{}: {e}", tr("nie da się otworzyć terminala", "cannot open a terminal")))?;

        let mut cmd = CommandBuilder::new(&u.profil.polecenie);
        cmd.args(&u.profil.argumenty);
        cmd.args(u.dodatkowe_argumenty);
        cmd.cwd(u.katalog);
        cmd.env("TERM", "xterm-256color");
        cmd.env("COLORTERM", "truecolor");
        // macOS: program z Findera nie ma LANG (Terminal.app ustawia go sam) - bez UTF-8 polskie litery w powłoce
        // i u agentów wychodzą jako „\303\263”
        if cfg!(target_os = "macos") && ["LANG", "LC_ALL", "LC_CTYPE"].iter().all(|k| std::env::var_os(k).is_none()) {
            cmd.env("LANG", "en_US.UTF-8");
        }
        // kopia do testów obok zainstalowanego programu (SWARMDECK_OSOBNO, ustawienia w osobnych katalogach XDG_*):
        // agenci w terminalach dostają zwykłe katalogi użytkownika, nie te testowe
        if std::env::var_os("SWARMDECK_OSOBNO").is_some() {
            for k in ["SWARMDECK_OSOBNO", "XDG_CONFIG_HOME", "XDG_CACHE_HOME", "XDG_DATA_HOME"] {
                cmd.env_remove(k);
            }
        }
        for (k, v) in u.zmienne {
            cmd.env(k, v);
        }
        let proces = para
            .slave
            .spawn_command(cmd)
            .map_err(|e| format!("{} „{}”: {e}", tr("nie da się uruchomić", "cannot start"), u.profil.polecenie))?;
        // Bez zamknięcia drugiej strony PTY czytanie nie dostałoby końca pliku po wyjściu procesu.
        drop(para.slave);

        let mut czytnik = para.master.try_clone_reader().map_err(|e| e.to_string())?;
        let pisarz = para.master.take_writer().map_err(|e| e.to_string())?;
        let t = Arc::new(Terminal {
            pisarz: Mutex::new(pisarz),
            master: Mutex::new(para.master),
            proces: Mutex::new(proces),
            ekran: Mutex::new(vt100::Parser::new(nz(rozmiar.rows), nz(rozmiar.cols), 0)),
            rozp: Mutex::new(Rozpoznawanie::nowe(reguly)),
            katalog: u.katalog.to_path_buf(),
            wpisywane: Mutex::new(Wpisywane::default()),
            okresy_pracy: Mutex::new(vec![]),
            zdarzenia: Mutex::new(None),
            komunikat: Mutex::new(None),
            bez_plikow: Default::default(),
            pomocniczy: Default::default(),
        });

        let tt = t.clone();
        std::thread::Builder::new()
            .name("pty-czytnik".into())
            .spawn(move || {
                let mut bufor = vec![0u8; 64 * 1024];
                loop {
                    match czytnik.read(&mut bufor) {
                        Ok(0) | Err(_) => break, // na Linuksie koniec procesu to często EIO
                        Ok(n) => {
                            let dane = &bufor[..n];
                            na_wyjscie(dane);
                            tt.ekran.lock().unwrap().process(dane);
                            tt.rozp.lock().unwrap().wyjscie(Instant::now());
                        }
                    }
                }
                let kod = tt.proces.lock().unwrap().wait().ok().map(|s| s.exit_code());
                na_koniec(kod);
            })
            .map_err(|e| e.to_string())?;
        Ok(t)
    }

    pub fn pisz(&self, dane: &[u8]) -> Result<(), String> {
        let czeka = {
            let mut r = self.rozp.lock().unwrap();
            r.wejscie(dane);
            r.stan() == Stan::Czeka
        };
        // Odpowiedź na pytanie agenta („1”, „y”) to nie nowe zadanie sesji.
        self.wpisywane.lock().unwrap().dodaj(&String::from_utf8_lossy(dane), !czeka);
        let mut p = self.pisarz.lock().unwrap();
        p.write_all(dane).and_then(|_| p.flush()).map_err(|e| e.to_string())
    }

    pub fn zmien_rozmiar(&self, kolumny: u16, wiersze: u16) -> Result<(), String> {
        let (kolumny, wiersze) = (kolumny.max(10), wiersze.max(2));
        self.ekran.lock().unwrap().set_size(nz(wiersze), nz(kolumny));
        self.master
            .lock()
            .unwrap()
            .resize(PtySize { rows: wiersze, cols: kolumny, pixel_width: 0, pixel_height: 0 })
            .map_err(|e| e.to_string())
    }

    /// Tekst widocznego ekranu (np. do kafelków Pulpitu i testów).
    pub fn tekst_ekranu(&self) -> String {
        self.ekran.lock().unwrap().screen().contents()
    }

    /// Ostatnie `n` niepustych wierszy ekranu (kafelek Pulpitu: ostatnie kroki / pytanie agenta).
    pub fn dolne_linie(&self, n: usize) -> Vec<String> {
        dolne(&self.tekst_ekranu(), n).lines().map(|l| l.trim_end().to_string()).collect()
    }

    /// Od teraz czytaj zdarzenia agenta z tego pliku (hooki).
    pub fn ustaw_bez_plikow(&self) {
        self.bez_plikow.store(true, std::sync::atomic::Ordering::Relaxed);
    }

    pub fn bez_plikow(&self) -> bool {
        self.bez_plikow.load(std::sync::atomic::Ordering::Relaxed)
    }

    pub fn ustaw_pomocniczy(&self) {
        self.pomocniczy.store(true, std::sync::atomic::Ordering::Relaxed);
        self.ustaw_bez_plikow();
    }

    pub fn pomocniczy(&self) -> bool {
        self.pomocniczy.load(std::sync::atomic::Ordering::Relaxed)
    }

    pub fn ustaw_plik_zdarzen(&self, plik: PathBuf) {
        *self.zdarzenia.lock().unwrap() = Some((plik, 0));
    }

    /// Nowe linie z pliku zdarzeń (każda = JSON jednego zdarzenia).
    pub fn nowe_zdarzenia(&self) -> Vec<serde_json::Value> {
        use std::io::{Read, Seek, SeekFrom};
        let mut z = self.zdarzenia.lock().unwrap();
        let Some((plik, przeczytane)) = z.as_mut() else { return vec![] };
        let Ok(mut f) = std::fs::File::open(&plik) else { return vec![] };
        let mut tekst = String::new();
        if f.seek(SeekFrom::Start(*przeczytane)).is_err() || f.read_to_string(&mut tekst).is_err() {
            return vec![];
        }
        // tylko pełne linie - ostatnia może być właśnie dopisywana
        let koniec = tekst.rfind('\n').map_or(0, |i| i + 1);
        *przeczytane += koniec as u64;
        tekst[..koniec].lines().filter_map(|l| serde_json::from_str(l).ok()).collect()
    }

    pub fn zdarzenie_agenta(&self, z: crate::stan::ZdarzenieAgenta) {
        self.rozp.lock().unwrap().zdarzenie(z, Instant::now());
    }

    /// Dokładne zadanie z hooka (tekst wysłanego polecenia) - zamiast odgadywania z klawiszy.
    pub fn ustaw_polecenie(&self, tekst: &str) {
        let t: String = tekst.trim().lines().next().unwrap_or("").chars().take(300).collect();
        if !t.is_empty() {
            self.wpisywane.lock().unwrap().ostatnie = t;
        }
    }

    pub fn ustaw_komunikat(&self, k: Option<String>) {
        *self.komunikat.lock().unwrap() = k;
    }

    pub fn komunikat(&self) -> Option<String> {
        self.komunikat.lock().unwrap().clone()
    }

    pub fn ostatnie_polecenie(&self) -> String {
        self.wpisywane.lock().unwrap().ostatnie.clone()
    }

    /// Ocena stanu; zwraca nowy stan, jeśli się zmienił.
    pub fn ocen(&self, teraz: Instant) -> Option<Stan> {
        let n = self.rozp.lock().unwrap().dolne_wiersze();
        let dol = dolne(&self.tekst_ekranu(), n);
        let zmiana = self.rozp.lock().unwrap().ocen(&dol, teraz);
        if let Some(stan) = zmiana {
            let mut okresy = self.okresy_pracy.lock().unwrap();
            let trwa = okresy.last().is_some_and(|(_, koniec)| koniec.is_none());
            if stan == Stan::Pracuje && !trwa {
                okresy.push((SystemTime::now(), None));
            } else if stan != Stan::Pracuje && trwa {
                okresy.last_mut().unwrap().1 = Some(SystemTime::now());
            }
        }
        zmiana
    }

    pub fn okresy_pracy(&self) -> Vec<crate::pliki::Okres> {
        self.okresy_pracy.lock().unwrap().clone()
    }

    pub fn stan(&self) -> Stan {
        self.rozp.lock().unwrap().stan()
    }

    pub fn widziana(&self) -> Option<Stan> {
        self.rozp.lock().unwrap().widziana()
    }

    pub fn zabij(&self) {
        let _ = self.proces.lock().unwrap().kill();
    }
}

#[cfg(all(test, unix))]
mod testy {
    use super::*;
    use crate::profil::wbudowane;
    use std::sync::mpsc;
    use std::time::Duration;

    fn udawany() -> Profil {
        wbudowane().into_iter().find(|p| p.id == "udawany").unwrap()
    }

    /// Czeka (do `limit`), aż ocena da stan `cel`; zwraca kolejne zmiany stanu po drodze.
    fn czekaj_na(t: &Terminal, cel: Stan, limit: Duration) -> Vec<Stan> {
        let start = Instant::now();
        let mut zmiany = vec![];
        while start.elapsed() < limit {
            if let Some(s) = t.ocen(Instant::now()) {
                zmiany.push(s);
            }
            if t.stan() == cel {
                return zmiany;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        panic!("nie doczekałem się stanu {cel:?}; zmiany: {zmiany:?}; ekran:\n{}", t.tekst_ekranu());
    }

    fn uruchom(arg: &[&str]) -> (Arc<Terminal>, mpsc::Receiver<Option<u32>>) {
        let profil = udawany();
        let arg: Vec<String> = arg.iter().map(|s| s.to_string()).collect();
        let (tx, rx) = mpsc::channel();
        let t = Terminal::uruchom(
            Uruchomienie { profil: &profil, dodatkowe_argumenty: &arg, katalog: Path::new("/tmp"), kolumny: 80, wiersze: 24, zmienne: &[] },
            |_| {},
            move |kod| {
                let _ = tx.send(kod);
            },
        )
        .unwrap();
        (t, rx)
    }

    #[test]
    fn udawany_agent_pytanie_zgoda_praca_gotowe() {
        let (t, _) = uruchom(&["Napisz testy", "pytanie"]);
        let s = Duration::from_secs(10);
        czekaj_na(&t, Stan::Pracuje, s);
        czekaj_na(&t, Stan::Czeka, s);
        assert!(t.tekst_ekranu().contains("Do you want to proceed?"));
        t.pisz(b"1\r").unwrap();
        czekaj_na(&t, Stan::Pracuje, s);
        czekaj_na(&t, Stan::Gotowe, s);
        assert!(t.tekst_ekranu().contains("Gotowe."));
        assert_eq!(t.widziana(), Some(Stan::Bezczynna));
        // nowe polecenie od użytkownika - znów praca, tym razem z pytaniem (scenariusz pętli)
        t.pisz(b"jeszcze raz\r").unwrap();
        czekaj_na(&t, Stan::Czeka, s);
        t.zabij();
    }

    /// Prawdziwe ssh do lokalnego serwera (jeśli działa): pytanie o klucz hosta i o hasło = czeka. Hasła nie wpisujemy.
    /// `cargo test ssh_na_zywo -- --ignored`
    #[test]
    #[ignore]
    fn ssh_na_zywo_pytanie_o_haslo_to_czeka() {
        let ssh = wbudowane().into_iter().find(|p| p.id == "ssh").unwrap();
        let polaczenie = crate::ssh::Polaczenie { host: "localhost".into(), ..Default::default() };
        let mut arg = vec!["-o", "UserKnownHostsFile=/dev/null", "-o", "StrictHostKeyChecking=ask", "-o", "PubkeyAuthentication=no", "-o", "PreferredAuthentications=password"]
            .into_iter().map(String::from).collect::<Vec<_>>();
        arg.extend(crate::ssh::argumenty(&polaczenie, None, None));
        let profil = crate::ssh::profil_zdalny(&ssh, None, arg);
        let t = Terminal::uruchom(
            Uruchomienie { profil: &profil, dodatkowe_argumenty: &[], katalog: Path::new("/tmp"), kolumny: 100, wiersze: 24, zmienne: &[] },
            |_| {},
            |_| {},
        )
        .unwrap();
        let s = Duration::from_secs(10);
        czekaj_na(&t, Stan::Czeka, s);
        assert!(t.tekst_ekranu().contains("(yes/no"), "{}", t.tekst_ekranu());
        t.pisz(b"yes\r").unwrap();
        // po odpowiedzi pytanie o klucz zostaje wyżej - czeka gaśnie, potem serwer pyta o hasło: znowu czeka
        std::thread::sleep(Duration::from_millis(300));
        czekaj_na(&t, Stan::Czeka, s);
        assert!(t.tekst_ekranu().to_lowercase().contains("password"), "{}", t.tekst_ekranu());
        eprintln!("ekran:\n{}", t.tekst_ekranu().trim_end());
        t.zabij();
    }

    #[test]
    fn bez_zadania_sesja_jest_bezczynna_a_koniec_procesu_jest_zglaszany() {
        let (t, koniec) = uruchom(&[]);
        std::thread::sleep(Duration::from_millis(1500));
        assert_eq!(t.ocen(Instant::now()), None);
        assert_eq!(t.stan(), Stan::Bezczynna);
        assert!(t.tekst_ekranu().contains("Udawany agent"));
        t.pisz(&[4]).unwrap(); // Ctrl+D = koniec wejścia -> skrypt kończy się
        let kod = koniec.recv_timeout(Duration::from_secs(5)).expect("brak zgłoszenia końca procesu");
        assert_eq!(kod, Some(0));
    }

    #[test]
    fn ostatnie_polecenie_z_klawiszy() {
        let mut w = Wpisywane::default();
        w.dodaj("Dodaj testx", true);
        w.dodaj("\x7f", true);
        w.dodaj("y\r", true);
        w.dodaj("\x1b[A", true); // strzałka w górę
        w.dodaj("\x1b[200~wklejone\nzadanie\x1b[201~", true);
        assert_eq!(w.ostatnie, "wklejone");
        w.dodaj("\r", true);
        assert_eq!(w.ostatnie, "zadanie");
        w.dodaj("   \r", true);
        assert_eq!(w.ostatnie, "zadanie", "puste linie się nie liczą");
        w.dodaj("1\r", false);
        assert_eq!(w.ostatnie, "zadanie", "odpowiedź na pytanie agenta się nie liczy");
        let mut v = Wpisywane::default();
        v.dodaj("Dodaj testx\x7fy\r", true);
        assert_eq!(v.ostatnie, "Dodaj testy");
    }

    #[test]
    fn zdarzenia_z_pliku_czytane_przyrostowo_bez_niedokonczonej_linii() {
        let (t, _) = uruchom(&[]);
        let plik = std::env::temp_dir().join(format!("swarmdeck-zdarzenia-{}.jsonl", std::process::id()));
        std::fs::write(&plik, "").unwrap();
        t.ustaw_plik_zdarzen(plik.clone());
        assert!(t.nowe_zdarzenia().is_empty());
        let dopisz = |s: &str| {
            use std::io::Write;
            std::fs::OpenOptions::new().append(true).open(&plik).unwrap().write_all(s.as_bytes()).unwrap();
        };
        dopisz("{\"hook_event_name\":\"UserPromptSubmit\",\"prompt\":\"a\"}\n{\"hook_event_name\":\"St");
        let z = t.nowe_zdarzenia();
        assert_eq!(z.len(), 1, "niedokończona linia czeka na resztę");
        assert_eq!(z[0]["prompt"], "a");
        dopisz("op\"}\n");
        assert_eq!(t.nowe_zdarzenia()[0]["hook_event_name"], "Stop");
        assert!(t.nowe_zdarzenia().is_empty());
        t.zabij();
        let _ = std::fs::remove_file(plik);
    }

    /// Test na PRAWDZIWYM Claude Code (zużywa limit - tylko za zgodą użytkownika, ręcznie):
    /// cargo test --workspace claude_na_zywo -- --ignored --nocapture
    /// Hooki przez --settings, prośba o zgodę na zapis -> czeka, „1” = zgoda, plik, koniec -> gotowe, wznowienie.
    #[test]
    #[ignore]
    fn claude_na_zywo() {
        use crate::stan::z_hooka;
        let claude = wbudowane().into_iter().find(|p| p.id == "claude").unwrap();
        let katalog = std::env::temp_dir().join(format!("swarmdeck-claude-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&katalog);
        std::fs::create_dir_all(&katalog).unwrap();
        let plik_zdarzen = katalog.with_extension("jsonl");
        std::fs::write(&plik_zdarzen, "").unwrap();
        let czat = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/debug/swarmdeck-czat");
        assert!(czat.exists(), "najpierw: cargo build -p swarmdeck-czat");
        let sesja = format!("5a3d0000-0000-4000-8000-{:012}", std::process::id());
        let start = |wznow: bool| {
            let mut arg = claude.argumenty_startu(Some(&sesja), wznow);
            arg.extend(["--settings".into(), crate::profil::ustawienia_hookow(&czat.to_string_lossy())]);
            // tylko w teście: zwykłe pytanie o zgodę (u użytkownika bywa włączony tryb auto, który nie pyta)
            arg.extend(["--permission-mode".into(), "default".into()]);
            let zm = vec![
                ("SWARMDECK_ZDARZENIA".to_string(), plik_zdarzen.to_string_lossy().into_owned()),
                ("PATH".to_string(), format!("{}/.local/bin:{}", std::env::var("HOME").unwrap(), std::env::var("PATH").unwrap())),
            ];
            let t = Terminal::uruchom(
                Uruchomienie { profil: &claude, dodatkowe_argumenty: &arg, katalog: &katalog, kolumny: 120, wiersze: 40, zmienne: &zm },
                |_| {},
                |_| {},
            )
            .unwrap();
            t.ustaw_plik_zdarzen(plik_zdarzen.clone());
            t
        };
        let zdarzenia = std::sync::Mutex::new(Vec::<String>::new());
        // ocena jak w programie: zdarzenia z hooków + ekran
        let czekaj = |t: &Terminal, warunek: &dyn Fn(&Terminal, &[String]) -> bool, opis: &str| {
            let poczatek = Instant::now();
            while poczatek.elapsed() < Duration::from_secs(120) {
                for z in t.nowe_zdarzenia() {
                    if let Some(zd) = z_hooka(&z) {
                        t.zdarzenie_agenta(zd);
                    }
                    let nazwa = z["hook_event_name"].as_str().unwrap_or("?").to_string();
                    let szczegol = z["tool_name"].as_str().or(z["source"].as_str()).unwrap_or("");
                    eprintln!("  zdarzenie: {nazwa} {szczegol}");
                    zdarzenia.lock().unwrap().push(nazwa);
                }
                if let Some(s) = t.ocen(Instant::now()) {
                    eprintln!("  stan: {s:?}");
                }
                if warunek(t, &zdarzenia.lock().unwrap()) {
                    eprintln!("OK: {opis}");
                    return;
                }
                std::thread::sleep(Duration::from_millis(200));
            }
            panic!("nie doczekałem się: {opis}\nzdarzenia: {:?}\nekran:\n{}", zdarzenia.lock().unwrap(), t.tekst_ekranu());
        };
        let t = start(false);
        // pierwszy start w nowym katalogu: Claude pyta, czy ufamy katalogowi - zgoda (to też stan „czeka”)
        czekaj(&t, &|t, z| z.iter().any(|e| e == "SessionStart") || t.tekst_ekranu().to_lowercase().contains("trust"), "start sesji");
        if t.tekst_ekranu().to_lowercase().contains("trust") {
            czekaj(&t, &|t, _| t.stan() == Stan::Czeka, "pytanie o zaufanie do katalogu = czeka");
            // „Yes, I trust this folder” (domyślnie zaznaczone jest „No, exit”); okno przyjmuje klawisze chwilę po narysowaniu
            std::thread::sleep(Duration::from_millis(1500));
            t.pisz(b"\x1b[B").unwrap();
            czekaj(&t, &|t, _| t.tekst_ekranu().contains("❯ Yes"), "zaznaczone „Yes, I trust this folder”");
            t.pisz(b"\r").unwrap();
        }
        czekaj(&t, &|_, z| z.iter().any(|e| e == "SessionStart"), "SessionStart z hooka (hooki z --settings działają)");
        std::thread::sleep(Duration::from_secs(2));
        t.pisz("Create a file named a.txt containing the word hello. Use the Write tool. Do nothing else.".as_bytes()).unwrap();
        std::thread::sleep(Duration::from_millis(500));
        t.pisz(b"\r").unwrap();
        czekaj(&t, &|_, z| z.iter().any(|e| e == "UserPromptSubmit"), "UserPromptSubmit");
        assert_eq!(t.ostatnie_polecenie().is_empty(), false);
        czekaj(&t, &|t, _| t.stan() == Stan::Czeka, "prośba o zgodę na zapis = czeka");
        eprintln!("ekran przy prośbie o zgodę:\n{}", crate::stan::dolne(&t.tekst_ekranu(), 12));
        t.pisz(claude.zgoda.as_deref().unwrap().as_bytes()).unwrap(); // „Zezwól” z Pulpitu
        czekaj(&t, &|_, z| z.iter().any(|e| e == "PostToolUse"), "PostToolUse po zgodzie");
        czekaj(&t, &|t, _| t.stan() == Stan::Gotowe, "koniec odpowiedzi = gotowe");
        assert!(zdarzenia.lock().unwrap().iter().any(|e| e == "Stop"), "Stop z hooka");
        assert_eq!(std::fs::read_to_string(katalog.join("a.txt")).unwrap_or_default().trim(), "hello");
        t.zabij();
        std::thread::sleep(Duration::from_secs(1));
        // wznowienie po restarcie programu: --resume <ta sama rozmowa>
        zdarzenia.lock().unwrap().clear();
        let t = start(true);
        czekaj(&t, &|_, z| z.iter().any(|e| e == "SessionStart"), "SessionStart po wznowieniu");
        std::thread::sleep(Duration::from_secs(3));
        let ekran = t.tekst_ekranu();
        eprintln!("ekran po wznowieniu:\n{}", crate::stan::dolne(&ekran, 15));
        assert!(ekran.contains("a.txt"), "wznowiona rozmowa powinna pokazać wcześniejszą wymianę");
        t.zabij();
        let _ = std::fs::remove_dir_all(&katalog);
        let _ = std::fs::remove_file(&plik_zdarzen);
    }

    #[test]
    fn zmiana_rozmiaru_dociera_do_procesu() {
        let profil = Profil { argumenty: vec!["-c".into(), "sleep 0.5; stty size; sleep 1".into()], ..udawany() };
        let t = Terminal::uruchom(
            Uruchomienie { profil: &profil, dodatkowe_argumenty: &[], katalog: Path::new("/tmp"), kolumny: 80, wiersze: 24, zmienne: &[] },
            |_| {},
            |_| {},
        )
        .unwrap();
        t.zmien_rozmiar(132, 40).unwrap();
        std::thread::sleep(Duration::from_millis(1000));
        assert!(t.tekst_ekranu().contains("40 132"), "ekran: {}", t.tekst_ekranu());
    }
}
