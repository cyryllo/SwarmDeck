//! Połączenia: zapisane (ssh.json - SSH oraz RDP / VNC otwierane w programie systemu), hosty z ~/.ssh/config
//! (tylko odczyt), import z CSV Remote Desktop Managera i polecenie `ssh` dla terminala panelu.
//! Haseł NIE zapisujemy (decyzja użytkownika - trzyma je w Bitwardenie): o hasło pyta serwer w terminalu panelu,
//! a sesja pokazuje wtedy stan „czeka” (wzorce niżej).

use crate::profil::Profil;
use serde::{Deserialize, Serialize};
use std::path::Path;

/// Zapisane połączenie. Puste pola = domyślne ssh (port 22, użytkownik lokalny albo z ~/.ssh/config).
#[derive(Clone, Default, Serialize, Deserialize, Debug, PartialEq)]
#[serde(default)]
pub struct Polaczenie {
    pub id: String,
    pub nazwa: String,
    /// Adres, IP albo nazwa hosta z ~/.ssh/config (wtedy ssh dołoży resztę ustawień z configu).
    pub host: String,
    pub port: String,
    pub uzytkownik: String,
    /// Plik klucza (opcjonalnie), np. ~/.ssh/id_ed25519.
    pub klucz: String,
    /// „ssh” (puste = ssh - zapisy sprzed RDP), „rdp” albo „vnc”. RDP / VNC nie otwierają się w panelu.
    pub rodzaj: String,
    /// Grupa jak katalog w Remote Desktop Managerze, zagnieżdżona przez „\” („Serwery Linux\Testowe”); puste = bez grupy.
    pub grupa: String,
}

impl Polaczenie {
    pub fn rodzaj(&self) -> &str {
        match self.rodzaj.as_str() {
            "rdp" => "rdp",
            "vnc" => "vnc",
            _ => "ssh",
        }
    }
}

/// Połączenie z pliku CSV do importu (podgląd - zapisuje dopiero interfejs, po wyborze użytkownika).
#[derive(Clone, Serialize, Debug, PartialEq)]
pub struct Importowane {
    pub nazwa: String,
    pub rodzaj: String,
    pub grupa: String,
    pub host: String,
    pub port: String,
    pub uzytkownik: String,
    /// w pliku było hasło - NIE importujemy go, tylko ostrzegamy
    pub haslo: bool,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct PodgladImportu {
    pub polaczenia: Vec<Importowane>,
    /// wiersze innych rodzajów (strony WWW, dane logowania...) albo bez adresu
    pub pominiete: usize,
}

/// Wiersze CSV (RFC 4180: przecinek, pola w cudzysłowie z "" w środku i z nowymi liniami).
pub fn wiersze_csv(tekst: &str) -> Vec<Vec<String>> {
    let tekst = tekst.trim_start_matches('\u{feff}');
    let (mut wiersze, mut wiersz, mut pole) = (vec![], vec![], String::new());
    let mut znaki = tekst.chars().peekable();
    let mut w_cudzyslowie = false;
    while let Some(z) = znaki.next() {
        match (z, w_cudzyslowie) {
            ('"', true) if znaki.peek() == Some(&'"') => {
                znaki.next();
                pole.push('"');
            }
            ('"', true) => w_cudzyslowie = false,
            ('"', false) if pole.is_empty() => w_cudzyslowie = true,
            (',', false) => wiersz.push(std::mem::take(&mut pole)),
            ('\r', false) => {}
            ('\n', false) => {
                wiersz.push(std::mem::take(&mut pole));
                wiersze.push(std::mem::take(&mut wiersz));
            }
            (z, _) => pole.push(z),
        }
    }
    if !pole.is_empty() || !wiersz.is_empty() {
        wiersz.push(pole);
        wiersze.push(wiersz);
    }
    wiersze.retain(|w| w.iter().any(|p| !p.trim().is_empty()));
    wiersze
}

/// Rodzaj połączenia z kolumny ConnectionType RDM - nazwy są w języku programu („Powłoka SSH” / „SSH Shell”,
/// „RDP (Pulpit zdalny firmy Microsoft)” / „RDP (Microsoft Remote Desktop)”, „Katalog” / „Folder”).
fn rodzaj_rdm(typ: &str) -> Option<&'static str> {
    let t = typ.to_lowercase();
    if t.contains("ssh") {
        Some("ssh")
    } else if t.starts_with("rdp") || t.contains("remote desktop") || t.contains("pulpit zdalny") {
        Some("rdp")
    } else if t.contains("vnc") {
        Some("vnc")
    } else {
        None
    }
}

