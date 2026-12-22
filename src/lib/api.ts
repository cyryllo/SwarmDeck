// Polecenia backendu (src-tauri/src/lib.rs) i zdarzenia z niego.
import { Channel, invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

export type StanSesji = "pracuje" | "czeka" | "gotowe" | "bezczynna";

export type RodzajCzatu = "ollama" | "litellm";

export interface ProfilAgenta {
  id: string;
  nazwa: string;
  polecenie: string;
  argumenty: string[];
  /** Czat z modelem (Ollama / LiteLLM) - wymaga adresu i modelu. */
  czat: RodzajCzatu | null;
  /** Klawisze wysyłane przy „Zezwól” / „Odrzuć” (null = agent nie pyta o zgodę). */
  zgoda: string | null;
  odmowa: string | null;
  hooki: boolean;
  wzorce_czeka: string[];
  wzorce_pracuje: string[];
  zmienne: string[];
  wlasny: boolean;
  dostepny: boolean;
  /** Agent umie wznowić swoją rozmowę po ponownym uruchomieniu SwarmDecka. */
  wznawia: boolean;
  /** Panel okienkowy (ACP): polecenie i nakładka do zainstalowania (id z ekranu Agenci); null = tylko terminal. */
  acp: { polecenie: string; argumenty: string[]; nakladka: string | null } | null;
  /** Polecenie ACP / nakładka jest zainstalowana. */
  okno_dostepne: boolean;
}

/** Start sesji w panelu okienkowym (ACP). */
export interface StartOkna {
  sessionId: string;
  modes?: { currentModeId?: string; availableModes?: { id: string; name: string; description?: string }[] } | null;
  agentInfo?: { name?: string; title?: string };
  /** opcje sesji agenta: model, wysiłek myślenia, tryb... (ACP configOptions) */
  configOptions?: OpcjaAcp[] | null;
  /** agent przyjmuje obrazy w wiadomości */
  obrazy?: boolean;
  /** agent umie wypisać wcześniejsze rozmowy (session/list) */
  historia?: boolean;
  wczytana: boolean;
}

/** Opcja sesji agenta (ACP SessionConfigOption): lista wyboru albo przełącznik. */
export interface OpcjaAcp {
  id: string;
  name: string;
  description?: string;
  category?: string;
  type: "select" | "boolean";
  currentValue: string | boolean;
  options?: ({ value: string; name: string; description?: string } | { group: string; name: string; options: { value: string; name: string; description?: string }[] })[];
}

/** Okno limitu planu Claude: zużycie 0-100 i kiedy się odnowi (sekundy od 1970). */
export interface OknoLimitu {
  procent: number;
  odnowienie: number;
}

/** Limity planu Claude (Pro / Max) z paska stanu Claude Code - wspólne dla konta. */
export interface LimityClaude {
  piec_godzin: OknoLimitu | null;
  tydzien: OknoLimitu | null;
  /** kiedy przyszły (ms) */
  czas: number;
  /** sesja SwarmDecka, która je zgłosiła */
  sesja: string;
}

/** Jedno okno limitu Codexa: długość okna podaje sam Codex (5 h, tydzień; darmowe konto - 30 dni). */
export interface OknoCodexa {
  procent: number;
  odnowienie: number;
  /** długość okna w minutach (0 = nie wiadomo) */
  minuty: number;
}

/** Limity Codexa (plan ChatGPT) z nakładki codex-acp - wspólne dla konta. */
export interface LimityCodexa {
  okna: OknoCodexa[];
  czas: number;
  sesja: string;
}

/** Krótki obraz sesji dla Pulpitu: ostatnie wiersze ekranu, ostatnie polecenie, gałąź git. */
export interface Podsumowanie {
  id: string;
  linie: string[];
  polecenie: string;
  /** Ostatni komunikat agenta z hooka (np. „Bash: npm test” przy prośbie o zgodę). */
  komunikat: string | null;
  galaz: string | null;
}

/** Zapamiętane źródło modeli (adres, klucz, ostatni model). */
export interface Zrodlo {
  id: string;
  rodzaj: RodzajCzatu;
  nazwa: string;
  adres: string;
  klucz: string;
  model: string;
}

/** Przełączniki dostępu lokalnego modelu (jak w LamaDecku). */
export interface Przelaczniki {
  pliki: boolean;
  terminal: boolean;
  internet: boolean;
}

export interface UstawieniaInternetu {
  wyszukiwarka: "searxng" | "ollama";
  searxng: string;
  ollama_klucz: string;
}

export interface UstawieniaCzatu {
  adres: string;
  klucz: string;
  model: string;
}

export interface WpisPliku {
  nazwa: string;
  sciezka: string;
  katalog: boolean;
  /** dowiązanie do bazy wiedzy */
  baza?: boolean;
}

// ---- baza wiedzy (src-tauri/src/wiedza.rs) ----
export interface UstawieniaBazy {
  tryb: "folder" | "nas";
  folder: string;
  pliki: string[];
  pamiec: boolean;
  wspolne: string[];
  pominiete: string[];
}

export interface StanSynchronizacji {
  nas: boolean;
  dostepny: boolean;
  czas: number;
  oczekujace: string[];
  wyslane: number;
  pobrane: number;
  konflikty: string[];
  blad: string | null;
}

export interface UstawieniaWiedzy {
  ustawienia: UstawieniaBazy;
  dostepna: boolean;
  baza: string | null;
  wspolne_polaczone: string[];
  synchronizacja: StanSynchronizacji | null;
  dom: string;
}

export interface StanWiedzy {
  korzen: string;
  nazwa: string | null;
  folder: string | null;
  pliki: string[];
  do_polaczenia: boolean;
  konflikty: number;
}

export type CoZPlikiem = "polaczony" | "przenies" | "dowiaz" | "takie_same" | "rozne" | "scal" | "w_gicie" | "brak" | "zajety";

export interface PozycjaPlanu {
  plik: string;
  co: CoZPlikiem;
  gitignore: boolean;
  pominiety: boolean;
  ile: number;
  lokalna: string;
  w_bazie: string;
}

export interface PlanWiedzy {
  korzen: string;
  repo: string | null;
  nazwa: string;
  w_bazie: boolean;
  folder: string;
  pominiety: boolean;
  pozycje: PozycjaPlanu[];
}

export interface WynikLaczenia {
  polaczone: string[];
  odlozone: string[];
  bledy: string[];
}

export interface ProjektBazy {
  nazwa: string;
  repo: string;
  pliki: number;
  lokalnie: string | null;
  polaczone: number;
}

export interface KonfliktWiedzy {
  kopia: string;
  oryginal: string;
  nazwa: string;
}

export interface Plik {
  tekst: string | null;
  rozmiar: number;
  binarny: boolean;
  zmieniony: number;
}

/** Zmieniony plik i sesje, które go zmieniły (pewne: pracowała sama; niepewne: kilka pracowało naraz). */
export interface ZmienionyPlik {
  sciezka: string;
  pewne: string[];
  niepewne: string[];
}

/** Agent z katalogu ekranu Agenci. */
export interface StanAgenta {
  id: string;
  nazwa: string;
  opis: string;
  metoda: "skrypt" | "npm";
  instalacja: string;
  aktualizacja: string;
  odinstalowanie: string;
  zainstalowany: boolean;
  wersja: string | null;
  brakuje: string | null;
}

export interface Nadpisanie {
  polecenie?: string | null;
  argumenty?: string | null;
  zmienne?: string | null;
  wzorce_czeka?: string[] | null;
  wzorce_pracuje?: string[] | null;
  zgoda?: string | null;
  odmowa?: string | null;
  hooki?: boolean | null;
  wznawianie?: boolean | null;
}

export interface WlasnyAgent {
  id: string;
  nazwa: string;
  polecenie: string;
  argumenty: string;
  zmienne: string;
  wzorce_czeka: string[];
  wzorce_pracuje: string[];
  zgoda: string;
  odmowa: string;
}

export interface UstawieniaAgentow {
  profile: Record<string, Nadpisanie>;
  wlasne: WlasnyAgent[];
}

/** Zapisane połączenie (bez hasła - tego SwarmDeck nigdy nie zapisuje). Puste pola = domyślne ssh. */
export interface Polaczenie {
  id: string;
  nazwa: string;
  host: string;
  port: string;
  uzytkownik: string;
  klucz: string;
  /** „ssh” (puste = ssh), „rdp”, „vnc” - RDP / VNC otwiera program pulpitu zdalnego, nie panel */
  rodzaj?: string;
  /** grupa jak katalog w Remote Desktop Managerze, zagnieżdżona przez „\\”; puste = bez grupy */
  grupa?: string;
}

/** Ustawienia programu (program.json): zasobnik, hosty z ~/.ssh/config na listach połączeń. */
export interface UstawieniaProgramu {
  do_zasobnika: boolean;
  hosty_ssh_config: boolean;
}

/** Połączenie z pliku CSV (podgląd importu); `haslo` - w pliku było hasło (nie przenosimy go). */
export interface Importowane {
  nazwa: string;
  rodzaj: string;
  grupa: string;
  host: string;
  port: string;
  uzytkownik: string;
  haslo: boolean;
}

/** Host z ~/.ssh/config (id „config:<alias>”) i jego adres (HostName). */
export interface HostConfigu {
  polaczenie: Polaczenie;
  adres: string;
}

/** Co uruchomić na serwerze po połączeniu. */
export interface SesjaSsh {
  polaczenie: string;
  katalog: string;
  /** Agent na serwerze (id profilu) - jego wzorce rozpoznają stan; null = powłoka albo własne polecenie. */
  agent: string | null;
  polecenie: string;
}

export interface Start {
  katalog_domowy: string;
  tryb_pokazowy: boolean;
  widok_pokazowy: string | null;
  katalog_pokazowy: string | null;
  jezyk_pokazowy: string | null;
  pomiar: boolean;
}

export const api = {
  start: () => invoke<Start>("start"),
  pomiarZapisz: (tekst: string) => invoke<void>("pomiar_zapisz", { tekst }),
  profile: () => invoke<ProfilAgenta[]>("profile"),
  zrodla: () => invoke<Zrodlo[]>("zrodla"),
  polaczeniaSsh: () => invoke<{ zapisane: Polaczenie[]; z_configu: HostConfigu[] }>("polaczenia_ssh"),
  zapiszPolaczeniaSsh: (lista: Polaczenie[]) => invoke<void>("zapisz_polaczenia_ssh", { lista }),
  importPolaczenCsv: (sciezka: string) => invoke<{ polaczenia: Importowane[]; pominiete: number }>("import_polaczen_csv", { sciezka }),
  /** RDP / VNC w programie pulpitu zdalnego; zwraca nazwę programu */
  polaczPulpit: (id: string) => invoke<string>("polacz_pulpit", { id }),
  ostatnieKatalogi: () => invoke<string[]>("ostatnie_katalogi"),
  wczytajSzablony: () => invoke<string | null>("wczytaj_szablony"),
  zapiszSzablony: (szablony: string) => invoke<void>("zapisz_szablony", { szablony }),
  wczytajStan: () => invoke<string | null>("wczytaj_stan"),
  zapiszStan: (stan: string) => invoke<void>("zapisz_stan", { stan }),
  ustawDostep: (id: string, dostep: Przelaczniki) => invoke<void>("ustaw_dostep", { id, dostep }),
  piaskownica: () => invoke<string | null>("piaskownica"),
  ustawieniaInternetu: () => invoke<UstawieniaInternetu>("ustawienia_internetu"),
  zapiszUstawieniaInternetu: (ustawienia: UstawieniaInternetu) => invoke<void>("zapisz_ustawienia_internetu", { ustawienia }),
  sprawdzWyszukiwarke: (ustawienia: UstawieniaInternetu) => invoke<string>("sprawdz_wyszukiwarke", { ustawienia }),
  listaPlikow: (katalog: string) => invoke<WpisPliku[]>("lista_plikow", { katalog }),
  wiedzaUstawienia: () => invoke<UstawieniaWiedzy>("wiedza_ustawienia"),
  wiedzaZapisz: (ustawienia: UstawieniaBazy) => invoke<string[]>("wiedza_zapisz", { ustawienia }),
  wiedzaStan: (katalog: string) => invoke<StanWiedzy>("wiedza_stan", { katalog }),
  wiedzaPlan: (katalog: string, nazwa: string | null = null) => invoke<PlanWiedzy>("wiedza_plan", { katalog, nazwa }),
  wiedzaPolacz: (katalog: string, nazwa: string | null, pliki: string[], decyzje: Record<string, "baza" | "lokalny"> = {}) =>
    invoke<WynikLaczenia>("wiedza_polacz", { katalog, nazwa, pliki, decyzje }),
  wiedzaOdlacz: (katalog: string) => invoke<string[]>("wiedza_odlacz", { katalog }),
  wiedzaPomin: (katalog: string, plik: string | null) => invoke<void>("wiedza_pomin", { katalog, plik }),
  wiedzaProjekty: (katalogi: string[]) => invoke<ProjektBazy[]>("wiedza_projekty", { katalogi }),
  wiedzaKonflikty: () => invoke<KonfliktWiedzy[]>("wiedza_konflikty"),
  wiedzaRozwiaz: (kopia: string, zachowaj: "obecny" | "kopia") => invoke<void>("wiedza_rozwiaz", { kopia, zachowaj }),
  wiedzaSynchronizuj: () => invoke<StanSynchronizacji>("wiedza_synchronizuj"),
  naSynchronizacjeWiedzy: (f: (s: StanSynchronizacji) => void) => listen<StanSynchronizacji>("wiedza-synchronizacja", (e) => f(e.payload)),
  czytajPlik: (sciezka: string) => invoke<Plik>("czytaj_plik", { sciezka }),
  zapiszPlik: (sciezka: string, tekst: string) => invoke<number>("zapisz_plik", { sciezka, tekst }),
  naPytanieZakonczenia: (f: (zajete: string[]) => void) => listen<{ zajete: string[] }>("pytanie-zakonczenia", (e) => f(e.payload.zajete)),
  zakoncz: () => invoke<void>("zakoncz_program"),
  ustawieniaProgramu: () => invoke<UstawieniaProgramu>("ustawienia_programu"),
  eksportujUstawienia: (sciezka: string, klucze: boolean, interfejs: unknown) => invoke<void>("eksportuj_ustawienia", { sciezka, klucze, interfejs }),
  importujUstawienia: (sciezka: string) => invoke<{ czesci: string[]; interfejs: { jezyk?: string } | null }>("importuj_ustawienia", { sciezka }),
  zapiszUstawieniaProgramu: (ustawienia: UstawieniaProgramu) => invoke<void>("zapisz_ustawienia_programu", { ustawienia }),
  agenciStan: () => invoke<StanAgenta[]>("agenci_stan"),
  /** Najnowsze wydanie SwarmDecka (tylko Windows i macOS; null = nie sprawdzano / brak sieci). */
  najnowszeWydanie: () => invoke<{ wersja: string; adres: string } | null>("najnowsze_wydanie"),
  najnowszeWersje: () => invoke<Record<string, string>>("najnowsze_wersje"),
  akcjaAgenta: (id: string, akcja: "instaluj" | "aktualizuj" | "odinstaluj", naLinie: (l: string) => void) => {
    const wyjscie = new Channel<string>();
    wyjscie.onmessage = naLinie;
    return invoke<number>("akcja_agenta", { id, akcja, wyjscie });
  },
  ustawieniaAgentow: () => invoke<UstawieniaAgentow>("ustawienia_agentow"),
  zapiszUstawieniaAgentow: (ustawienia: UstawieniaAgentow) => invoke<void>("zapisz_ustawienia_agentow", { ustawienia }),
  powiadom: (id: string, tytul: string, tresc: string) => invoke<void>("powiadom", { id, tytul, tresc }),
  stanZasobnika: (l: { pracuje: number; czeka: number; gotowe: number; bezczynna: number }) => invoke<void>("stan_zasobnika", l),
  naNastepnaCzekajaca: (f: () => void) => listen("nastepna-czekajaca", () => f()),
  /** klik w stan w menu zasobnika: Pulpit z tym stanem */
  naPulpitZeStanem: (f: (stan: StanSesji) => void) => listen<StanSesji>("pulpit-ze-stanem", (e) => f(e.payload)),
  naOtworzSesje: (f: (id: string) => void) => listen<{ id: string }>("otworz-sesje", (e) => f(e.payload.id)),
  zmienNazwe: (sciezka: string, nazwa: string) => invoke<string>("zmien_nazwe_pliku", { sciezka, nazwa }),
  doKosza: (sciezka: string) => invoke<void>("plik_do_kosza", { sciezka }),
  czyPlik: (sciezka: string) => invoke<boolean>("czy_plik", { sciezka }),
  czyKatalog: (sciezka: string) => invoke<boolean>("czy_katalog", { sciezka }),
  czasPliku: (sciezka: string) => invoke<number>("czas_pliku", { sciezka }),
  zmianyPliku: (sciezka: string) => invoke<string>("zmiany_pliku", { sciezka }),
  zmienionePliki: () => invoke<ZmienionyPlik[]>("zmienione_pliki"),
  podsumowanie: () => invoke<Podsumowanie[]>("podsumowanie"),
  modele: (rodzaj: RodzajCzatu, adres: string, klucz: string) => invoke<string[]>("modele", { rodzaj, adres, klucz }),
  uruchom: (a: {
    id: string;
    profil: string;
    argumenty: string[];
    katalog: string;
    kolumny: number;
    wiersze: number;
    czat?: UstawieniaCzatu;
    /** Identyfikator rozmowy agenta (UUID) i czy ją wznowić (po ponownym uruchomieniu programu). */
    sesjaAgenta?: string;
    wznow?: boolean;
    dostep?: Przelaczniki;
    ssh?: SesjaSsh;
    /** Powłoka na dole widoku sesji - nie jest sesją (bez Pulpitu, stanów i pytania przy zakończeniu). */
    pomocniczy?: boolean;
    naWyjscie: (dane: Uint8Array) => void;
  }) => {
    const wyjscie = new Channel<ArrayBuffer | Uint8Array | number[]>();
    wyjscie.onmessage = (d) => a.naWyjscie(d instanceof Uint8Array ? d : new Uint8Array(d as ArrayBuffer));
    return invoke<void>("uruchom_sesje", {
      id: a.id, profil: a.profil, argumenty: a.argumenty, katalog: a.katalog,
      kolumny: a.kolumny, wiersze: a.wiersze, czat: a.czat ?? null,
      sesjaAgenta: a.sesjaAgenta ?? null, wznow: !!a.wznow, dostep: a.dostep ?? null, ssh: a.ssh ?? null, pomocniczy: !!a.pomocniczy, wyjscie,
    });
  },
  pisz: (id: string, dane: string) => invoke<void>("pisz", { id, dane }),
  zmienRozmiar: (id: string, kolumny: number, wiersze: number) => invoke<void>("zmien_rozmiar", { id, kolumny, wiersze }),
  zamknij: (id: string) => invoke<void>("zamknij_sesje", { id }),
  widziana: (id: string) => invoke<void>("oznacz_widziana", { id }),
  naStan: (f: (z: { id: string; stan: StanSesji }) => void) => listen<{ id: string; stan: StanSesji }>("stan-sesji", (e) => f(e.payload)),
  limity: () => invoke<LimityClaude | null>("limity"),
  limityCodexa: () => invoke<LimityCodexa | null>("limity_codexa"),
  // panel okienkowy (ACP) - zdarzenia rozmowy idą kanałem do `naZdarzenie`
  acpStart: (a: { id: string; profil: string; katalog: string; poprzednia?: string; czat?: UstawieniaCzatu; dostep?: Przelaczniki; naZdarzenie: (z: unknown) => void }) => {
    const zdarzenia = new Channel<unknown>();
    zdarzenia.onmessage = a.naZdarzenie;
    return invoke<StartOkna>("acp_start", { id: a.id, profil: a.profil, katalog: a.katalog, poprzednia: a.poprzednia ?? null, czat: a.czat ?? null, dostep: a.dostep ?? null, zdarzenia });
  },
  acpWyslij: (id: string, tresc: unknown[]) => invoke<void>("acp_wyslij", { id, tresc }),
  acpPrzerwij: (id: string) => invoke<void>("acp_przerwij", { id }),
  acpZgoda: (id: string, numer: number, opcja: string | null) => invoke<void>("acp_zgoda", { id, numer, opcja }),
  acpPytania: (id: string, numer: number, odpowiedz: unknown) => invoke<void>("acp_pytania", { id, numer, odpowiedz }),
  acpOpcja: (id: string, opcja: string, wartosc: string | boolean) => invoke<OpcjaAcp[]>("acp_opcja", { id, opcja, wartosc }),
  obrazBase64: (sciezka: string) => invoke<[string, string]>("obraz_base64", { sciezka }),
  acpRozmowy: (id: string) => invoke<{ sessionId: string; title?: string | null; updatedAt?: string | null }[]>("acp_rozmowy", { id }),
  acpLogowanie: (id: string) => invoke<void>("acp_logowanie", { id }),
  acpTryb: (id: string, tryb: string) => invoke<void>("acp_tryb", { id, tryb }),
  plikiProjektu: (katalog: string) => invoke<string[]>("pliki_projektu", { katalog }),
  naLimity: (f: (l: LimityClaude) => void) => listen<LimityClaude>("limity", (e) => f(e.payload)),
  naLimityCodexa: (f: (l: LimityCodexa) => void) => listen<LimityCodexa>("limity-codexa", (e) => f(e.payload)),
  naSesjeAgenta: (f: (z: { id: string; sesja: string }) => void) => listen<{ id: string; sesja: string }>("sesja-agenta", (e) => f(e.payload)),
  naKoniec: (f: (z: { id: string; kod: number | null }) => void) => listen<{ id: string; kod: number | null }>("sesja-koniec", (e) => f(e.payload)),
};
