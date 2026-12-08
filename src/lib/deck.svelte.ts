// Stan programu: zestawy, sesje, układy paneli, pinezki, widoki. Zasada: panele NIGDY nie zmieniają się same -
// tylko po kliknięciu użytkownika (inaczej znowu myliłby okna).
import { isPermissionGranted, requestPermission, sendNotification } from "@tauri-apps/plugin-notification";
import { api, type Podsumowanie, type ProfilAgenta, type StanSesji, type UstawieniaCzatu } from "./api";
import { KOLUMNY_STARTOWE, WIERSZE_STARTOWE, terminal, usunTerminal, utworzTerminal } from "./terminale";

export interface Sesja {
  id: string;
  nazwa: string;
  kolor: string;
  profil: string;
  katalog: string;
  zestaw: string;
  /** Model czatu (Ollama / LiteLLM) - widać go w nagłówku panelu. */
  model?: string;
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
  pelny: string | null;
}

export type Widok = "panele" | "pulpit" | "sesja";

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
}

let licznikId = 0;
const noweId = (p: string) => `${p}${Date.now().toString(36)}${++licznikId}`;

function nowyZestaw(nazwa: string, kolor: string): Zestaw {
  return { id: noweId("z"), nazwa, kolor, uklad: "2", panele: Array(MAKS_PANELI).fill(null), przypiete: [], pelny: null };
}

function uklad(z: Zestaw) {
  return UKLADY.find((u) => u.k === z.uklad) ?? UKLADY[1];
}

/** „czeka 2 min”, „pracuje od 4 min”, „skończyła 6 min temu”. */
export function opisCzasu(s: Sesja, teraz: number) {
  const sek = Math.max(0, Math.round((teraz - s.odKiedy) / 1000));
  const t = sek < 60 ? `${sek} s` : sek < 3600 ? `${Math.round(sek / 60)} min` : `${Math.floor(sek / 3600)} h ${Math.round((sek % 3600) / 60)} min`;
  if (s.zakonczona) return `zakończona ${t} temu`;
  switch (s.stan) {
    case "czeka": return `czeka ${t}`;
    case "pracuje": return `pracuje od ${t}`;
    case "gotowe": return `skończyła ${t} temu`;
    default: return `bezczynna od ${t}`;
  }
}

