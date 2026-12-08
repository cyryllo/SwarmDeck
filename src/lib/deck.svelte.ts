// Stan programu: sesje, układ paneli, pinezki. Zasada: panele NIGDY nie zmieniają się same -
// tylko po kliknięciu użytkownika (inaczej znowu myliłby okna).
import { api, type StanSesji, type UstawieniaCzatu } from "./api";
import { KOLUMNY_STARTOWE, WIERSZE_STARTOWE, terminal, usunTerminal, utworzTerminal } from "./terminale";

export interface Sesja {
  id: string;
  nazwa: string;
  kolor: string;
  profil: string;
  katalog: string;
  /** Model czatu (Ollama / LiteLLM) - widać go w nagłówku panelu. */
  model?: string;
  stan: StanSesji;
  zakonczona: boolean;
}

export const KOLORY_SESJI = ["#c792ea", "#4fd1c5", "#fb7185", "#facc15", "#60a5fa", "#f6a35b", "#e879a8", "#a3e635", "#8fb8ff"];

export const KOLORY_STANU: Record<StanSesji, string> = {
  pracuje: "#3daee9",
  czeka: "#f0b453",
  gotowe: "#5fd38d",
  bezczynna: "#6b737d",
};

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
  argumenty?: string[];
  czat?: UstawieniaCzatu;
}

class Deck {
  sesje = $state<Sesja[]>([]);
  uklad = $state("2");
  /** Która sesja na którym panelu (miejsca 0..3; widać tyle, ile ma układ). */
  panele = $state<(string | null)[]>(Array(MAKS_PANELI).fill(null));
  przypiete = $state<string[]>([]);
  aktywna = $state<string | null>(null);
  pelny = $state<string | null>(null);
  komunikat = $state("");
  oknoNowej = $state(false);
  private uzycie: Record<string, number> = {};
  private tik = 0;
  private licznik = 0;

  get ukladBiezacy() {
    return UKLADY.find((u) => u.k === this.uklad) ?? UKLADY[1];
  }
  /** Miejsca widoczne w tym układzie (null = pusty panel). */
  get widoczne(): (string | null)[] {
    return this.pelny ? [this.pelny] : this.panele.slice(0, this.ukladBiezacy.n);
  }
  sesja(id: string | null) {
    return this.sesje.find((s) => s.id === id);
  }
  naPanelu(id: string) {
    return this.panele.slice(0, this.ukladBiezacy.n).includes(id);
  }
  get czekajace() {
    return this.sesje.filter((s) => s.stan === "czeka");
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
    this.uklad = k;
    this.pelny = null;
  }

  /** Klik w sesję: jest na panelu - aktywuj; nie ma - wchodzi w pusty albo najdawniej używany nieprzypięty panel. */
  otworz(id: string) {
    this.pelny = null;
    if (this.naPanelu(id)) {
      this.aktywuj(id);
      terminal(id)?.term.focus();
      return;
    }
    const n = this.ukladBiezacy.n;
    let miejsce = this.panele.slice(0, n).findIndex((p) => p === null);
    if (miejsce < 0) {
      const wolne = [...Array(n).keys()].filter((i) => !this.przypiete.includes(this.panele[i]!));
      if (!wolne.length) {
        this.komunikat = "Wszystkie panele są przypięte - odepnij któryś albo wybierz układ z większą liczbą paneli.";
        return;
      }
      miejsce = wolne.reduce((a, b) => ((this.uzycie[this.panele[a]!] ?? 0) <= (this.uzycie[this.panele[b]!] ?? 0) ? a : b));
      const stara = this.sesja(this.panele[miejsce]);
      if (stara) this.komunikat = `„${this.sesja(id)?.nazwa}” zastąpiła w panelu „${stara.nazwa}” - ta dalej działa w tle.`;
    }
    // Sesja mogła stać na niewidocznym miejscu (przy mniejszym układzie) - zdejmij ją stamtąd.
    const p = this.panele.map((x) => (x === id ? null : x));
    p[miejsce] = id;
    this.panele = p;
    this.aktywuj(id);
    requestAnimationFrame(() => terminal(id)?.term.focus());
  }

  przypnij(id: string) {
    this.przypiete = this.przypiete.includes(id) ? this.przypiete.filter((x) => x !== id) : [...this.przypiete, id];
  }

  maksymalizuj(id: string) {
    this.pelny = this.pelny ? null : id;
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
    this.otworz(cz[(i + 1) % cz.length].id);
  }

  async nowa(d: NowaSesja) {
    const id = `s${Date.now().toString(36)}${++this.licznik}`;
    this.sesje.push({ id, nazwa: d.nazwa, kolor: d.kolor, profil: d.profil, katalog: d.katalog, model: d.czat?.model, stan: "bezczynna", zakonczona: false });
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
    if (s && !s.zakonczona) s.stan = stan;
  }

  zakonczona(id: string, kod: number | null) {
    const s = this.sesja(id);
    if (!s || s.zakonczona) return;
    s.zakonczona = true;
    s.stan = "bezczynna";
    terminal(id)?.term.write(`\r\n\x1b[90m[proces zakończony${kod !== null ? `, kod ${kod}` : ""}]\x1b[0m\r\n`);
  }

  /** Zamyka proces (jeśli działa) i usuwa sesję z programu. */
  usun(id: string) {
    api.zamknij(id).catch(() => {});
    usunTerminal(id);
    this.sesje = this.sesje.filter((s) => s.id !== id);
    this.panele = this.panele.map((p) => (p === id ? null : p));
    this.przypiete = this.przypiete.filter((p) => p !== id);
    if (this.pelny === id) this.pelny = null;
    if (this.aktywna === id) this.aktywna = null;
  }
}

/** Skróty, które obsługuje program, a nie terminal. */
export function czySkrotProgramu(e: KeyboardEvent) {
  return e.ctrlKey && (e.key === "Tab" || (e.shiftKey && (e.key === "M" || e.key === "m" || e.key === "N" || e.key === "n")));
}

export const deck = new Deck();
