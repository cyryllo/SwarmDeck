//! SwarmDeck - backend: sesje (terminale z agentami), rozpoznawanie stanu, polecenia dla interfejsu.

mod acp;
mod agenci;
mod git;
mod jezyk;
mod kopia;
mod limity;
#[cfg(target_os = "linux")]
mod powiadomienia;
mod pliki;
mod profil;
mod ssh;
mod stan;
mod terminal;
mod wiedza;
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

/// Proces pomocniczy bez okna konsoli. Na Windowsie każdy program konsolowy (git, `claude --version`, PowerShell)
/// uruchomiony z programu okienkowego dostaje własne okno - migałoby co chwilę (np. `git status` dla drzewa plików).
pub(crate) fn bez_okna(c: &mut std::process::Command) -> &mut std::process::Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        c.creation_flags(CREATE_NO_WINDOW);
    }
    c
}

#[derive(Default)]
struct Sesje(Mutex<HashMap<String, Arc<Terminal>>>);

impl Sesje {
    fn wez(&self, id: &str) -> Result<Arc<Terminal>, String> {
        self.0.lock().unwrap().get(id).cloned().ok_or_else(|| format!("{} {id}", tr("nie ma sesji", "no session")))
    }
}

/// Przełączniki dostępu lokalnego modelu (czat Ollama / LiteLLM) - jak w LamaDecku.
#[derive(Clone, Copy, Default, serde::Deserialize, Serialize)]
struct Przelaczniki {
    pliki: bool,
    terminal: bool,
    internet: bool,
}

#[derive(Default)]
struct Dostepy(Mutex<HashMap<String, Przelaczniki>>);

/// Wyszukiwarka dla lokalnych modeli (Ustawienia → Internet). SwarmDeck niczego nie instaluje - tylko się łączy.
#[derive(Clone, serde::Deserialize, Serialize)]
#[serde(default)]
struct UstawieniaInternetu {
    /// „searxng” albo „ollama” (API wyszukiwania konta Ollama)
    wyszukiwarka: String,
    searxng: String,
    ollama_klucz: String,
}

impl Default for UstawieniaInternetu {
    fn default() -> Self {
        // SearXNG z LamaDecka słucha domyślnie tutaj
        Self { wyszukiwarka: "searxng".into(), searxng: "http://127.0.0.1:8888".into(), ollama_klucz: String::new() }
    }
}

fn plik_internetu(app: &AppHandle) -> Option<PathBuf> {
    app.path().app_config_dir().ok().map(|k| k.join("internet.json"))
}

fn wczytaj_internet(app: &AppHandle) -> UstawieniaInternetu {
    plik_internetu(app).and_then(|p| std::fs::read_to_string(p).ok()).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

/// Zapis pliku tylko dla właściciela (mogą w nim być klucze).
fn zapisz_prywatnie(plik: &Path, tresc: &str) -> Result<(), String> {
    if let Some(k) = plik.parent() {
        std::fs::create_dir_all(k).map_err(|e| e.to_string())?;
    }
    std::fs::write(plik, tresc).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(plik, std::fs::Permissions::from_mode(0o600));
    }
    Ok(())
}

fn plik_dostepu(app: &AppHandle, id: &str) -> Option<PathBuf> {
    app.path().app_cache_dir().ok().map(|k| k.join("dostep").join(format!("{id}.json")))
}

/// Plik dostępu czytany przez swarmdeck-czat przed każdym krokiem modelu: przełączniki sesji + wyszukiwarka.
fn zapisz_dostep(app: &AppHandle, id: &str) -> Result<(), String> {
    let p = app.state::<Dostepy>().0.lock().unwrap().get(id).copied().unwrap_or_default();
    let i = wczytaj_internet(app);
    let json = serde_json::json!({
        "pliki": p.pliki, "terminal": p.terminal, "internet": p.internet,
        "wyszukiwarka": i.wyszukiwarka, "searxng": i.searxng, "ollama_klucz": i.ollama_klucz,
    });
    zapisz_prywatnie(&plik_dostepu(app, id).ok_or("?")?, &json.to_string())
}

#[tauri::command]
fn ustaw_dostep(app: AppHandle, id: String, dostep: Przelaczniki) -> Result<(), String> {
    app.state::<Dostepy>().0.lock().unwrap().insert(id.clone(), dostep);
    zapisz_dostep(&app, &id)
}

/// Dlaczego terminal dla lokalnych modeli jest niedostępny (None = działa) - piaskownica bwrap.
#[tauri::command]
fn piaskownica() -> Option<String> {
    swarmdeck_czat::piaskownica::niedostepna()
}

#[tauri::command]
fn ustawienia_internetu(app: AppHandle) -> UstawieniaInternetu {
    wczytaj_internet(&app)
}

#[tauri::command]
fn zapisz_ustawienia_internetu(app: AppHandle, ustawienia: UstawieniaInternetu) -> Result<(), String> {
    let plik = plik_internetu(&app).ok_or("?")?;
    zapisz_prywatnie(&plik, &serde_json::to_string_pretty(&ustawienia).map_err(|e| e.to_string())?)?;
    // działające czaty dostają nową wyszukiwarkę od następnego kroku
    let ids: Vec<String> = app.state::<Dostepy>().0.lock().unwrap().keys().cloned().collect();
    for id in ids {
        let _ = zapisz_dostep(&app, &id);
    }
    Ok(())
}

/// Próbne wyszukiwanie - czy wyszukiwarka odpowiada (przycisk „Sprawdź” w Ustawieniach).
#[tauri::command]
async fn sprawdz_wyszukiwarke(ustawienia: UstawieniaInternetu) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let wynik = if ustawienia.wyszukiwarka == "ollama" {
            swarmdeck_czat::www::szukaj_ollama(&ustawienia.ollama_klucz, "SwarmDeck")
        } else {
            swarmdeck_czat::www::szukaj(&ustawienia.searxng, "SwarmDeck")
        }?;
        Ok(format!("{} {}", wynik.matches("\n[").count() + usize::from(wynik.starts_with('[')), tr("wyników", "results")))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Ostatnie limity planu Claude (z paska stanu dowolnej sesji) - kafel na Pulpicie; zapamiętane w limity.json.
#[derive(Default)]
struct Limity(Mutex<Option<limity::Limity>>);

fn plik_limitow(app: &AppHandle) -> Option<PathBuf> {
    app.path().app_cache_dir().ok().map(|k| k.join("limity.json"))
}

/// Limity do kafla: ostatnie z tego uruchomienia albo zapamiętane z poprzedniego. Pokaz - przykładowe.
#[tauri::command]
fn limity(app: AppHandle, stan: State<Limity>) -> Option<limity::Limity> {
    if tryb_pokazowy() {
        let teraz = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
        let s = teraz.as_secs();
        return Some(limity::Limity {
            piec_godzin: Some(limity::Okno { procent: 42.0, odnowienie: s + 2 * 3600 + 14 * 60 }),
            tydzien: Some(limity::Okno { procent: 83.0, odnowienie: s + 3 * 86400 + 5 * 3600 }),
            czas: teraz.as_millis() as u64 - 3 * 60_000,
            sesja: String::new(),
        });
    }
    let mut l = stan.0.lock().unwrap();
    if l.is_none() {
        *l = plik_limitow(&app).and_then(|p| std::fs::read_to_string(p).ok()).and_then(|t| serde_json::from_str(&t).ok());
    }
    l.clone()
}

/// Ostatnie limity Codexa (quota/status nakładki codex-acp) - drugi kafel na Pulpicie; zapamiętane w limity-codexa.json.
#[derive(Default)]
struct LimityCodexa(Mutex<Option<limity::LimityCodexa>>);

fn plik_limitow_codexa(app: &AppHandle) -> Option<PathBuf> {
    app.path().app_cache_dir().ok().map(|k| k.join("limity-codexa.json"))
}

/// Limity Codexa do kafla: ostatnie z tego uruchomienia albo zapamiętane. Pokaz - brak (w pokazie nie ma Codexa).
#[tauri::command]
fn limity_codexa(app: AppHandle, stan: State<LimityCodexa>) -> Option<limity::LimityCodexa> {
    if tryb_pokazowy() {
        return None;
    }
    let mut l = stan.0.lock().unwrap();
    if l.is_none() {
        *l = plik_limitow_codexa(&app).and_then(|p| std::fs::read_to_string(p).ok()).and_then(|t| serde_json::from_str(&t).ok());
    }
    l.clone()
}

/// Nowe limity Codexa z sesji `id`: zapamiętane i wysłane do okna (tylko gdy się zmieniły albo minęła minuta).
fn nowe_limity_codexa(app: &AppHandle, id: &str, status: &serde_json::Value) {
    let okna = acp::limity_codexa_z_acp(status);
    if okna.is_empty() {
        return;
    }
    let czas = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis() as u64;
    let nowe = limity::LimityCodexa { okna, czas, sesja: id.into() };
    {
        let stan = app.state::<LimityCodexa>();
        let mut l = stan.0.lock().unwrap();
        if l.as_ref().is_some_and(|s| s.okna == nowe.okna && czas.saturating_sub(s.czas) < 60_000) {
            return;
        }
        *l = Some(nowe.clone());
    }
    if let (Some(p), Ok(t)) = (plik_limitow_codexa(app), serde_json::to_string(&nowe)) {
        if let Some(k) = p.parent() {
            let _ = std::fs::create_dir_all(k);
        }
        let _ = std::fs::write(p, t);
    }
    let _ = app.emit("limity-codexa", nowe);
}

/// Nowe limity z paska stanu sesji `id`: zapamiętane i wysłane do okna (tylko gdy się zmieniły).
fn nowe_limity(app: &AppHandle, id: &str, rate_limits: &serde_json::Value) {
    let czas = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis() as u64;
    let Some(nowe) = limity::z_paska(rate_limits, id, czas) else { return };
    {
        let stan = app.state::<Limity>();
        let mut l = stan.0.lock().unwrap();
        if l.as_ref().is_some_and(|s| s.piec_godzin == nowe.piec_godzin && s.tydzien == nowe.tydzien && czas.saturating_sub(s.czas) < 60_000) {
            return; // to samo co przed chwilą - bez zapisu i zdarzenia
        }
        *l = Some(nowe.clone());
    }
    if let (Some(p), Ok(t)) = (plik_limitow(app), serde_json::to_string(&nowe)) {
        if let Some(k) = p.parent() {
            let _ = std::fs::create_dir_all(k);
        }
        let _ = std::fs::write(p, t);
    }
    let _ = app.emit("limity", nowe);
}

/// Pamięć, które sesje zmieniły które pliki (zbierana przy każdym odpytaniu - patrz pliki::przypisz).
#[derive(Default)]
struct KtoZmienil(Mutex<HashMap<PathBuf, pliki::KtoZmienil>>);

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
    /// Czy da się go uruchomić w panelu okienkowym (polecenie ACP / nakładka zainstalowana).
    okno_dostepne: bool,
}

/// PATH dla agentów: PATH z powłoki logowania (liczony raz) + katalogi, do których instalują się agenci, jeśli
/// istnieją - sprawdzane przy każdym wywołaniu. Windows nie odświeża PATH działającego programu: instalator Claude Code
/// dopisuje %USERPROFILE%\.local\bin do PATH w rejestrze, a SwarmDeck by go nie widział aż do ponownego uruchomienia.
fn sciezka() -> String {
    let baza = sciezka_startowa();
    let mut katalogi: Vec<PathBuf> = std::env::split_paths(baza).collect();
    let dom = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from);
    let mut dodatkowe: Vec<PathBuf> = dom.iter().map(|d| d.join(".local").join("bin")).collect();
    if cfg!(windows) {
        // globalne paczki npm na Windowsie (codex.cmd, gemini.cmd...)
        dodatkowe.extend(std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join("npm")));
    }
    if cfg!(target_os = "macos") {
        // Homebrew (Apple Silicon: /opt/homebrew, dawniej /usr/local) - na wypadek, gdyby powłoka nie podała PATH
        dodatkowe.extend(["/opt/homebrew/bin", "/usr/local/bin"].map(PathBuf::from));
    }
    for k in dodatkowe {
        if k.is_dir() && !katalogi.contains(&k) {
            katalogi.push(k);
        }
    }
    std::env::join_paths(katalogi).map(|p| p.to_string_lossy().into_owned()).unwrap_or_else(|_| baza.to_string())
}