class Deck {
  sesje = $state<Sesja[]>([]);
  zestawy = $state<Zestaw[]>([nowyZestaw("Zestaw 1", KOLORY_SESJI[4])]);
  zestawId = $state("");
  widok = $state<Widok>("panele");
  /** Sesja otwarta w widoku „jedna sesja”. */
  sesjaWidoku = $state<string | null>(null);
  aktywna = $state<string | null>(null);
  komunikat = $state("");
  oknoNowej = $state(false);
  profile = $state<ProfilAgenta[]>([]);
  /** Z backendu co chwilę: ostatnie linie ekranu, ostatnie polecenie, gałąź git. */
  podsumowania = $state<Record<string, Podsumowanie>>({});
  private uzycie: Record<string, number> = {};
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
    this.zestawId = id;
    this.widok = "panele";
    this.komunikat = "";
  }
  dodajZestaw(nazwa?: string) {
    const zajete = new Set(this.zestawy.map((x) => x.kolor));
    const kolor = KOLORY_SESJI.find((k) => !zajete.has(k)) ?? KOLORY_SESJI[this.zestawy.length % KOLORY_SESJI.length];
    const z = nowyZestaw(nazwa || `Zestaw ${this.zestawy.length + 1}`, kolor);
    this.zestawy.push(z);
    this.wybierzZestaw(z.id);
    return z.id;
  }
  zmienNazweZestawu(id: string, nazwa: string) {
    const z = this.zestaw(id);
    if (z && nazwa.trim()) z.nazwa = nazwa.trim();
  }
  /** Usuwa pusty zestaw (z sesjami - nie, żeby nic nie zginęło przypadkiem). */
  usunZestaw(id: string) {
    if (this.sesjeZestawu(id).length || this.zestawy.length < 2) return;
    this.zestawy = this.zestawy.filter((x) => x.id !== id);
    if (this.zestawId === id) this.zestawId = this.zestawy[0].id;
  }

  // --- panele bieżącego zestawu ---
  get ukladBiezacy() {
    return uklad(this.z);
  }
  /** Miejsca widoczne w tym układzie (null = pusty panel). */
  get widoczne(): (string | null)[] {
    return this.z.pelny ? [this.z.pelny] : this.z.panele.slice(0, this.ukladBiezacy.n);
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
  profilSesji(id: string) {
    return this.profile.find((p) => p.id === this.sesja(id)?.profil);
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
    if (this.sesja(id)?.stan === "gotowe") api.widziana(id).catch(() => {});
  }

  wybierzUklad(k: string) {
    this.z.uklad = k;
    this.z.pelny = null;
  }

  /** Klik w sesję: przechodzi do jej zestawu; jest na panelu - aktywuj; nie ma - wchodzi w pusty
   *  albo najdawniej używany nieprzypięty panel. */
  otworz(id: string) {
    const s = this.sesja(id);
    if (!s) return;
    this.zestawId = s.zestaw;
    this.widok = "panele";
    const z = this.z;
    z.pelny = null;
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
        this.komunikat = "Wszystkie panele są przypięte - odepnij któryś albo wybierz układ z większą liczbą paneli.";
        return;
      }
      miejsce = wolne.reduce((a, b) => ((this.uzycie[z.panele[a]!] ?? 0) <= (this.uzycie[z.panele[b]!] ?? 0) ? a : b));
      const stara = this.sesja(z.panele[miejsce]);
      if (stara) this.komunikat = `„${s.nazwa}” zastąpiła w panelu „${stara.nazwa}” - ta dalej działa w tle.`;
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
    this.sesjaWidoku = id;
    this.widok = "sesja";
    this.aktywuj(id);
    requestAnimationFrame(() => terminal(id)?.term.focus());
  }

  pokazPulpit() {
    this.widok = "pulpit";
  }

  przypnij(id: string) {
    const z = this.zestaw(this.sesja(id)?.zestaw ?? "") ?? this.z;
    z.przypiete = z.przypiete.includes(id) ? z.przypiete.filter((x) => x !== id) : [...z.przypiete, id];
  }

  maksymalizuj(id: string) {
    this.z.pelny = this.z.pelny ? null : id;
    this.aktywuj(id);
    requestAnimationFrame(() => terminal(id)?.term.focus());
  }

  /** Ctrl+Tab: następna czekająca sesja (po kolei, od aktywnej). */
  nastepnaCzekajaca() {
    const cz = this.czekajace;
    if (!cz.length) {
      this.komunikat = "Żadna sesja nie czeka.";
      return;
    }
    const i = cz.findIndex((s) => s.id === this.aktywna);
    const id = cz[(i + 1) % cz.length].id;
    if (this.widok === "sesja") this.pokazSesje(id);
    else this.otworz(id);
  }

  /** Zezwól / Odrzuć z Pulpitu albo widoku sesji - klawisze z profilu agenta. */
  odpowiedz(id: string, zgoda: boolean) {
    const p = this.profilSesji(id);
    const klawisze = zgoda ? p?.zgoda : p?.odmowa;
    if (klawisze) api.pisz(id, klawisze).catch(() => {});
  }

  async nowa(d: NowaSesja) {
    let zestaw = d.zestaw ?? this.zestawId;
    if (zestaw.startsWith("+")) zestaw = this.dodajZestaw(zestaw.slice(1));
    const id = noweId("s");
    this.sesje.push({
      id, nazwa: d.nazwa, kolor: d.kolor, profil: d.profil, katalog: d.katalog, zestaw, model: d.czat?.model,
      stan: "bezczynna", odKiedy: Date.now(), zakonczona: false,
    });
    const w = utworzTerminal(id, {
      naDane: (dane) => api.pisz(id, dane).catch(() => {}),
      naRozmiar: (k, r) => api.zmienRozmiar(id, k, r).catch(() => {}),
      naFokus: () => this.aktywuj(id),
      czyNasz: czySkrotProgramu,
    });
    this.otworz(id);
    try {
      await api.uruchom({
        id, profil: d.profil, argumenty: d.argumenty ?? [], katalog: d.katalog,
        kolumny: w.term.cols || KOLUMNY_STARTOWE, wiersze: w.term.rows || WIERSZE_STARTOWE, czat: d.czat,
        naWyjscie: (bajty) => w.term.write(bajty),
      });
      // Panel mógł zmienić rozmiar terminala, zanim proces wystartował.
      api.zmienRozmiar(id, w.term.cols, w.term.rows).catch(() => {});
    } catch (e) {
      w.term.write(`\x1b[31mNie udało się uruchomić sesji: ${e}\x1b[0m\r\n`);
      this.zakonczona(id, null);
    }
    return id;
  }

  ustawStan(id: string, stan: StanSesji) {
    const s = this.sesja(id);
    if (!s || s.zakonczona || s.stan === stan) return;
    const poprzedni = s.stan;
    s.stan = stan;
    s.odKiedy = Date.now();
    if (stan === "czeka" || (stan === "gotowe" && poprzedni === "pracuje")) powiadom(s, this.podsumowania[id]?.linie, this.widoczna(id));
  }

  zakonczona(id: string, kod: number | null) {
    const s = this.sesja(id);
    if (!s || s.zakonczona) return;
    s.zakonczona = true;
    s.stan = "bezczynna";
    s.odKiedy = Date.now();
    terminal(id)?.term.write(`\r\n\x1b[90m[proces zakończony${kod !== null ? `, kod ${kod}` : ""}]\x1b[0m\r\n`);
  }

  /** Zamyka proces (jeśli działa) i usuwa sesję z programu. */
  usun(id: string) {
    api.zamknij(id).catch(() => {});
    usunTerminal(id);
    this.sesje = this.sesje.filter((s) => s.id !== id);
    for (const z of this.zestawy) {
      z.panele = z.panele.map((p) => (p === id ? null : p));
      z.przypiete = z.przypiete.filter((p) => p !== id);
      if (z.pelny === id) z.pelny = null;
    }
    if (this.aktywna === id) this.aktywna = null;
    if (this.sesjaWidoku === id) {
      this.sesjaWidoku = null;
      this.widok = "pulpit";
    }
  }

  async odswiezPodsumowania() {
    const lista = await api.podsumowanie().catch(() => [] as Podsumowanie[]);
    this.podsumowania = Object.fromEntries(lista.map((p) => [p.id, p]));
  }
}