/// Podgląd importu z CSV Remote Desktop Managera (Eksportuj -> CSV). Katalogi (grupy) nie są osobnymi wpisami -
/// grupa połączenia to jego kolumna Group. Hasła nie są przenoszone.
pub fn z_csv_rdm(tekst: &str) -> Result<PodgladImportu, String> {
    let mut wiersze = wiersze_csv(tekst).into_iter();
    let naglowek = wiersze.next().ok_or("pusty plik")?;
    let kolumna = |n: &str| naglowek.iter().position(|k| k.trim().eq_ignore_ascii_case(n));
    let (Some(k_typ), Some(k_nazwa), Some(k_host)) = (kolumna("ConnectionType"), kolumna("Name"), kolumna("Host")) else {
        return Err("to nie jest eksport CSV z Remote Desktop Managera (brak kolumn ConnectionType, Name, Host)".into());
    };
    let (k_grupa, k_port, k_uzytkownik, k_haslo) = (kolumna("Group"), kolumna("Port"), kolumna("CredentialUserName"), kolumna("CredentialPassword"));
    let mut wynik = PodgladImportu { polaczenia: vec![], pominiete: 0 };
    for w in wiersze {
        let pole = |k: Option<usize>| k.and_then(|k| w.get(k)).map(|p| p.trim().to_string()).unwrap_or_default();
        let typ = pole(Some(k_typ));
        let host = pole(Some(k_host));
        let Some(rodzaj) = rodzaj_rdm(&typ).filter(|_| !host.is_empty()) else {
            // katalog to tylko grupa - nie liczymy go jako pominięte połączenie
            if !["katalog", "folder", "group", "grupa"].contains(&typ.to_lowercase().as_str()) {
                wynik.pominiete += 1;
            }
            continue;
        };
        let nazwa = pole(Some(k_nazwa));
        wynik.polaczenia.push(Importowane {
            nazwa: if nazwa.is_empty() { host.clone() } else { nazwa },
            rodzaj: rodzaj.into(),
            grupa: pole(k_grupa).split(['\\', '/']).map(str::trim).filter(|c| !c.is_empty()).collect::<Vec<_>>().join("\\"),
            host,
            port: pole(k_port),
            uzytkownik: pole(k_uzytkownik),
            haslo: !pole(k_haslo).is_empty(),
        });
    }
    Ok(wynik)
}