/// PATH z powłoki logowania. Program uruchomiony z menu KDE nie zawsze ma np. ~/.local/bin w PATH,
/// a tam instalują się agenci (claude, codex...). Na Windowsie zwykły PATH programu.
fn sciezka_startowa() -> &'static str {
    static P: OnceLock<String> = OnceLock::new();
    P.get_or_init(|| {
        let zwykla = std::env::var("PATH").unwrap_or_default();
        #[cfg(all(unix, not(target_os = "macos")))]
        {
            let powloka = std::env::var("SHELL").unwrap_or_else(|_| "/bin/bash".into());
            if let Ok(w) = std::process::Command::new(powloka).args(["-lc", "printf %s \"$PATH\""]).output() {
                let p = String::from_utf8_lossy(&w.stdout).trim().to_string();
                if w.status.success() && !p.is_empty() {
                    return p;
                }
            }
        }
        // macOS: program z Findera / Docka ma tylko /usr/bin:/bin:/usr/sbin:/sbin, a domyślna powłoka to zsh;
        // npm / nvm / Homebrew dopisują się zwykle w ~/.zshrc (tylko powłoka interaktywna - stąd -i). .zshrc może coś
        // wypisać, więc PATH między znacznikami; stdin pusty - żadna wtyczka nie czeka na odpowiedź.
        #[cfg(target_os = "macos")]
        {
            let powloka = std::env::var("SHELL").unwrap_or_else(|_| "/bin/zsh".into());
            let wynik = std::process::Command::new(powloka)
                .args(["-ilc", "printf '\\n@@SWARMDECK@@%s@@SWARMDECK@@\\n' \"$PATH\""])
                .stdin(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .output();
            if let Ok(w) = wynik
                && let Some(p) = String::from_utf8_lossy(&w.stdout).split("@@SWARMDECK@@").nth(1).map(str::trim).filter(|p| !p.is_empty())
            {
                return p.to_string();
            }
        }
        zwykla
    })
}

/// Odsiewa programy-zaślepki o nazwie agenta, np. `copilot` z VS Code (dowiązanie do code/bin/copilot-shim).
fn prawdziwy_program(p: &Path) -> bool {
    let cel = dunce::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    !cel.to_string_lossy().contains("copilot-shim")
}

fn znajdz_polecenie(polecenie: &str) -> Option<PathBuf> {
    let p = Path::new(polecenie);
    if p.is_absolute() {
        return p.exists().then(|| p.to_path_buf());
    }
    znajdz_w_katalogach(polecenie, std::env::split_paths(&sciezka()), cfg!(windows))
}

/// Windows: najpierw .exe / .cmd / .bat, bez rozszerzenia na końcu - npm kładzie obok `program.cmd` także
/// `program` (skrypt basha), którego Windows nie uruchomi (os error 193).
fn znajdz_w_katalogach(polecenie: &str, katalogi: impl Iterator<Item = PathBuf>, windows: bool) -> Option<PathBuf> {
    let rozszerzenia: &[&str] = if windows { &[".exe", ".cmd", ".bat", ""] } else { &[""] };
    katalogi.into_iter().find_map(|k| rozszerzenia.iter().map(|r| k.join(format!("{polecenie}{r}"))).find(|f| f.is_file()))
}

fn tryb_pokazowy() -> bool {
    std::env::var("SWARMDECK_DEMO").is_ok_and(|v| v == "1")
}

#[tauri::command]
fn ustaw_jezyk(app: AppHandle, jezyk: String) {
    jezyk::ustaw(&jezyk);
    // menu w zasobniku w nowym języku
    if let (Some(tray), Ok(menu)) = (app.tray_by_id("glowny"), menu_zasobnika(&app)) {
        let _ = tray.set_menu(Some(menu));
    }
}

/// Ustawienia programu (Ustawienia → Ogólne), ~/.config/pl.cyryllo.swarmdeck/program.json.
#[derive(Clone, Serialize, serde::Deserialize)]
#[serde(default)]
struct UstawieniaProgramu {
    /// ✕ chowa okno do zasobnika (agenci pracują dalej); koniec - „Zakończ” w menu zasobnika
    do_zasobnika: bool,
    /// hosty z ~/.ssh/config na listach połączeń - domyślnie nie (decyzja użytkownika: tam są np. wpisy dla gita)
    hosty_ssh_config: bool,
}

impl Default for UstawieniaProgramu {
    fn default() -> Self {
        Self { do_zasobnika: true, hosty_ssh_config: false }
    }
}

static DO_ZASOBNIKA: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

fn plik_programu(app: &AppHandle) -> Option<PathBuf> {
    app.path().app_config_dir().ok().map(|k| k.join("program.json"))
}

fn wczytaj_program(app: &AppHandle) -> UstawieniaProgramu {
    plik_programu(app).and_then(|p| std::fs::read_to_string(p).ok()).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

#[tauri::command]
fn ustawienia_programu(app: AppHandle) -> UstawieniaProgramu {
    wczytaj_program(&app)
}

#[tauri::command]
fn zapisz_ustawienia_programu(app: AppHandle, ustawienia: UstawieniaProgramu) -> Result<(), String> {
    DO_ZASOBNIKA.store(ustawienia.do_zasobnika, std::sync::atomic::Ordering::Relaxed);
    let plik = plik_programu(&app).ok_or("?")?;
    if let Some(k) = plik.parent() {
        std::fs::create_dir_all(k).map_err(|e| e.to_string())?;
    }
    std::fs::write(plik, serde_json::to_string_pretty(&ustawienia).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
}

#[derive(Clone, Serialize)]
struct PytanieZakonczenia {
    /// sesje, które pracują albo czekają - zakończenie programu je zatrzyma
    zajete: Vec<String>,
}

/// Koniec programu („Zakończ” w zasobniku albo ✕ bez minimalizowania): gdy jakiś agent pracuje albo czeka - najpierw
/// pytanie w oknie (interfejs pokazuje nazwy sesji, potwierdzenie woła `zakoncz_program`); inaczej od razu.
fn zakoncz_lub_zapytaj(app: &AppHandle) {
    let zajete: Vec<String> = app
        .state::<Sesje>()
        .0
        .lock()
        .unwrap()
        .iter()
        .filter(|(_, t)| !t.pomocniczy() && matches!(t.stan(), Stan::Pracuje | Stan::Czeka))
        .map(|(id, _)| id.clone())
        .collect();
    if zajete.is_empty() {
        app.exit(0);
        return;
    }
    pokaz_okno(app);
    let _ = app.emit("pytanie-zakonczenia", PytanieZakonczenia { zajete });
}

#[tauri::command]
fn zakoncz_program(app: AppHandle) {
    app.exit(0);
}

fn pokaz_okno(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        // Windows blokuje przejmowanie pierwszego planu przez proces w tle - samo set_focus zwykle tylko miga
        // na pasku zadań; chwilowe „zawsze na wierzchu” wyciąga okno przed inne
        #[cfg(windows)]
        let _ = w.set_always_on_top(true);
        let _ = w.set_focus();
        #[cfg(windows)]
        let _ = w.set_always_on_top(false);
    }
}

/// Okno na wierzch po kliknięciu powiadomienia. Linux / Wayland: z tokenem aktywacji od serwera powiadomień (GTK
/// przekazuje go kompozytorowi - xdg-activation), bez niego KDE nie pozwoli oknu wyjść przed inne. Tylko Linux
/// (Windows: pokaz_okno przy kliknięciu w toast).
#[cfg(target_os = "linux")]
fn pokaz_okno_z_tokenem(app: &AppHandle, token: Option<String>) {
    if let (Some(token), Some(w)) = (token, app.get_webview_window("main")) {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = app.run_on_main_thread(move || {
            use gtk::prelude::GtkWindowExt;
            if let Ok(okno) = w.gtk_window() {
                okno.set_startup_id(&token);
                okno.present();
            }
        });
        return;
    }
    pokaz_okno(app);
}

/// Okno na wierzch z menu zasobnika: na Linuksie z tokenem aktywacji, który Plasma dała ikonie przy otwieraniu menu.
fn pokaz_okno_z_zasobnika(app: &AppHandle) {
    #[cfg(target_os = "linux")]
    pokaz_okno_z_tokenem(app, powiadomienia::token_zasobnika());
    #[cfg(not(target_os = "linux"))]
    pokaz_okno(app);
}

/// Stany w menu zasobnika (kolejność jak na Pulpicie) z kolorowym kółkiem w kolorze stanu. Kółko jest emoji
/// w tekście: ikony pozycji (IconMenuItem) nie przechodzą przez appindicator do menu panelu, a ich tekst się wtedy
/// nie odświeża (sprawdzone przez D-Bus: GetLayout bez icon-data, liczby stały na 0).
const STANY_ZASOBNIKA: [(&str, &str); 4] = [("czeka", "🟠"), ("pracuje", "🔵"), ("gotowe", "🟢"), ("bezczynna", "⚪")];

fn nazwa_stanu(stan: &str) -> &'static str {
    match stan {
        "czeka" => tr("Czeka", "Waiting"),
        "pracuje" => tr("Pracuje", "Working"),
        "gotowe" => tr("Gotowe", "Done"),
        _ => tr("Bezczynna", "Idle"),
    }
}

fn pozycja_stanu(stan: &str, n: u32) -> String {
    let kolko = STANY_ZASOBNIKA.iter().find(|(s, _)| *s == stan).map(|(_, k)| *k).unwrap_or("⚪");
    format!("{kolko}  {}: {n}", nazwa_stanu(stan))
}

/// Pozycje menu zasobnika z liczbą sesji w każdym stanie (klik = Pulpit z tym stanem) - na Linuksie zamiast dymku
/// nad ikoną, którego appindicator nie obsługuje.
#[derive(Default)]
struct MenuStanu(Mutex<Vec<(&'static str, tauri::menu::MenuItem<tauri::Wry>)>>);

fn menu_zasobnika(app: &AppHandle) -> tauri::Result<tauri::menu::Menu<tauri::Wry>> {
    use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
    let menu = Menu::new(app)?;
    let mut stany = Vec::new();
    for (stan, _) in STANY_ZASOBNIKA {
        let p = MenuItem::with_id(app, format!("stan-{stan}"), pozycja_stanu(stan, 0), true, None::<&str>)?;
        menu.append(&p)?;
        stany.push((stan, p));
    }
    *app.state::<MenuStanu>().0.lock().unwrap() = stany;
    menu.append(&PredefinedMenuItem::separator(app)?)?;
    menu.append(&MenuItem::with_id(app, "pokaz", tr("Pokaż SwarmDeck", "Show SwarmDeck"), true, None::<&str>)?)?;
    menu.append(&PredefinedMenuItem::separator(app)?)?;
    menu.append(&MenuItem::with_id(app, "koniec", tr("Zakończ", "Quit"), true, None::<&str>)?)?;
    Ok(menu)
}

/// Ikona w zasobniku: klik pokazuje okno; menu - liczby sesji w każdym stanie (klik = Pulpit z tym stanem), „Pokaż”,
/// „Zakończ”; kropka na ikonie, gdy coś czeka (stan_zasobnika).
fn utworz_zasobnik(app: &AppHandle) -> tauri::Result<()> {
    use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
    let Some(ikona) = ikona_zasobnika() else { return Ok(()) };
    TrayIconBuilder::with_id("glowny")
        .icon(ikona)
        .tooltip("SwarmDeck")
        .menu(&menu_zasobnika(app)?)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, e| match e.id.as_ref() {
            "pokaz" => pokaz_okno_z_zasobnika(app),
            "koniec" => zakoncz_lub_zapytaj(app),
            id if id.starts_with("stan-") => {
                pokaz_okno_z_zasobnika(app);
                let _ = app.emit("pulpit-ze-stanem", &id["stan-".len()..]);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, e| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                pokaz_okno(tray.app_handle());
            }
        })
        .build(app)?;
    Ok(())
}

/// Ikona do zasobnika: maskotka z ikony programu (packaging/ikona.png zmniejszona do 64 px; prośba użytkownika -
/// wcześniejsza pszczoła w sześciokącie nie pasowała do reszty).
fn ikona_zasobnika() -> Option<tauri::image::Image<'static>> {
    tauri::image::Image::from_bytes(include_bytes!("../icons/zasobnik.png")).ok().map(|i| i.to_owned())
}

