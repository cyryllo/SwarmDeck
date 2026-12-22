// Stan programu: zestawy, sesje, układy paneli, pinezki, widoki. Zasada: panele NIGDY nie zmieniają się same -
// tylko po kliknięciu użytkownika (inaczej znowu myliłby okna).
import { api, type LimityClaude, type LimityCodexa, type StanAgenta, type Przelaczniki, type ZmienionyPlik, type Podsumowanie, type Polaczenie, type ProfilAgenta, type SesjaSsh, type StanSesji, type UstawieniaCzatu } from "./api";
import { t } from "./i18n.svelte";
import { KOLUMNY_STARTOWE, WIERSZE_STARTOWE, koniecSzukania, liczniki, terminal, usunTerminal, utworzTerminal } from "./terminale";
import { nowaRozmowa, rozmowa, usunRozmowe } from "./rozmowa.svelte";
import { wKatalogu } from "./sciezki";

export interface Sesja {
  id: string;
  nazwa: string;
  kolor: string;
  profil: string;
  katalog: string;
  zestaw: string;
  /** Model czatu (Ollama / LiteLLM) - widać go w nagłówku panelu. */
  model?: string;
  /** Adres czatu (Ollama / LiteLLM) - do ponownego startu; klucz NIE jest tu trzymany (jest w źródłach). */
  adresCzatu?: string;
  /** Identyfikator rozmowy agenta (UUID) - po ponownym uruchomieniu SwarmDecka sesja wraca do swojej rozmowy. */
  sesjaAgenta?: string;
  /** Czat z lokalnym modelem: dostęp do plików / terminala / internetu (przełączniki w nagłówku panelu). */
  dostep?: Przelaczniki;
  /** Sesja SSH: połączenie i co działa na serwerze; `adres` (użytkownik@host) do nagłówka panelu. */
  ssh?: SesjaSsh & { adres: string };
  /** Panel okienkowy: agent przez ACP (rozmowa zamiast terminala). */
  okno?: boolean;
  /** Nazwa nadana automatycznie (nie wpisana) - w oknie zastępuje ją tytuł rozmowy od agenta. */
  nazwaAuto?: boolean;
  /** Tytuł rozmowy od agenta (ACP session_info_update) - w dymku nagłówka. */
  tytulRozmowy?: string;
  stan: StanSesji;
  /** Od kiedy sesja jest w obecnym stanie (ms) - „czeka 2 min” na Pulpicie. */
  odKiedy: number;
  zakonczona: boolean;
}

/** Zestaw = karta nad panelami (np. jeden na projekt): własny układ, panele i pinezki. */
export interface Zestaw {
  id: string;
  nazwa: string;
  kolor: string;
  uklad: string;
  panele: (string | null)[];
  przypiete: string[];
  /** Proporcje kolumn i wierszy (przeciągane granice), osobno dla każdego układu. Brak = równe. */
  podzialy?: Record<string, { kol: number[]; wier: number[] }>;
  /** nazwa nadana sama („Zestaw 3”) - pierwsza sesja zmienia ją na nazwę projektu; zmiana ręczna to wyłącza */
  nazwaAuto?: boolean;
}

/** Liczba kolumn i wierszy siatki dla układu. */
export function siatka(k: string): { kol: number; wier: number } {
  if (k === "2x2" || k === "1+2") return { kol: 2, wier: 2 };
  return { kol: Number(k) || 1, wier: 1 };
}

export type Widok = "panele" | "pulpit" | "sesja" | "ustawienia";
export type SekcjaUstawien = "ogolne" | "agenci" | "szablony" | "wiedza" | "ssh" | "internet" | "o-programie" | "wesprzyj";

/** Czy wersja b jest nowsza od a (liczby po kolei; dopiski typu „-beta” pomijane). */
export function nowszaWersja(a: string | null | undefined, b: string | null | undefined) {
  if (!a || !b) return false;
  const l = (s: string) => s.split(/[.-]/).slice(0, 3).map((x) => parseInt(x, 10) || 0);
  const [x, y] = [l(a), l(b)];
  for (let i = 0; i < 3; i++) if ((y[i] ?? 0) !== (x[i] ?? 0)) return (y[i] ?? 0) > (x[i] ?? 0);
  return false;
}

/** Zapisywany stan programu (~/.config/pl.cyryllo.swarmdeck/sesje.json). */
interface ZapisanyStan {
  wersja: 1;
  zestawId: string;
  zestawy: Zestaw[];
  sesje: Pick<Sesja, "id" | "nazwa" | "kolor" | "profil" | "katalog" | "zestaw" | "model" | "adresCzatu" | "sesjaAgenta" | "dostep" | "ssh" | "okno" | "nazwaAuto" | "tytulRozmowy">[];
}

export const KOLORY_SESJI = ["#c792ea", "#4fd1c5", "#fb7185", "#facc15", "#60a5fa", "#f6a35b", "#e879a8", "#a3e635", "#8fb8ff"];

export const KOLORY_STANU: Record<StanSesji, string> = {
  pracuje: "#3daee9",
  czeka: "#f0b453",
  gotowe: "#5fd38d",
  bezczynna: "#6b737d",
};

export const KOLEJNOSC_STANOW: StanSesji[] = ["czeka", "pracuje", "gotowe", "bezczynna"];

export interface Uklad {
  k: string;
  nazwa: string;
  opis: string;
  n: number;
  css: string;
}

export const UKLADY: Uklad[] = [
  { k: "1", nazwa: "1", opis: "Jedna sesja", n: 1, css: "grid-template-columns: 1fr; grid-template-rows: 1fr;" },
  { k: "2", nazwa: "2", opis: "Dwie kolumny", n: 2, css: "grid-template-columns: repeat(2, minmax(0, 1fr)); grid-template-rows: 1fr;" },
  { k: "3", nazwa: "3", opis: "Trzy kolumny", n: 3, css: "grid-template-columns: repeat(3, minmax(0, 1fr)); grid-template-rows: 1fr;" },
  { k: "4", nazwa: "4", opis: "Cztery kolumny - na szeroki ekran", n: 4, css: "grid-template-columns: repeat(4, minmax(0, 1fr)); grid-template-rows: 1fr;" },
  { k: "2x2", nazwa: "2×2", opis: "Siatka 2 na 2", n: 4, css: "grid-template-columns: repeat(2, minmax(0, 1fr)); grid-template-rows: repeat(2, minmax(0, 1fr));" },
  { k: "1+2", nazwa: "1+2", opis: "Duża po lewej, dwie po prawej", n: 3, css: "grid-template-columns: repeat(2, minmax(0, 1fr)); grid-template-rows: repeat(2, minmax(0, 1fr));" },
];

const MAKS_PANELI = 4;

export interface NowaSesja {
  nazwa: string;
  profil: string;
  katalog: string;
  kolor: string;
  /** Id zestawu albo nazwa nowego zestawu poprzedzona „+”. Brak = bieżący. */
  zestaw?: string;
  argumenty?: string[];
  czat?: UstawieniaCzatu;
  dostep?: Przelaczniki;
  ssh?: SesjaSsh & { adres: string };
  /** Nie wstawiaj w panel (sesja z szablonu, dla której zabrakło paneli) - działa w tle. */
  wTle?: boolean;
  /** Panel okienkowy (ACP) zamiast terminala. */
  okno?: boolean;
  /** Nazwa nie wpisana przez użytkownika - tytuł rozmowy od agenta może ją zastąpić. */
  nazwaAuto?: boolean;
}

/** Sesja w szablonie zestawu: agent i wygląd, bez katalogu (ten wybiera się przy otwieraniu szablonu). */
export interface SesjaSzablonu {
  profil: string;
  kolor: string;
  przypieta: boolean;
  model?: string;
  adresCzatu?: string;
  dostep?: Przelaczniki;
  ssh?: SesjaSsh & { adres: string };
  /** Panel okienkowy (ACP) zamiast terminala. */
  okno?: boolean;
}

/** Sesja w szablonie całego obszaru pracy - pamięta też nazwę i katalog projektu. */
export interface SesjaObszaru extends SesjaSzablonu {
  nazwa: string;
  katalog: string;
}

/** Zestaw (karta) w szablonie obszaru pracy. */
export interface ZestawObszaru {
  nazwa: string;
  uklad: string;
  sesje: SesjaObszaru[];
}

/** Szablon zestawu: układ + sesje po kolei (kolejność = miejsca na panelach). Z polem „obszar” - szablon WSZYSTKICH
 *  zestawów naraz („Zapisz wszystkie jako szablon…”): karty z katalogami wracają 1:1, bez wybierania katalogu
 *  (wtedy „uklad” i „sesje” są puste). */
export interface Szablon {
  id: string;
  nazwa: string;
  uklad: string;
  sesje: SesjaSzablonu[];
  obszar?: ZestawObszaru[];
}

/** Gotowe szablony na start (gdy użytkownik jeszcze żadnych nie zapisał) - można je zmienić albo usunąć. */
function szablonyStartowe(): Szablon[] {
  const s = (profil: string, kolor: string): SesjaSzablonu => ({ profil, kolor, przypieta: false });
  return [
    { id: "s-claude-terminal", nazwa: t("Claude + terminal"), uklad: "2", sesje: [s("claude", KOLORY_SESJI[0]), s("powloka", KOLORY_SESJI[8])] },
    { id: "s-claude2-terminal", nazwa: t("Claude ×2 + terminal"), uklad: "3", sesje: [s("claude", KOLORY_SESJI[0]), s("claude", KOLORY_SESJI[1]), s("powloka", KOLORY_SESJI[8])] },
  ];
}