/** Pytanie agenta z dolnych linii ekranu: ostatnia linia ze znakiem zapytania i linia nad nią
 *  (np. „Chcę uruchomić: npm test · Do you want to proceed?”). */
export function pytanieAgenta(linie: string[] | undefined) {
  const l = (linie ?? []).map((x) => x.trim()).filter(Boolean);
  let i = l.length - 1;
  while (i >= 0 && !l[i].includes("?")) i--;
  if (i < 0) return l.slice(-2).join(" · ");
  return (i > 0 ? [l[i - 1], l[i]] : [l[i]]).join(" · ");
}

/** Powiadomienie na pulpicie systemu, gdy sesja zaczyna czekać albo kończy pracę - chyba że użytkownik
 *  właśnie na nią patrzy (okno aktywne i sesja na ekranie). */
async function powiadom(s: Sesja, linie: string[] | undefined, widoczna: boolean) {
  if (widoczna && document.hasFocus()) return;
  try {
    let zgoda = await isPermissionGranted();
    if (!zgoda) zgoda = (await requestPermission()) === "granted";
    if (!zgoda) return;
    const ostatnia = s.stan === "czeka" ? pytanieAgenta(linie) : (linie ?? []).filter((l) => l.trim()).slice(-2).join(" · ");
    sendNotification({
      title: s.stan === "czeka" ? `${s.nazwa} czeka` : `${s.nazwa} - gotowe`,
      body: ostatnia || (s.stan === "czeka" ? "Sesja czeka na Twoją odpowiedź." : "Sesja skończyła pracę."),
    });
  } catch {
    /* brak usługi powiadomień - trudno */
  }
}

/** Skróty, które obsługuje program, a nie terminal. */
export function czySkrotProgramu(e: KeyboardEvent) {
  if (!e.ctrlKey || e.altKey) return false;
  if (e.key === "Tab") return true;
  if (!e.shiftKey && /^[1-9]$/.test(e.key)) return true; // Ctrl+1..9 - zestawy
  return e.shiftKey && ["m", "n", "d"].includes(e.key.toLowerCase());
}

export const deck = new Deck();
