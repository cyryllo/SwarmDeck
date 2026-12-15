// Połączenia: rodzaje (SSH w panelu, RDP / VNC w programie pulpitu zdalnego), grupy jak katalogi w Remote Desktop
// Managerze („Serwery Linux\Testowe”) i drzewo grup do list.
import { api, type Polaczenie } from "./api";
import { deck } from "./deck.svelte";
import { t } from "./i18n.svelte";

export type Rodzaj = "ssh" | "rdp" | "vnc";

export function rodzaj(p: { rodzaj?: string }): Rodzaj {
  return p.rodzaj === "rdp" || p.rodzaj === "vnc" ? p.rodzaj : "ssh";
}

export const DOMYSLNY_PORT: Record<Rodzaj, string> = { ssh: "22", rdp: "3389", vnc: "5900" };

/** Części ścieżki grupy („A\B” -> [„A”, „B”]); „/” też dzieli - łatwiej wpisać ręcznie. */
export function czesciGrupy(grupa: string | undefined) {
  return (grupa ?? "").split(/[\\/]/).map((c) => c.trim()).filter(Boolean);
}

export function grupaZCzesci(czesci: string[]) {
  return czesci.join("\\");
}

/** Grupa do pokazania: „Serwery Linux › Testowe”. */
export function nazwaGrupy(grupa: string | undefined) {
  return czesciGrupy(grupa).join(" › ");
}

export interface Galaz<T> {
  nazwa: string;
  /** pełna ścieżka „A\B” - klucz do zwijania */
  sciezka: string;
  galezie: Galaz<T>[];
  elementy: T[];
  /** wszystkie elementy w gałęzi razem z podgrupami */
  ile: number;
}

/** Drzewo grup: elementy bez grupy w korzeniu, grupy alfabetycznie, elementy w kolejności listy. */
export function drzewo<T>(lista: T[], grupa: (x: T) => string | undefined): Galaz<T> {
  const korzen: Galaz<T> = { nazwa: "", sciezka: "", galezie: [], elementy: [], ile: 0 };
  for (const x of lista) {
    let g = korzen;
    g.ile++;
    const czesci = czesciGrupy(grupa(x));
    czesci.forEach((c, i) => {
      let dalej = g.galezie.find((d) => d.nazwa.toLowerCase() === c.toLowerCase());
      if (!dalej) {
        dalej = { nazwa: c, sciezka: grupaZCzesci(czesci.slice(0, i + 1)), galezie: [], elementy: [], ile: 0 };
        g.galezie.push(dalej);
      }
      g = dalej;
      g.ile++;
    });
    g.elementy.push(x);
  }
  const sortuj = (g: Galaz<T>) => {
    g.galezie.sort((a, b) => a.nazwa.localeCompare(b.nazwa));
    g.galezie.forEach(sortuj);
  };
  sortuj(korzen);
  return korzen;
}

/** Wszystkie ścieżki grup (do podpowiedzi w polu „Grupa”). */
export function wszystkieGrupy(lista: { grupa?: string }[]) {
  const zbior = new Set<string>();
  for (const p of lista) {
    const c = czesciGrupy(p.grupa);
    for (let i = 1; i <= c.length; i++) zbior.add(grupaZCzesci(c.slice(0, i)));
  }
  return [...zbior].sort((a, b) => a.localeCompare(b));
}

/** To samo połączenie (import nie dubluje): rodzaj, host, użytkownik i port (pusty = domyślny). */
export function kluczPolaczenia(p: { rodzaj?: string; host: string; uzytkownik: string; port: string }) {
  const r = rodzaj(p);
  return [r, p.host.trim().toLowerCase(), p.uzytkownik.trim().toLowerCase(), p.port.trim() || DOMYSLNY_PORT[r]].join("|");
}

/** Zwinięte grupy (zapamiętane w oknie) - wspólne dla Ustawień i okna importu. */
const ZWINIETE = "zwinieteGrupyPolaczen";
export function zwiniete(): Set<string> {
  try {
    return new Set(JSON.parse(localStorage.getItem(ZWINIETE) ?? "[]"));
  } catch {
    return new Set();
  }
}
export function zapiszZwiniete(z: Set<string>) {
  localStorage.setItem(ZWINIETE, JSON.stringify([...z]));
}

let czasomierzKomunikatu = 0;

/** RDP / VNC: otwiera program pulpitu zdalnego; wynik albo błąd na chwilę w pasku na dole okna. */
export async function polaczPulpit(p: Polaczenie) {
  let tekst: string;
  try {
    const program = await api.polaczPulpit(p.id);
    const nazwy: Record<string, string> = { krdc: "KRDC", remmina: "Remmina", xfreerdp: "FreeRDP", xfreerdp3: "FreeRDP", mstsc: "mstsc", vncviewer: "VNC Viewer", "windows-app": "Windows App", "screen-sharing": t("Udostępnianie ekranu") };
    tekst = t("„{nazwa}” - otwieram w {program}.", { nazwa: p.nazwa, program: nazwy[program.toLowerCase()] ?? program });
  } catch (e) {
    tekst = t("Nie udało się otworzyć „{nazwa}”: {blad}", { nazwa: p.nazwa, blad: String(e) });
  }
  deck.komunikat = tekst;
  clearTimeout(czasomierzKomunikatu);
  czasomierzKomunikatu = window.setTimeout(() => {
    if (deck.komunikat === tekst) deck.komunikat = "";
  }, 8000);
}