/// Ikona zasobnika z bursztynową kropką w rogu (coś czeka).
fn ikona_z_kropka() -> Option<tauri::image::Image<'static>> {
    let baza = ikona_zasobnika()?;
    let (w, h) = (baza.width() as i64, baza.height() as i64);
    let mut px = baza.rgba().to_vec();
    let (cx, cy, r) = (w * 3 / 4, h * 3 / 4, w * 23 / 100);
    for y in 0..h {
        for x in 0..w {
            let d2 = (x - cx).pow(2) + (y - cy).pow(2);
            let kolor: Option<[u8; 4]> = if d2 <= (r - w / 16).pow(2) {
                Some([0xf0, 0xb4, 0x53, 0xff]) // bursztyn „czeka”
            } else if d2 <= r.pow(2) {
                Some([0x1b, 0x1e, 0x22, 0xff]) // gruba ciemna obwódka - bez niej bursztyn ginie na pomarańczowej ikonie
            } else {
                None
            };
            if let Some(k) = kolor {
                let i = ((y * w + x) * 4) as usize;
                px[i..i + 4].copy_from_slice(&k);
            }
        }
    }
    Some(tauri::image::Image::new_owned(px, w as u32, h as u32))
}

/// „pracuje 3 · czeka 1 · gotowe 2” (tylko niezerowe; kolejność jak na Pulpicie: czeka pierwsze).
fn liczniki_stanow(pracuje: u32, czeka: u32, gotowe: u32, bezczynna: u32) -> String {
    let czesci: Vec<String> = [
        (czeka, tr("czeka", "waiting")),
        (pracuje, tr("pracuje", "working")),
        (gotowe, tr("gotowe", "done")),
        (bezczynna, tr("bezczynna", "idle")),
    ]
    .iter()
    .filter(|(n, _)| *n > 0)
    .map(|(n, nazwa)| format!("{nazwa} {n}"))
    .collect();
    if czesci.is_empty() { tr("Brak sesji", "No sessions").into() } else { czesci.join(" · ") }
}

/// Ikona w zasobniku: kropka, gdy coś czeka; liczniki stanów w dymku (Windows) i w pierwszej pozycji menu (wszędzie).
#[tauri::command]
fn stan_zasobnika(app: AppHandle, pracuje: u32, czeka: u32, gotowe: u32, bezczynna: u32) {
    let Some(tray) = app.tray_by_id("glowny") else { return };
    let ikona = if czeka > 0 { ikona_z_kropka() } else { ikona_zasobnika() };
    let _ = tray.set_icon(ikona);
    let liczniki = liczniki_stanow(pracuje, czeka, gotowe, bezczynna);
    let _ = tray.set_tooltip(Some(format!("SwarmDeck · {liczniki}")));
    for (stan, p) in app.state::<MenuStanu>().0.lock().unwrap().iter() {
        let n = match *stan {
            "czeka" => czeka,
            "pracuje" => pracuje,
            "gotowe" => gotowe,
            _ => bezczynna,
        };
        let _ = p.set_text(pozycja_stanu(stan, n));
    }
}

/// Zdarzenie „otworz-sesje” po kliknięciu powiadomienia (Linux: akcja „Pokaż”, Windows: klik w toast).
#[cfg(any(target_os = "linux", windows))]
#[derive(Clone, Serialize)]
struct OtworzSesje {
    id: String,
}

/// Powiadomienie na pulpicie. Klik przenosi do sesji (okno na wierzch + zdarzenie „otworz-sesje” dla interfejsu):
/// na Linuksie akcja „Pokaż”, na Windowsie klik w dymek (toast). Gdzie indziej zwykłe powiadomienie wtyczki.
#[tauri::command]
fn powiadom(app: AppHandle, id: String, tytul: String, tresc: String) {
    // tryb pokazowy (zrzuty, testy) nie wysyła powiadomień na prawdziwy pulpit użytkownika - tylko ślad do testów
    if tryb_pokazowy() {
        eprintln!("swarmdeck: powiadomienie (pokaz): {tytul}");
        return;
    }
    #[cfg(target_os = "linux")]
    {
        std::thread::spawn(move || {
            let app2 = app.clone();
            let id2 = id.clone();
            let wynik = powiadomienia::pokaz(&tytul, &tresc, tr("Pokaż", "Show"), move |token| {
                pokaz_okno_z_tokenem(&app2, token);
                let _ = app2.emit("otworz-sesje", OtworzSesje { id: id2 });
            });
            // brak usługi powiadomień przez D-Bus - jak dotąd, przez bibliotekę (bez wyciągania okna na wierzch)
            if wynik.is_err()
                && let Ok(uchwyt) = notify_rust::Notification::new().appname("SwarmDeck").summary(&tytul).body(&tresc).icon("swarmdeck").action("default", tr("Pokaż", "Show")).show()
            {
                uchwyt.wait_for_action(|akcja| {
                    if akcja == "default" {
                        pokaz_okno(&app);
                        let _ = app.emit("otworz-sesje", OtworzSesje { id: id.clone() });
                    }
                });
            }
        });
    }
    #[cfg(windows)]
    {
        // AppUserModelID = identyfikator programu (skrót z instalatora) - jak we wtyczce; klik wraca do NASZEGO procesu
        let app2 = app.clone();
        let wynik = tauri_winrt_notification::Toast::new(&app.config().identifier)
            .title(&tytul)
            .text1(&tresc)
            .on_activated(move |_| {
                pokaz_okno(&app2);
                let _ = app2.emit("otworz-sesje", OtworzSesje { id: id.clone() });
                Ok(())
            })
            .show();
        if wynik.is_err() {
            use tauri_plugin_notification::NotificationExt;
            let _ = app.notification().builder().title(tytul).body(tresc).show();
        }
    }
    #[cfg(not(any(target_os = "linux", windows)))]
    {
        use tauri_plugin_notification::NotificationExt;
        let _ = id;
        let _ = app.notification().builder().title(tytul).body(tresc).show();
    }
}

fn plik_agentow(app: &AppHandle) -> Option<PathBuf> {
    app.path().app_config_dir().ok().map(|k| k.join("agenci.json"))
}

fn wczytaj_agentow(app: &AppHandle) -> profil::UstawieniaAgentow {
    plik_agentow(app).and_then(|p| std::fs::read_to_string(p).ok()).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

/// Profile wbudowane ze zmianami z ekranu Agenci + własni agenci.
fn wszystkie_profile(app: &AppHandle) -> Vec<Profil> {
    profil::wszystkie(&wczytaj_agentow(app))
}

#[tauri::command]
fn ustawienia_agentow(app: AppHandle) -> profil::UstawieniaAgentow {
    wczytaj_agentow(&app)
}

/// Zapis zmian profili i własnych agentów; zły wzorzec (wyrażenie regularne) = błąd z jego treścią.
#[tauri::command]
fn zapisz_ustawienia_agentow(app: AppHandle, ustawienia: profil::UstawieniaAgentow) -> Result<(), String> {
    for p in profil::wszystkie(&ustawienia) {
        p.reguly().map_err(|e| format!("{}: {e}", p.nazwa))?;
    }
    let plik = plik_agentow(&app).ok_or("?")?;
    if let Some(k) = plik.parent() {
        std::fs::create_dir_all(k).map_err(|e| e.to_string())?;
    }
    std::fs::write(plik, serde_json::to_string_pretty(&ustawienia).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
}

#[derive(Serialize)]
struct StanAgenta {
    id: String,
    nazwa: String,
    opis: String,
    metoda: agenci::Metoda,
    /// polecenia (do dymków przy przyciskach)
    instalacja: String,
    aktualizacja: String,
    odinstalowanie: String,
    zainstalowany: bool,
    wersja: Option<String>,
    /// czego brakuje do instalacji (npm, uv...) - None = można
    brakuje: Option<String>,
}

/// Katalog agentów: zainstalowany? wersja? (`--version` każdego - w osobnym wątku, nie blokuje okna)
#[tauri::command]
async fn agenci_stan() -> Vec<StanAgenta> {
    tauri::async_runtime::spawn_blocking(|| {
        agenci::KATALOG
            .iter()
            .map(|a| {
                let program = znajdz_polecenie(a.program).filter(|p| prawdziwy_program(p));
                let wersja = program.as_ref().and_then(|p| agenci::wersja(p, &sciezka()));
                StanAgenta {
                    id: a.id.into(),
                    nazwa: a.nazwa.into(),
                    opis: if jezyk::angielski() { a.opis_en } else { a.opis_pl }.into(),
                    metoda: a.metoda,
                    instalacja: agenci::polecenie(a, agenci::Akcja::Instaluj),
                    aktualizacja: agenci::polecenie(a, agenci::Akcja::Aktualizuj),
                    odinstalowanie: agenci::polecenie(a, agenci::Akcja::Odinstaluj),
                    // bez wersji = to nie ten program (np. nakładka „copilot” z VS Code, która tylko odsyła do instalacji)
                    zainstalowany: wersja.is_some(),
                    wersja,
                    brakuje: agenci::brakuje(a, |p| znajdz_polecenie(p).is_some()),
                }
            })
            .collect()
    })
    .await
    .unwrap_or_default()
}

/// Najnowsze wersje z rejestru npm / PyPI (id -> wersja; brak sieci = pusto).
#[derive(Serialize)]
struct WydanieProgramu {
    wersja: String,
    adres: String,
}

/// Najnowsze wydanie SwarmDecka z GitHuba - tylko na Windowsie i macOS (na Linuksie aktualizacje daje apt z deb.cyryllo.pl).
/// SWARMDECK_SPRAWDZ_WYDANIE=1 wymusza sprawdzenie (testy, zrzuty). Porównanie z bieżącą wersją robi interfejs.
#[tauri::command]
async fn najnowsze_wydanie() -> Option<WydanieProgramu> {
    if !cfg!(any(windows, target_os = "macos")) && std::env::var("SWARMDECK_SPRAWDZ_WYDANIE").is_err() {
        return None;
    }
    tauri::async_runtime::spawn_blocking(|| {
        let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(10))).build().into();
        // GitHub wymaga nagłówka User-Agent - ogólna nazwa programu, bez danych użytkownika
        let json: serde_json::Value = agent
            .get("https://api.github.com/repos/cyryllo/SwarmDeck/releases/latest")
            .header("User-Agent", "SwarmDeck")
            .header("Accept", "application/vnd.github+json")
            .call()
            .ok()?
            .body_mut()
            .read_json()
            .ok()?;
        let wersja = json["tag_name"].as_str()?.trim_start_matches('v').to_string();
        let adres = json["html_url"].as_str().unwrap_or("https://github.com/cyryllo/SwarmDeck/releases/latest").to_string();
        Some(WydanieProgramu { wersja, adres })
    })
    .await
    .ok()
    .flatten()
}

#[tauri::command]
async fn najnowsze_wersje() -> HashMap<String, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let watki: Vec<_> = agenci::KATALOG.iter().map(|a| (a.id, std::thread::spawn(move || agenci::najnowsza(a)))).collect();
        watki.into_iter().filter_map(|(id, w)| w.join().ok().flatten().map(|v| (id.to_string(), v))).collect()
    })
    .await
    .unwrap_or_default()
}