/** użytkownik@host (port, jeśli inny niż 22) - nagłówek panelu, listy połączeń. */
export function adresPolaczenia(p: Pick<Polaczenie, "host" | "port" | "uzytkownik" | "rodzaj">) {
  const port = p.port.trim();
  const domyslny = { rdp: "3389", vnc: "5900" }[p.rodzaj ?? ""] ?? "22";
  return (p.uzytkownik.trim() ? `${p.uzytkownik.trim()}@` : "") + p.host.trim() + (port && port !== domyslny ? `:${port}` : "");
}

/** Gdzie działa sesja: katalog projektu albo (SSH) użytkownik@host i katalog na serwerze. */
export function miejsceSesji(s: Sesja) {
  if (s.ssh) return s.ssh.adres + (s.ssh.katalog ? `:${s.ssh.katalog}` : "");
  return s.katalog.replace(/^\/home\/[^/]+/, "~").replace(/^C:\\Users\\[^\\]+/i, "~");
}

export const DOMYSLNA_WYSOKOSC_DOLNEGO = { panel: 0.3, sesja: 0.25 };

function wczytajWysokoscDolnego() {
  try {
    const w = JSON.parse(localStorage.getItem("wysokoscDolnego") ?? "null");
    if (typeof w?.panel === "number" && typeof w?.sesja === "number") return w;
  } catch {
    /* brak / zepsuty wpis - domyślna */
  }
  return { ...DOMYSLNA_WYSOKOSC_DOLNEGO };
}

const PRZYROSTEK_DOLNEGO = "~terminal";
/** Id dolnego terminala sesji (powłoka w katalogu projektu w widoku jednej sesji). */
export const idTerminalaDolnego = (id: string) => id + PRZYROSTEK_DOLNEGO;

let licznikId = 0;
const noweId = (p: string) => `${p}${Date.now().toString(36)}${++licznikId}`;

function nowyZestaw(nazwa: string, kolor: string): Zestaw {
  return { id: noweId("z"), nazwa, kolor, uklad: "2", panele: Array(MAKS_PANELI).fill(null), przypiete: [] };
}

function uklad(z: Zestaw) {
  return UKLADY.find((u) => u.k === z.uklad) ?? UKLADY[1];
}

/** „czeka 2 min”, „pracuje od 4 min”, „skończyła 6 min temu”. */
export function opisCzasu(s: Sesja, teraz: number) {
  const sek = Math.max(0, Math.round((teraz - s.odKiedy) / 1000));
  const c = sek < 60 ? `${sek} s` : sek < 3600 ? `${Math.round(sek / 60)} min` : `${Math.floor(sek / 3600)} h ${Math.round((sek % 3600) / 60)} min`;
  if (s.zakonczona) return t("zakończona {czas} temu", { czas: c });
  switch (s.stan) {
    case "czeka": return t("czeka {czas}", { czas: c });
    case "pracuje": return t("pracuje od {czas}", { czas: c });
    case "gotowe": return t("skończyła {czas} temu", { czas: c });
    default: return t("bezczynna od {czas}", { czas: c });
  }
}

class Deck {
  sesje = $state<Sesja[]>([]);
  // pierwszy zestaw na czystej instalacji też bierze nazwę od projektu pierwszej sesji
  zestawy = $state<Zestaw[]>([{ ...nowyZestaw(t("Zestaw {n}", { n: 1 }), KOLORY_SESJI[4]), nazwaAuto: true }]);
  zestawId = $state("");
  widok = $state<Widok>("panele");
  /** Sesja otwarta w widoku „jedna sesja”. */
  sesjaWidoku = $state<string | null>(null);
  aktywna = $state<string | null>(null);
  komunikat = $state("");
  oknoNowej = $state(false);
  /** Połączenie SSH do ustawienia w „Nowej sesji” (z Ctrl+Shift+K) - NowaSesja zabiera je przy otwarciu. */
  polaczenieNowej = $state<string | null>(null);
  /** Plik CSV do importu połączeń bez okna wyboru pliku (widok testowy import-csv:<plik>). */
  importPlik = $state<string | null>(null);
  /** Widok jednej sesji: czy dolny terminal (lokalna powłoka w katalogu projektu) jest pokazany - per sesja. */
  terminalDolny = $state<Record<string, boolean>>({});
  /** dolny terminal otwarty przez „Zaloguj” - co najmniej pół wysokości, dopóki użytkownik nie przeciągnie krawędzi */
  dolnyLogowanie = $state<Record<string, boolean>>({});
  private czasomierzeLogowania: Record<string, number> = {};
  /** sesje, których dolny terminal otworzył „Zaloguj” (po zalogowaniu zamykany, nie tylko chowany) */
  private terminalLogowania = new Set<string>();
  /** „Zaloguj” przy sesji, która nie wystartowała bez logowania - po udanym ponownym starcie sprzątamy */
  private logowaniePrzyStarcie = new Set<string>();
  /** Limity planu Claude (kafel na dole Pulpitu) - ostatnie zgłoszone przez pasek stanu którejś sesji Claude. */
  limity = $state<LimityClaude | null>(null);
  limityCodexa = $state<LimityCodexa | null>(null);
  /** tryb pokazowy (SWARMDECK_DEMO) - np. przykładowe limity Claude bez sesji Claude */
  pokazowy = $state(false);
  /** SWARMDECK_POMIAR=1 - czasy przełączania zestawów na dolnym pasku. */
  pomiar = false;
  /** Terminal z otwartym paskiem szukania (Ctrl+Shift+F) - id sesji albo jej dolnego terminala. */
  szukanie = $state<string | null>(null);
  /** Wysokość dolnego terminala (część wysokości panelu / widoku sesji) - przeciągana, zapamiętana w oknie. */
  wysokoscDolnego = $state<{ panel: number; sesja: number }>(wczytajWysokoscDolnego());
  /** Menu pod prawym klikiem w terminalu: Kopiuj / Wklej / Zaznacz wszystko / Szukaj (id terminala). */
  menuTerminala = $state<{ x: number; y: number; id: string } | null>(null);
  /** Menu sesji pod prawym klikiem (lista, nagłówek panelu, kafelek Pulpitu) i okno edycji sesji. */
  menuSesji = $state<{ x: number; y: number; id: string } | null>(null);
  edycjaSesji = $state<string | null>(null);
  /** Okno szybkiego przełączania (Ctrl+Shift+K). */
  przelacznik = $state(false);
  /** Pulpit: pokazywany tylko ten stan (klik w licznik albo w stan w menu zasobnika). */
  filtrPulpitu = $state<StanSesji | null>(null);
  /** Wołane, gdy agent skończył turę (pracuje -> gotowe) - baza wiedzy na NAS-ie synchronizuje się wtedy. */
  poTurze: (() => void) | null = null;
  /** Sesje zamykane po to, żeby od razu wystartowały z nowymi ustawieniami (np. inny model). */
  private restartPo = new Set<string>();
  /** Sesje przełączane okno <-> terminal: koniec starego procesu nie oznacza ich jako zakończonych. */
  private pomijajKoniec = new Set<string>();
  /** Szablony zestawów (szablony.json) i otwarte okno szablonu: otwieranie z katalogiem albo zapis zestawu. */
  szablony = $state<Szablon[]>([]);
  oknoSzablonu = $state<{ tryb: "otworz"; id: string } | { tryb: "zapisz"; zestaw: string } | { tryb: "zapisz-wszystkie" } | null>(null);
  /** Agent wybrany na start w „Nowej sesji” (np. SSH z Ustawień → Połączenia SSH). */
  profilNowej = $state<string | null>(null);
  profile = $state<ProfilAgenta[]>([]);
  /** Ekran Agenci: katalog (zainstalowany, wersja) i najnowsze wersje z sieci. */
  agenci = $state<StanAgenta[]>([]);
  /** Sekcja ekranu Ustawień (zębatka); Agenci są jedną z nich. */
  sekcjaUstawien = $state<SekcjaUstawien>("ogolne");
  najnowsze = $state<Record<string, string>>({});
  /** Nowsze wydanie SwarmDecka na GitHubie (Windows, macOS) - kropka na zębatce i w „O programie”. */
  nowyProgram = $state<{ wersja: string; adres: string } | null>(null);
  /** Z backendu co chwilę: ostatnie linie ekranu, ostatnie polecenie, gałąź git. */
  podsumowania = $state<Record<string, Podsumowanie>>({});
  /** Zmienione pliki (ścieżka -> kto zmienił) - kropki w drzewie i ostrzeżenie w podglądzie. */
  zmienionePliki = $state<Record<string, ZmienionyPlik>>({});
  /** Podgląd pliku: domyślnie pływa nad panelami z prawej; przypięty = kolumna (terminale się zwężają). */
  podglad = $state<{ otwarty: boolean; sciezka: string | null; przypiety: boolean; linia?: number | null }>({ otwarty: false, sciezka: null, przypiety: false });
  private uzycie: Record<string, number> = {};
  /** Sesje wznowione przy starcie: id -> chwila startu (wznowienie nieudane = szybki koniec procesu). */
  private wznowione = new Map<string, number>();
  /** kiedy wystartował proces sesji - powłoka, która padła zaraz po starcie, nie zamyka się sama (widać błąd) */
  private startProcesu = new Map<string, number>();
  private tik = 0;

  constructor() {
    this.zestawId = this.zestawy[0].id;
  }

  // --- zestawy ---
  get z(): Zestaw {
    return this.zestawy.find((x) => x.id === this.zestawId) ?? this.zestawy[0];
  }
  zestaw(id: string) {
    return this.zestawy.find((x) => x.id === id);
  }
  sesjeZestawu(id: string) {
    return this.sesje.filter((s) => s.zestaw === id);
  }
  czyZestawCzeka(id: string) {
    return this.sesje.some((s) => s.zestaw === id && s.stan === "czeka");
  }
  wybierzZestaw(id: string) {
    const [t0, r0] = [performance.now(), liczniki.rozmiary];
    this.zestawId = id;
    this.widok = "panele";
    this.komunikat = "";
    if (this.pomiar) this.zmierzPrzelaczenie(id, t0, r0);
  }

