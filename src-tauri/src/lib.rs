//! SwarmDeck - backend: sesje (terminale z agentami), rozpoznawanie stanu, polecenia dla interfejsu.

mod git;
mod jezyk;
mod profil;
mod stan;
mod terminal;
mod zrodla;


use profil::Profil;
use serde::Serialize;
use stan::Stan;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};
use tauri::ipc::{Channel, InvokeResponseBody};
use tauri::{AppHandle, Emitter, Manager, State};
use jezyk::tr;
use terminal::{Terminal, Uruchomienie};
use zrodla::{Rodzaj, Zrodlo};

#[derive(Default)]
struct Sesje(Mutex<HashMap<String, Arc<Terminal>>>);

impl Sesje {
    fn wez(&self, id: &str) -> Result<Arc<Terminal>, String> {
        self.0.lock().unwrap().get(id).cloned().ok_or_else(|| format!("{} {id}", tr("nie ma sesji", "no session")))
    }
}

#[derive(Clone, Serialize)]
struct ZmianaStanu {
    id: String,
    stan: Stan,
}

#[derive(Clone, Serialize)]
struct KoniecSesji {
    id: String,
    kod: Option<u32>,
}

#[derive(Serialize)]
struct ProfilInfo {
    #[serde(flatten)]
    profil: Profil,
    /// Czy polecenie agenta jest zainstalowane (jest w PATH).
    dostepny: bool,
    /// Czy agent umie wznowić swoją rozmowę po ponownym uruchomieniu SwarmDecka.
    wznawia: bool,
}

/// PATH z powłoki logowania. Program uruchomiony z menu KDE nie zawsze ma np. ~/.local/bin w PATH,
/// a tam instalują się agenci (claude, codex...). Na Windowsie zwykły PATH wystarcza.
fn sciezka() -> &'static str {
    static P: OnceLock<String> = OnceLock::new();
    P.get_or_init(|| {
        let zwykla = std::env::var("PATH").unwrap_or_default();
        #[cfg(unix)]
        {
            let powloka = std::env::var("SHELL").unwrap_or_else(|_| "/bin/bash".into());
            if let Ok(w) = std::process::Command::new(powloka).args(["-lc", "printf %s \"$PATH\""]).output() {
                let p = String::from_utf8_lossy(&w.stdout).trim().to_string();
                if w.status.success() && !p.is_empty() {
                    return p;
                }
            }
        }
        zwykla
    })
}

fn znajdz_polecenie(polecenie: &str) -> Option<PathBuf> {
    let p = Path::new(polecenie);
    if p.is_absolute() {
        return p.exists().then(|| p.to_path_buf());
    }
    let rozszerzenia: &[&str] = if cfg!(windows) { &["", ".exe", ".cmd", ".bat"] } else { &[""] };
    std::env::split_paths(sciezka()).find_map(|k| {
        rozszerzenia.iter().map(|r| k.join(format!("{polecenie}{r}"))).find(|f| f.is_file())
    })
}

fn tryb_pokazowy() -> bool {
    std::env::var("SWARMDECK_DEMO").is_ok_and(|v| v == "1")
}

#[tauri::command]
fn ustaw_jezyk(jezyk: String) {
    jezyk::ustaw(&jezyk);
}

#[tauri::command]
fn profile() -> Vec<ProfilInfo> {
    profil::wbudowane()
        .into_iter()
        .filter(|p| p.id != "udawany" || tryb_pokazowy() || cfg!(debug_assertions))
        .map(|p| ProfilInfo { dostepny: znajdz_polecenie(&p.polecenie).is_some(), wznawia: p.wznawia(), profil: p })
        .collect()
}

#[derive(Serialize)]
struct Start {
    katalog_domowy: String,
    tryb_pokazowy: bool,
    /// Tylko do zrzutów w trybie pokazowym: od razu otwórz ekran (nowa / pulpit / sesja).
    widok_pokazowy: Option<String>,
}