/// Instalacja / aktualizacja / odinstalowanie agenta; każda linia wyjścia idzie kanałem do interfejsu.
#[tauri::command]
async fn akcja_agenta(id: String, akcja: agenci::Akcja, wyjscie: Channel<String>) -> Result<i32, String> {
    let a = agenci::agent(&id).ok_or_else(|| format!("{}: {id}", tr("nieznany agent", "unknown agent")))?;
    let polecenie = agenci::polecenie(a, akcja);
    let _ = wyjscie.send(format!("$ {polecenie}"));
    tauri::async_runtime::spawn_blocking(move || agenci::wykonaj(&polecenie, &sciezka(), |l| {
        let _ = wyjscie.send(l);
    }))
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn profile(app: AppHandle) -> Vec<ProfilInfo> {
    wszystkie_profile(&app)
        .into_iter()
        .filter(|p| p.id != "udawany" || tryb_pokazowy() || cfg!(debug_assertions))
        .map(|p| ProfilInfo {
            dostepny: znajdz_polecenie(&p.polecenie).is_some_and(|x| prawdziwy_program(&x)),
            okno_dostepne: p.acp.as_ref().is_some_and(|a| znajdz_polecenie(&a.polecenie).is_some()),
            wznawia: p.wznawia(),
            profil: p,
        })
        .collect()
}

#[derive(Serialize)]
struct Start {
    katalog_domowy: String,
    tryb_pokazowy: bool,
    /// Tylko do zrzutów w trybie pokazowym: od razu otwórz ekran (nowa / pulpit / sesja).
    widok_pokazowy: Option<String>,
    /// Tryb pokazowy: katalog projektu dla udawanych sesji (domyślnie katalog domowy).
    katalog_pokazowy: Option<String>,
    /// Tryb pokazowy: język interfejsu na zrzuty (pl / en) - bez zapisywania wyboru użytkownika.
    jezyk_pokazowy: Option<String>,
    /// SWARMDECK_POMIAR=1: po każdym przełączeniu zestawu czas i szczegóły na dolnym pasku (diagnoza wolnego przełączania).
    pomiar: bool,
}

#[tauri::command]
fn start(app: AppHandle) -> Start {
    let dom = app.path().home_dir().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
    Start { katalog_domowy: dom, tryb_pokazowy: tryb_pokazowy(), // kopia do testów (SWARMDECK_OSOBNO) też może otworzyć widok, np. ustawienia:wiedza - zrzuty z prawdziwymi danymi
        widok_pokazowy: std::env::var("SWARMDECK_DEMO_WIDOK").ok().filter(|_| tryb_pokazowy() || std::env::var_os("SWARMDECK_OSOBNO").is_some()),
        katalog_pokazowy: std::env::var("SWARMDECK_DEMO_KATALOG").ok().filter(|_| tryb_pokazowy()),
        jezyk_pokazowy: std::env::var("SWARMDECK_DEMO_JEZYK").ok().filter(|_| tryb_pokazowy() || std::env::var_os("SWARMDECK_OSOBNO").is_some()),
        pomiar: std::env::var_os("SWARMDECK_POMIAR").is_some(),
    }
}

/// SWARMDECK_POMIAR=<plik>: linia pomiaru dopisana do pliku (diagnoza bez zrzutów ekranu).
#[tauri::command]
fn pomiar_zapisz(tekst: String) {
    use std::io::Write;
    let Some(plik) = std::env::var_os("SWARMDECK_POMIAR").filter(|p| Path::new(p).is_absolute()) else { return };
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(plik) {
        let _ = writeln!(f, "{tekst}");
    }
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
    // tryb pokazowy (zrzuty do instrukcji i na stronę) - przykładowe katalogi zamiast prawdziwych projektów
    if tryb_pokazowy() {
        let dom = app.path().home_dir().unwrap_or_default();
        let katalogi = if jezyk::angielski() { ["shop", "blog", "api", "app"] } else { ["sklep", "blog", "api", "aplikacja"] };
        let projekty = tr("Projekty", "Projects");
        return katalogi.iter().map(|k| dom.join(projekty).join(k).to_string_lossy().into_owned()).collect();
    }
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

fn plik_ssh(app: &AppHandle) -> Option<PathBuf> {
    app.path().app_config_dir().ok().map(|k| k.join("ssh.json"))
}

/// Hosty z ~/.ssh/config (SwarmDeck go tylko czyta).
fn hosty_configu(app: &AppHandle) -> Vec<ssh::HostConfigu> {
    app.path().home_dir().ok().and_then(|d| std::fs::read_to_string(d.join(".ssh").join("config")).ok()).map(|t| ssh::z_configu(&t)).unwrap_or_default()
}

#[derive(Serialize)]
struct PolaczeniaSsh {
    zapisane: Vec<ssh::Polaczenie>,
    z_configu: Vec<ssh::HostConfigu>,
}

#[tauri::command]
fn polaczenia_ssh(app: AppHandle) -> PolaczeniaSsh {
    // tryb pokazowy - przykładowe serwery zamiast zapisanych i ~/.ssh/config użytkownika
    if tryb_pokazowy() {
        let p = |id: &str, nazwa: &str, host: &str, port: &str, u: &str, k: &str| ssh::Polaczenie {
            id: id.into(), nazwa: nazwa.into(), host: host.into(), port: port.into(), uzytkownik: u.into(), klucz: k.into(), ..Default::default()
        };
        let w_grupie = |mut x: ssh::Polaczenie, rodzaj: &str, grupa: &str| {
            x.rodzaj = rodzaj.into();
            x.grupa = grupa.into();
            x
        };
        return PolaczeniaSsh {
            zapisane: vec![
                p("p1", tr("Serwer domowy", "Home server"), "192.168.1.20", "22", "dev", ""),
                p("p2", "GPU (Ollama)", "10.0.0.7", "2222", "dev", "~/.ssh/id_ed25519"),
                w_grupie(p("p3", "gitlab", "10.0.0.12", "", "admin", ""), "ssh", tr("Serwery Linux", "Linux servers")),
                w_grupie(p("p4", "dev-docker", "10.0.1.5", "", "dev", ""), "ssh", tr("Serwery Linux\\Testowe", "Linux servers\\Test")),
                w_grupie(p("p5", "AD / DNS", "10.0.2.10", "3389", "Administrator", ""), "rdp", "Windows Server"),
                w_grupie(p("p6", tr("Kiosk recepcja", "Reception kiosk"), "10.0.2.30", "5900", "", ""), "vnc", "Windows Server"),
            ],
            z_configu: if !wczytaj_program(&app).hosty_ssh_config { vec![] } else { vec![ssh::HostConfigu { polaczenie: p("config:vps", "vps", "vps", "", "root", ""), adres: "vps.example.com".into() }] },
        };
    }
    let z_configu = if wczytaj_program(&app).hosty_ssh_config { hosty_configu(&app) } else { vec![] };
    PolaczeniaSsh { zapisane: plik_ssh(&app).map(|p| ssh::wczytaj(&p)).unwrap_or_default(), z_configu }
}

/// Zapis listy połączeń (bez haseł - tych SwarmDeck nigdy nie dostaje).
#[tauri::command]
fn zapisz_polaczenia_ssh(app: AppHandle, lista: Vec<ssh::Polaczenie>) -> Result<(), String> {
    let plik = plik_ssh(&app).ok_or("brak katalogu ustawień")?;
    zapisz_prywatnie(&plik, &serde_json::to_string_pretty(&lista).map_err(|e| e.to_string())?)
}

/// Podgląd importu połączeń z pliku CSV Remote Desktop Managera (nic nie zapisuje; hasła pomijane).
#[tauri::command]
fn import_polaczen_csv(sciezka: String) -> Result<ssh::PodgladImportu, String> {
    let dane = std::fs::read(&sciezka).map_err(|e| format!("{sciezka}: {e}"))?;
    if dane.len() > 20 * 1024 * 1024 {
        return Err(tr("plik jest za duży jak na listę połączeń", "the file is too large for a connection list").into());
    }
    ssh::z_csv_rdm(&String::from_utf8_lossy(&dane)).map_err(|e| if jezyk::angielski() { "this is not a CSV export from Remote Desktop Manager (no ConnectionType, Name, Host columns)".into() } else { e })
}

/// RDP / VNC: otwiera połączenie w programie pulpitu zdalnego (KRDC / Remmina / xfreerdp, Windows: mstsc).
/// Zwraca nazwę użytego programu.
#[tauri::command]
fn polacz_pulpit(app: AppHandle, id: String) -> Result<String, String> {
    // pokaz: przykładowe połączenia nie są w ssh.json, a programu i tak nie uruchamiamy
    if tryb_pokazowy() {
        return Ok("krdc".into());
    }
    let p = znajdz_polaczenie(&app, &id).ok_or(tr("nie ma takiego połączenia", "no such connection"))?;
    if cfg!(target_os = "macos") {
        return polacz_pulpit_mac(&p);
    }
    let (program, argumenty) = ssh::polecenie_pulpitu(&p, cfg!(windows), znajdz_polecenie).ok_or_else(|| {
        if cfg!(windows) {
            tr("brak programu VNC - zainstaluj np. TigerVNC (vncviewer)", "no VNC program - install e.g. TigerVNC (vncviewer)").to_string()
        } else {
            tr("brak programu pulpitu zdalnego - zainstaluj KRDC, Remminę albo FreeRDP", "no remote desktop program - install KRDC, Remmina or FreeRDP").to_string()
        }
    })?;
    let mut proces = std::process::Command::new(&program);
    proces.args(&argumenty).env("PATH", sciezka()).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    let mut dziecko = proces.spawn().map_err(|e| format!("{}: {e}", program.display()))?;
    // program żyje osobno; czekamy w tle, żeby nie zostawić procesu-zombie
    std::thread::spawn(move || {
        let _ = dziecko.wait();
    });
    Ok(program.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default())
}

/// macOS: `open` z adresem vnc:// albo z plikiem .rdp (w katalogu tymczasowym). `open` kończy się od razu i zwraca
/// błąd, gdy w systemie nie ma programu do takiego adresu / pliku - wtedy podpowiedź, co doinstalować.
fn polacz_pulpit_mac(p: &ssh::Polaczenie) -> Result<String, String> {
    let (mut argumenty, plik_rdp) = ssh::pulpit_mac(p).ok_or(tr("to nie jest połączenie RDP ani VNC", "not an RDP or VNC connection"))?;
    let rdp = plik_rdp.is_some();
    if let Some(tresc) = plik_rdp {
        let nazwa: String = p.id.chars().map(|z| if z.is_ascii_alphanumeric() { z } else { '-' }).collect();
        let plik = std::env::temp_dir().join(format!("swarmdeck-{nazwa}.rdp"));
        std::fs::write(&plik, tresc).map_err(|e| format!("{}: {e}", plik.display()))?;
        argumenty.push(plik.to_string_lossy().into_owned());
    }
    let wynik = std::process::Command::new("/usr/bin/open").args(&argumenty).stdin(std::process::Stdio::null()).output().map_err(|e| format!("open: {e}"))?;
    if !wynik.status.success() {
        return Err(if rdp {
            tr("brak programu RDP - zainstaluj „Windows App” z App Store", "no RDP program - install \"Windows App\" from the App Store").to_string()
        } else {
            String::from_utf8_lossy(&wynik.stderr).trim().to_string()
        });
    }
    Ok(if rdp { "windows-app" } else { "screen-sharing" }.into())
}

/// Połączenie po id: zapisane albo „config:<alias>” z ~/.ssh/config.
fn znajdz_polaczenie(app: &AppHandle, id: &str) -> Option<ssh::Polaczenie> {
    let zapisane = plik_ssh(app).map(|p| ssh::wczytaj(&p)).unwrap_or_default();
    zapisane.into_iter().find(|p| p.id == id).or_else(|| hosty_configu(app).into_iter().map(|h| h.polaczenie).find(|p| p.id == id))
}

#[derive(serde::Deserialize)]
struct UstawieniaCzatu {
    adres: String,
    klucz: String,
    model: String,
}

/// Zmienne `swarmdeck-czat` (Ollama / LiteLLM) - te same w terminalu i w panelu okienkowym: adres, klucz, model,
/// język, plik z przełącznikami dostępu (zmieniany w trakcie - ustaw_dostep); adres i model zapamiętane w źródłach.
fn zmienne_czatu(app: &AppHandle, id: &str, rodzaj: Rodzaj, c: Option<&UstawieniaCzatu>, dostep: Option<Przelaczniki>, zapamietuj: bool) -> Result<Vec<(String, String)>, String> {
    let c = c.ok_or(tr("dla tego agenta trzeba podać adres i model", "this agent needs an address and a model"))?;
    if c.model.is_empty() {
        return Err(tr("nie wybrano modelu", "no model chosen").into());
    }
    use swarmdeck_czat as czat;
    let nazwa_rodzaju = if rodzaj == Rodzaj::Litellm { "litellm" } else { "ollama" };
    let mut zmienne = vec![
        (czat::ZM_RODZAJ.into(), nazwa_rodzaju.into()),
        (czat::ZM_ADRES.into(), c.adres.clone()),
        (czat::ZM_KLUCZ.into(), c.klucz.clone()),
        (czat::ZM_MODEL.into(), c.model.clone()),
        (czat::ZM_JEZYK.into(), if jezyk::angielski() { "en" } else { "pl" }.into()),
    ];
    app.state::<Dostepy>().0.lock().unwrap().insert(id.to_string(), dostep.unwrap_or_default());
    zapisz_dostep(app, id)?;
    if let Some(p) = plik_dostepu(app, id) {
        zmienne.push((czat::ZM_DOSTEP.into(), p.to_string_lossy().into_owned()));
    }
    // rozmowy czatu w oknie (wracają po ponownym uruchomieniu - session/load)
    if let Ok(k) = app.path().app_data_dir() {
        zmienne.push((czat::acp::ZM_HISTORIA.into(), k.join("rozmowy-czatu").to_string_lossy().into_owned()));
    }
    if let Some(plik) = plik_zrodel(app).filter(|_| zapamietuj) {
        let mut lista = wczytaj_zrodla(app);
        zrodla::zapamietaj(&mut lista, rodzaj, &c.adres, &c.klucz, &c.model);
        let _ = zrodla::zapisz(&plik, &lista);
    }
    Ok(zmienne)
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
    dostep: Option<Przelaczniki>,
    ssh: Option<ssh::SesjaSsh>,
    pomocniczy: Option<bool>,
    wyjscie: Channel<InvokeResponseBody>,
) -> Result<(), String> {
    let profile = wszystkie_profile(&app);
    let mut p = profile.iter().find(|x| x.id == profil).cloned().ok_or_else(|| format!("{}: {profil}", tr("nieznany agent", "unknown agent")))?;
    // SSH: lokalnie tylko `ssh` w katalogu domowym; katalog projektu i agent są na serwerze
    let zdalna = p.id == "ssh";
    let katalog = if zdalna { app.path().home_dir().map_err(|e| e.to_string())? } else { PathBuf::from(&katalog) };
    if zdalna {
        let s = ssh.ok_or(tr("nie wybrano połączenia SSH", "no SSH connection chosen"))?;
        let polaczenie = znajdz_polaczenie(&app, &s.polaczenie).ok_or(tr("nie ma takiego połączenia SSH", "no such SSH connection"))?;
        let agent = match s.agent.as_deref().filter(|a| !a.is_empty()) {
            Some(a) => Some(profile.iter().find(|x| x.id == a).cloned().ok_or_else(|| format!("{}: {a}", tr("nieznany agent", "unknown agent")))?),
            None => None,
        };
        let polecenie = match &agent {
            Some(a) => ssh::linia_polecenia(&a.polecenie, &a.argumenty),
            None => s.polecenie.clone(),
        };
        let argumenty_ssh = ssh::argumenty(&polaczenie, ssh::polecenie_zdalne(&s.katalog, &polecenie), Some(&katalog));
        p = ssh::profil_zdalny(&p, agent.as_ref(), argumenty_ssh);
    }
    if !katalog.is_dir() {
        return Err(format!("{}: {}", tr("nie ma katalogu", "no such folder"), katalog.display()));
    }
    let mut zmienne = vec![("PATH".to_string(), sciezka()), ("SWARMDECK_SESJA".to_string(), id.clone())];
    // tryb pokazowy: powłoka bez plików startowych użytkownika i z neutralnym monitem (zrzuty bez nazwy komputera)
    if tryb_pokazowy() && p.id == "powloka" && cfg!(unix) {
        p.polecenie = "bash".into();
        p.argumenty = vec!["--norc".into(), "--noprofile".into()];
        zmienne.push(("PS1".into(), "\\[\\e[32m\\]dev@swarmdeck\\[\\e[0m\\]:\\[\\e[94m\\]\\w\\[\\e[0m\\]$ ".into()));
    }
    // udawany agent (testy, tryb pokazowy) mówi w języku interfejsu - zrzuty po polsku i po angielsku
    zmienne.push(("UDAWANY_JEZYK".to_string(), if jezyk::angielski() { "en" } else { "pl" }.to_string()));
    // Tryb pokazowy nie zaśmieca ostatnio używanych katalogów i modeli użytkownika.
    let zapamietuj = !tryb_pokazowy();
    // zmienne z profilu (ekran Agenci)
    zmienne.extend(p.zmienne.iter().filter_map(|z| z.split_once('=')).map(|(k, v)| (k.trim().to_string(), v.to_string())));
    if p.czat.is_none() && zapamietuj && !zdalna && pomocniczy != Some(true) {
        zapamietaj_katalog(&app, &katalog.to_string_lossy());
    }
    if let Some(rodzaj) = p.czat {
        zmienne.extend(zmienne_czatu(&app, &id, rodzaj, czat.as_ref(), dostep, zapamietuj)?);
    }
    // np. Claude Code: --session-id <uuid> przy nowej sesji, --resume <uuid> po ponownym uruchomieniu SwarmDecka
    let mut argumenty_wszystkie = p.argumenty_startu(sesja_agenta.as_deref(), wznow);
    // hooki agenta (Claude Code): zdarzenia trafiają do pliku sesji, czytanego razem z oceną stanu
    let plik_zdarzen = p.hooki.then(|| app.path().app_cache_dir().ok()).flatten().map(|k| k.join("zdarzenia").join(format!("{id}.jsonl")));
    if let Some(plik) = &plik_zdarzen {
        if let Some(k) = plik.parent() {
            let _ = std::fs::create_dir_all(k);
        }
        let _ = std::fs::write(plik, ""); // od zera - stare zdarzenia nie należą do tej sesji
        zmienne.push((swarmdeck_czat::ZM_ZDARZENIA.into(), plik.to_string_lossy().into_owned()));
        // własny pasek stanu użytkownika - `swarmdeck-czat --pasek` woła go sam (nasz pasek zastępuje jego ustawienie)
        let katalog_claude = std::env::var_os("CLAUDE_CONFIG_DIR").map(PathBuf::from).or_else(|| app.path().home_dir().ok().map(|d| d.join(".claude")));
        if let Some(pasek) = katalog_claude.and_then(|k| limity::pasek_uzytkownika(&katalog, &k)) {
            zmienne.push((swarmdeck_czat::ZM_PASEK.into(), pasek));
        }
        argumenty_wszystkie.extend(["--settings".to_string(), profil::ustawienia_hookow(&profil::program_czatu())]);
    }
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
            if app2.state::<Dostepy>().0.lock().unwrap().remove(&id2).is_some()
                && let Some(p) = plik_dostepu(&app2, &id2)
            {
                let _ = std::fs::remove_file(p);
            }
            let _ = app2.emit("sesja-koniec", KoniecSesji { id: id2, kod });
        },
    )?;
    if let Some(plik) = plik_zdarzen {
        t.ustaw_plik_zdarzen(plik);
    }
    if zdalna {
        t.ustaw_bez_plikow();
    }
    // udawany agent dostaje zadanie w argumencie, nie z klawiatury - Pulpit pokazuje je jak wpisane
    if profil == "udawany" && let Some(zadanie) = argumenty.first() {
        t.ustaw_polecenie(zadanie);
    }
    // powłoka na dole widoku sesji (przycisk „Terminal”) - nie jest sesją
    if pomocniczy == Some(true) {
        t.ustaw_pomocniczy();
    }
    sesje.0.lock().unwrap().insert(id, t);
    Ok(())
}