  /** SWARMDECK_POMIAR: czas do narysowania zestawu + co w nim było (terminale ze zmianą rozmiaru, elementy rozmów). */
  private async zmierzPrzelaczenie(id: string, t0: number, r0: number) {
    await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
    const ms = Math.round(performance.now() - t0);
    const terminale = this.widoczne.filter((x) => x && !this.sesja(x)?.okno).length;
    await new Promise((r) => setTimeout(r, 700));
    const okna = document.querySelectorAll(".rozmowa").length;
    const elementy = document.querySelectorAll(".rozmowa > :not(.warstwa)").length;
    const linieZmian = document.querySelectorAll(".rozmowa .linia").length;
    // każde okno: pokazane / wszystkie elementy rozmowy i ile razy dorysowało starsze (z jakiego powodu)
    const szczegoly = [...document.querySelectorAll<HTMLElement>(".rozmowa[data-wszystkie]")].map((x) => `${x.dataset.pokazane}/${x.dataset.wszystkie} [${x.dataset.doladowania || "-"}]`).join(", ");
    this.komunikat = `POMIAR „${this.zestaw(id)?.nazwa}”: ${ms} ms · terminale: ${terminale} (zmiana rozmiaru: ${liczniki.rozmiary - r0}) · okna: ${okna}, elementów: ${elementy}, linii zmian: ${linieZmian}`;
    api.pomiarZapisz(`${new Date().toLocaleTimeString()} ${this.komunikat} · okna (pokazane/wszystkie [dorysowania]): ${szczegoly}`).catch(() => {});
  }
  dodajZestaw(nazwa?: string) {
    const zajete = new Set(this.zestawy.map((x) => x.kolor));
    const kolor = KOLORY_SESJI.find((k) => !zajete.has(k)) ?? KOLORY_SESJI[this.zestawy.length % KOLORY_SESJI.length];
    const z = nowyZestaw(nazwa || t("Zestaw {n}", { n: this.zestawy.length + 1 }), kolor);
    if (!nazwa) z.nazwaAuto = true;
    this.zestawy.push(z);
    this.wybierzZestaw(z.id);
    return z.id;
  }
  zmienNazweZestawu(id: string, nazwa: string) {
    const z = this.zestaw(id);
    if (z && nazwa.trim()) {
      z.nazwa = nazwa.trim();
      z.nazwaAuto = false;
    }
  }
  /** Zmiana kolejności kart zestawów (przeciąganie karty, menu karty) - Ctrl+1..9 idzie za kolejnością. */
  przesunZestaw(skad: number, dokad: number) {
    if (skad === dokad || skad < 0 || dokad < 0 || skad >= this.zestawy.length || dokad >= this.zestawy.length) return;
    const lista = [...this.zestawy];
    const [z] = lista.splice(skad, 1);
    lista.splice(dokad, 0, z);
    this.zestawy = lista;
  }

  /** Usuwa pusty zestaw (z sesjami - nie, żeby nic nie zginęło przypadkiem; do tego zamknijZestaw). */
  usunZestaw(id: string) {
    if (this.sesjeZestawu(id).length || this.zestawy.length < 2) return;
    const nr = this.zestawy.findIndex((x) => x.id === id);
    this.zestawy = this.zestawy.filter((x) => x.id !== id);
    // jak w przeglądarce: karta obok zamkniętej, nie zawsze pierwsza
    if (this.zestawId === id) this.zestawId = this.zestawy[Math.min(nr, this.zestawy.length - 1)].id;
  }

  /** Zestaw, o którego zamknięcie (razem z sesjami) pytamy - okno w Zestawy.svelte. */
  pytanieZestawu = $state<string | null>(null);

  /** ✕ / „Zamknij zestaw…”: pusty od razu, z sesjami - najpierw pytanie. */
  poprosOZamkniecieZestawu(id: string) {
    if (this.zestawy.length < 2) return;
    if (this.sesjeZestawu(id).length) this.pytanieZestawu = id;
    else this.usunZestaw(id);
  }

  /** Zamyka zestaw razem z jego sesjami (agenci zatrzymani) - po potwierdzeniu użytkownika. */
  zamknijZestaw(id: string) {
    this.pytanieZestawu = null;
    if (this.zestawy.length < 2) return;
    for (const s of this.sesjeZestawu(id)) this.usun(s.id);
    this.usunZestaw(id);
  }

  // --- panele bieżącego zestawu ---
  /** Proporcje bieżącego układu w zestawie (równe, jeśli nikt nie przeciągał). */
  get podzial(): { kol: number[]; wier: number[] } {
    const g = siatka(this.z.uklad);
    const p = this.z.podzialy?.[this.z.uklad];
    return p && p.kol.length === g.kol && p.wier.length === g.wier ? p : { kol: Array(g.kol).fill(1), wier: Array(g.wier).fill(1) };
  }

  ustawPodzial(p: { kol: number[]; wier: number[] }) {
    this.z.podzialy = { ...(this.z.podzialy ?? {}), [this.z.uklad]: p };
  }

  /** CSS siatki z proporcjami (zamiast stałych 1fr z UKLADY). */
  get cssSiatki(): string {
    const p = this.podzial;
    const fr = (l: number[]) => l.map((f) => `minmax(0, ${f}fr)`).join(" ");
    return `grid-template-columns: ${fr(p.kol)}; grid-template-rows: ${fr(p.wier)};`;
  }

  get ukladBiezacy() {
    return uklad(this.z);
  }
  /** Miejsca widoczne w tym układzie (null = pusty panel). */
  get widoczne(): (string | null)[] {
    return this.z.panele.slice(0, this.ukladBiezacy.n);
  }
  sesja(id: string | null) {
    return this.sesje.find((s) => s.id === id);
  }
  /** Czy sesja stoi na panelu w swoim zestawie. */
  naPanelu(id: string) {
    const z = this.zestaw(this.sesja(id)?.zestaw ?? "");
    return !!z && z.panele.slice(0, uklad(z).n).includes(id);
  }
  /** Czy sesję teraz widać na ekranie (powiadomienie niepotrzebne, gdy użytkownik na nią patrzy). */
  widoczna(id: string) {
    if (this.widok === "sesja") return this.sesjaWidoku === id;
    if (this.widok === "pulpit") return false;
    return this.sesja(id)?.zestaw === this.zestawId && this.widoczne.includes(id);
  }
  get czekajace() {
    return this.sesje.filter((s) => s.stan === "czeka");
  }
  /** Profil sesji; w sesji SSH z agentem na serwerze - profil tego agenta (klawisze Zezwól / Odrzuć). */
  profilSesji(id: string) {
    const s = this.sesja(id);
    return this.profile.find((p) => p.id === (s?.ssh?.agent || s?.profil));
  }
  nastepnyKolor() {
    const zajete = new Set(this.sesje.map((s) => s.kolor));
    return KOLORY_SESJI.find((k) => !zajete.has(k)) ?? KOLORY_SESJI[this.sesje.length % KOLORY_SESJI.length];
  }

  private uzyj(id: string) {
    this.uzycie[id] = ++this.tik;
  }

  aktywuj(id: string) {
    if (this.aktywna !== id) this.aktywna = id;
    this.uzyj(id);
    const s = this.sesja(id);
    // panel okienkowy - stan liczy interfejs (rozmowa), terminal - backend
    if (s?.stan === "gotowe") s.okno ? this.ustawStan(id, "bezczynna") : api.widziana(id).catch(() => {});
  }

  /** Ile paneli musi mieć układ, żeby zmieściły się przypięte sesje (przypięty panel nigdy nie znika z ekranu). */
  /** Najmniejszy układ zestawu: tyle paneli, ile sesji (najwyżej 4 - reszta w tle), i nie mniej niż sięgają
   *  przypięte. Mniejszego układu nie da się wybrać - sesje nie „giną” w tle (prośba użytkownika). */
  minimumPaneliZestawu(z: Zestaw): number {
    return Math.max(Math.min(this.sesjeZestawu(z.id).length, MAKS_PANELI), ...z.przypiete.map((id) => z.panele.indexOf(id) + 1));
  }
  get minimumPaneli(): number {
    return this.minimumPaneliZestawu(this.z);
  }

  /** Po dodaniu sesji do zestawu: układ rośnie do liczby sesji (kolumny zostają kolumnami, siatka siatką), a sesje
   *  spoza paneli wchodzą w wolne miejsca. Nigdy nie zmniejsza układu. */
  dopasujUklad(zid: string) {
    const z = this.zestaw(zid);
    if (!z) return;
    const potrzeba = this.minimumPaneliZestawu(z);
    if (uklad(z).n < potrzeba) {
      const siatkowy = z.uklad === "2x2" || z.uklad === "1+2";
      z.uklad = potrzeba >= 4 ? (siatkowy ? "2x2" : "4") : potrzeba === 3 ? (siatkowy ? "1+2" : "3") : String(potrzeba);
    }
    const n = uklad(z).n;
    const poza = this.sesjeZestawu(zid).filter((s) => !z.panele.slice(0, n).includes(s.id));
    for (let i = 0; i < n && poza.length; i++) {
      if (z.panele[i] === null || !this.sesja(z.panele[i]!)) {
        const s = poza.shift()!;
        // sesja mogła stać na niewidocznym miejscu (dalej niż n) - zdejmij ją stamtąd
        z.panele = z.panele.map((p) => (p === s.id ? null : p));
        z.panele[i] = s.id;
      }
    }
  }

  wybierzUklad(k: string) {
    const u = UKLADY.find((x) => x.k === k);
    if (!u || u.n < this.minimumPaneli) return;
    this.z.uklad = k;
  }

