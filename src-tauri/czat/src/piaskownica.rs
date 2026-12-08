//! Polecenia modelu w piaskownicy bubblewrap (bwrap) - te same zasady co w LamaDecku:
//! cały system tylko do odczytu, /home, /tmp, /run itp. zasłonięte (puste), widoczne z powrotem tylko narzędzia
//! z domu (do odczytu) i katalog roboczy (do zapisu); sieć tylko przy włączonym „Internecie”; czyste środowisko.
//! /run zasłonięty całkiem: „tylko do odczytu” nie blokuje łączenia z gniazdami, a tam jest DBus sesji
//! (przez który da się uruchomić program poza piaskownicą), ssh-agent, pipewire.
//! Bez bwrap narzędzia nie ma - poleceń bez piaskownicy NIE uruchamiamy nigdy.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// Testy i budowanie mieszczą się zwykle w minucie; serwer (npm run dev) nie skończy się nigdy.
pub const LIMIT: Duration = Duration::from_secs(120);
const MAKS_WYJSCIA: usize = 4 * 1024 * 1024;

/// Katalogi z domu widoczne w piaskownicy (tylko do odczytu) - programy instalowane „dla użytkownika”.
const NARZEDZIA_DOMOWE: &[&str] = &[
    ".local/bin", ".local/lib", ".local/share/uv", ".local/share/pnpm", ".nvm", ".volta", ".bun", ".deno",
    ".cargo/bin", ".rustup", "go/bin", ".dotnet", ".gitconfig", ".config/git",
];

pub struct Wynik {
    pub kod: Option<i32>,
    pub wyjscie: String,
    pub czas: Duration,
    pub limit: bool,
    pub przerwano: bool,
}

fn dom() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/"))
}

/// Powód, dla którego konsoli nie ma (None = działa). Sprawdza bwrap próbnym uruchomieniem.
pub fn niedostepna() -> Option<String> {
    if !cfg!(target_os = "linux") {
        return Some("sandbox (bubblewrap) is available only on Linux".into());
    }
    let ok = Command::new("bwrap")
        .args(["--ro-bind", "/", "/", "--dev", "/dev", "--proc", "/proc", "--unshare-all", "--die-with-parent", "true"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success());
    (!ok).then(|| "bubblewrap (bwrap) is not installed or doesn't work".into())
}

fn sciezka_programow(dom: &Path) -> String {
    let mut s: Vec<String> = [".local/bin", ".cargo/bin", "go/bin", ".bun/bin", ".deno/bin", ".volta/bin", ".local/share/pnpm"]
        .iter()
        .map(|w| dom.join(w))
        .filter(|p| p.is_dir())
        .map(|p| p.to_string_lossy().into_owned())
        .collect();
    // nvm nie ma stałego katalogu z programami - najnowsza zainstalowana wersja Node
    if let Ok(wersje) = std::fs::read_dir(dom.join(".nvm/versions/node")) {
        let mut v: Vec<PathBuf> = wersje.filter_map(Result::ok).map(|e| e.path().join("bin")).filter(|p| p.is_dir()).collect();
        v.sort();
        if let Some(n) = v.last() {
            s.insert(0, n.to_string_lossy().into_owned());
        }
    }
    s.extend(["/usr/local/sbin", "/usr/local/bin", "/usr/sbin", "/usr/bin", "/sbin", "/bin"].map(String::from));
    s.join(":")
}

pub fn argumenty(katalog: &Path, siec: bool) -> Vec<String> {
    let dom = dom();
    let d = dom.to_string_lossy().into_owned();
    let mut a: Vec<String> = ["--ro-bind", "/", "/", "--dev", "/dev", "--tmpfs", "/dev/shm", "--proc", "/proc"].map(String::from).to_vec();
    let mut zasloniete = vec!["/tmp", "/var/tmp", "/run", "/home", "/media", "/mnt", "/srv", "/root"];
    if !zasloniete.iter().any(|z| d == *z || d.starts_with(&format!("{z}/"))) {
        zasloniete.push(&d); // dom poza /home (np. /var/home na Fedorze Silverblue)
    }
    for z in zasloniete {
        if Path::new(z).is_dir() {
            a.extend(["--tmpfs".into(), z.into()]);
        }
    }
    a.extend(["--dir".into(), d.clone()]);
    if siec {
        // /etc/resolv.conf bywa dowiązaniem do /run - bez tego nie działałyby nazwy (npm install, pip install)
        for r in ["/run/systemd/resolve", "/run/NetworkManager", "/run/resolvconf"] {
            a.extend(["--ro-bind-try".into(), r.into(), r.into()]);
        }
    }
    for w in NARZEDZIA_DOMOWE {
        let p = dom.join(w).to_string_lossy().into_owned();
        a.extend(["--ro-bind-try".into(), p.clone(), p]);
    }
    let k = katalog.to_string_lossy().into_owned();
    a.extend(["--bind".into(), k.clone(), k.clone(), "--chdir".into(), k]);
    a.extend(["--unshare-all", "--die-with-parent", "--new-session", "--clearenv"].map(String::from));
    if siec {
        a.push("--share-net".into());
    }
    let srodowisko = [
        ("PATH", sciezka_programow(&dom)),
        ("HOME", d.clone()),
        ("USER", std::env::var("USER").unwrap_or_default()),
        ("LANG", std::env::var("LANG").unwrap_or_else(|_| "C.UTF-8".into())),
        ("TERM", "dumb".into()),
        ("NO_COLOR", "1".into()),
        ("CI", "1".into()),
        ("PAGER", "cat".into()),
        ("GIT_PAGER", "cat".into()),
    ];
    for (k, v) in srodowisko {
        a.extend(["--setenv".into(), k.into(), v]);
    }
    a
}

/// Uruchamia polecenie w piaskownicy; stdout i stderr razem (jak w terminalu), limit czasu, przerwanie Ctrl+C.
pub fn uruchom(katalog: &Path, polecenie: &str, siec: bool, przerwij: &AtomicBool) -> Result<Wynik, String> {
    if let Some(powod) = niedostepna() {
        return Err(powod);
    }
    let powloka = if Path::new("/bin/bash").exists() { "/bin/bash" } else { "/bin/sh" };
    let start = Instant::now();
    let mut proces = Command::new("bwrap")
        .args(argumenty(katalog, siec))
        .args([powloka, "-c", &format!("exec 2>&1\n{polecenie}")])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| e.to_string())?;
    let mut wyjscie = proces.stdout.take().unwrap();
    let czytnik = std::thread::spawn(move || {
        let mut bufor = Vec::new();
        let mut kawalek = [0u8; 8192];
        while let Ok(n) = wyjscie.read(&mut kawalek) {
            if n == 0 {
                break;
            }
            if bufor.len() < MAKS_WYJSCIA {
                bufor.extend_from_slice(&kawalek[..n]);
            }
        }
        bufor
    });
    let (mut limit, mut przerwano) = (false, false);
    let kod = loop {
        if let Some(s) = proces.try_wait().map_err(|e| e.to_string())? {
            break s.code();
        }
        if start.elapsed() > LIMIT || przerwij.load(Ordering::SeqCst) {
            limit = start.elapsed() > LIMIT;
            przerwano = !limit;
            let _ = proces.kill(); // --die-with-parent: procesy w piaskownicy giną razem z bwrap
            break proces.wait().ok().and_then(|s| s.code());
        }
        std::thread::sleep(Duration::from_millis(100));
    };
    let bajty = czytnik.join().unwrap_or_default();
    Ok(Wynik { kod, wyjscie: bez_ansi(&String::from_utf8_lossy(&bajty)), czas: start.elapsed(), limit, przerwano })
}