/// Narzędzie agenta po ludzku, w języku interfejsu: nazwa czynności + polecenie albo plik (względem projektu).
fn opis_narzedzia(narzedzie: &str, wejscie: &serde_json::Value, katalog: &Path) -> String {
    let nazwa = match narzedzie {
        "Bash" | "PowerShell" => tr("Polecenie", "Command"),
        "Write" => tr("Zapis pliku", "Write file"),
        "Edit" | "MultiEdit" => tr("Zmiana pliku", "Edit file"),
        "NotebookEdit" => tr("Zmiana notatnika", "Edit notebook"),
        "Read" => tr("Odczyt pliku", "Read file"),
        "WebFetch" => tr("Strona", "Web page"),
        "WebSearch" => tr("Wyszukiwanie w internecie", "Web search"),
        "Task" | "Agent" => tr("Podagent", "Subagent"),
        "Glob" | "Grep" => tr("Szukanie w plikach", "File search"),
        _ => "",
    };
    let nazwa = if nazwa.is_empty() { narzedzie.to_string() } else { nazwa.to_string() };
    let szczegol = ["command", "file_path", "notebook_path", "url", "query", "pattern", "description"]
        .iter()
        .find_map(|k| wejscie[*k].as_str())
        .unwrap_or("");
    // ścieżka w projekcie zamiast pełnej ścieżki
    let szczegol = Path::new(szczegol).strip_prefix(katalog).map_or(szczegol.to_string(), |p| p.to_string_lossy().into_owned());
    let szczegol: String = szczegol.lines().next().unwrap_or("").chars().take(120).collect();
    if szczegol.is_empty() { nazwa } else { format!("{nazwa}: {szczegol}") }
}

#[derive(Clone, Serialize)]
struct SesjaAgenta {
    id: String,
    sesja: String,
}