  /** Klik w sesję: przechodzi do jej zestawu; jest na panelu - aktywuj; nie ma - wchodzi w pusty
   *  albo najdawniej używany nieprzypięty panel. */
  otworz(id: string) {
    const s = this.sesja(id);
    if (!s) return;
    this.zestawId = s.zestaw;
    this.widok = "panele";
    const z = this.z;
    if (this.naPanelu(id)) {
      this.aktywuj(id);
      requestAnimationFrame(() => terminal(id)?.term.focus());
      return;
    }
    const n = uklad(z).n;
    let miejsce = z.panele.slice(0, n).findIndex((p) => p === null);
    if (miejsce < 0) {
      const wolne = [...Array(n).keys()].filter((i) => !z.przypiete.includes(z.panele[i]!));
      if (!wolne.length) {
        this.komunikat = t("Wszystkie panele są przypięte - odepnij któryś albo wybierz układ z większą liczbą paneli.");
        return;
      }
      miejsce = wolne.reduce((a, b) => ((this.uzycie[z.panele[a]!] ?? 0) <= (this.uzycie[z.panele[b]!] ?? 0) ? a : b));
      const stara = this.sesja(z.panele[miejsce]);
      if (stara) this.komunikat = t("„{nowa}” zastąpiła w panelu „{stara}” - ta dalej działa w tle.", { nowa: s.nazwa, stara: stara.nazwa });
    }
    // Sesja mogła stać na niewidocznym miejscu (przy mniejszym układzie) - zdejmij ją stamtąd.
    const p = z.panele.map((x) => (x === id ? null : x));
    p[miejsce] = id;
    z.panele = p;
    this.aktywuj(id);
    requestAnimationFrame(() => terminal(id)?.term.focus());
  }

  /** Jedna sesja na cały ekran (z Pulpitu). */
  pokazSesje(id: string) {
    const s = this.sesja(id);
    // podgląd pliku spoza projektu tej sesji nie ma sensu obok niej
    if (s && this.podglad.sciezka && (s.ssh || !this.podglad.sciezka.startsWith(s.katalog))) this.podglad.otwarty = false;
    this.sesjaWidoku = id;
    this.widok = "sesja";
    this.aktywuj(id);
    requestAnimationFrame(() => terminal(id)?.term.focus());
  }

  /** Przycisk „Sesja” w górnym pasku: ostatnio oglądana w tym widoku, inaczej aktywna, inaczej pierwsza. */
  pokazJednaSesje() {
    const id = [this.sesjaWidoku, this.aktywna, this.sesje[0]?.id].find((x) => x && this.sesja(x));
    if (id) this.pokazSesje(id);
    else this.komunikat = t("Brak sesji. Kliknij „+ Nowa sesja”.");
  }

  /** Klik w powiadomienie: sesja sama na cały ekran (jak z Pulpitu) - panele zestawu zostają nietknięte,
   *  „Pokaż w panelach” wraca do zestawu. */
  poKlikuPowiadomienia(id: string) {
    if (this.sesja(id)) this.pokazSesje(id);
  }

  pokazPulpit() {
    this.widok = "pulpit";
  }

  przypnij(id: string) {
    const z = this.zestaw(this.sesja(id)?.zestaw ?? "") ?? this.z;
    z.przypiete = z.przypiete.includes(id) ? z.przypiete.filter((x) => x !== id) : [...z.przypiete, id];
  }


  /** Ctrl+Tab: następna czekająca sesja (po kolei, od aktywnej). */
  nastepnaCzekajaca() {
    const cz = this.czekajace;
    if (!cz.length) {
      this.komunikat = t("Żadna sesja nie czeka.");
      return;
    }
    const i = cz.findIndex((s) => s.id === this.aktywna);
    const id = cz[(i + 1) % cz.length].id;
    if (this.widok === "sesja") this.pokazSesje(id);
    else this.otworz(id);
  }

  /** Zezwól / Odrzuć z Pulpitu albo widoku sesji - klawisze z profilu agenta. */
  async odpowiedz(id: string, zgoda: boolean) {
    // panel okienkowy: pierwsza opcja „zezwól raz” albo „odrzuć raz” z prośby agenta
    const r = this.sesja(id)?.okno ? rozmowa(id) : undefined;
    if (r) {
      const prosba = r.elementy.find((e) => e.typ === "zgoda" && e.numer === r.zgoda);
      if (prosba?.typ === "zgoda") {
        const opcja = prosba.opcje.find((o) => o.rodzaj === (zgoda ? "allow_once" : "reject_once")) ?? prosba.opcje.find((o) => o.rodzaj.startsWith(zgoda ? "allow" : "reject"));
        this.zgodaOkno(id, prosba.numer, opcja ?? null);
      }
      return;
    }
    // Okno zaufania do folderu w Claude Code nie ma numerów („❯ No, exit / Yes, I trust this folder”, domyślnie
    // „No”) - cyfra z profilu nic tam nie robi. Strzałka do wybranej opcji (okno przyjmuje klawisze chwilę po
    // ruchu - sprawdzone w teście na żywo), potem Enter.
    const linie = ((await api.podsumowanie().catch(() => [])).find((x) => x.id === id)?.linie ?? []).join("\n");
    if (/trust this folder/i.test(linie)) {
      const naTak = /❯\s*Yes/.test(linie);
      const naNie = /❯\s*No/.test(linie);
      if ((zgoda && !naTak) || (!zgoda && !naNie)) {
        await api.pisz(id, zgoda ? "\x1b[B" : "\x1b[A").catch(() => {});
        await new Promise((r) => setTimeout(r, 300));
      }
      api.pisz(id, "\r").catch(() => {});
      return;
    }
    const p = this.profilSesji(id);
    const klawisze = zgoda ? p?.zgoda : p?.odmowa;
    if (klawisze) api.pisz(id, klawisze).catch(() => {});
  }

  async nowa(d: NowaSesja) {
    let zestaw = d.zestaw ?? this.zestawId;
    if (zestaw.startsWith("+")) zestaw = this.dodajZestaw(zestaw.slice(1));
    // pierwsza sesja w zestawie z nazwą nadaną samą („Zestaw 3”) - zestaw dostaje nazwę projektu
    const cel = this.zestaw(zestaw);
    if (cel?.nazwaAuto && !this.sesjeZestawu(zestaw).length) {
      const ostatni = (sciezka: string) => sciezka.replace(/[\\/]+$/, "").split(/[\\/]/).pop() ?? "";
      const projekt = d.ssh ? (d.ssh.katalog ? ostatni(d.ssh.katalog) : "") || d.nazwa : ostatni(d.katalog) || d.nazwa;
      if (projekt.trim()) {
        cel.nazwa = projekt.trim();
        cel.nazwaAuto = false;
      }
    }
    const id = noweId("s");
    const wznawia = this.profile.find((p) => p.id === d.profil)?.wznawia;
    this.sesje.push({
      id, nazwa: d.nazwa, kolor: d.kolor, profil: d.profil, katalog: d.katalog, zestaw, model: d.czat?.model,
      adresCzatu: d.czat?.adres, sesjaAgenta: wznawia ? crypto.randomUUID() : undefined, dostep: d.czat ? d.dostep : undefined,
      ssh: d.ssh, stan: "bezczynna", odKiedy: Date.now(), zakonczona: false, nazwaAuto: d.nazwaAuto,
      ...(d.okno ? { okno: true, sesjaAgenta: undefined } : {}),
    });
    if (!d.okno) this.terminalSesji(id);
    // układ rośnie do liczby sesji w zestawie - nowa sesja nie ląduje w tle, jeśli jest miejsce na panel
    this.dopasujUklad(zestaw);
    if (!d.wTle) this.otworz(id);
    await this.uruchom(id, { argumenty: d.argumenty, klucz: d.czat?.klucz ?? "", wznow: false });
    return id;
  }

  /** Startuje proces sesji (nową albo odtworzoną po ponownym uruchomieniu programu). */
  private async uruchom(id: string, o: { argumenty?: string[]; klucz: string; wznow: boolean }) {
    const s = this.sesja(id);
    if (!s) return;
    if (s.okno) return this.uruchomOkno(id, o.klucz);
    s.zakonczona = false;
    const w = this.terminalSesji(id);
    if (o.wznow) this.wznowione.set(id, Date.now());
    this.startProcesu.set(id, Date.now());
    try {
      await api.uruchom({
        id, profil: s.profil, argumenty: o.argumenty ?? [], katalog: s.katalog,
        kolumny: w.term.cols || KOLUMNY_STARTOWE, wiersze: w.term.rows || WIERSZE_STARTOWE,
        czat: s.adresCzatu ? { adres: s.adresCzatu, klucz: o.klucz, model: s.model ?? "" } : undefined,
        sesjaAgenta: s.sesjaAgenta, wznow: o.wznow, dostep: s.dostep ? { ...s.dostep } : undefined,
        ssh: s.ssh ? { polaczenie: s.ssh.polaczenie, katalog: s.ssh.katalog, agent: s.ssh.agent, polecenie: s.ssh.polecenie } : undefined,
        naWyjscie: (bajty) => w.term.write(bajty),
      });
      // Panel mógł zmienić rozmiar terminala, zanim proces wystartował.
      api.zmienRozmiar(id, w.term.cols, w.term.rows).catch(() => {});
    } catch (e) {
      w.term.write(`\x1b[31m${t("Nie udało się uruchomić sesji: {blad}", { blad: String(e) })}\x1b[0m\r\n`);
      this.zakonczona(id, null);
    }
  }