/// Program pulpitu zdalnego i jego argumenty dla połączenia RDP / VNC. `znajdz` - pełna ścieżka programu z PATH.
/// Linux: KRDC, Remmina, xfreerdp / vncviewer; Windows: mstsc (RDP) i vncviewer. None = brak programu.
pub fn polecenie_pulpitu(p: &Polaczenie, windows: bool, znajdz: impl Fn(&str) -> Option<std::path::PathBuf>) -> Option<(std::path::PathBuf, Vec<String>)> {
    let (host, port, uzytkownik) = (p.host.trim(), p.port.trim(), p.uzytkownik.trim());
    let z_portem = if port.is_empty() { host.to_string() } else { format!("{host}:{port}") };
    let adres_url = |schemat: &str| {
        let kto = if uzytkownik.is_empty() || schemat == "vnc" { String::new() } else { format!("{uzytkownik}@") };
        format!("{schemat}://{kto}{z_portem}")
    };
    // vncviewer (TigerVNC): „host::port” = numer portu, „host:N” = numer ekranu
    let vncviewer = || if port.is_empty() { host.to_string() } else { format!("{host}::{port}") };
    let kandydaci: Vec<(&str, Vec<String>)> = match (p.rodzaj(), windows) {
        ("rdp", true) => vec![("mstsc", vec![format!("/v:{z_portem}")])],
        ("vnc", true) => vec![("vncviewer", vec![vncviewer()])],
        ("rdp", false) => {
            let mut xfree = vec![format!("/v:{z_portem}")];
            if !uzytkownik.is_empty() {
                xfree.push(format!("/u:{uzytkownik}"));
            }
            vec![("krdc", vec![adres_url("rdp")]), ("remmina", vec!["-c".into(), adres_url("rdp")]), ("xfreerdp3", xfree.clone()), ("xfreerdp", xfree)]
        }
        ("vnc", false) => vec![("krdc", vec![adres_url("vnc")]), ("remmina", vec!["-c".into(), adres_url("vnc")]), ("vncviewer", vec![vncviewer()])],
        _ => vec![],
    };
    kandydaci.into_iter().find_map(|(program, argumenty)| znajdz(program).map(|sciezka| (sciezka, argumenty)))
}

/// macOS: RDP / VNC przez `open` - VNC wbudowanym „Udostępnianiem ekranu” (vnc://), RDP plikiem .rdp, który system
/// otwiera w aplikacji Microsoftu (Windows App, dawniej Microsoft Remote Desktop - z App Store). Plik .rdp zamiast
/// adresu rdp://, bo skojarzenie plików .rdp jest pewne we wszystkich wersjach tej aplikacji.
/// Zwraca argumenty dla `open` i treść pliku .rdp (gdy RDP - zapisuje go wołający).
pub fn pulpit_mac(p: &Polaczenie) -> Option<(Vec<String>, Option<String>)> {
    let (host, port, uzytkownik) = (p.host.trim(), p.port.trim(), p.uzytkownik.trim());
    let z_portem = if port.is_empty() { host.to_string() } else { format!("{host}:{port}") };
    match p.rodzaj() {
        "vnc" => {
            let kto = if uzytkownik.is_empty() { String::new() } else { format!("{uzytkownik}@") };
            Some((vec![format!("vnc://{kto}{z_portem}")], None))
        }
        "rdp" => {
            let mut plik = format!("full address:s:{z_portem}\r\n");
            if !uzytkownik.is_empty() {
                plik.push_str(&format!("username:s:{uzytkownik}\r\n"));
            }
            Some((vec![], Some(plik)))
        }
        _ => None,
    }
}

/// Host z ~/.ssh/config: połączenie przez alias + adres (HostName) do pokazania.
#[derive(Clone, Serialize, Debug, PartialEq)]
pub struct HostConfigu {
    pub polaczenie: Polaczenie,
    pub adres: String,
}

/// Co uruchomić po połączeniu (z „Nowej sesji”).
#[derive(Clone, Default, Deserialize, Debug)]
#[serde(default)]
pub struct SesjaSsh {
    /// Id zapisanego połączenia albo „config:<alias>”.
    pub polaczenie: String,
    /// Katalog na serwerze (opcjonalnie).
    pub katalog: String,
    /// Agent uruchamiany na serwerze (id profilu) - jego wzorce rozpoznają stan.
    pub agent: Option<String>,
    /// Własne polecenie na serwerze (gdy nie agent).
    pub polecenie: String,
}

/// Pytania ssh, przy których sesja czeka na człowieka. Zakotwiczone na końcu ekranu (`\z`): po wpisaniu hasła
/// pytanie zostaje wyżej na ekranie, a „czeka” ma zgasnąć.
pub fn wzorce_czeka() -> Vec<String> {
    vec![
        r"(?i)(password|passphrase for key [^\n]*|password for [^\n]*|verification code|one-time password)\s*:\s*\z".into(),
        r"(?i)\(yes/no(/\[fingerprint\])?\)\?\s*\z".into(),
    ]
}