/// Zdarzenie z hooka agenta (Claude Code) -> stan sesji, zadanie, zmienione pliki, komunikat, id rozmowy.
fn obsluz_zdarzenie(app: &AppHandle, id: &str, t: &Terminal, z: &serde_json::Value) {
    // limity planu z paska stanu (`swarmdeck-czat --pasek`), nie zdarzenie hooka
    if let Some(l) = z.get("swarmdeck_limity") {
        nowe_limity(app, id, l);
        return;
    }
    let tekst = |v: &serde_json::Value| v.as_str().unwrap_or("").to_string();
    let wejscie = &z["tool_input"];
    // czego dotyczy narzędzie - po polsku (powiadomienia, Pulpit): „Polecenie: npm test”, „Zapis pliku: src/a.txt”
    let opis_narzedzia = || opis_narzedzia(&tekst(&z["tool_name"]), wejscie, &t.katalog);
    if let Some(zd) = stan::z_hooka(z) {
        t.zdarzenie_agenta(zd);
    }
    match z["hook_event_name"].as_str().unwrap_or("") {
        "SessionStart" => {
            // nowa rozmowa (start, /clear, wznowienie) - zapamiętujemy jej id do wznawiania po restarcie programu
            if let Some(s) = z["session_id"].as_str() {
                let _ = app.emit("sesja-agenta", SesjaAgenta { id: id.into(), sesja: s.into() });
            }
        }
        "UserPromptSubmit" => {
            t.ustaw_polecenie(&tekst(&z["prompt"]));
            t.ustaw_komunikat(None);
        }
        "PostToolUse" => {
            // odpowiedź na pytanie / plan przyjęty - komunikat „czeka” już nieaktualny
            if stan::czeka_na_czlowieka(z) {
                t.ustaw_komunikat(None);
            }
            // plik zmieniony przez agenta - pewne przypisanie do tej sesji (lepsze niż zgadywanie po czasie)
            if matches!(z["tool_name"].as_str(), Some("Write" | "Edit" | "MultiEdit" | "NotebookEdit")) {
                let plik = wejscie["file_path"].as_str().or(wejscie["notebook_path"].as_str()).unwrap_or("");
                if let Ok(p) = dunce::canonicalize(plik) {
                    let stan = app.state::<KtoZmienil>();
                    let mut pamiec = stan.0.lock().unwrap();
                    let wpis = pamiec.entry(p).or_default();
                    wpis.pewne.insert(id.to_string());
                    wpis.z_hooka = true;
                }
            }
        }
        "PermissionRequest" => t.ustaw_komunikat(Some(opis_narzedzia())),
        // pytanie z wyborem odpowiedzi / plan do akceptacji - własny opis (treść pytania bywa w innym języku)
        "PreToolUse" if stan::czeka_na_czlowieka(z) => t.ustaw_komunikat(Some(
            if z["tool_name"].as_str() == Some("ExitPlanMode") {
                tr("Agent czeka na akceptację planu", "The agent waits for you to approve the plan")
            } else {
                tr("Agent zadaje pytanie", "The agent asks a question")
            }
            .into(),
        )),
        // komunikat Claude („Claude needs your permission…”) jest po angielsku - zastępujemy własnym
        "Notification" if z["notification_type"].as_str() == Some("permission_prompt") && t.komunikat().is_none() => {
            t.ustaw_komunikat(Some(tr("Agent prosi o zgodę", "The agent asks for permission").into()));
        }
        "Stop" | "StopFailure" => t.ustaw_komunikat(None),
        _ => {}
    }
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
fn zamknij_sesje(app: AppHandle, sesje: State<Sesje>, okna: State<Okna>, id: String) {
    if let Some(t) = sesje.0.lock().unwrap().remove(&id) {
        t.zabij();
    }
    if let Some(k) = okna.0.lock().unwrap().remove(&id) {
        k.zakoncz();
        // czat w oknie: plik przełączników dostępu już niepotrzebny
        if app.state::<Dostepy>().0.lock().unwrap().remove(&id).is_some()
            && let Some(p) = plik_dostepu(&app, &id)
        {
            let _ = std::fs::remove_file(p);
        }
    }
}

/// Sesje w panelu okienkowym: klient ACP na sesję (id SwarmDecka).
#[derive(Default)]
struct Okna(Mutex<HashMap<String, Arc<acp::Klient>>>);

impl Okna {
    fn wez(&self, id: &str) -> Result<Arc<acp::Klient>, String> {
        self.0.lock().unwrap().get(id).cloned().ok_or_else(|| tr("sesja nie działa", "the session is not running").into())
    }
}

/// Start sesji w panelu okienkowym: agent przez ACP w katalogu projektu. Zdarzenia rozmowy idą kanałem `zdarzenia`.
/// `poprzednia` - identyfikator rozmowy agenta do wczytania (po ponownym uruchomieniu SwarmDecka), jeśli umie.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
async fn acp_start(app: AppHandle, id: String, profil: String, katalog: String, poprzednia: Option<String>, czat: Option<UstawieniaCzatu>, dostep: Option<Przelaczniki>, zdarzenia: Channel<serde_json::Value>) -> Result<serde_json::Value, String> {
    let p = wszystkie_profile(&app).into_iter().find(|x| x.id == profil).ok_or(tr("nieznany agent", "unknown agent"))?;
    let a = p.acp.clone().ok_or(tr("ten agent nie ma panelu okienkowego", "this agent has no window panel"))?;
    let program = znajdz_polecenie(&a.polecenie).ok_or_else(|| match &a.nakladka {
        Some(_) => tr("brak nakładki okienkowej - zainstaluj ją w Ustawienia → Agenci", "the window add-on is missing - install it in Settings → Agents").to_string(),
        None => format!("{}: {}", tr("nie znaleziono", "not found"), a.polecenie),
    })?;
    let katalog = PathBuf::from(&katalog);
    if !katalog.is_dir() {
        return Err(format!("{}: {}", tr("nie ma katalogu", "no such folder"), katalog.display()));
    }
    let mut zmienne = vec![("PATH".to_string(), sciezka()), ("SWARMDECK_SESJA".to_string(), id.clone())];
    zmienne.push(("UDAWANY_JEZYK".to_string(), if jezyk::angielski() { "en" } else { "pl" }.to_string()));
    zmienne.extend(p.zmienne.iter().filter_map(|z| z.split_once('=')).map(|(k, v)| (k.trim().to_string(), v.to_string())));
    // nakładka Claude korzysta z zainstalowanego Claude Code (jego logowanie i ustawienia)
    // (Windows: tylko claude.exe - nakładka uruchamia go bez powłoki, a claude.cmd z npm tak nie wystartuje)
    if p.id == "claude" && let Some(c) = znajdz_polecenie("claude").filter(|c| !cfg!(windows) || c.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe"))) {
        zmienne.push(("CLAUDE_CODE_EXECUTABLE".to_string(), c.to_string_lossy().into_owned()));
    }
    // Ollama / LiteLLM w oknie: ten sam swarmdeck-czat co w terminalu, tylko w trybie --acp
    if let Some(rodzaj) = p.czat {
        zmienne.extend(zmienne_czatu(&app, &id, rodzaj, czat.as_ref(), dostep, !tryb_pokazowy())?);
    }
    if !tryb_pokazowy() {
        zapamietaj_katalog(&app, &katalog.to_string_lossy());
    }
    let wersja = app.package_info().version.to_string();
    let app2 = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let kanal = zdarzenia.clone();
        let (app3, id3) = (app2.clone(), id.clone());
        let codex = p.id == "codex";
        let k = acp::Klient::uruchom(&program, &a.argumenty, &katalog, &zmienne, Arc::new(move |v| {
            // limity planu (nakładki Claude i Codexa) - do kafli na Pulpicie, nie do rozmowy
            if v["typ"] == "limity" && codex {
                nowe_limity_codexa(&app3, &id3, &v["status"]);
                return;
            }
            if v["typ"] == "limity" {
                let l = acp::limity_z_acp(&v["status"]);
                if l.as_object().is_some_and(|o| !o.is_empty()) {
                    nowe_limity(&app3, &id3, &l);
                }
                return;
            }
            let _ = kanal.send(v);
        }))?;
        let wynik = acp::rozpocznij(&k, &wersja, poprzednia.as_deref()).map_err(|e| {
            k.zakoncz();
            if e.kod == -32000 {
                // znacznik dla interfejsu: pokaże pasek „Zaloguj” z poleceniem logowania TEGO agenta
                ZNACZNIK_LOGOWANIA.to_string()
            } else {
                e.tekst
            }
        })?;
        // znacznik w kanale PO ostatnim kawałku wczytanej rozmowy - wynik polecenia może dojść do okna wcześniej
        let _ = zdarzenia.send(serde_json::json!({ "typ": "wczytano" }));
        acp::odswiez_limity(&k);
        if wynik["logowanie"] == true {
            acp::odswiez_logowanie(&k);
        }
        app2.state::<Okna>().0.lock().unwrap().insert(id, k);
        Ok::<_, String>(wynik)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Wiadomość użytkownika (bloki treści ACP: tekst, odnośniki do plików); koniec tury przychodzi zdarzeniem.
#[tauri::command]
fn acp_wyslij(okna: State<Okna>, id: String, tresc: serde_json::Value) -> Result<(), String> {
    acp::wyslij(&okna.wez(&id)?, tresc);
    Ok(())
}

#[tauri::command]
fn acp_przerwij(okna: State<Okna>, id: String) -> Result<(), String> {
    okna.wez(&id)?.anuluj();
    Ok(())
}

/// Odpowiedź na prośbę o zgodę: identyfikator opcji agenta albo null = anuluj.
#[tauri::command]
fn acp_zgoda(okna: State<Okna>, id: String, numer: u64, opcja: Option<String>) -> Result<(), String> {
    okna.wez(&id)?.zgoda(numer, opcja.as_deref());
    Ok(())
}

/// Odpowiedź na pytania agenta (formularz): accept + treść, decline (pominięte) albo cancel.
#[tauri::command]
fn acp_pytania(okna: State<Okna>, id: String, numer: u64, odpowiedz: serde_json::Value) -> Result<(), String> {
    okna.wez(&id)?.odpowiedz_prosbie(numer, odpowiedz);
    Ok(())
}

#[tauri::command]
async fn acp_tryb(app: AppHandle, id: String, tryb: String) -> Result<(), String> {
    let k = app.state::<Okna>().wez(&id)?;
    tauri::async_runtime::spawn_blocking(move || {
        let sesja = k.sesja.lock().unwrap().clone();
        k.zadanie_czekaj("session/set_mode", serde_json::json!({ "sessionId": sesja, "modeId": tryb }), Duration::from_secs(10)).map(|_| ()).map_err(|e| e.tekst)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Opcja sesji agenta (model, wysiłek myślenia, tryb...) - `session/set_config_option`; zwraca wszystkie opcje.
/// Wcześniejsze rozmowy agenta w projekcie sesji (przycisk „Historia” w oknie).
#[tauri::command]
async fn acp_rozmowy(app: AppHandle, id: String) -> Result<Vec<serde_json::Value>, String> {
    let k = app.state::<Okna>().wez(&id)?;
    tauri::async_runtime::spawn_blocking(move || acp::lista_rozmow(&k).map_err(|e| e.tekst)).await.map_err(|e| e.to_string())?
}

/// Błąd acp_start, gdy agent wymaga zalogowania (ACP -32000) - interfejs pokazuje wtedy pasek „Zaloguj”.
const ZNACZNIK_LOGOWANIA: &str = "swarmdeck:wymaga-logowania";

/// Zapytaj agenta o stan logowania (po „Zaloguj” w terminalu) - wynik przychodzi zdarzeniem „logowanie”.
#[tauri::command]
fn acp_logowanie(app: AppHandle, id: String) -> Result<(), String> {
    acp::odswiez_logowanie(&app.state::<Okna>().wez(&id)?);
    Ok(())
}

#[tauri::command]
async fn acp_opcja(app: AppHandle, id: String, opcja: String, wartosc: serde_json::Value) -> Result<serde_json::Value, String> {
    let k = app.state::<Okna>().wez(&id)?;
    tauri::async_runtime::spawn_blocking(move || {
        let sesja = k.sesja.lock().unwrap().clone();
        let mut params = serde_json::json!({ "sessionId": sesja, "configId": opcja, "value": wartosc });
        if wartosc.is_boolean() {
            params["type"] = "boolean".into();
        }
        k.zadanie_czekaj("session/set_config_option", params, Duration::from_secs(15)).map(|r| r["configOptions"].clone()).map_err(|e| e.tekst)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Obraz z dysku do wiadomości w panelu okienkowym: typ i treść w base64 (do 10 MB).
#[tauri::command]
fn obraz_base64(sciezka: String) -> Result<(String, String), String> {
    use base64::Engine;
    let p = Path::new(&sciezka);
    let typ = match p.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).as_deref() {
        Some("png") => "image/png",
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("gif") => "image/gif",
        Some("webp") => "image/webp",
        _ => return Err(tr("to nie jest obraz (png, jpg, gif, webp)", "not an image (png, jpg, gif, webp)").into()),
    };
    let dane = std::fs::read(p).map_err(|e| e.to_string())?;
    if dane.len() > 10 * 1024 * 1024 {
        return Err(tr("obraz jest za duży (ponad 10 MB)", "the image is too large (over 10 MB)").into());
    }
    Ok((typ.into(), base64::engine::general_purpose::STANDARD.encode(dane)))
}

/// Pliki projektu do „@” w panelu okienkowym: ścieżki względne, bez .git, node_modules, target itp.
#[tauri::command]
async fn pliki_projektu(katalog: String) -> Vec<String> {
    tauri::async_runtime::spawn_blocking(move || {
        let baza = PathBuf::from(&katalog);
        let mut wynik = vec![];
        let mut kolejka = vec![baza.clone()];
        while let Some(k) = kolejka.pop() {
            let Ok(wpisy) = std::fs::read_dir(&k) else { continue };
            for w in wpisy.flatten() {
                let nazwa = w.file_name().to_string_lossy().into_owned();
                if [".git", "node_modules", "target", "dist", "build", ".venv", "__pycache__"].contains(&nazwa.as_str()) {
                    continue;
                }
                let sciezka = w.path();
                if w.file_type().is_ok_and(|t| t.is_dir()) {
                    kolejka.push(sciezka);
                } else if let Ok(wzgl) = sciezka.strip_prefix(&baza) {
                    wynik.push(wzgl.to_string_lossy().replace('\\', "/"));
                    if wynik.len() >= 5000 {
                        return wynik;
                    }
                }
            }
        }
        wynik.sort();
        wynik
    })
    .await
    .unwrap_or_default()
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
    /// ostatni komunikat agenta z hooka (np. „Bash: npm test” przy prośbie o zgodę)
    komunikat: Option<String>,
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
        .filter(|(_, t)| !t.pomocniczy())
        .map(|(id, t)| Podsumowanie { linie: t.dolne_linie(6), polecenie: t.ostatnie_polecenie(), komunikat: t.komunikat(), galaz: if t.bez_plikow() { None } else { git::galaz(&t.katalog) }, id })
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

fn plik_szablonow(app: &AppHandle) -> Option<PathBuf> {
    app.path().app_config_dir().ok().map(|k| k.join("szablony.json"))
}

/// Szablony zestawów (JSON zapisany przez interfejs). Brak pliku = interfejs podstawia gotowe szablony.
#[tauri::command]
fn wczytaj_szablony(app: AppHandle) -> Option<String> {
    if tryb_pokazowy() {
        return None;
    }
    std::fs::read_to_string(plik_szablonow(&app)?).ok()
}

#[tauri::command]
fn zapisz_szablony(app: AppHandle, szablony: String) -> Result<(), String> {
    if tryb_pokazowy() {
        return Ok(()); // pokaz nie nadpisuje szablonów użytkownika
    }
    let plik = plik_szablonow(&app).ok_or("brak katalogu ustawień")?;
    if let Some(k) = plik.parent() {
        std::fs::create_dir_all(k).map_err(|e| e.to_string())?;
    }
    let tymczasowy = plik.with_extension("json.tmp");
    std::fs::write(&tymczasowy, szablony).map_err(|e| e.to_string())?;
    std::fs::rename(&tymczasowy, &plik).map_err(|e| e.to_string())
}

#[tauri::command]
fn lista_plikow(app: AppHandle, katalog: String) -> Result<Vec<pliki::Wpis>, String> {
    let mut lista = pliki::lista(Path::new(&katalog))?;
    // baza wiedzy: dowiązania do bazy oznaczone; pliki wiedzy są zwykle w .gitignore (lista ich nie pokazuje) -
    // dokładamy je, żeby dało się je otworzyć z drzewa
    if let Some(baza) = wiedza::baza(&wczytaj_wiedze(&app), &miejsca_wiedzy(&app)) {
        let kat = dunce::canonicalize(&katalog).unwrap_or_else(|_| PathBuf::from(&katalog));
        for w in lista.iter_mut() {
            w.baza = wiedza::w_bazie(Path::new(&w.sciezka), &baza);
        }
        let mut dodane = false;
        for e in std::fs::read_dir(&kat).into_iter().flatten().flatten() {
            let sciezka = e.path();
            let s = sciezka.to_string_lossy().into_owned();
            if wiedza::w_bazie(&sciezka, &baza) && !lista.iter().any(|w| w.sciezka == s) {
                lista.push(pliki::Wpis { nazwa: e.file_name().to_string_lossy().into_owned(), katalog: sciezka.is_dir(), sciezka: s, baza: true });
                dodane = true;
            }
        }
        if dodane {
            lista.sort_by(|a, b| b.katalog.cmp(&a.katalog).then_with(|| a.nazwa.to_lowercase().cmp(&b.nazwa.to_lowercase())));
        }
    }
    Ok(lista)
}

// ---------- baza wiedzy (wiedza.rs) ----------

fn plik_wiedzy(app: &AppHandle) -> Option<PathBuf> {
    app.path().app_config_dir().ok().map(|k| k.join("wiedza.json"))
}

fn wczytaj_wiedze(app: &AppHandle) -> wiedza::Ustawienia {
    plik_wiedzy(app).and_then(|p| std::fs::read_to_string(p).ok()).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

fn zapisz_wiedze(app: &AppHandle, u: &wiedza::Ustawienia) -> Result<(), String> {
    let plik = plik_wiedzy(app).ok_or("?")?;
    if let Some(k) = plik.parent() {
        std::fs::create_dir_all(k).map_err(|e| e.to_string())?;
    }
    std::fs::write(plik, serde_json::to_string_pretty(u).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
}

fn miejsca_wiedzy(app: &AppHandle) -> wiedza::Miejsca {
    wiedza::Miejsca::z_systemu(app.path().home_dir().unwrap_or_default(), app.path().app_data_dir().unwrap_or_default())
}

#[derive(Serialize)]
struct UstawieniaWiedzy {
    ustawienia: wiedza::Ustawienia,
    /// tylko Linux (dowiązania)
    dostepna: bool,
    /// folder, na który wskazują dowiązania (NAS: lokalna kopia)
    baza: Option<String>,
    /// globalne instrukcje agentów, które są teraz dowiązaniem do WSPOLNE.md
    wspolne_polaczone: Vec<String>,
    synchronizacja: Option<wiedza::StanSynchronizacji>,
    /// katalog domowy - ścieżki pokazywane jako ~/...
    dom: String,
}

#[tauri::command]
fn wiedza_ustawienia(app: AppHandle) -> UstawieniaWiedzy {
    let u = wczytaj_wiedze(&app);
    let m = miejsca_wiedzy(&app);
    UstawieniaWiedzy {
        baza: wiedza::baza(&u, &m).map(|b| b.to_string_lossy().into_owned()),
        wspolne_polaczone: wiedza::wspolne_polaczone(&u, &m),
        synchronizacja: wiedza::ostatnia_synchronizacja(),
        dostepna: wiedza::dostepna() && !tryb_pokazowy(),
        dom: m.dom.to_string_lossy().into_owned(),
        ustawienia: u,
    }
}

/// Zapis ustawień: nowa baza dostaje INDEX.md / WSPOLNE.md, wspólne instrukcje agentów są (od)łączane,
/// NAS - od razu synchronizacja. Zwraca uwagi do pokazania (np. „~/.claude/CLAUDE.md → WSPOLNE.md”).
#[tauri::command]
async fn wiedza_zapisz(app: AppHandle, ustawienia: wiedza::Ustawienia) -> Result<Vec<String>, String> {
    zapisz_wiedze(&app, &ustawienia)?;
    tauri::async_runtime::spawn_blocking(move || {
        let m = miejsca_wiedzy(&app);
        if ustawienia.tryb == "nas" && !ustawienia.folder.trim().is_empty() {
            let s = wiedza::synchronizuj(&ustawienia, &m);
            let _ = app.emit("wiedza-synchronizacja", &s);
        }
        if let Some(b) = wiedza::baza(&ustawienia, &m) {
            if ustawienia.tryb != "nas" || Path::new(&b).exists() {
                wiedza::przygotuj(&b).map_err(|e| e.to_string())?;
            }
        }
        wiedza::ustaw_wspolne(&ustawienia, &m)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn wiedza_stan(app: AppHandle, katalog: String) -> wiedza::StanProjektu {
    if !wiedza::dostepna() || tryb_pokazowy() {
        return Default::default();
    }
    wiedza::stan(&wczytaj_wiedze(&app), &miejsca_wiedzy(&app), Path::new(&katalog))
}

#[tauri::command]
async fn wiedza_plan(app: AppHandle, katalog: String, nazwa: Option<String>) -> Result<wiedza::Plan, String> {
    tauri::async_runtime::spawn_blocking(move || wiedza::plan(&wczytaj_wiedze(&app), &miejsca_wiedzy(&app), Path::new(&katalog), nazwa.as_deref()))
        .await
        .map_err(|e| e.to_string())?
}

fn synchronizuj_wiedze_w_tle(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        let u = wczytaj_wiedze(&app);
        if u.tryb == "nas" && !u.folder.trim().is_empty() {
            let s = wiedza::synchronizuj(&u, &miejsca_wiedzy(&app));
            let _ = app.emit("wiedza-synchronizacja", &s);
        }
    });
}

#[tauri::command]
async fn wiedza_polacz(app: AppHandle, katalog: String, nazwa: Option<String>, pliki: Vec<String>, decyzje: std::collections::HashMap<String, String>) -> Result<wiedza::WynikLaczenia, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let mut u = wczytaj_wiedze(&app);
        let w = wiedza::polacz(&u, &miejsca_wiedzy(&app), Path::new(&katalog), nazwa.as_deref(), &pliki, &decyzje)?;
        let przed = u.pominiete.len();
        wiedza::nie_pomijaj(&mut u, Path::new(&katalog));
        if u.pominiete.len() != przed {
            zapisz_wiedze(&app, &u)?;
        }
        synchronizuj_wiedze_w_tle(&app);
        Ok(w)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn wiedza_odlacz(app: AppHandle, katalog: String) -> Result<Vec<String>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let mut u = wczytaj_wiedze(&app);
        let w = wiedza::odlacz(&u, &miejsca_wiedzy(&app), Path::new(&katalog))?;
        wiedza::pomin(&mut u, Path::new(&katalog), None); // bez tego połączyłby się zaraz sam
        zapisz_wiedze(&app, &u)?;
        Ok(w)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// „Pomiń” w pytaniu o połączenie: cały projekt albo jeden plik - na tym komputerze nie pytamy więcej.
#[tauri::command]
fn wiedza_pomin(app: AppHandle, katalog: String, plik: Option<String>) -> Result<(), String> {
    let mut u = wczytaj_wiedze(&app);
    wiedza::pomin(&mut u, Path::new(&katalog), plik.as_deref());
    zapisz_wiedze(&app, &u)
}

#[tauri::command]
async fn wiedza_projekty(app: AppHandle, katalogi: Vec<String>) -> Vec<wiedza::ProjektBazy> {
    tauri::async_runtime::spawn_blocking(move || {
        let mut wszystkie = katalogi;
        wszystkie.extend(ostatnie_katalogi(app.clone()));
        wiedza::projekty(&wczytaj_wiedze(&app), &miejsca_wiedzy(&app), &wszystkie)
    })
    .await
    .unwrap_or_default()
}

#[tauri::command]
fn wiedza_konflikty(app: AppHandle) -> Vec<wiedza::Konflikt> {
    wiedza::konflikty(&wczytaj_wiedze(&app), &miejsca_wiedzy(&app))
}

#[tauri::command]
fn wiedza_rozwiaz(app: AppHandle, kopia: String, zachowaj: String) -> Result<(), String> {
    wiedza::rozwiaz(&wczytaj_wiedze(&app), &miejsca_wiedzy(&app), &kopia, &zachowaj)?;
    synchronizuj_wiedze_w_tle(&app);
    Ok(())
}

#[tauri::command]
async fn wiedza_synchronizuj(app: AppHandle) -> wiedza::StanSynchronizacji {
    tauri::async_runtime::spawn_blocking(move || {
        let s = wiedza::synchronizuj(&wczytaj_wiedze(&app), &miejsca_wiedzy(&app));
        let _ = app.emit("wiedza-synchronizacja", &s);
        s
    })
    .await
    .unwrap_or_default()
}

#[tauri::command]
fn czytaj_plik(sciezka: String) -> Result<pliki::Plik, String> {
    pliki::czytaj(Path::new(&sciezka))
}

#[tauri::command]
fn zapisz_plik(sciezka: String, tekst: String) -> Result<u64, String> {
    pliki::zapisz(Path::new(&sciezka), &tekst)
}

#[tauri::command]
fn zmien_nazwe_pliku(sciezka: String, nazwa: String) -> Result<String, String> {
    pliki::zmien_nazwe(Path::new(&sciezka), &nazwa).map(|p| p.to_string_lossy().into_owned())
}

#[tauri::command]
fn plik_do_kosza(sciezka: String) -> Result<(), String> {
    pliki::do_kosza(Path::new(&sciezka))
}

/// Czy ścieżka to istniejący plik (klik w ścieżkę na ekranie agenta otwiera tylko pliki, nie katalogi).
#[tauri::command]
fn czy_plik(sciezka: String) -> bool {
    Path::new(&sciezka).is_file()
}

#[derive(Serialize)]
struct WynikImportu {
    /// przywrócone części kopii (program, agenci, szablony, ssh, zrodla, internet, katalogi)
    czesci: Vec<String>,
    /// ustawienia okna z kopii (język) - stosuje interfejs
    interfejs: serde_json::Value,
}

/// Ustawienia → Ogólne → Eksportuj: kopia ustawień do pliku wybranego przez użytkownika (klucze API tylko na życzenie).
#[tauri::command]
fn eksportuj_ustawienia(app: AppHandle, sciezka: String, klucze: bool, interfejs: serde_json::Value) -> Result<(), String> {
    let katalog = app.path().app_config_dir().map_err(|e| e.to_string())?;
    let kopia = kopia::eksport(&katalog, klucze, interfejs, &app.package_info().version.to_string());
    let tekst = serde_json::to_string_pretty(&kopia).map_err(|e| e.to_string())?;
    kopia::zapisz(Path::new(&sciezka), &tekst, true)
}

/// Ustawienia → Ogólne → Importuj: przywraca kopię (części z pliku zastępują obecne; puste klucze - zostają obecne).
#[tauri::command]
fn importuj_ustawienia(app: AppHandle, sciezka: String) -> Result<WynikImportu, String> {
    if tryb_pokazowy() {
        return Err("tryb pokazowy".into()); // pokaz nie nadpisuje ustawień użytkownika
    }
    let tekst = std::fs::read_to_string(&sciezka).map_err(|e| e.to_string())?;
    let v: serde_json::Value = serde_json::from_str(&tekst).map_err(|_| tr("To nie jest plik kopii ustawień SwarmDecka.", "This is not a SwarmDeck settings backup file.").to_string())?;
    let katalog = app.path().app_config_dir().map_err(|e| e.to_string())?;
    let (czesci, interfejs) = kopia::import(&katalog, &v)?;
    // ustawienie programu działające w tle (✕ do zasobnika) - od razu, bez ponownego uruchamiania
    DO_ZASOBNIKA.store(wczytaj_program(&app).do_zasobnika, std::sync::atomic::Ordering::Relaxed);
    Ok(WynikImportu { czesci, interfejs })
}

/// Czy katalog istnieje - szablon obszaru pracy pomija sesje, których katalogu projektu już nie ma.
#[tauri::command]
fn czy_katalog(sciezka: String) -> bool {
    Path::new(&sciezka).is_dir()
}

#[tauri::command]
fn czas_pliku(sciezka: String) -> u64 {
    pliki::czas(Path::new(&sciezka))
}

#[tauri::command]
async fn zmiany_pliku(sciezka: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || pliki::zmiany(Path::new(&sciezka))).await.map_err(|e| e.to_string())?
}

#[derive(Serialize)]
struct ZmienionyPlik {
    sciezka: String,
    pewne: Vec<String>,
    niepewne: Vec<String>,
}

/// Zmienione pliki w repozytoriach wszystkich sesji i kto je zmienił (kropki w kolorach sesji w drzewie).
#[tauri::command]
async fn zmienione_pliki(app: AppHandle) -> Vec<ZmienionyPlik> {
    tauri::async_runtime::spawn_blocking(move || {
        let lista: Vec<(String, Arc<Terminal>)> =
            app.state::<Sesje>().0.lock().unwrap().iter().map(|(k, v)| (k.clone(), v.clone())).collect();
        // sesje pogrupowane wg repozytorium (kilka sesji w jednym projekcie = jedno `git status`)
        let mut repo: HashMap<PathBuf, Vec<(String, Vec<pliki::Okres>)>> = HashMap::new();
        for (id, t) in lista.into_iter().filter(|(_, t)| !t.bez_plikow()) {
            if let Some(k) = pliki::korzen_repo(&t.katalog) {
                repo.entry(k).or_default().push((id, t.okresy_pracy()));
            }
        }
        let stan = app.state::<KtoZmienil>();
        let mut pamiec = stan.0.lock().unwrap();
        let teraz = std::time::SystemTime::now();
        let mut aktualne = std::collections::HashSet::new();
        for (korzen, sesje) in &repo {
            let zmienione = pliki::zmienione_w_repo(korzen);
            pliki::przypisz(&mut pamiec, &zmienione, sesje, teraz);
            aktualne.extend(zmienione);
        }
        // plik już niezmieniony (commit, cofnięcie) - zapominamy, kto go ruszał
        // (zmiany zgłoszone hookiem poza gitem zostają - nie ma ich w `git status`)
        let korzenie: Vec<&PathBuf> = repo.keys().collect();
        pamiec.retain(|p, k| aktualne.contains(p) || (k.z_hooka && !korzenie.iter().any(|r| p.starts_with(r))));
        pamiec
            .iter()
            .map(|(p, k)| ZmienionyPlik {
                sciezka: p.to_string_lossy().into_owned(),
                pewne: k.pewne.iter().cloned().collect(),
                niepewne: k.niepewne.difference(&k.pewne).cloned().collect(),
            })
            .collect()
    })
    .await
    .unwrap_or_default()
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
                for z in t.nowe_zdarzenia() {
                    obsluz_zdarzenie(&app, &id, &t, &z);
                }
                if let Some(stan) = t.ocen(teraz) {
                    let _ = app.emit("stan-sesji", ZmianaStanu { id, stan });
                }
            }
        }
    });
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let mut budowa = tauri::Builder::default();
    // drugie uruchomienie = pokaż okno działającego SwarmDecka (np. schowanego w zasobniku), bez drugiej kopii sesji;
    // tryb pokazowy (zrzuty, testy) i SWARMDECK_OSOBNO (kopia do testów z osobnymi XDG_*) działają obok prawdziwego programu
    if !tryb_pokazowy() && std::env::var_os("SWARMDECK_OSOBNO").is_none() {
        budowa = budowa.plugin(tauri_plugin_single_instance::init(|app, _argumenty, _katalog| pokaz_okno(app)));
    }
    budowa
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .manage(Sesje::default())
        .manage(KtoZmienil::default())
        .manage(Limity::default())
        .manage(LimityCodexa::default())
        .manage(MenuStanu::default())
        .manage(Okna::default())
        .manage(Dostepy::default())
        .setup(|app| {
            let _ = sciezka_startowa(); // policz PATH od razu, nie przy pierwszej sesji
            DO_ZASOBNIKA.store(wczytaj_program(app.handle()).do_zasobnika, std::sync::atomic::Ordering::Relaxed);
            obserwuj_stany(app.handle().clone());
            // baza wiedzy na NAS-ie: synchronizacja przy starcie i co 5 minut (plus po turach agentów - z interfejsu)
            if wiedza::dostepna() && !tryb_pokazowy() {
                let app = app.handle().clone();
                std::thread::spawn(move || loop {
                    std::thread::sleep(std::time::Duration::from_secs(5));
                    let u = wczytaj_wiedze(&app);
                    if u.tryb == "nas" && !u.folder.trim().is_empty() {
                        let s = wiedza::synchronizuj(&u, &miejsca_wiedzy(&app));
                        let _ = app.emit("wiedza-synchronizacja", &s);
                    }
                    std::thread::sleep(std::time::Duration::from_secs(295));
                });
            }
            if let Err(e) = utworz_zasobnik(app.handle()) {
                eprintln!("brak ikony w zasobniku: {e}"); // np. pulpit bez zasobnika - program działa dalej
            }
            #[cfg(target_os = "linux")]
            powiadomienia::sluchaj_tokenow_zasobnika();
            // test klikania w powiadomienie (tylko kopia do testów, SWARMDECK_OSOBNO): trzy powiadomienia co 30 s,
            // pierwsze po 20 s - między nimi można przełączyć się na inne okno i kliknąć
            if std::env::var_os("SWARMDECK_OSOBNO").is_some() && std::env::var_os("SWARMDECK_TEST_POWIADOMIEN").is_some() {
                let app = app.handle().clone();
                std::thread::spawn(move || {
                    for n in 1..=3 {
                        std::thread::sleep(Duration::from_secs(if n == 1 { 20 } else { 30 }));
                        powiadom(app.clone(), String::new(), format!("{} {n}/3", tr("Test powiadomienia", "Notification test")),
                            tr("Kliknij - okno SwarmDecka powinno wyjść na wierzch.", "Click - the SwarmDeck window should come to the front.").into());
                    }
                });
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![zakoncz_program, ustawienia_programu, zapisz_ustawienia_programu, agenci_stan, najnowsze_wersje, najnowsze_wydanie, akcja_agenta, ustawienia_agentow, zapisz_ustawienia_agentow, stan_zasobnika, powiadom, zmien_nazwe_pliku, plik_do_kosza, ustaw_dostep, piaskownica, ustawienia_internetu, zapisz_ustawienia_internetu, sprawdz_wyszukiwarke, lista_plikow, wiedza_ustawienia, wiedza_zapisz, wiedza_stan, wiedza_plan, wiedza_polacz, wiedza_odlacz, wiedza_pomin, wiedza_projekty, wiedza_konflikty, wiedza_rozwiaz, wiedza_synchronizuj, czytaj_plik, zapisz_plik, czas_pliku, czy_plik, czy_katalog, acp_start, acp_wyslij, acp_przerwij, acp_zgoda, acp_pytania, acp_tryb, acp_opcja, acp_rozmowy, acp_logowanie, limity_codexa, obraz_base64, pliki_projektu, limity, eksportuj_ustawienia, importuj_ustawienia, zmiany_pliku, zmienione_pliki, ustaw_jezyk, wczytaj_stan, zapisz_stan, wczytaj_szablony, zapisz_szablony, profile, start, zrodla, modele, ostatnie_katalogi, polaczenia_ssh, zapisz_polaczenia_ssh, import_polaczen_csv, polacz_pulpit, podsumowanie, uruchom_sesje, pisz, zmien_rozmiar, zamknij_sesje, oznacz_widziana, pomiar_zapisz])
        .on_window_event(|okno, zdarzenie| {
            // ✕ chowa okno do zasobnika (jeśli włączone i zasobnik jest) - agenci pracują dalej
            if let tauri::WindowEvent::CloseRequested { api, .. } = zdarzenie {
                api.prevent_close();
                if DO_ZASOBNIKA.load(std::sync::atomic::Ordering::Relaxed) && okno.app_handle().tray_by_id("glowny").is_some() {
                    let _ = okno.hide();
                } else {
                    // ✕ bez minimalizowania = koniec programu, ale z pytaniem, gdy agenci pracują
                    zakoncz_lub_zapytaj(okno.app_handle());
                }
                return;
            }
            // Zamknięcie okna kończy procesy agentów.
            if let tauri::WindowEvent::Destroyed = zdarzenie {
                for (_, t) in okno.state::<Sesje>().0.lock().unwrap().drain() {
                    t.zabij();
                }
            }
        })
        .run(tauri::generate_context!())
        .expect("błąd uruchamiania SwarmDecka");
}

#[cfg(test)]
#[test]
fn opis_narzedzia_po_polsku_i_wzgledna_sciezka() {
    jezyk::ustaw("pl");
    let k = Path::new("/home/x/projekt");
    assert_eq!(opis_narzedzia("Bash", &serde_json::json!({"command": "npm test\necho 2"}), k), "Polecenie: npm test");
    assert_eq!(opis_narzedzia("Write", &serde_json::json!({"file_path": "/home/x/projekt/src/a.txt"}), k), "Zapis pliku: src/a.txt");
    assert_eq!(opis_narzedzia("NowyTool", &serde_json::json!({}), k), "NowyTool");
}

#[cfg(test)]
mod testy_zasobnika {
    use super::liczniki_stanow;

    #[test]
    fn liczniki_tylko_niezerowe_czeka_pierwsze() {
        assert_eq!(liczniki_stanow(3, 1, 2, 0), "czeka 1 · pracuje 3 · gotowe 2");
        assert_eq!(liczniki_stanow(0, 0, 0, 4), "bezczynna 4");
        assert_eq!(liczniki_stanow(0, 0, 0, 0), "Brak sesji");
    }
}

#[cfg(test)]
#[test]
fn windows_wybiera_cmd_z_npm_a_nie_skrypt_basha() {
    let d = std::env::temp_dir().join(format!("swarmdeck-polecenie-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    for plik in ["narzedzie", "narzedzie.cmd", "narzedzie.ps1", "tylko-bez"] {
        std::fs::write(d.join(plik), "").unwrap();
    }
    let szukaj = |p: &str, w: bool| znajdz_w_katalogach(p, std::iter::once(d.clone()), w);
    assert_eq!(szukaj("narzedzie", true), Some(d.join("narzedzie.cmd")));
    assert_eq!(szukaj("narzedzie", false), Some(d.join("narzedzie")));
    // polecenie podane już z rozszerzeniem i plik bez rozszerzenia - dalej znajdowane
    assert_eq!(szukaj("narzedzie.cmd", true), Some(d.join("narzedzie.cmd")));
    assert_eq!(szukaj("tylko-bez", true), Some(d.join("tylko-bez")));
    let _ = std::fs::remove_dir_all(&d);
}

#[cfg(test)]
#[test]
fn ikona_zasobnika_wczytuje_sie_i_ma_kropke() {
    // zepsuty plik dałby po cichu brak ikony w zasobniku
    let ikona = ikona_zasobnika().expect("icons/zasobnik.png");
    assert_eq!((ikona.width(), ikona.height()), (64, 64));
    let z_kropka = ikona_z_kropka().unwrap();
    // środek kropki (3/4 szerokości i wysokości) jest bursztynowy
    let i = ((48 * 64 + 48) * 4) as usize;
    assert_eq!(&z_kropka.rgba()[i..i + 4], &[0xf0, 0xb4, 0x53, 0xff]);
}
