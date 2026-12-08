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

    #[allow(dead_code)] // używane w testach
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
