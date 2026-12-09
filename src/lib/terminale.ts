// Terminale xterm.js żyją niezależnie od paneli: sesja przeniesiona do innego panelu albo w tło
// zachowuje cały ekran i dalej dostaje dane. Panel tylko „wpina” gotowy element terminala u siebie.
import { Terminal } from "@xterm/xterm";
import { FitAddon } from "@xterm/addon-fit";
import { WebglAddon } from "@xterm/addon-webgl";
import { SearchAddon } from "@xterm/addon-search";
import "@xterm/xterm/css/xterm.css";

export interface WpisTerminala {
  term: Terminal;
  fit: FitAddon;
  szukanie: SearchAddon;
  el: HTMLDivElement;
  otwarty: boolean;
  renderer: "webgl" | "dom";
}

const mapa = new Map<string, WpisTerminala>();
/** Terminal, który ostatnio miał fokus - do niego trafia szukanie (Ctrl+Shift+F). */
let ostatni: string | null = null;

export const KOLUMNY_STARTOWE = 120;
export const WIERSZE_STARTOWE = 32;

const motyw = {
  background: "#0f1114",
  foreground: "#c9cfd6",
  cursor: "#3daee9",
  cursorAccent: "#0f1114",
  selectionBackground: "#3daee955",
  black: "#1b1e22", red: "#f47c84", green: "#5fd38d", yellow: "#f0b453",
  blue: "#3daee9", magenta: "#c792ea", cyan: "#4fd1c5", white: "#c9cfd6",
  brightBlack: "#6b737d", brightRed: "#ff9aa2", brightGreen: "#86e3ab", brightYellow: "#f6cd85",
  brightBlue: "#7cc8f0", brightMagenta: "#dcb5f5", brightCyan: "#7ee3d9", brightWhite: "#e8eaed",
};

export function utworzTerminal(
  id: string,
  zdarzenia: {
    naDane: (d: string) => void;
    naRozmiar: (k: number, w: number) => void;
    naFokus: () => void;
    czyNasz: (e: KeyboardEvent) => boolean;
    /** Klik w ścieżkę pliku na ekranie (np. link Claude Code) - true = przejęte (podgląd SwarmDecka). */
    naPlik?: (sciezka: string) => void;
  },
): WpisTerminala {
  const term = new Terminal({
    cols: KOLUMNY_STARTOWE,
    rows: WIERSZE_STARTOWE,
    fontFamily: '"JetBrains Mono", monospace',
    fontSize: 13,
    lineHeight: 1.15,
    scrollback: 10000,
    theme: motyw,
    allowProposedApi: true,
    cursorBlink: true,
  });
  const fit = new FitAddon();
  term.loadAddon(fit);
  const szukanie = new SearchAddon();
  term.loadAddon(szukanie);
  term.onData(zdarzenia.naDane);
  term.onResize(({ cols, rows }) => zdarzenia.naRozmiar(cols, rows));
  // Skróty programu (Ctrl+Tab itd.) nie idą do agenta.
  term.attachCustomKeyEventHandler((e) => !zdarzenia.czyNasz(e));
  const el = document.createElement("div");
  el.style.cssText = "width:100%;height:100%";
  // Klik w ścieżkę pliku: przed terminalem (faza przechwytywania), żeby agent przechwytujący mysz (Claude Code
  // otwiera wtedy własny podgląd) nie dostał kliknięcia - plik otwiera się w podglądzie SwarmDecka.
  if (zdarzenia.naPlik) {
    const naPlik = zdarzenia.naPlik;
    let polknijPuszczenie = false;
    el.addEventListener("mousedown", (e) => {
      if (e.button !== 0 || e.shiftKey || e.altKey) return;
      const sciezka = sciezkaPodMysza(term, e);
      if (!sciezka) return;
      e.preventDefault();
      e.stopImmediatePropagation();
      polknijPuszczenie = true;
      naPlik(sciezka);
    }, true);
    for (const typ of ["mouseup", "click"] as const) {
      el.addEventListener(typ, (e) => {
        if (!polknijPuszczenie) return;
        e.preventDefault();
        e.stopImmediatePropagation();
        if (typ === "click") polknijPuszczenie = false;
      }, true);
    }
  }
  el.addEventListener("focusin", () => {
    ostatni = id;
    zdarzenia.naFokus();
  });
  const wpis: WpisTerminala = { term, fit, szukanie, el, otwarty: false, renderer: "dom" };
  mapa.set(id, wpis);
  return wpis;
}

export function terminal(id: string) {
  return mapa.get(id);
}

