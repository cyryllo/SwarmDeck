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

/** Zapisane połączenie SSH (bez hasła - tego SwarmDeck nigdy nie zapisuje). Puste pola = domyślne ssh. */
export interface Polaczenie {
  id: string;
  nazwa: string;
  host: string;
  port: string;
  uzytkownik: string;
  klucz: string;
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
}

export const api = {
  start: () => invoke<Start>("start"),
  profile: () => invoke<ProfilAgenta[]>("profile"),
  zrodla: () => invoke<Zrodlo[]>("zrodla"),
  polaczeniaSsh: () => invoke<{ zapisane: Polaczenie[]; z_configu: HostConfigu[] }>("polaczenia_ssh"),
  zapiszPolaczeniaSsh: (lista: Polaczenie[]) => invoke<void>("zapisz_polaczenia_ssh", { lista }),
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
  czytajPlik: (sciezka: string) => invoke<Plik>("czytaj_plik", { sciezka }),
  zapiszPlik: (sciezka: string, tekst: string) => invoke<number>("zapisz_plik", { sciezka, tekst }),
  naPytanieZakonczenia: (f: (zajete: string[]) => void) => listen<{ zajete: string[] }>("pytanie-zakonczenia", (e) => f(e.payload.zajete)),
  zakoncz: () => invoke<void>("zakoncz_program"),
  ustawieniaProgramu: () => invoke<{ do_zasobnika: boolean }>("ustawienia_programu"),
  eksportujUstawienia: (sciezka: string, klucze: boolean, interfejs: unknown) => invoke<void>("eksportuj_ustawienia", { sciezka, klucze, interfejs }),
  importujUstawienia: (sciezka: string) => invoke<{ czesci: string[]; interfejs: { jezyk?: string } | null }>("importuj_ustawienia", { sciezka }),
  zapiszUstawieniaProgramu: (ustawienia: { do_zasobnika: boolean }) => invoke<void>("zapisz_ustawienia_programu", { ustawienia }),
  agenciStan: () => invoke<StanAgenta[]>("agenci_stan"),
  /** Najnowsze wydanie SwarmDecka (tylko Windows; null = nie sprawdzano / brak sieci). */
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
  naLimity: (f: (l: LimityClaude) => void) => listen<LimityClaude>("limity", (e) => f(e.payload)),
  naSesjeAgenta: (f: (z: { id: string; sesja: string }) => void) => listen<{ id: string; sesja: string }>("sesja-agenta", (e) => f(e.payload)),
  naKoniec: (f: (z: { id: string; kod: number | null }) => void) => listen<{ id: string; kod: number | null }>("sesja-koniec", (e) => f(e.payload)),
};
