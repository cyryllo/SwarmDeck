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
  dostepny: boolean;
  /** Agent umie wznowić swoją rozmowę po ponownym uruchomieniu SwarmDecka. */
  wznawia: boolean;
}

/** Krótki obraz sesji dla Pulpitu: ostatnie wiersze ekranu, ostatnie polecenie, gałąź git. */
export interface Podsumowanie {
  id: string;
  linie: string[];
  polecenie: string;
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

export interface Start {
  katalog_domowy: string;
  tryb_pokazowy: boolean;
  widok_pokazowy: string | null;
  katalog_pokazowy: string | null;
}

export const api = {
  start: () => invoke<Start>("start"),
  profile: () => invoke<ProfilAgenta[]>("profile"),
  zrodla: () => invoke<Zrodlo[]>("zrodla"),
  ostatnieKatalogi: () => invoke<string[]>("ostatnie_katalogi"),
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
    naWyjscie: (dane: Uint8Array) => void;
  }) => {
    const wyjscie = new Channel<ArrayBuffer | Uint8Array | number[]>();
    wyjscie.onmessage = (d) => a.naWyjscie(d instanceof Uint8Array ? d : new Uint8Array(d as ArrayBuffer));
    return invoke<void>("uruchom_sesje", {
      id: a.id, profil: a.profil, argumenty: a.argumenty, katalog: a.katalog,
      kolumny: a.kolumny, wiersze: a.wiersze, czat: a.czat ?? null,
      sesjaAgenta: a.sesjaAgenta ?? null, wznow: !!a.wznow, dostep: a.dostep ?? null, wyjscie,
    });
  },
  pisz: (id: string, dane: string) => invoke<void>("pisz", { id, dane }),
  zmienRozmiar: (id: string, kolumny: number, wiersze: number) => invoke<void>("zmien_rozmiar", { id, kolumny, wiersze }),
  zamknij: (id: string) => invoke<void>("zamknij_sesje", { id }),
  widziana: (id: string) => invoke<void>("oznacz_widziana", { id }),
  naStan: (f: (z: { id: string; stan: StanSesji }) => void) => listen<{ id: string; stan: StanSesji }>("stan-sesji", (e) => f(e.payload)),
  naKoniec: (f: (z: { id: string; kod: number | null }) => void) => listen<{ id: string; kod: number | null }>("sesja-koniec", (e) => f(e.payload)),
};