/** Wpina terminal w kontener panelu; zwraca funkcję wypinającą. */
export function wepnij(id: string, kontener: HTMLElement): () => void {
  const w = mapa.get(id);
  if (!w) return () => {};
  kontener.appendChild(w.el);
  if (!w.otwarty) {
    // xterm mierzy znaki przy otwarciu - musi być już w dokumencie.
    w.term.open(w.el);
    w.otwarty = true;
    try {
      const webgl = new WebglAddon();
      webgl.onContextLoss(() => {
        webgl.dispose();
        w.renderer = "dom";
      });
      w.term.loadAddon(webgl);
      w.renderer = "webgl";
    } catch (e) {
      console.warn("WebGL niedostępny - terminal rysowany przez DOM (wolniej)", e);
    }
  }
  const dopasuj = () => {
    if (kontener.clientWidth > 0 && kontener.clientHeight > 0) w.fit.fit();
  };
  let ramka = 0;
  const obserwator = new ResizeObserver(() => {
    cancelAnimationFrame(ramka);
    ramka = requestAnimationFrame(dopasuj);
  });
  obserwator.observe(kontener);
  dopasuj();
  // Po ponownym wpięciu (powrót z innego zestawu / widoku) renderer WebGL ma pusty obraz i rysuje dopiero przy zmianie
  // treści albo ruchu myszy - terminal bez ruchu (np. agent czekający na polecenie) byłby pusty. Wymuś przerysowanie.
  const przerysuj = () => w.term.refresh(0, w.term.rows - 1);
  const ramkaRysowania = requestAnimationFrame(() => {
    dopasuj();
    przerysuj();
  });
  return () => {
    cancelAnimationFrame(ramkaRysowania);
    obserwator.disconnect();
    cancelAnimationFrame(ramka);
    if (w.el.parentElement === kontener) kontener.removeChild(w.el);
  };
}

/** Ścieżka pliku pod myszą: słowo w komórce terminala, które wygląda na plik (ma „/” albo rozszerzenie), np.
 *  `./uaktualnij.sh`, `src/lib/api.ts:42`. Adresy WWW i zwykłe słowa - null (klik idzie do terminala). */
export function sciezkaPodMysza(term: Terminal, e: MouseEvent): string | null {
  const ekran = term.element?.querySelector(".xterm-screen") as HTMLElement | null;
  if (!ekran || !term.cols || !term.rows) return null;
  const r = ekran.getBoundingClientRect();
  const kol = Math.floor(((e.clientX - r.left) / r.width) * term.cols);
  const wiersz = Math.floor(((e.clientY - r.top) / r.height) * term.rows);
  if (kol < 0 || wiersz < 0 || kol >= term.cols || wiersz >= term.rows) return null;
  const linia = term.buffer.active.getLine(term.buffer.active.viewportY + wiersz)?.translateToString(false) ?? "";
  return sciezkaWLinii(linia, kol);
}

/** Słowo-ścieżka obejmujące kolumnę `kol` (czysta funkcja - testowalna bez terminala). */
export function sciezkaWLinii(linia: string, kol: number): string | null {
  const dozwolone = /[\w.\/~+@:-]/;
  if (!dozwolone.test(linia[kol] ?? "")) return null;
  let a = kol, b = kol;
  while (a > 0 && dozwolone.test(linia[a - 1])) a--;
  while (b < linia.length - 1 && dozwolone.test(linia[b + 1])) b++;
  let slowo = linia.slice(a, b + 1).replace(/[.:,;]+$/, "");
  if (/^[a-z]+:\/\//i.test(slowo)) return null; // http://, https://, file:// - nie nasze
  // „plik:12” / „plik:12:5” - numer linii odcinamy (podgląd otwiera plik)
  slowo = slowo.replace(/(:\d+)+$/, "");
  const wygladaNaPlik = /\//.test(slowo) || /\.[a-z0-9]{1,8}$/i.test(slowo);
  if (!wygladaNaPlik || /^[.\/]+$/.test(slowo) || /^\d/.test(slowo)) return null;
  return slowo;
}

/** Id terminala z ostatnim fokusem (jeśli dalej istnieje). */
export function ostatniTerminal() {
  return ostatni && mapa.has(ostatni) ? ostatni : null;
}

/** Szuka w terminalu (z przewijaniem historii) - zaznacza znalezione; false = nie ma. */
export function szukaj(id: string, tekst: string, wstecz = false) {
  const w = mapa.get(id);
  if (!w || !tekst) return false;
  return wstecz ? w.szukanie.findPrevious(tekst) : w.szukanie.findNext(tekst);
}

export function koniecSzukania(id: string) {
  const w = mapa.get(id);
  w?.szukanie.clearDecorations();
  w?.term.clearSelection();
  w?.term.focus();
}

export function usunTerminal(id: string) {
  mapa.get(id)?.term.dispose();
  mapa.delete(id);
}