  /** Panel okienkowy: agent przez ACP. Rozmowa od nowa (albo wczytana od agenta, jeśli umie - session/load);
   *  stan sesji liczy rozmowa: wiadomość = pracuje, prośba o zgodę = czeka, koniec tury = gotowe. */
  private async uruchomOkno(id: string, klucz = "") {
    const s = this.sesja(id);
    if (!s) return;
    s.zakonczona = false;
    // nowy proces agenta - stan sprzed ponownego uruchomienia (np. „czeka”) już nieaktualny
    s.stan = "bezczynna";
    s.odKiedy = Date.now();
    const r = nowaRozmowa(id);
    r.naStan = (st, cicho) => this.ustawStan(id, st, cicho);
    r.naTytul = (tytul) => this.tytulRozmowy(id, tytul);
    r.naKoniec = () => {
      // koniec STAREGO procesu (ponowne uruchomienie, przełączenie na terminal) nie kończy nowej sesji
      const x = this.sesja(id);
      if (x && rozmowa(id) === r) x.zakonczona = true;
    };
    try {
      // Ollama / LiteLLM w oknie: adres, klucz, model i przełączniki dostępu jak w terminalu
      const czat = s.adresCzatu ? { adres: s.adresCzatu, klucz, model: s.model ?? "" } : undefined;
      const start = await api.acpStart({ id, profil: s.profil, katalog: s.katalog, poprzednia: s.sesjaAgenta, czat, dostep: s.dostep ? { ...s.dostep } : undefined, naZdarzenie: (z) => r.zdarzenie(z) });
      s.sesjaAgenta = start.sessionId;
      r.start(start);
      // start po „Zaloguj” (agent nie chciał wystartować bez logowania) - terminal logowania już niepotrzebny
      if (this.logowaniePrzyStarcie.delete(id)) this.poZalogowaniu(id);
    } catch (e) {
      r.startuje = false;
      r.wczytuje = false;
      if (String(e) === "swarmdeck:wymaga-logowania") {
        // pasek „Zaloguj” (polecenie logowania tego agenta) + „Uruchom ponownie”
        r.konto = { stan: "unauthenticated", opis: "" };
        r.info(t("Agent wymaga zalogowania."), "blad");
      } else r.info(t("Nie udało się uruchomić sesji: {blad}", { blad: String(e) }), "blad");
      s.zakonczona = true;
    }
  }

  /** „Historia” w oknie: inna rozmowa agenta w tym samym panelu (null = nowa). Proces agenta startuje od nowa
   *  i wczytuje wybraną rozmowę (session/load). */
  async wznowRozmowe(id: string, sesjaAgenta: string | null) {
    const s = this.sesja(id);
    if (!s?.okno) return;
    const klucz = s.adresCzatu ? ((await api.zrodla().catch(() => [])).find((z) => z.adres === s.adresCzatu)?.klucz ?? "") : "";
    await api.zamknij(id).catch(() => {});
    usunRozmowe(id);
    s.sesjaAgenta = sesjaAgenta ?? undefined;
    s.tytulRozmowy = undefined; // nowy tytuł przyjdzie od agenta
    s.zakonczona = false;
    await this.uruchomOkno(id, klucz);
  }

  /** Wiadomość w panelu okienkowym: tekst + dołączone pliki (odnośniki file://). */
  async wyslijOkno(id: string, tekst: string, pliki: string[], obrazy: { typ: string; dane: string }[] = []) {
    const s = this.sesja(id);
    const r = rozmowa(id);
    if (!s || !r || (!tekst.trim() && !pliki.length && !obrazy.length)) return;
    const katalog = s.katalog.replace(/[\\/]+$/, "");
    const uri = (p: string) => "file://" + (/^[a-z]:/i.test(katalog) ? "/" : "") + encodeURI(`${katalog}/${p}`.replace(/\\/g, "/"));
    const tresc: unknown[] = [];
    if (tekst.trim()) tresc.push({ type: "text", text: tekst });
    for (const p of pliki) tresc.push({ type: "resource_link", uri: uri(p), name: p });
    for (const o of obrazy) tresc.push({ type: "image", mimeType: o.typ, data: o.dane });
    r.wyslana(tekst, pliki, obrazy.map((o) => `data:${o.typ};base64,${o.dane}`));
    await api.acpWyslij(id, tresc).catch((e) => r.zdarzenie({ typ: "blad", tekst: String(e) }));
  }

  /** Odpowiedź na prośbę o zgodę w panelu okienkowym (karta w rozmowie, Pulpit, widok sesji). */
  zgodaOkno(id: string, numer: number, opcja: { id: string; nazwa: string; rodzaj: string } | null) {
    const r = rozmowa(id);
    if (!r) return;
    api.acpZgoda(id, numer, opcja?.id ?? null).catch(() => {});
    r.odpowiedziano(numer, opcja);
  }

  /** Ta sama rozmowa w drugim widoku: okno (ACP) <-> terminal. Działa dla agentów, które wznawiają rozmowę po
   *  identyfikatorze (Claude Code: `--resume` w terminalu, session/load w oknie). */
  czyMozePrzelaczyc(id: string) {
    const s = this.sesja(id);
    const p = this.profilSesji(id);
    if (!s || s.ssh || !p || !s.sesjaAgenta) return false;
    return s.okno ? p.dostepny && p.wznawia : p.okno_dostepne;
  }

  async przelaczWidok(id: string) {
    const s = this.sesja(id);
    if (!s || !this.czyMozePrzelaczyc(id)) return;
    // stary proces kończymy po cichu - jego „koniec” nie może oznaczyć nowej sesji jako zakończonej
    if (!s.okno) this.pomijajKoniec.add(id);
    await api.zamknij(id).catch(() => {});
    usunRozmowe(id);
    usunTerminal(id);
    if (this.szukanie === id) this.szukanie = null;
    s.okno = !s.okno;
    s.zakonczona = false;
    s.stan = "bezczynna";
    if (s.okno) await this.uruchomOkno(id);
    else {
      this.terminalSesji(id);
      await this.uruchom(id, { klucz: "", wznow: true });
    }
  }

  /** Odpowiedzi na pytania agenta (formularz): treść albo null = pominięte. */
  pytaniaOkno(id: string, numer: number, tresc: Record<string, unknown> | null, podsumowanie: string) {
    const r = rozmowa(id);
    if (!r) return;
    api.acpPytania(id, numer, tresc ? { action: "accept", content: tresc } : { action: "decline" }).catch(() => {});
    r.odpowiedzianoPytania(numer, tresc ? podsumowanie : null);
  }

  /** Terminal sesji (tworzony raz). Musi istnieć, zanim panel z tą sesją się narysuje - panel go tylko wpina. */
  private terminalSesji(id: string) {
    return terminal(id) ?? utworzTerminal(id, {
      naDane: (dane) => api.pisz(id, dane).catch(() => {}),
      naRozmiar: (k, r) => api.zmienRozmiar(id, k, r).catch(() => {}),
      naFokus: () => this.aktywuj(id),
      czyNasz: czySkrotProgramu,
      naPlik: (sciezka) => this.otworzPlikZTerminala(id, sciezka),
      naMenu: (e) => this.pokazMenuTerminala(e, id),
    });
  }

  /** Menu pod prawym klikiem w terminalu (sesji albo dolnej powłoki). */
  pokazMenuTerminala(e: MouseEvent, id: string) {
    this.menuTerminala = { x: Math.min(e.clientX, window.innerWidth - 230), y: Math.min(e.clientY, window.innerHeight - 170), id };
  }

  /** Klik w ścieżkę na ekranie sesji: istniejący plik (względem katalogu projektu) otwiera się w podglądzie
   *  SwarmDecka. SSH - pliki są na serwerze, nic nie robimy. */
  async otworzPlikZTerminala(id: string, sciezka: string, linia: number | null = null) {
    const s = this.sesja(id);
    if (!s || s.ssh) return;
    // „src/a.rs:42” albo „src/a.rs:42:7” (kompilatory, agenci) - plik w tej linii
    const zLinia = sciezka.match(/^(.*?):(\d+)(?::\d+)?$/);
    if (zLinia && !linia) [sciezka, linia] = [zLinia[1], Number(zLinia[2])];
    const pelna = wKatalogu(s.katalog, sciezka);
    // tylko istniejący plik - katalog (np. „src/lib”) albo słowo, które tylko wygląda na plik, nic nie robi
    if (await api.czyPlik(pelna).catch(() => false)) this.otworzPlik(pelna, linia);
  }

  /** Stan do zapisania - zestawy i sesje (procesy nie przeżyją zamknięcia, ale ich opis tak). */
  doZapisu(): string {
    const stan: ZapisanyStan = {
      wersja: 1,
      zestawId: this.zestawId,
      zestawy: this.zestawy,
      sesje: this.sesje.map(({ id, nazwa, kolor, profil, katalog, zestaw, model, adresCzatu, sesjaAgenta, dostep, ssh, okno, nazwaAuto, tytulRozmowy }) =>
        ({ id, nazwa, kolor, profil, katalog, zestaw, model, adresCzatu, sesjaAgenta, dostep, ssh, okno, nazwaAuto, tytulRozmowy })),
    };
    return JSON.stringify(stan);
  }

  /** Odtwarza zestawy i sesje z poprzedniego uruchomienia i startuje ich procesy (agenci wznawiają rozmowy). */
  async przywroc(json: string, klucze: Record<string, string>) {
    let stan: ZapisanyStan;
    try {
      stan = JSON.parse(json);
    } catch {
      return;
    }
    if (stan?.wersja !== 1 || !stan.zestawy?.length) return;
    const znane = new Set(this.profile.map((p) => p.id));
    const sesje = stan.sesje.filter((s) => znane.has(s.profil));
    const ids = new Set(sesje.map((s) => s.id));
    for (const s of sesje) if (!s.okno) this.terminalSesji(s.id);
    this.zestawy = stan.zestawy.map((z) => ({
      ...z,
      panele: z.panele.map((p) => (p && ids.has(p) ? p : null)),
      przypiete: z.przypiete.filter((p) => ids.has(p)),
    }));
    this.zestawId = this.zestaw(stan.zestawId) ? stan.zestawId : this.zestawy[0].id;
    this.sesje = sesje.map((s) => ({ ...s, stan: "bezczynna", odKiedy: Date.now(), zakonczona: false }));
    // sesje zapisane w tle przy za małym układzie - teraz każdy zestaw pokazuje tyle paneli, ile ma sesji (max 4)
    for (const z of this.zestawy) this.dopasujUklad(z.id);
    for (const s of sesje) {
      await this.uruchom(s.id, { klucz: (s.adresCzatu && klucze[s.adresCzatu]) || "", wznow: !!s.sesjaAgenta });
    }
  }