#[tauri::command]
fn start(app: AppHandle) -> Start {
    let dom = app.path().home_dir().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
    Start { katalog_domowy: dom, tryb_pokazowy: tryb_pokazowy(), widok_pokazowy: std::env::var("SWARMDECK_DEMO_WIDOK").ok().filter(|_| tryb_pokazowy()) }
}

fn plik_zrodel(app: &AppHandle) -> Option<PathBuf> {
    app.path().app_config_dir().ok().map(|k| k.join("zrodla.json"))
}

/// Zapamiętane źródła modeli; za pierwszym razem odczytane z LamaDecka (jeśli jest) albo domyślna Ollama.
fn wczytaj_zrodla(app: &AppHandle) -> Vec<Zrodlo> {
    let plik = plik_zrodel(app);
    if let Some(lista) = plik.as_deref().and_then(zrodla::wczytaj) {
        return lista;
    }
    let lamadeck = app.path().config_dir().ok().map(|k| k.join("LamaDeck/LamaDeck.conf"));
    let mut lista = lamadeck.and_then(|p| std::fs::read_to_string(p).ok()).map(|t| zrodla::z_lamadecka(&t)).unwrap_or_default();
    if !lista.iter().any(|z| z.rodzaj == Rodzaj::Ollama) {
        lista.splice(0..0, zrodla::domyslne());
    }
    if let Some(p) = plik {
        let _ = zrodla::zapisz(&p, &lista);
    }
    lista
}

#[tauri::command]
fn zrodla(app: AppHandle) -> Vec<Zrodlo> {
    wczytaj_zrodla(&app)
}

/// Lista modeli ze źródła (async + osobny wątek: zapytanie sieciowe nie może blokować okna).
#[tauri::command]
async fn modele(rodzaj: Rodzaj, adres: String, klucz: String) -> Result<Vec<String>, String> {
    let z = Zrodlo { id: String::new(), rodzaj, nazwa: String::new(), adres, klucz, model: String::new() };
    tauri::async_runtime::spawn_blocking(move || zrodla::lista_modeli(&z)).await.map_err(|e| e.to_string())?
}

fn plik_katalogow(app: &AppHandle) -> Option<PathBuf> {
    app.path().app_config_dir().ok().map(|k| k.join("katalogi.json"))
}

/// Ostatnio używane katalogi projektów (najnowsze pierwsze, tylko istniejące).
#[tauri::command]
fn ostatnie_katalogi(app: AppHandle) -> Vec<String> {
    let lista: Vec<String> = plik_katalogow(&app)
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    lista.into_iter().filter(|k| Path::new(k).is_dir()).collect()
}

fn zapamietaj_katalog(app: &AppHandle, katalog: &str) {
    let Some(plik) = plik_katalogow(app) else { return };
    let mut lista = ostatnie_katalogi(app.clone());
    lista.retain(|k| k != katalog);
    lista.insert(0, katalog.to_string());
    lista.truncate(12);
    if let Some(k) = plik.parent() {
        let _ = std::fs::create_dir_all(k);
    }
    let _ = std::fs::write(plik, serde_json::to_string_pretty(&lista).unwrap_or_default());
}

#[derive(serde::Deserialize)]
struct UstawieniaCzatu {
    adres: String,
    klucz: String,
    model: String,
}