fn bez_ansi(t: &str) -> String {
    let mut w = String::with_capacity(t.len());
    let mut znaki = t.chars().peekable();
    while let Some(c) = znaki.next() {
        if c == '\x1b' {
            // CSI: ESC [ ... litera; OSC: ESC ] ... BEL
            match znaki.peek() {
                Some('[') => {
                    znaki.next();
                    for z in znaki.by_ref() {
                        if z.is_ascii_alphabetic() || z == '@' || z == '~' {
                            break;
                        }
                    }
                }
                Some(']') => {
                    for z in znaki.by_ref() {
                        if z == '\x07' {
                            break;
                        }
                    }
                }
                _ => {}
            }
        } else if c != '\r' {
            w.push(c);
        }
    }
    w
}

#[cfg(all(test, target_os = "linux"))]
mod testy {
    use super::*;

    #[test]
    fn piaskownica_zapis_tylko_w_katalogu_dom_ukryty_bez_sieci() {
        if niedostepna().is_some() {
            eprintln!("bwrap niedostępny - test pominięty");
            return;
        }
        let k = std::env::current_dir().unwrap().join("target").join(format!("piaskownica-test-{}", std::process::id()));
        std::fs::create_dir_all(&k).unwrap();
        let nie = AtomicBool::new(false);
        let w = uruchom(&k, "echo ok > plik.txt && cat plik.txt && echo blad >&2", false, &nie).unwrap();
        assert_eq!(w.kod, Some(0));
        assert!(w.wyjscie.contains("ok") && w.wyjscie.contains("blad"), "{}", w.wyjscie);
        // poza katalogiem roboczym nie da się pisać, a dom jest pusty
        let w = uruchom(&k, "touch /usr/zakazany 2>/dev/null; echo kod=$?; ls -A ~/.ssh 2>/dev/null | wc -l", false, &nie).unwrap();
        assert!(w.wyjscie.contains("kod=1"), "{}", w.wyjscie);
        assert!(w.wyjscie.trim().ends_with('0'), "dom powinien być ukryty: {}", w.wyjscie);
        // bez sieci
        let w = uruchom(&k, "getent hosts example.com >/dev/null && echo SIEC || echo BRAK", false, &nie).unwrap();
        assert!(w.wyjscie.contains("BRAK"), "{}", w.wyjscie);
        let _ = std::fs::remove_dir_all(&k);
    }

    #[test]
    fn kolory_ansi_usuwane() {
        assert_eq!(bez_ansi("\x1b[31mczerwony\x1b[0m\r\n\x1b]0;tytuł\x07ok"), "czerwony\nok");
    }
}