  /** Polecenie logowania agenta w terminalu (dla „Zaloguj” w oknie) - null, gdy nie znamy. */
  polecenieLogowania(id: string): string | null {
    const p = this.sesja(id)?.profil;
    return p === "claude" ? "claude /login" : p === "codex" ? "codex login" : p === "gemini" ? "gemini"
      : p === "udawany" ? "echo udawane logowanie" : null;
  }

  /** „Zaloguj” w oknie: terminal pod panelem (powłoka w katalogu projektu) z poleceniem logowania agenta. Terminal
   *  wyższy niż zwykle (logowanie pokazuje link i kod), a po udanym logowaniu pasek i terminal znikają same. */
  async zalogujAgenta(id: string) {
    const polecenie = this.polecenieLogowania(id);
    if (!polecenie) return;
    const tid = idTerminalaDolnego(id);
    const byl = !!terminal(tid);
    this.dolnyLogowanie[id] = true;
    if (!this.terminalDolny[id]) await this.przelaczTerminalDolny(id);
    // świeża powłoka potrzebuje chwili na monit
    setTimeout(() => api.pisz(tid, polecenie + "\r").catch(() => {}), byl ? 0 : 700);
    // agent sam nie zauważy logowania w innym procesie (sprawdza przy starcie i przy wiadomości) - pytamy co 3 s,
    // najwyżej 10 min; nakładka Claude odpowiada od razu starym stanem, a nowy wysyła potem auth/status_update
    if (!byl) this.terminalLogowania.add(id);
    clearInterval(this.czasomierzeLogowania[id]);
    // agent nie wystartował bez logowania - nie ma kogo pytać; po zalogowaniu użytkownik uruchamia sesję ponownie
    if (this.sesja(id)?.zakonczona) return void this.logowaniePrzyStarcie.add(id);
    const od = Date.now();
    this.czasomierzeLogowania[id] = window.setInterval(() => {
      const stan = rozmowa(id)?.konto?.stan;
      if (!this.sesja(id) || stan !== "unauthenticated" || Date.now() - od > 600_000) {
        clearInterval(this.czasomierzeLogowania[id]);
        delete this.czasomierzeLogowania[id];
        if (stan === "authenticated" && this.sesja(id)) this.poZalogowaniu(id);
        return;
      }
      api.acpLogowanie(id).catch(() => {});
    }, 3000);
  }

  /** Zalogowano: terminal otwarty przez „Zaloguj” zamykamy (w środku zostałby agent), wcześniejszy tylko chowamy. */
  private poZalogowaniu(id: string) {
    delete this.dolnyLogowanie[id];
    const nasz = this.terminalLogowania.delete(id);
    if (!this.terminalDolny[id]) return;
    if (!nasz) return void this.przelaczTerminalDolny(id);
    const tid = idTerminalaDolnego(id);
    api.zamknij(tid).catch(() => {});
    usunTerminal(tid);
    delete this.terminalDolny[id];
  }

  /** Tytuł rozmowy od agenta: w dymku nagłówka; sesja z nazwą nadaną automatycznie - „projekt · tytuł”. */
  tytulRozmowy(id: string, tytul: string) {
    const s = this.sesja(id);
    const t = tytul.trim();
    if (!s || !t) return;
    s.tytulRozmowy = t;
    if (s.nazwaAuto) {
      const projekt = s.katalog.replace(/[\\/]+$/, "").split(/[\\/]/).pop();
      s.nazwa = projekt ? `${projekt} · ${t}` : t;
    }
  }

  /** `cicho` - bez powiadomienia (np. tura, którą agent zaczął sam i nic nie napisał) */
  ustawStan(id: string, stan: StanSesji, cicho = false) {
    const s = this.sesja(id);
    if (!s || s.zakonczona || s.stan === stan) return;
    const poprzedni = s.stan;
    s.stan = stan;
    s.odKiedy = Date.now();
    if (!cicho && (stan === "czeka" || (stan === "gotowe" && poprzedni === "pracuje"))) {
      const agent = s.model ?? t(this.profilSesji(id)?.nazwa ?? s.profil);
      const kontekst = { zestaw: this.zestaw(s.zestaw)?.nazwa ?? "", agent: s.ssh ? `${agent} · ${s.ssh.adres}` : agent };
      powiadom(s, kontekst, this.widoczna(id));
    }
    if (stan === "gotowe" && poprzedni === "pracuje") this.poTurze?.();
  }

  pokazMenuSesji(e: MouseEvent, id: string) {
    e.preventDefault();
    e.stopPropagation();
    this.menuSesji = { x: Math.min(e.clientX, window.innerWidth - 240), y: Math.min(e.clientY, window.innerHeight - 200), id };
  }

  /** Zmiany sesji z okna edycji. Nazwa, kolor, zestaw, dostęp - od razu; model czatu - ponowne uruchomienie. */
  zmienSesje(id: string, z: { nazwa: string; kolor: string; zestaw: string; dostep?: Przelaczniki; model?: string }) {
    const s = this.sesja(id);
    if (!s) return;
    if (z.nazwa.trim() && z.nazwa.trim() !== s.nazwa) s.nazwaAuto = false;
    s.nazwa = z.nazwa.trim() || s.nazwa;
    s.kolor = z.kolor;
    if (z.zestaw !== s.zestaw) this.przeniesDoZestawu(id, z.zestaw.startsWith("+") ? this.dodajZestaw(z.zestaw.slice(1)) : z.zestaw);
    if (z.dostep && s.dostep) {
      s.dostep = { ...z.dostep };
      api.ustawDostep(id, { ...s.dostep }).catch(() => {});
    }
    if (z.model && z.model !== s.model) {
      s.model = z.model;
      if (s.zakonczona) this.uruchomPonownie(id);
      else {
        this.restartPo.add(id);
        api.zamknij(id).catch(() => {});
      }
    }
  }

  /** Zamienia miejscami dwa panele bieżącego zestawu (przeciąganie nagłówka, „Przesuń w lewo / prawo”). Pinezka
   *  idzie razem z sesją - to ręczna zmiana użytkownika, nie automatyczna. */
  zamienPanele(i: number, j: number) {
    const z = this.z;
    const n = uklad(z).n;
    if (i === j || i < 0 || j < 0 || i >= n || j >= n) return;
    const p = [...z.panele];
    [p[i], p[j]] = [p[j], p[i]];
    z.panele = p;
  }

  /** Miejsce sesji na panelu bieżącego zestawu (-1 = nie ma jej na panelu). */
  miejscePanelu(id: string) {
    return this.z.panele.slice(0, uklad(this.z).n).indexOf(id);
  }

  /** Liczba paneli w bieżącym układzie. */
  get liczbaPaneli() {
    return uklad(this.z).n;
  }

  /** Przenosi sesję do innego zestawu: znika z paneli starego (działa dalej), w nowym czeka na liście. */
  przeniesDoZestawu(id: string, zid: string) {
    const s = this.sesja(id);
    if (!s || !this.zestaw(zid)) return;
    const stary = this.zestaw(s.zestaw);
    if (stary) {
      stary.panele = stary.panele.map((p) => (p === id ? null : p));
      stary.przypiete = stary.przypiete.filter((p) => p !== id);
    }
    s.zestaw = zid;
    this.dopasujUklad(zid);
  }

  zakonczona(id: string, kod: number | null) {
    if (this.pomijajKoniec.delete(id)) return;
    // zamknięta na życzenie z nowymi ustawieniami (okno edycji) - start od razu
    if (this.restartPo.delete(id)) {
      const s = this.sesja(id);
      if (s) {
        s.zakonczona = true;
        this.uruchomPonownie(id);
      }
      return;
    }
    // dolny terminal: powłoka zakończona (exit / Ctrl+D) - chowamy go, następne „Terminal” uruchomi nową
    if (id.endsWith(PRZYROSTEK_DOLNEGO)) {
      usunTerminal(id);
      delete this.terminalDolny[id.slice(0, -PRZYROSTEK_DOLNEGO.length)];
      delete this.dolnyLogowanie[id.slice(0, -PRZYROSTEK_DOLNEGO.length)];
      return;
    }
    const s = this.sesja(id);
    if (!s || s.zakonczona) return;
    // Wznowienie rozmowy nie wyszło (proces od razu się zakończył, np. rozmowy nie było, bo nic w niej nie
    // napisano) - start od nowa z tym samym identyfikatorem rozmowy.
    const wznowiona = this.wznowione.get(id);
    this.wznowione.delete(id);
    if (wznowiona && Date.now() - wznowiona < 8000 && kod !== 0) {
      terminal(id)?.term.write(`\r\n\x1b[90m${t("[nie udało się wznowić rozmowy - nowa rozmowa]")}\x1b[0m\r\n`);
      this.uruchom(id, { klucz: "", wznow: false });
      return;
    }
    // powłoka (lokalna albo na serwerze przez SSH): „exit” / Ctrl+D = koniec pracy - sesja zamyka się razem z nią.
    // Zostaje z komunikatem: zerwane połączenie / błąd ssh (kod 255), proces zabity (brak kodu) i koniec zaraz po
    // starcie (np. zła powłoka) - żeby było widać, co się stało.
    const powloka = s.profil === "powloka" || (s.profil === "ssh" && !s.ssh?.agent && !s.ssh?.polecenie);
    const dzialala = Date.now() - (this.startProcesu.get(id) ?? Date.now()) > 5000;
    if (powloka && dzialala && kod !== null && !(s.profil === "ssh" && kod === 255)) {
      this.usun(id);
      return;
    }
    s.zakonczona = true;
    s.stan = "bezczynna";
    s.odKiedy = Date.now();
    const opis = kod !== null ? t("[proces zakończony, kod {kod}]", { kod }) : t("[proces zakończony]");
    terminal(id)?.term.write(`\r\n\x1b[90m${opis}\x1b[0m\r\n`);
  }