pub fn wczytaj(plik: &Path) -> Vec<Polaczenie> {
    std::fs::read_to_string(plik).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

/// Hosty z ~/.ssh/config (bez wzorców z * ? !). Bloki `Match` pomijamy.
pub fn z_configu(tekst: &str) -> Vec<HostConfigu> {
    let mut wynik: Vec<HostConfigu> = vec![];
    // indeksy hostów bieżącego bloku `Host` (jedna linia może nazwać kilka)
    let mut biezace: Vec<usize> = vec![];
    for linia in tekst.lines() {
        let linia = linia.trim();
        if linia.is_empty() || linia.starts_with('#') {
            continue;
        }
        let (klucz, wartosc) = match linia.split_once(|c: char| c.is_whitespace() || c == '=') {
            Some((k, v)) => (k.to_ascii_lowercase(), v.trim_start_matches(|c: char| c.is_whitespace() || c == '=').trim().trim_matches('"')),
            None => continue,
        };
        match klucz.as_str() {
            "host" => {
                biezace.clear();
                for alias in wartosc.split_whitespace() {
                    if alias.contains(['*', '?', '!']) || wynik.iter().any(|h| h.polaczenie.host == alias) {
                        continue;
                    }
                    biezace.push(wynik.len());
                    wynik.push(HostConfigu {
                        polaczenie: Polaczenie { id: format!("config:{alias}"), nazwa: alias.into(), host: alias.into(), ..Default::default() },
                        adres: alias.into(),
                    });
                }
            }
            "match" => biezace.clear(),
            _ => {
                for &i in &biezace {
                    let h = &mut wynik[i];
                    // jak ssh: pierwsza wartość wygrywa
                    match klucz.as_str() {
                        "hostname" if h.adres == h.polaczenie.host => h.adres = wartosc.into(),
                        "user" if h.polaczenie.uzytkownik.is_empty() => h.polaczenie.uzytkownik = wartosc.into(),
                        "port" if h.polaczenie.port.is_empty() => h.polaczenie.port = wartosc.into(),
                        "identityfile" if h.polaczenie.klucz.is_empty() => h.polaczenie.klucz = wartosc.into(),
                        _ => {}
                    }
                }
            }
        }
    }
    wynik
}

/// Tekst w pojedynczym cudzysłowie dla powłoki na serwerze.
fn cytuj(s: &str) -> String {
    format!("'{}'", s.replace('\'', r"'\''"))
}

/// Polecenie agenta z argumentami jako jedna linia dla powłoki na serwerze (argumenty ze spacjami w cudzysłowie).
pub fn linia_polecenia(polecenie: &str, argumenty: &[String]) -> String {
    let zwykly = |a: &str| !a.is_empty() && a.chars().all(|c| c.is_ascii_alphanumeric() || "-_./=:,@+%".contains(c));
    std::iter::once(polecenie.to_string()).chain(argumenty.iter().map(|a| if zwykly(a) { a.clone() } else { cytuj(a) })).collect::<Vec<_>>().join(" ")
}

/// `cd` do katalogu na serwerze - z tyldą rozwijaną przez serwer (`~/'projekty/sklep'`).
fn cd(katalog: &str) -> String {
    match katalog {
        "~" => "cd".into(),
        k if k.starts_with("~/") => format!("cd ~/{}", cytuj(&k[2..])),
        k => format!("cd {}", cytuj(k)),
    }
}

/// Polecenie dla serwera: katalog + agent / polecenie albo powłoka. None = zwykłe logowanie (powłoka w katalogu domowym).
/// Agent startuje w powłoce logowania i interaktywnej (`-lic`), bo programy z ~/.local/bin czy nvm są w PATH
/// dopiero po wczytaniu .profile / .bashrc.
pub fn polecenie_zdalne(katalog: &str, polecenie: &str) -> Option<String> {
    let (katalog, polecenie) = (katalog.trim(), polecenie.trim());
    let powloka = "\"${SHELL:-/bin/sh}\"";
    match (katalog.is_empty(), polecenie.is_empty()) {
        (true, true) => None,
        // katalogu może nie być - wtedy błąd cd zostaje na ekranie, a powłoka i tak się otwiera
        (false, true) => Some(format!("{}; exec {powloka} -l", cd(katalog))),
        (true, false) => Some(format!("exec {powloka} -lic {}", cytuj(polecenie))),
        (false, false) => Some(format!("{} && exec {powloka} -lic {}", cd(katalog), cytuj(polecenie))),
    }
}

/// Argumenty `ssh` (bez samego „ssh”): `-t`, port, klucz, użytkownik@host i polecenie dla serwera.
pub fn argumenty(p: &Polaczenie, zdalne: Option<String>, dom: Option<&Path>) -> Vec<String> {
    let mut a = vec!["-t".to_string()];
    let port = p.port.trim();
    if !port.is_empty() && port != "22" {
        a.extend(["-p".into(), port.into()]);
    }
    let klucz = p.klucz.trim();
    if !klucz.is_empty() {
        // tylda rozwijana tutaj - ssh na Windowsie nie zawsze to robi
        let klucz = match (klucz.strip_prefix("~/"), dom) {
            (Some(reszta), Some(d)) => d.join(reszta).to_string_lossy().into_owned(),
            _ => klucz.to_string(),
        };
        a.extend(["-i".into(), klucz]);
    }
    let uzytkownik = p.uzytkownik.trim();
    a.push(if uzytkownik.is_empty() { p.host.trim().to_string() } else { format!("{uzytkownik}@{}", p.host.trim()) });
    a.extend(zdalne);
    a
}

/// Profil sesji SSH: polecenie `ssh` z argumentami; z agentem na serwerze - jego wzorce stanu i klawisze zgody
/// (hooków i wznawiania rozmowy przez ssh nie ma: plik zdarzeń i identyfikator rozmowy są na tym komputerze).
pub fn profil_zdalny(ssh: &Profil, agent: Option<&Profil>, argumenty: Vec<String>) -> Profil {
    let mut p = agent.cloned().unwrap_or_else(|| ssh.clone());
    p.polecenie = ssh.polecenie.clone();
    p.argumenty = argumenty;
    p.czat = None;
    p.hooki = false;
    p.acp = None; // panel okienkowy tylko lokalnie
    p.nowa_sesja.clear();
    p.wznowienie.clear();
    // zmienne profilu agenta dotyczą jego komputera, nie lokalnego ssh
    p.zmienne = ssh.zmienne.clone();
    if agent.is_some() {
        p.wzorce_czeka.extend(ssh.wzorce_czeka.iter().cloned());
    }
    p
}

#[cfg(test)]
mod testy {
    use super::*;

    #[test]
    fn import_z_csv_remote_desktop_managera() {
        let csv = "\u{feff}ConnectionType,ConnectionSubType,SubMode,Name,Group,Description,Host,Port,CredentialUserName,CredentialPassword\r\n\
                   Katalog,,0,Serwery,Serwery,,,,,\r\n\
                   Katalog,,0,Testowe,Serwery\\Testowe,,,,,\r\n\
                   Powłoka SSH,,0,gitlab,Serwery,,10.0.0.12,,admin,\r\n\
                   Powłoka SSH,,0,\"db, \"\"test\"\"\",Serwery\\Testowe,\"opis\nw dwóch liniach\",10.0.1.6,2222,dev,\r\n\
                   RDP (Pulpit zdalny firmy Microsoft),,0,AD,Windows Server,,10.0.2.10,3389,Administrator,\r\n\
                   VNC,,0,Kiosk,,,10.0.2.30,5900,,tajne\r\n\
                   Strona internetowa,,0,Panel,,,https://x,,,\r\n\
                   SSH Shell,,0,bez-adresu,,,,,,\r\n";
        let p = z_csv_rdm(csv).unwrap();
        let nazwy: Vec<_> = p.polaczenia.iter().map(|x| (x.nazwa.as_str(), x.rodzaj.as_str(), x.grupa.as_str())).collect();
        assert_eq!(nazwy, [("gitlab", "ssh", "Serwery"), ("db, \"test\"", "ssh", "Serwery\\Testowe"), ("AD", "rdp", "Windows Server"), ("Kiosk", "vnc", "")]);
        assert_eq!((p.polaczenia[1].port.as_str(), p.polaczenia[1].uzytkownik.as_str()), ("2222", "dev"));
        assert!(p.polaczenia[3].haslo && !p.polaczenia[0].haslo, "hasło tylko zaznaczone, nie przenoszone");
        assert_eq!(p.pominiete, 2, "strona WWW i SSH bez adresu; katalogi to nie pominięte");
        assert!(z_csv_rdm("a,b\n1,2\n").is_err());
    }

    /// Prawdziwy eksport z RDM: SWARMDECK_CSV=<plik> cargo test import_pliku -- --ignored --nocapture (tylko liczby).
    #[test]
    #[ignore]
    fn import_pliku() {
        let p = z_csv_rdm(&std::fs::read_to_string(std::env::var("SWARMDECK_CSV").unwrap()).unwrap()).unwrap();
        let ile = |r: &str| p.polaczenia.iter().filter(|x| x.rodzaj == r).count();
        let grupy: std::collections::BTreeSet<_> = p.polaczenia.iter().map(|x| x.grupa.matches('\\').count() + usize::from(!x.grupa.is_empty())).collect();
        println!("ssh {} rdp {} vnc {} pominięte {} z hasłem {} głębokości grup {:?}", ile("ssh"), ile("rdp"), ile("vnc"), p.pominiete, p.polaczenia.iter().filter(|x| x.haslo).count(), grupy);
    }

    #[test]
    fn program_pulpitu_zdalnego() {
        let rdp = Polaczenie { host: "10.0.2.10".into(), port: "6784".into(), uzytkownik: "kasia".into(), rodzaj: "rdp".into(), ..Default::default() };
        let vnc = Polaczenie { host: "10.0.2.30".into(), port: "5900".into(), rodzaj: "vnc".into(), ..Default::default() };
        let tylko = |jest: &'static [&'static str]| move |p: &str| jest.contains(&p).then(|| std::path::PathBuf::from(format!("/usr/bin/{p}")));
        assert_eq!(polecenie_pulpitu(&rdp, false, tylko(&["krdc", "remmina"])).unwrap().1, ["rdp://kasia@10.0.2.10:6784"]);
        assert_eq!(polecenie_pulpitu(&rdp, false, tylko(&["remmina"])).unwrap().1, ["-c", "rdp://kasia@10.0.2.10:6784"]);
        assert_eq!(polecenie_pulpitu(&rdp, false, tylko(&["xfreerdp"])).unwrap().1, ["/v:10.0.2.10:6784", "/u:kasia"]);
        assert_eq!(polecenie_pulpitu(&rdp, true, tylko(&["mstsc"])).unwrap().1, ["/v:10.0.2.10:6784"]);
        assert_eq!(polecenie_pulpitu(&vnc, false, tylko(&["krdc"])).unwrap().1, ["vnc://10.0.2.30:5900"]);
        assert_eq!(polecenie_pulpitu(&vnc, false, tylko(&["vncviewer"])).unwrap().1, ["10.0.2.30::5900"]);
        assert!(polecenie_pulpitu(&vnc, true, tylko(&["mstsc"])).is_none(), "Windows bez klienta VNC");
        assert!(polecenie_pulpitu(&Polaczenie { host: "x".into(), ..Default::default() }, false, tylko(&["krdc"])).is_none(), "SSH to nie pulpit");
        // macOS: VNC adresem (z użytkownikiem), RDP plikiem .rdp
        assert_eq!(pulpit_mac(&vnc).unwrap(), (vec!["vnc://10.0.2.30:5900".to_string()], None));
        let (argumenty, plik) = pulpit_mac(&rdp).unwrap();
        assert!(argumenty.is_empty());
        assert_eq!(plik.unwrap(), "full address:s:10.0.2.10:6784\r\nusername:s:kasia\r\n");
        assert!(pulpit_mac(&Polaczenie { host: "x".into(), ..Default::default() }).is_none());
    }
    use crate::stan::{Rozpoznawanie, Stan, dolne};
    use std::time::Instant;

    #[test]
    fn hosty_z_configu() {
        let config = "# komentarz\nHost vps backup\n  HostName vps.example.pl\n  User root\n  Port 2222\n\nHost *.lan !x\n  User pi\n\
                      Host github.com\n  IdentityFile ~/.ssh/id_ed25519_github\n  User git\nMatch host foo\n  User zly\n";
        let h = z_configu(config);
        assert_eq!(h.iter().map(|x| x.polaczenie.host.as_str()).collect::<Vec<_>>(), ["vps", "backup", "github.com"]);
        assert_eq!(h[0].adres, "vps.example.pl");
        assert_eq!((h[0].polaczenie.uzytkownik.as_str(), h[0].polaczenie.port.as_str()), ("root", "2222"));
        assert_eq!(h[1].polaczenie.uzytkownik, "root");
        assert_eq!(h[2].polaczenie.klucz, "~/.ssh/id_ed25519_github");
        assert_eq!(h[2].polaczenie.uzytkownik, "git", "blok Match nie nadpisuje");
        assert_eq!(h[0].polaczenie.id, "config:vps");
    }

    #[test]
    fn argumenty_i_polecenie_dla_serwera() {
        let p = Polaczenie { host: "10.0.0.7".into(), port: "2222".into(), uzytkownik: "cyryl".into(), klucz: "~/.ssh/id".into(), ..Default::default() };
        assert_eq!(argumenty(&p, None, Some(Path::new("/home/x"))), ["-t", "-p", "2222", "-i", "/home/x/.ssh/id", "cyryl@10.0.0.7"]);
        let alias = Polaczenie { host: "vps".into(), port: "22".into(), ..Default::default() };
        assert_eq!(argumenty(&alias, None, None), ["-t", "vps"]);
        assert_eq!(polecenie_zdalne("", ""), None);
        assert_eq!(polecenie_zdalne("~/projekty/sklep", "").unwrap(), r#"cd ~/'projekty/sklep'; exec "${SHELL:-/bin/sh}" -l"#);
        assert_eq!(polecenie_zdalne("/srv/it's", "claude").unwrap(), r#"cd '/srv/it'\''s' && exec "${SHELL:-/bin/sh}" -lic 'claude'"#);
        assert_eq!(polecenie_zdalne("", "htop").unwrap(), r#"exec "${SHELL:-/bin/sh}" -lic 'htop'"#);
        assert_eq!(linia_polecenia("claude", &["--model".into(), "opus 4".into()]), "claude --model 'opus 4'");
    }

    #[test]
    fn pytanie_o_haslo_czeka_tylko_na_dole_ekranu() {
        let reguly = crate::stan::Reguly::z_wzorcow(&wzorce_czeka(), &[], 1200, 10).unwrap();
        for ekran in ["cyryl@10.0.0.7's password: ", "Enter passphrase for key '/home/c/.ssh/id': ", "Are you sure you want to continue connecting (yes/no/[fingerprint])? "] {
            let mut r = Rozpoznawanie::nowe(reguly.clone());
            assert_eq!(r.ocen(&dolne(ekran, 10), Instant::now()), Some(Stan::Czeka), "{ekran}");
        }
        // po zalogowaniu pytanie zostaje wyżej na ekranie - to już nie „czeka”
        let mut r = Rozpoznawanie::nowe(reguly);
        assert_eq!(r.ocen(&dolne("cyryl@host's password: \nWelcome to Debian\ncyryl@host:~$ ", 10), Instant::now()), None);
    }
}
