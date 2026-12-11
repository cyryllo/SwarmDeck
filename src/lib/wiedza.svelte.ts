// Baza wiedzy w interfejsie: ustawienia, stan projektów sesji (znaczek w nagłówku), samo łączenie na drugim
// komputerze (pasek u góry), pytania o pliki, które różnią się od bazy, i okno „Połącz z bazą wiedzy…”.
// Logika plików jest w backendzie (src-tauri/src/wiedza.rs).
import { api, type StanSynchronizacji, type StanWiedzy, type UstawieniaWiedzy } from "./api";
import { t } from "./i18n.svelte";

/** Pytanie w oknie porównania: plik projektu inny niż w bazie albo kopia konfliktu (Nextcloud / NAS). */
export type PytanieWiedzy =
  | { rodzaj: "plik"; katalog: string; nazwa: string; plik: string; lokalna: string; wBazie: string }
  | { rodzaj: "konflikt"; kopia: string; oryginal: string; nazwa: string };

class Wiedza {
  ustawienia = $state<UstawieniaWiedzy | null>(null);
  /** katalog sesji -> stan projektu w bazie */
  stany = $state<Record<string, StanWiedzy>>({});
  synchronizacja = $state<StanSynchronizacji | null>(null);
  /** okno „Połącz z bazą wiedzy…” dla katalogu */
  oknoPolaczenia = $state<string | null>(null);
  pytania = $state<PytanieWiedzy[]>([]);
  /** pasek nad panelami po samym połączeniu (z „Cofnij”) */
  pasek = $state<{ tekst: string; katalog: string } | null>(null);
  private sprawdzone = new Set<string>();
  private czasomierzTury = 0;

  /** Linux i wybrany folder bazy. */
  get wlaczona() {
    return !!this.ustawienia?.dostepna && !!this.ustawienia.baza;
  }
  get dostepna() {
    return !!this.ustawienia?.dostepna;
  }

  async wczytaj() {
    this.ustawienia = await api.wiedzaUstawienia().catch(() => null);
    if (this.ustawienia?.synchronizacja) this.synchronizacja = this.ustawienia.synchronizacja;
  }

  async odswiez(katalog: string) {
    if (!this.wlaczona) return null;
    const s = await api.wiedzaStan(katalog).catch(() => null);
    if (s) this.stany[katalog] = s;
    return s;
  }

  odswiezWszystkie(katalogi: string[]) {
    for (const k of new Set(katalogi)) this.odswiez(k);
  }

  /** Pierwsza sesja w katalogu (raz na uruchomienie programu): projekt jest w bazie, a tu nie połączony -
   *  łączymy sami to, co się da bez pytania; pliki, które się różnią - pytanie. */
  async sprawdz(katalog: string) {
    if (!this.wlaczona || this.sprawdzone.has(katalog)) return;
    this.sprawdzone.add(katalog);
    const s = await this.odswiez(katalog);
    if (!s?.do_polaczenia) return;
    try {
      const plan = await api.wiedzaPlan(katalog);
      if (plan.pominiety) return;
      const bezPytania = plan.pozycje.filter((p) => !p.pominiety && (p.co === "dowiaz" || p.co === "takie_same" || p.co === "scal"));
      if (bezPytania.length) {
        const w = await api.wiedzaPolacz(katalog, plan.nazwa, bezPytania.map((p) => p.plik));
        if (w.polaczone.length)
          this.pasek = { katalog, tekst: t("{projekt} jest w bazie wiedzy - połączono: {pliki}.", { projekt: plan.nazwa, pliki: w.polaczone.map(nazwaPliku).join(", ") }) };
      }
      for (const p of plan.pozycje.filter((p) => p.co === "rozne" && !p.pominiety))
        this.pytania.push({ rodzaj: "plik", katalog, nazwa: plan.nazwa, plik: p.plik, lokalna: p.lokalna, wBazie: p.w_bazie });
    } catch {
      // brak bazy (np. NAS bez kopii) - spróbujemy przy następnym uruchomieniu
    }
    this.odswiez(katalog);
  }

  async cofnij() {
    const p = this.pasek;
    this.pasek = null;
    if (p) await api.wiedzaOdlacz(p.katalog).catch(() => {});
    if (p) this.odswiez(p.katalog);
  }

  /** Po turze agenta (NAS): synchronizacja, ale nie częściej niż co 20 s. */
  poTurze() {
    if (this.ustawienia?.ustawienia.tryb !== "nas" || !this.wlaczona) return;
    clearTimeout(this.czasomierzTury);
    this.czasomierzTury = window.setTimeout(() => api.wiedzaSynchronizuj().catch(() => {}), 20_000);
  }
}

/** „pamiec-claude” -> „pamięć Claude” (reszta to nazwy plików). */
export function nazwaPliku(plik: string) {
  return plik === "pamiec-claude" ? t("pamięć Claude") : plik;
}

export const wiedza = new Wiedza();