  // --- szablony zestawów ---
  async wczytajSzablony() {
    const json = await api.wczytajSzablony().catch(() => null);
    try {
      const lista = json ? JSON.parse(json) : null;
      this.szablony = Array.isArray(lista) ? lista : szablonyStartowe();
    } catch {
      this.szablony = szablonyStartowe();
    }
  }

  zapiszSzablony() {
    api.zapiszSzablony(JSON.stringify(this.szablony)).catch(() => {});
  }

  /** Wszystkie sesje szablonu po kolei (szablon obszaru - ze wszystkich zestawów) - kolorowe paski w listach. */
  sesjeSzablonu(sz: Szablon): SesjaSzablonu[] {
    return sz.obszar ? sz.obszar.flatMap((z) => z.sesje) : sz.sesje;
  }

  /** „3 kolumny · Claude, Codex, terminal” - do menu i listy szablonów; obszar: „Zestawy: blog, sklep · 5 sesji”. */
  opisSzablonu(sz: Szablon) {
    if (sz.obszar) {
      return `${t("Zestawy")}: ${sz.obszar.map((z) => z.nazwa).join(", ")} · ${t("sesji: {n}", { n: this.sesjeSzablonu(sz).length })}`;
    }
    const u = UKLADY.find((x) => x.k === sz.uklad);
    return `${u ? t(u.opis).split(" - ")[0] : sz.uklad} · ${sz.sesje.map((s) => this.nazwaAgenta(s)).join(", ")}`;
  }

  /** Krótka nazwa agenta sesji: model (Ollama / LiteLLM), adres serwera (SSH) albo pierwsze słowo nazwy agenta. */
  nazwaAgenta(s: Pick<SesjaSzablonu, "profil" | "model" | "ssh">) {
    if (s.model) return s.model;
    if (s.ssh) return s.ssh.adres;
    const nazwa = this.profile.find((p) => p.id === s.profil)?.nazwa;
    return nazwa ? t(nazwa).split(" ")[0] : s.profil;
  }

  /** Sesje zestawu do szablonu: najpierw te z paneli (po kolei = miejsca), potem pozostałe; z nazwą i katalogiem
   *  (szablon jednego zestawu ich nie zapisuje, szablon obszaru tak). */
  sesjeZestawuDoSzablonu(zestawId: string): SesjaObszaru[] {
    const z = this.zestaw(zestawId);
    if (!z) return [];
    const naPanelach = z.panele.slice(0, uklad(z).n).filter((id): id is string => !!id);
    const kolejnosc = [...naPanelach, ...this.sesjeZestawu(z.id).map((s) => s.id).filter((id) => !naPanelach.includes(id))];
    return kolejnosc.map((id) => this.sesja(id)).filter((s): s is Sesja => !!s).map((s): SesjaObszaru => ({
      nazwa: s.nazwa, katalog: s.katalog,
      profil: s.profil, kolor: s.kolor, przypieta: z.przypiete.includes(s.id),
      model: s.model, adresCzatu: s.adresCzatu, dostep: s.dostep ? { ...s.dostep } : undefined,
      ssh: s.ssh ? { ...s.ssh } : undefined, okno: s.okno || undefined,
    }));
  }

  /** Zapisuje zestaw jako szablon: układ, pinezki i sesje (bez nazw i katalogu - ten wybiera się przy otwieraniu). */
  zapiszJakoSzablon(zestawId: string, nazwa: string) {
    const z = this.zestaw(zestawId);
    if (!z) return;
    const sesje = this.sesjeZestawuDoSzablonu(z.id).map(({ nazwa: _n, katalog: _k, ...reszta }): SesjaSzablonu => reszta);
    this.szablony = [...this.szablony, { id: noweId("sz"), nazwa: nazwa.trim() || z.nazwa, uklad: z.uklad, sesje }];
    this.zapiszSzablony();
  }

  /** Zestawy, które weszłyby do szablonu obszaru pracy (puste karty się pomija). */
  get obszarDoZapisu(): ZestawObszaru[] {
    return this.zestawy
      .map((z) => ({ nazwa: z.nazwa, uklad: z.uklad, sesje: this.sesjeZestawuDoSzablonu(z.id) }))
      .filter((z) => z.sesje.length);
  }

  /** „Zapisz wszystkie jako szablon…”: cały obszar pracy (karty, układy, pinezki, sesje z nazwami i katalogami). */
  zapiszObszarJakoSzablon(nazwa: string) {
    const obszar = this.obszarDoZapisu;
    if (!obszar.length) return;
    this.szablony = [...this.szablony, { id: noweId("sz"), nazwa: nazwa.trim() || t("Obszar pracy"), uklad: "", sesje: [], obszar }];
    this.zapiszSzablony();
  }

  /** Otwiera szablon obszaru pracy: każda karta jako nowy zestaw, sesje w zapisanych katalogach i pod swoimi nazwami.
   *  Pominięte: agent niezainstalowany, katalog, którego już nie ma (zwraca opisy pominiętych). */
  async otworzObszar(id: string) {
    const sz = this.szablony.find((x) => x.id === id);
    if (!sz?.obszar) return [];
    const zrodla = this.sesjeSzablonu(sz).some((s) => s.adresCzatu) ? await api.zrodla().catch(() => []) : [];
    const pominiete: string[] = [];
    let pierwszy: string | null = null;
    for (const zo of sz.obszar) {
      const zid = this.dodajZestaw(zo.nazwa);
      pierwszy ??= zid;
      const z = this.zestaw(zid)!;
      z.uklad = zo.uklad;
      const paneli = uklad(z).n;
      let miejsce = 0;
      for (const s of zo.sesje) {
        const profil = this.profile.find((p) => p.id === s.profil);
        if (!profil?.dostepny) {
          pominiete.push(`${s.nazwa} (${t("agent niezainstalowany")})`);
          continue;
        }
        if (!s.ssh && !(await api.czyKatalog(s.katalog).catch(() => false))) {
          pominiete.push(`${s.nazwa} (${t("brak katalogu")})`);
          continue;
        }
        const sid = await this.nowa({
          nazwa: s.nazwa, profil: s.profil, katalog: s.katalog, kolor: s.kolor, zestaw: zid, wTle: miejsce >= paneli,
          czat: s.adresCzatu ? { adres: s.adresCzatu, klucz: zrodla.find((x) => x.adres === s.adresCzatu)?.klucz ?? "", model: s.model ?? "" } : undefined,
          dostep: s.dostep ? { ...s.dostep } : undefined,
          ssh: s.ssh ? { ...s.ssh } : undefined,
          okno: !!s.okno && !!profil?.okno_dostepne,
        });
        miejsce++;
        if (s.przypieta && this.naPanelu(sid)) this.przypnij(sid);
      }
    }
    if (pierwszy) this.wybierzZestaw(pierwszy);
    if (pominiete.length) this.komunikat = t("Pominięte: {sesje}", { sesje: pominiete.join(", ") });
    return pominiete;
  }

  /** Otwiera szablon w katalogu projektu: nowy zestaw nazwany jak katalog, sesje na swoich miejscach. Agent
   *  niezainstalowany = sesja pominięta (zwraca nazwy pominiętych). */
  async otworzSzablon(id: string, katalog: string) {
    const sz = this.szablony.find((x) => x.id === id);
    if (!sz) return [];
    const nazwaKatalogu = katalog.replace(/[\\/]+$/, "").split(/[\\/]/).pop() || sz.nazwa;
    const zid = this.dodajZestaw(nazwaKatalogu);
    const z = this.zestaw(zid)!;
    z.uklad = sz.uklad;
    const paneli = uklad(z).n;
    const zrodla = sz.sesje.some((s) => s.adresCzatu) ? await api.zrodla().catch(() => []) : [];
    const pominiete: string[] = [];
    const uzyte: Record<string, number> = {};
    let miejsce = 0;
    for (const s of sz.sesje) {
      const profil = this.profile.find((p) => p.id === s.profil);
      if (!profil?.dostepny) {
        pominiete.push(profil ? t(profil.nazwa) : s.profil);
        continue;
      }
      // dwie sesje tego samego agenta: „blog · Claude”, „blog · Claude 2”
      const agent = this.nazwaAgenta(s);
      uzyte[agent] = (uzyte[agent] ?? 0) + 1;
      const nazwa = `${nazwaKatalogu} · ${agent}${uzyte[agent] > 1 ? ` ${uzyte[agent]}` : ""}`;
      const sid = await this.nowa({
        nazwa, profil: s.profil, katalog, kolor: s.kolor, zestaw: zid, wTle: miejsce >= paneli,
        czat: s.adresCzatu ? { adres: s.adresCzatu, klucz: zrodla.find((x) => x.adres === s.adresCzatu)?.klucz ?? "", model: s.model ?? "" } : undefined,
        dostep: s.dostep ? { ...s.dostep } : undefined,
        ssh: s.ssh ? { ...s.ssh } : undefined,
        okno: !!s.okno && !!profil?.okno_dostepne,
      });
      miejsce++;
      if (s.przypieta && this.naPanelu(sid)) this.przypnij(sid);
    }
    if (pominiete.length) this.komunikat = t("Pominięte (agent niezainstalowany): {agenci}", { agenci: pominiete.join(", ") });
    return pominiete;
  }