#[allow(clippy::too_many_arguments)]
#[tauri::command]
fn uruchom_sesje(
    app: AppHandle,
    sesje: State<Sesje>,
    id: String,
    profil: String,
    argumenty: Vec<String>,
    katalog: String,
    kolumny: u16,
    wiersze: u16,
    czat: Option<UstawieniaCzatu>,
    sesja_agenta: Option<String>,
    wznow: bool,
    wyjscie: Channel<InvokeResponseBody>,
) -> Result<(), String> {
    let p = profil::wbudowane().into_iter().find(|x| x.id == profil).ok_or_else(|| format!("{}: {profil}", tr("nieznany agent", "unknown agent")))?;
    let katalog = PathBuf::from(&katalog);
    if !katalog.is_dir() {
        return Err(format!("{}: {}", tr("nie ma katalogu", "no such folder"), katalog.display()));
    }
    let mut zmienne = vec![("PATH".to_string(), sciezka().to_string()), ("SWARMDECK_SESJA".to_string(), id.clone())];
    // Tryb pokazowy nie zaśmieca ostatnio używanych katalogów i modeli użytkownika.
    let zapamietuj = !tryb_pokazowy();
    if p.czat.is_none() && zapamietuj {
        zapamietaj_katalog(&app, &katalog.to_string_lossy());
    }
    if let Some(rodzaj) = p.czat {
        let c = czat.ok_or(tr("dla tego agenta trzeba podać adres i model", "this agent needs an address and a model"))?;
        if c.model.is_empty() {
            return Err(tr("nie wybrano modelu", "no model chosen").into());
        }
        let nazwa_rodzaju = if rodzaj == Rodzaj::Litellm { "litellm" } else { "ollama" };
        use swarmdeck_czat as czat;
        zmienne.push((czat::ZM_RODZAJ.into(), nazwa_rodzaju.into()));
        zmienne.push((czat::ZM_ADRES.into(), c.adres.clone()));
        zmienne.push((czat::ZM_KLUCZ.into(), c.klucz.clone()));
        zmienne.push((czat::ZM_MODEL.into(), c.model.clone()));
        zmienne.push((czat::ZM_JEZYK.into(), if jezyk::angielski() { "en" } else { "pl" }.into()));
        if let Some(plik) = plik_zrodel(&app).filter(|_| zapamietuj) {
            let mut lista = wczytaj_zrodla(&app);
            zrodla::zapamietaj(&mut lista, rodzaj, &c.adres, &c.klucz, &c.model);
            let _ = zrodla::zapisz(&plik, &lista);
        }
    }
    // np. Claude Code: --session-id <uuid> przy nowej sesji, --resume <uuid> po ponownym uruchomieniu SwarmDecka
    let mut argumenty_wszystkie = p.argumenty_startu(sesja_agenta.as_deref(), wznow);
    argumenty_wszystkie.extend(argumenty);
    let argumenty = argumenty_wszystkie;
    let (app2, id2) = (app.clone(), id.clone());
    let t = Terminal::uruchom(
        Uruchomienie { profil: &p, dodatkowe_argumenty: &argumenty, katalog: &katalog, kolumny, wiersze, zmienne: &zmienne },
        // Surowe bajty idą kanałem jako ArrayBuffer - bez kodowania na tekst (xterm.js sam składa UTF-8).
        move |dane| {
            let _ = wyjscie.send(InvokeResponseBody::Raw(dane.to_vec()));
        },
        move |kod| {
            app2.state::<Sesje>().0.lock().unwrap().remove(&id2);
            let _ = app2.emit("sesja-koniec", KoniecSesji { id: id2, kod });
        },
    )?;
    sesje.0.lock().unwrap().insert(id, t);
    Ok(())
}

#[tauri::command]
fn pisz(sesje: State<Sesje>, id: String, dane: String) -> Result<(), String> {
    sesje.wez(&id)?.pisz(dane.as_bytes())
}

#[tauri::command]
fn zmien_rozmiar(sesje: State<Sesje>, id: String, kolumny: u16, wiersze: u16) -> Result<(), String> {
    sesje.wez(&id)?.zmien_rozmiar(kolumny, wiersze)
}

#[tauri::command]
fn zamknij_sesje(sesje: State<Sesje>, id: String) {
    if let Some(t) = sesje.0.lock().unwrap().remove(&id) {
        t.zabij();
    }
}

