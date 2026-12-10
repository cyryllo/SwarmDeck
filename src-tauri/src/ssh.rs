//! Sesje SSH: zapisane połączenia (ssh.json), hosty z ~/.ssh/config (tylko odczyt) i polecenie `ssh` dla terminala panelu.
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