  /** Zakończona sesja (agent zamknięty, zerwane SSH) - start od nowa z tymi samymi ustawieniami; agent, który umie,
   *  wznawia swoją rozmowę. Stary ekran zostaje w historii terminala (przewijanie w górę). */
  async uruchomPonownie(id: string) {
    const s = this.sesja(id);
    if (!s?.zakonczona) return;
    const klucz = s.adresCzatu ? ((await api.zrodla().catch(() => [])).find((z) => z.adres === s.adresCzatu)?.klucz ?? "") : "";
    const w = terminal(id);
    if (w) w.term.write(`\x1b[90m${t("[uruchamiam ponownie]")}\x1b[0m` + "\r\n".repeat(w.term.rows) + "\x1b[H");
    s.odKiedy = Date.now();
    await this.uruchom(id, { klucz, wznow: !!s.sesjaAgenta });
    requestAnimationFrame(() => terminal(id)?.term.focus());
  }

  /** Lupa w nagłówku panelu / jednej sesji: otwiera pasek szukania w terminalu sesji, drugi klik zamyka. */
  przelaczSzukanie(id: string) {
    if (this.szukanie === id) {
      this.szukanie = null;
      koniecSzukania(id);
    } else this.szukanie = id;
  }

  /** Pokaż / schowaj dolny terminal sesji. Powłoka startuje przy pierwszym pokazaniu i działa dalej po schowaniu. */
  async przelaczTerminalDolny(id: string) {
    const s = this.sesja(id);
    if (!s) return;
    const pokaz = !this.terminalDolny[id];
    this.terminalDolny[id] = pokaz;
    if (!pokaz) delete this.dolnyLogowanie[id];
    const tid = idTerminalaDolnego(id);
    if (!pokaz || terminal(tid)) {
      if (pokaz) requestAnimationFrame(() => terminal(tid)?.term.focus());
      return;
    }
    const w = utworzTerminal(tid, {
      naDane: (dane) => api.pisz(tid, dane).catch(() => {}),
      naRozmiar: (k, r) => api.zmienRozmiar(tid, k, r).catch(() => {}),
      naFokus: () => {},
      czyNasz: czySkrotProgramu,
      naPlik: (sciezka) => this.otworzPlikZTerminala(id, sciezka),
      naMenu: (e) => this.pokazMenuTerminala(e, tid),
    });
    try {
      await api.uruchom({
        id: tid, profil: "powloka", argumenty: [], katalog: s.katalog, pomocniczy: true,
        kolumny: w.term.cols || KOLUMNY_STARTOWE, wiersze: w.term.rows || WIERSZE_STARTOWE,
        naWyjscie: (bajty) => w.term.write(bajty),
      });
      api.zmienRozmiar(tid, w.term.cols, w.term.rows).catch(() => {});
      requestAnimationFrame(() => w.term.focus());
    } catch (e) {
      w.term.write(`\x1b[31m${t("Nie udało się uruchomić sesji: {blad}", { blad: String(e) })}\x1b[0m\r\n`);
    }
  }

  /** Zamyka proces (jeśli działa) i usuwa sesję z programu. */
  usun(id: string) {
    api.zamknij(id).catch(() => {});
    usunTerminal(id);
    usunRozmowe(id);
    // jej dolny terminal też
    api.zamknij(idTerminalaDolnego(id)).catch(() => {});
    usunTerminal(idTerminalaDolnego(id));
    delete this.terminalDolny[id];
    this.sesje = this.sesje.filter((s) => s.id !== id);
    for (const z of this.zestawy) {
      z.panele = z.panele.map((p) => (p === id ? null : p));
      z.przypiete = z.przypiete.filter((p) => p !== id);
    }
    if (this.aktywna === id) this.aktywna = null;
    if (this.sesjaWidoku === id) {
      this.sesjaWidoku = null;
      this.widok = "pulpit";
    }
  }

  /** Ile agentów ma dostępną aktualizację (licznik na przycisku „Agenci”). */
  get aktualizacje() {
    return this.agenci.filter((a) => a.zainstalowany && nowszaWersja(a.wersja, this.najnowsze[a.id])).length;
  }

  async odswiezAgentow(zSiecia = false) {
    const [stan, najnowsze] = await Promise.all([
      api.agenciStan().catch(() => this.agenci),
      zSiecia || !Object.keys(this.najnowsze).length ? api.najnowszeWersje().catch(() => this.najnowsze) : Promise.resolve(this.najnowsze),
    ]);
    this.agenci = stan;
    this.najnowsze = najnowsze;
    this.profile = await api.profile().catch(() => this.profile);
  }

  /** Sprawdza, czy na GitHubie jest nowsze wydanie SwarmDecka niż uruchomione (tylko Windows i macOS - backend). */
  async sprawdzWydanie(biezaca: string) {
    const w = await api.najnowszeWydanie().catch(() => null);
    this.nowyProgram = w && nowszaWersja(biezaca, w.wersja) ? w : null;
  }

  pokazUstawienia(sekcja: SekcjaUstawien = this.sekcjaUstawien) {
    this.sekcjaUstawien = sekcja;
    this.widok = "ustawienia";
  }

  /** Plik w podglądzie; `linia` (od 1) - widok Kod przewinięty do tej linii. */
  otworzPlik(sciezka: string, linia: number | null = null) {
    this.podglad.sciezka = sciezka;
    this.podglad.linia = linia;
    this.podglad.otwarty = true;
  }

  /** Katalog projektu dla drzewa plików: sesji w widoku jednej sesji; w panelach aktywnej sesji, a gdy jej nie ma -
   *  pierwszej sesji zestawu. */
  get katalogDrzewa(): string | null {
    if (this.widok === "sesja") {
      const s = this.sesja(this.sesjaWidoku);
      return s && !s.ssh ? s.katalog : null;
    }
    // sesje SSH nie mają lokalnego projektu (pliki są na serwerze)
    const a = this.sesja(this.aktywna);
    if (a && a.zestaw === this.zestawId) return a.ssh ? null : a.katalog;
    return this.sesjeZestawu(this.zestawId).find((s) => !s.ssh)?.katalog ?? null;
  }

  /** Przełącznik dostępu lokalnego modelu (działa od następnego kroku modelu). */
  przelaczDostep(id: string, co: keyof Przelaczniki) {
    const s = this.sesja(id);
    if (!s?.dostep) return;
    s.dostep[co] = !s.dostep[co];
    api.ustawDostep(id, { ...s.dostep }).catch(() => {});
  }

  async odswiezZmienionePliki() {
    const lista = await api.zmienionePliki().catch(() => [] as ZmienionyPlik[]);
    this.zmienionePliki = Object.fromEntries(lista.map((p) => [p.sciezka, p]));
  }

  async odswiezPodsumowania() {
    const lista = await api.podsumowanie().catch(() => [] as Podsumowanie[]);
    const okna = this.sesje.filter((s) => s.okno).map((s) => this.podsumowanieOkna(s.id)).filter((p): p is Podsumowanie => !!p);
    this.podsumowania = Object.fromEntries([...lista, ...okna].map((p) => [p.id, p]));
  }

  /** Podsumowanie sesji z panelu okienkowego (Pulpit, powiadomienia) - z rozmowy, nie z ekranu terminala. */
  podsumowanieOkna(id: string): Podsumowanie | undefined {
    const r = rozmowa(id);
    if (!r) return undefined;
    return { ...(this.podsumowania[id] ?? {}), id, ...r.podsumowanie() } as Podsumowanie;
  }
}



/** Powiadomienie na pulpicie systemu, gdy sesja zaczyna czekać albo kończy pracę - chyba że użytkownik
 *  właśnie na nią patrzy (okno aktywne i sesja na ekranie). Tytuł mówi, co się stało; treść - czego dotyczy prośba
 *  (opis z hooka, po polsku) albo ostatnie zadanie, a pod spodem zestaw i agent (żeby było wiadomo, skąd to). */
async function powiadom(s: Sesja, kontekst: { zestaw: string; agent: string }, widoczna: boolean) {
  if (widoczna && document.hasFocus()) return;
  try {
    // świeży obraz ekranu (podsumowania odświeżają się co 1,5 s - pytanie mogło jeszcze do nich nie trafić)
    const p = s.okno ? deck.podsumowanieOkna(s.id) : (await api.podsumowanie().catch(() => [])).find((x) => x.id === s.id);
    const czeka = s.stan === "czeka";
    const glowna = czeka
      ? // tylko nasz opis po polsku (hook: „Polecenie: npm test”) - nie tekst z ekranu agenta, ten bywa po angielsku
        p?.komunikat || t("Sesja czeka na Twoją odpowiedź.")
      : p?.polecenie ? t("Zadanie: {zadanie}", { zadanie: p.polecenie }) : t("Sesja skończyła pracę.");
    // klik w powiadomienie (Linux) = okno na wierzch i ta sesja w widoku jednej sesji (zdarzenie „otworz-sesje”)
    await api.powiadom(
      s.id,
      czeka ? t("{nazwa} czeka na odpowiedź", { nazwa: s.nazwa }) : t("{nazwa} skończyła pracę", { nazwa: s.nazwa }),
      `${glowna}\n${kontekst.zestaw} · ${kontekst.agent}`,
    );
  } catch {
    /* brak usługi powiadomień - trudno */
  }
}

/** Skróty, które obsługuje program, a nie terminal. */
export function czySkrotProgramu(e: KeyboardEvent) {
  if (!e.ctrlKey || e.altKey) return false;
  if (e.key === "Tab") return true;
  if (!e.shiftKey && /^[1-9]$/.test(e.key)) return true; // Ctrl+1..9 - zestawy
  return e.shiftKey && ["n", "d", "f", "k"].includes(e.key.toLowerCase());
}

export const deck = new Deck();