#[tauri::command]
fn oznacz_widziana(app: AppHandle, sesje: State<Sesje>, id: String) -> Result<(), String> {
    if let Some(stan) = sesje.wez(&id)?.widziana() {
        let _ = app.emit("stan-sesji", ZmianaStanu { id, stan });
    }
    Ok(())
}

#[derive(Serialize)]
struct Podsumowanie {
    id: String,
    /// ostatnie wiersze ekranu (kroki agenta albo jego pytanie)
    linie: Vec<String>,
    polecenie: String,
    galaz: Option<String>,
}

/// Dla Pulpitu: krótki obraz każdej sesji (wołane co sekundę, gdy Pulpit jest widoczny).
#[tauri::command]
fn podsumowanie(sesje: State<Sesje>) -> Vec<Podsumowanie> {
    let lista: Vec<(String, Arc<Terminal>)> = sesje.0.lock().unwrap().iter().map(|(k, v)| (k.clone(), v.clone())).collect();
    lista
        .into_iter()
        .map(|(id, t)| Podsumowanie { linie: t.dolne_linie(6), polecenie: t.ostatnie_polecenie(), galaz: git::galaz(&t.katalog), id })
        .collect()
}

fn plik_stanu(app: &AppHandle) -> Option<PathBuf> {
    app.path().app_config_dir().ok().map(|k| k.join("sesje.json"))
}

/// Zestawy i sesje z poprzedniego uruchomienia (JSON zapisany przez interfejs) - do odtworzenia po starcie.
#[tauri::command]
fn wczytaj_stan(app: AppHandle) -> Option<String> {
    if tryb_pokazowy() {
        return None;
    }
    std::fs::read_to_string(plik_stanu(&app)?).ok()
}

#[tauri::command]
fn zapisz_stan(app: AppHandle, stan: String) -> Result<(), String> {
    if tryb_pokazowy() {
        return Ok(()); // pokaz nie nadpisuje prawdziwych sesji użytkownika
    }
    let plik = plik_stanu(&app).ok_or("brak katalogu ustawień")?;
    if let Some(k) = plik.parent() {
        std::fs::create_dir_all(k).map_err(|e| e.to_string())?;
    }
    // zapis przez plik tymczasowy - przerwany zapis nie zostawi uszkodzonego pliku
    let tymczasowy = plik.with_extension("json.tmp");
    std::fs::write(&tymczasowy, stan).map_err(|e| e.to_string())?;
    std::fs::rename(&tymczasowy, &plik).map_err(|e| e.to_string())
}

/// Co 200 ms ocenia stan wszystkich sesji (także tych w tle) i wysyła zmiany do interfejsu.
fn obserwuj_stany(app: AppHandle) {
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(Duration::from_millis(200));
            let lista: Vec<(String, Arc<Terminal>)> =
                app.state::<Sesje>().0.lock().unwrap().iter().map(|(k, v)| (k.clone(), v.clone())).collect();
            let teraz = Instant::now();
            for (id, t) in lista {
                if let Some(stan) = t.ocen(teraz) {
                    let _ = app.emit("stan-sesji", ZmianaStanu { id, stan });
                }
            }
        }
    });
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .manage(Sesje::default())
        .setup(|app| {
            let _ = sciezka(); // policz PATH od razu, nie przy pierwszej sesji
            obserwuj_stany(app.handle().clone());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![ustaw_jezyk, wczytaj_stan, zapisz_stan, profile, start, zrodla, modele, ostatnie_katalogi, podsumowanie, uruchom_sesje, pisz, zmien_rozmiar, zamknij_sesje, oznacz_widziana])
        .on_window_event(|okno, zdarzenie| {
            // Zamknięcie okna kończy procesy agentów (później: pytanie, gdy coś pracuje).
            if let tauri::WindowEvent::Destroyed = zdarzenie {
                for (_, t) in okno.state::<Sesje>().0.lock().unwrap().drain() {
                    t.zabij();
                }
            }
        })
        .run(tauri::generate_context!())
        .expect("błąd uruchamiania SwarmDecka");
}
