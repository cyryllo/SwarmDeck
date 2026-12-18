// Rozmowa w panelu okienkowym (agent przez ACP): zdarzenia z backendu (acp.rs) zamienione na elementy do narysowania -
// dymki, kroki agenta, plan, prośby o zgodę. Rozmowa żyje niezależnie od panelu (jak terminal), więc sesja w tle
// dalej się zapisuje.
import { SvelteMap } from "svelte/reactivity";
import type { OpcjaAcp, StanSesji } from "./api";
import { t } from "./i18n.svelte";

export interface Diff {
  sciezka: string;
  stary: string | null;
  nowy: string;
}

/** Jedno pytanie formularza agenta (elicitation): wybór jednej / wielu odpowiedzi, tekst, tak / nie, liczba. */
export interface Pytanie {
  klucz: string;
  tytul: string;
  opis: string;
  rodzaj: "jeden" | "wiele" | "tekst" | "taknie" | "liczba";
  opcje: { wartosc: string; tytul: string; opis: string }[];
  /** pole „inna odpowiedź” do tego pytania (Claude: question_N_custom) */
  inny?: string;
}

/** Pola formularza agenta (JSON Schema z elicitation/create) -> pytania po kolei. */
export function pytaniaZeSchematu(schemat: any, wiadomosc: string): Pytanie[] {
  const pola: Record<string, any> = schemat?.properties ?? {};
  const klucze = Object.keys(pola);
  const lista: Pytanie[] = [];
  for (const k of klucze) {
    // „inna odpowiedź” do innego pytania - nie osobny krok
    if (k.endsWith("_custom") && klucze.includes(k.slice(0, -7))) continue;
    const p = pola[k] ?? {};
    const opcja = (o: any) => (typeof o === "object" ? { wartosc: String(o.const ?? o.title), tytul: String(o.title ?? o.const), opis: String(o.description ?? "") } : { wartosc: String(o), tytul: String(o), opis: "" });
    let rodzaj: Pytanie["rodzaj"] = "tekst";
    let opcje: Pytanie["opcje"] = [];
    if (p.type === "array") {
      rodzaj = "wiele";
      opcje = (p.items?.anyOf ?? p.items?.oneOf ?? p.items?.enum ?? []).map(opcja);
    } else if (p.oneOf || p.enum) {
      rodzaj = "jeden";
      opcje = (p.oneOf ?? p.enum).map(opcja);
    } else if (p.type === "boolean") rodzaj = "taknie";
    else if (p.type === "number" || p.type === "integer") rodzaj = "liczba";
    const jedyne = klucze.filter((x) => !x.endsWith("_custom")).length === 1;
    lista.push({
      klucz: k,
      // jedno pytanie - treść jest w wiadomości formularza; kilka - w opisie pola
      tytul: String((jedyne ? wiadomosc : p.description) || p.title || k),
      opis: jedyne || !p.description ? "" : String(p.title ?? ""),
      rodzaj, opcje,
      inny: klucze.includes(`${k}_custom`) ? `${k}_custom` : undefined,
    });
  }
  return lista;
}

/** najkrótsza przerwa między powiadomieniami z tur zaczętych przez agenta (jedna sesja) */
const PRZERWA_SAMO_POWIADOMIEN = 3 * 60_000;

export type Element =
  | { typ: "ty"; tekst: string; pliki: string[]; obrazy?: string[] }
  | { typ: "tekst"; tekst: string; mysl: boolean }
  | { typ: "krok"; id: string; tytul: string; rodzaj: string; status: string; tekst: string; diffy: Diff[]; sciezka: string; linia?: number | null; otwarty: boolean }
  | { typ: "plan"; punkty: { tresc: string; status: string }[] }
  | { typ: "zgoda"; numer: number; tytul: string; opcje: { id: string; nazwa: string; rodzaj: string }[] }
  | { typ: "pytania"; numer: number; wiadomosc: string; pytania: Pytanie[] }
  | { typ: "info"; tekst: string; rodzaj: "ok" | "nie" | "blad" }
  /** komunikat agenta (ACP notice): ostrzeżenie o limicie, informacja... */
  | { typ: "komunikat"; waga: string; tytul: string; opis: string }
  /** kompaktowanie rozmowy (ACP compaction_update): status + streszczenie do rozwinięcia */
  | { typ: "kompakt"; id: string; status: string; streszczenie: string; blad: string; otwarty: boolean };

/* eslint-disable @typescript-eslint/no-explicit-any */
type Zdarzenie = any;

export class Rozmowa {
  elementy = $state<Element[]>([]);
  tryby = $state<{ id: string; nazwa: string; opis: string }[]>([]);
  tryb = $state("");
  polecenia = $state<{ nazwa: string; opis: string }[]>([]);
  /** zajęty kontekst w procentach (usage_update), jeśli agent go podaje */
  kontekst = $state<number | null>(null);
  /** zużycie kontekstu w tokenach i (jeśli agent podaje) koszt w USD - dymek przy „zostało …%” */
  uzycie = $state<{ uzyte: number; rozmiar: number; koszt: number | null } | null>(null);
  pracuje = $state(false);
  /** session/prompt w toku. Wiadomość wysłana w trakcie pracy to DRUGIE zapytanie - koniec pierwszego nie jest
   *  końcem pracy agenta (inaczej: „gotowe”, powiadomienie i brak „Przerwij”, choć agent dalej pracuje). */
  private wToku = 0;
  /** Tura zaczęta przez samego agenta (np. Claude Code po zakończeniu zadania w tle) - bez naszego session/prompt,
   *  więc bez odpowiedzi na nie. Początek = pierwsza aktywność; koniec = usage_update (nakładka Claude wysyła je na
   *  końcu każdej tury) albo cisza bez trwających kroków i bez prośby o zgodę. */
  private samodzielna = false;
  /** agent coś do nas napisał w turze zaczętej przez siebie (nie tylko myśli i kroki) */
  private napisalSam = false;
  /** kiedy ostatnio tura zaczęta przez agenta dała powiadomienie - długie polecenia w tle (np. docker przez SSH)
   *  budzą Claude Code co chwilę, a każde przebudzenie to osobna tura */
  private ostatnieSamoPowiadomienie = 0;
  /** Historia wczytywanej rozmowy (session/load przysyła ją kawałkami przed startem) - zbierana tu i rysowana raz
   *  w start(); rysowanie kawałek po kawałku przewijało okno od początku do końca i trwało przy długiej rozmowie. */
  private wczytywane: any[] = [];
  /** trwa wczytywanie wcześniejszej rozmowy - okno pokazuje „Wczytuję rozmowę…” zamiast treści */
  wczytuje = $state(false);
  private czasomierzCiszy = 0;
  startuje = $state(true);
  /** numer prośby o zgodę czekającej na odpowiedź */
  zgoda = $state<number | null>(null);
  agent = $state("");
  /** opcje sesji od agenta (model, wysiłek myślenia, tryb...) */
  opcje = $state<OpcjaAcp[]>([]);
  /** agent przyjmuje obrazy */
  obrazy = $state(false);
  /** agent umie wypisać wcześniejsze rozmowy - przycisk „Historia” */
  historia = $state(false);
  /** stan logowania agenta (auth/status): authenticated / unauthenticated / unknown + opis konta */
  konto = $state<{ stan: string; opis: string } | null>(null);
  /** zmiana stanu sesji (pracuje / czeka / gotowe) - ustawia ją deck */
  /** `cicho` - zmiana stanu bez powiadomienia */
  naStan: (s: StanSesji, cicho?: boolean) => void = () => {};
  naKoniec: (blad: string) => void = () => {};
  /** tytuł rozmowy od agenta (session_info_update) */
  naTytul: (tytul: string) => void = () => {};

  /** Wczytana historia naraz: wszystkie kawałki w jednym przebiegu - jedno rysowanie i jedno przewinięcie. */
  private wczytajHistorie() {
    const kawalki = this.wczytywane;
    this.wczytywane = [];
    for (const u of kawalki) this.aktualizacja(u);
    this.wczytuje = false;
  }

  /** Koniec startu przychodzi dwiema drogami: wynik acp_start (polecenie) i znacznik „wczytano” w kanale zdarzeń, po
   *  ostatnim kawałku wczytywanej rozmowy. Kolejność między nimi nie jest pewna - przy długiej rozmowie wynik bywał
   *  pierwszy, a spóźnione kawałki historii wyglądały jak tura zaczęta przez agenta („pracuje”, potem „gotowe” i
   *  powiadomienie przy starcie programu). Start kończy się dopiero, gdy są oba. */
  private wynikStartu = false;
  private znacznikStartu = false;
  private czasomierzStartu = 0;

  private dokonczStart() {
    if (!this.startuje || !this.wynikStartu || !this.znacznikStartu) return;
    clearTimeout(this.czasomierzStartu);
    this.wczytajHistorie(); // jeszcze przy startuje = true - historia to nie praca agenta
    this.startuje = false;
  }

  start(r: { modes?: { currentModeId?: string; availableModes?: { id: string; name: string; description?: string }[] } | null; agentInfo?: { title?: string; name?: string }; configOptions?: OpcjaAcp[] | null; obrazy?: boolean; historia?: boolean }) {
    this.opcje = r.configOptions ?? [];
    this.obrazy = !!r.obrazy;
    this.historia = !!r.historia;
    this.tryby = (r.modes?.availableModes ?? []).map((m) => ({ id: m.id, nazwa: m.name, opis: m.description ?? "" }));
    this.tryb = r.modes?.currentModeId ?? "";
    this.agent = r.agentInfo?.title || r.agentInfo?.name || "";
    this.wynikStartu = true;
    // zapas: gdyby znacznik nie przyszedł (stary backend), nie blokujemy okna
    this.czasomierzStartu = window.setTimeout(() => {
      this.znacznikStartu = true;
      this.dokonczStart();
    }, 10_000);
    this.dokonczStart();
  }

  /** Wiadomość użytkownika - na ekran od razu, zanim agent odpowie. */
  wyslana(tekst: string, pliki: string[], obrazy: string[] = []) {
    this.elementy.push({ typ: "ty", tekst, pliki, obrazy });
    this.wToku++;
    this.samodzielna = false;
    clearTimeout(this.czasomierzCiszy);
    this.pracuje = true;
    this.naStan("pracuje");
  }

  info(tekst: string, rodzaj: "ok" | "nie" | "blad") {
    this.elementy.push({ typ: "info", tekst, rodzaj });
  }

  private krok(id: string) {
    return this.elementy.find((e): e is Extract<Element, { typ: "krok" }> => e.typ === "krok" && e.id === id);
  }

  zdarzenie(z: Zdarzenie) {
    switch (z.typ) {
      case "wczytano":
        this.znacznikStartu = true;
        this.dokonczStart();
        return;
      case "update":
        // przed startem to historia wczytywanej rozmowy - na raz w start()
        if (this.startuje) {
          this.wczytywane.push(z.update ?? {});
          this.wczytuje = true;
          return;
        }
        return this.aktualizacja(z.update ?? {});
      case "zgoda": {
        const p = z.params ?? {};
        const tc = p.toolCall ?? {};
        this.elementy.push({
          typ: "zgoda", numer: z.numer, tytul: tc.title || this.krok(tc.toolCallId)?.tytul || t("Agent prosi o zgodę"),
          opcje: (p.options ?? []).map((o: any) => ({ id: o.optionId, nazwa: o.name, rodzaj: o.kind })),
        });
        this.zgoda = z.numer;
        this.naStan("czeka");
        return;
      }
      case "pytania": {
        const p = z.params ?? {};
        const wiadomosc = String(p.message ?? "");
        this.elementy.push({ typ: "pytania", numer: z.numer, wiadomosc, pytania: pytaniaZeSchematu(p.requestedSchema, wiadomosc) });
        this.zgoda = z.numer;
        this.naStan("czeka");
        return;
      }
      case "koniec_tury":
        if (this.zakonczoneZapytanie()) this.koniecTury(z.stopReason === "cancelled" ? t("Przerwano.") : z.stopReason === "refusal" ? t("Agent odmówił.") : "");
        return;
      case "blad":
        this.info(String(z.tekst ?? ""), "blad");
        if (this.zakonczoneZapytanie()) this.koniecTury("");
        return;
      case "logowanie": {
        const st = z.status ?? {};
        const k = st.accounts?.find((a: any) => a.active) ?? st.accounts?.[0];
        const plan = k?._meta?.claudeCode?.plan;
        this.konto = { stan: String(st.state ?? "unknown"), opis: k ? [k.label, k.email, plan].filter(Boolean).join(" · ") : "" };
        return;
      }
      case "koniec":
        this.wToku = 0;
        this.samodzielna = false;
        clearTimeout(this.czasomierzCiszy);
        this.pracuje = false;
        this.zgoda = null;
        this.info(t("Agent zakończył działanie.") + (z.blad ? `\n${z.blad}` : ""), "blad");
        this.naKoniec(String(z.blad ?? ""));
        return;
    }
  }

  /** Jedno zapytanie skończone; true = to było ostatnie w toku (agent naprawdę skończył). */
  private zakonczoneZapytanie() {
    this.wToku = Math.max(0, this.wToku - 1);
    return this.wToku === 0;
  }

  private koniecTury(uwaga: string, cicho = false) {
    this.pracuje = false;
    // niewykorzystane prośby o zgodę (anulowane przy przerwaniu) - już nieaktualne
    if (this.zgoda !== null) this.elementy = this.elementy.filter((e) => e.typ !== "zgoda" && e.typ !== "pytania");
    this.zgoda = null;
    if (uwaga) this.info(uwaga, "nie");
    this.naStan("gotowe", cicho);
  }

  /** Aktywność agenta, gdy nic od nas nie czeka na odpowiedź = tura zaczęta przez agenta. `nowa` - tekst, myśl
   *  albo nowy krok (tylko one zaczynają turę: aktualizacja kroku czy planu dosłana po końcu zwykłej tury - nie). */
  private aktywnosc(nowa: boolean) {
    if (this.startuje) return; // historia wczytywanej rozmowy (session/load) to nie praca
    if (nowa && this.wToku === 0 && !this.pracuje) {
      this.samodzielna = true;
      this.napisalSam = false;
      this.pracuje = true;
      this.naStan("pracuje");
    }
    if (this.samodzielna) this.pilnujCiszy();
  }

  private pilnujCiszy() {
    clearTimeout(this.czasomierzCiszy);
    this.czasomierzCiszy = window.setTimeout(() => {
      if (!this.samodzielna || this.wToku > 0) return;
      const trwa = this.elementy.some((e) => e.typ === "krok" && (e.status === "in_progress" || e.status === "pending"));
      if (trwa || this.zgoda !== null) return this.pilnujCiszy();
      this.koniecSamodzielnej();
    }, 20_000);
  }

  private koniecSamodzielnej() {
    clearTimeout(this.czasomierzCiszy);
    if (!this.samodzielna) return;
    this.samodzielna = false;
    if (this.wToku > 0) return;
    // powiadomienie tylko, gdy agent coś napisał, i najwyżej raz na 3 min na sesję; inaczej „gotowe” po cichu
    const cicho = !this.napisalSam || Date.now() - this.ostatnieSamoPowiadomienie < PRZERWA_SAMO_POWIADOMIEN;
    if (!cicho) this.ostatnieSamoPowiadomienie = Date.now();
    this.koniecTury("", cicho);
  }

  private aktualizacja(u: any) {
    if (["agent_message_chunk", "agent_thought_chunk", "tool_call", "tool_call_update", "plan"].includes(u.sessionUpdate))
      this.aktywnosc(["agent_message_chunk", "agent_thought_chunk", "tool_call"].includes(u.sessionUpdate) && !(u.sessionUpdate === "tool_call" && this.krok(u.toolCallId)));
    const tekst = (c: any) => (c?.type === "text" ? String(c.text ?? "") : c?.type === "resource_link" ? `@${c.name ?? c.uri}` : "");
    switch (u.sessionUpdate) {
      case "agent_message_chunk":
      case "agent_thought_chunk": {
        const mysl = u.sessionUpdate === "agent_thought_chunk";
        if (this.samodzielna && !mysl && tekst(u.content).trim()) this.napisalSam = true;
        const ost = this.elementy.at(-1);
        if (ost?.typ === "tekst" && ost.mysl === mysl) ost.tekst += tekst(u.content);
        else this.elementy.push({ typ: "tekst", tekst: tekst(u.content), mysl });
        return;
      }
      case "user_message_chunk": {
        // historia wczytanej rozmowy (session/load)
        const ost = this.elementy.at(-1);
        if (ost?.typ === "ty") ost.tekst += tekst(u.content);
        else this.elementy.push({ typ: "ty", tekst: tekst(u.content), pliki: [] });
        return;
      }
      case "tool_call": {
        const k = this.krok(u.toolCallId);
        if (k) return this.zmienKrok(k, u);
        this.elementy.push({ typ: "krok", id: u.toolCallId, tytul: u.title ?? "", rodzaj: u.kind ?? "other", status: u.status ?? "pending",
          tekst: "", diffy: [], sciezka: u.locations?.[0]?.path ?? "", linia: u.locations?.[0]?.line ?? null, otwarty: false });
        this.zmienKrok(this.krok(u.toolCallId)!, u);
        return;
      }
      case "tool_call_update": {
        const k = this.krok(u.toolCallId);
        if (k) this.zmienKrok(k, u);
        return;
      }
      case "plan": {
        const punkty = (u.entries ?? []).map((e: any) => ({ tresc: String(e.content ?? ""), status: String(e.status ?? "pending") }));
        const plan = this.elementy.find((e) => e.typ === "plan");
        if (plan && plan.typ === "plan") plan.punkty = punkty;
        else this.elementy.push({ typ: "plan", punkty });
        return;
      }
      case "notice":
        this.elementy.push({ typ: "komunikat", waga: String(u.severity ?? "info"), tytul: String(u.title ?? ""), opis: String(u.description ?? "") });
        return;
      // NIE w aktywnosc(): nakładka Claude sama kompaktuje bezczynną rozmowę przed wygaśnięciem pamięci podręcznej -
      // to nie praca dla użytkownika, więc bez „pracuje” / „gotowe” i powiadomienia
      case "compaction_update":
      case "compaction_summary_chunk": {
        const id = String(u.compactionId ?? "");
        let k = this.elementy.find((e): e is Extract<Element, { typ: "kompakt" }> => e.typ === "kompakt" && e.id === id);
        if (!k) {
          this.elementy.push({ typ: "kompakt", id, status: "in_progress", streszczenie: "", blad: "", otwarty: false });
          k = this.elementy.at(-1) as Extract<Element, { typ: "kompakt" }>;
        }
        if (u.sessionUpdate === "compaction_summary_chunk") {
          k.streszczenie += tekst(u.content);
          return;
        }
        if (u.status) k.status = String(u.status);
        // łatka: brak pola = bez zmian, null / [] = wyczyść
        if (u.summary !== undefined) k.streszczenie = (u.summary ?? []).map(tekst).join("");
        if (u.error !== undefined) k.blad = String(u.error ?? "");
        return;
      }
      case "session_info_update":
        if (typeof u.title === "string" && u.title.trim()) this.naTytul(u.title);
        return;
      case "available_commands_update":
        this.polecenia = (u.availableCommands ?? []).map((c: any) => ({ nazwa: String(c.name), opis: String(c.description ?? "") }));
        return;
      case "current_mode_update":
        this.tryb = String(u.currentModeId ?? "");
        return;
      case "config_option_update":
        if (Array.isArray(u.configOptions)) this.opcje = u.configOptions;
        return;
      case "usage_update":
        if (u.size > 0) {
          this.kontekst = Math.round((u.used / u.size) * 100);
          this.uzycie = { uzyte: u.used, rozmiar: u.size, koszt: typeof u.cost?.amount === "number" ? u.cost.amount : null };
        }
        // koniec tury zaczętej przez agenta (zużycie przychodzi na końcu każdej tury)
        if (this.samodzielna && this.wToku === 0) this.koniecSamodzielnej();
        return;
    }
  }

  private zmienKrok(k: Extract<Element, { typ: "krok" }>, u: any) {
    if (u.title) k.tytul = u.title;
    if (u.kind) k.rodzaj = u.kind;
    if (u.status) k.status = u.status;
    if (u.locations?.[0]?.path) k.sciezka = u.locations[0].path;
    // linia od agenta (ACP location.line) - klik w ścieżkę otwiera plik w tym miejscu
    if (typeof u.locations?.[0]?.line === "number") k.linia = u.locations[0].line;
    if (Array.isArray(u.content)) {
      // content zastępuje całą zawartość kroku
      k.tekst = u.content.filter((c: any) => c.type === "content").map((c: any) => (c.content?.type === "text" ? c.content.text : "")).join("\n").trim();
      k.diffy = u.content.filter((c: any) => c.type === "diff").map((c: any) => ({ sciezka: String(c.path ?? ""), stary: c.oldText ?? null, nowy: String(c.newText ?? "") }));
      if (k.diffy.length && !k.sciezka) k.sciezka = k.diffy[0].sciezka;
      // zmiany pliku widać od razu (to o nie agent zwykle pyta); wynik polecenia - po kliknięciu
      if (k.diffy.length) k.otwarty = true;
      // plan do zatwierdzenia (Claude Code: ExitPlanMode, „Approve Plan”) - użytkownik czyta go przed „Zezwól”
      if (k.rodzaj === "switch_mode" && k.tekst) k.otwarty = true;
    }
  }

  /** Odpowiedź na prośbę o zgodę - element znika, zostaje krótka informacja. */
  odpowiedziano(numer: number, opcja: { nazwa: string; rodzaj: string } | null) {
    this.elementy = this.elementy.filter((e) => !(e.typ === "zgoda" && e.numer === numer));
    if (this.zgoda === numer) this.zgoda = null;
    const tak = !!opcja && opcja.rodzaj.startsWith("allow");
    this.info(tak ? (opcja!.rodzaj === "allow_always" ? t("✓ Zezwolono - zawsze w tej sesji") : t("✓ Zezwolono")) : t("✕ Odrzucono"), tak ? "ok" : "nie");
    if (this.pracuje) this.naStan("pracuje");
  }

  /** Odpowiedzi na pytania wysłane (albo pominięte) - formularz znika, zostaje krótkie podsumowanie. */
  odpowiedzianoPytania(numer: number, podsumowanie: string | null) {
    this.elementy = this.elementy.filter((e) => !(e.typ === "pytania" && e.numer === numer));
    if (this.zgoda === numer) this.zgoda = null;
    this.info(podsumowanie === null ? t("Pominięto pytania.") : `✓ ${t("Odpowiedzi")}:\n${podsumowanie}`, podsumowanie === null ? "nie" : "ok");
    if (this.pracuje) this.naStan("pracuje");
  }

  /** Dla Pulpitu i powiadomień: ostatnie polecenie, kilka ostatnich linii, opis prośby o zgodę. */
  podsumowanie() {
    const ostatnieTy = [...this.elementy].reverse().find((e) => e.typ === "ty");
    // jedna linia na element (tytuł kroku bywa całym poleceniem wieloliniowym - kafelek Pulpitu się rozciągał)
    const pierwsza = (t: string) => t.trim().split("\n")[0] ?? "";
    const linie: string[] = [];
    for (const e of this.elementy.slice(-6)) {
      if (e.typ === "ty") linie.push(`> ${pierwsza(e.tekst)}`);
      else if (e.typ === "tekst" && !e.mysl) linie.push(...e.tekst.trim().split("\n").filter((l) => l.trim()).slice(-2));
      else if (e.typ === "krok") linie.push(`● ${pierwsza(e.tytul)}`);
      else if (e.typ === "zgoda") linie.push(pierwsza(e.tytul));
      else if (e.typ === "pytania") linie.push(pierwsza(e.pytania[0]?.tytul ?? e.wiadomosc));
      else if (e.typ === "info") linie.push(pierwsza(e.tekst));
      else if (e.typ === "komunikat") linie.push(`⚠ ${pierwsza(e.tytul)}`);
      else if (e.typ === "kompakt") linie.push(`⇣ ${tytulKompaktu(e.status)}`);
    }
    const prosba = this.elementy.find((e) => (e.typ === "zgoda" || e.typ === "pytania") && e.numer === this.zgoda);
    return {
      polecenie: ostatnieTy?.typ === "ty" ? pierwsza(ostatnieTy.tekst) : "",
      linie: linie.slice(-5),
      komunikat: prosba?.typ === "zgoda" ? prosba.tytul : prosba?.typ === "pytania" ? t("Agent zadaje pytania ({n})", { n: prosba.pytania.length }) : "",
    };
  }
}

/** Napis karty kompaktowania (okno i kafelek Pulpitu). */
export function tytulKompaktu(status: string) {
  return status === "completed" ? t("Rozmowa skompaktowana")
    : status === "failed" ? t("Kompaktowanie nieudane")
    : status === "cancelled" ? t("Kompaktowanie przerwane")
    : t("Kompaktuję rozmowę…");
}

// mapa reaktywna: panel narysowany przed startem rozmowy (przywracanie sesji po uruchomieniu programu, ponowne
// uruchomienie) musi zauważyć, że rozmowa doszła - inaczej zostaje pusty, choć agent oddał całą historię
const rozmowy = new SvelteMap<string, Rozmowa>();

export function rozmowa(id: string) {
  return rozmowy.get(id);
}

/** Nowa (albo wyczyszczona przy ponownym starcie) rozmowa sesji. */
export function nowaRozmowa(id: string) {
  const r = new Rozmowa();
  rozmowy.set(id, r);
  return r;
}

export function usunRozmowe(id: string) {
  rozmowy.delete(id);
}

/** Prosty diff linii (LCS) do kart zmian: [znak, linia], znak: " " / "+" / "-". Duże pliki - tylko nowa treść. */
export function roznice(stary: string | null, nowy: string): [string, string][] {
  const b = nowy.replace(/\n$/, "").split("\n");
  if (stary === null) return b.map((l) => ["+", l]);
  const a = stary.replace(/\n$/, "").split("\n");
  if (a.length * b.length > 400_000) return b.map((l) => ["+", l]);
  const n = a.length, m = b.length;
  const d: number[][] = Array.from({ length: n + 1 }, () => new Array(m + 1).fill(0));
  for (let i = n - 1; i >= 0; i--) for (let j = m - 1; j >= 0; j--) d[i][j] = a[i] === b[j] ? d[i + 1][j + 1] + 1 : Math.max(d[i + 1][j], d[i][j + 1]);
  const wynik: [string, string][] = [];
  let i = 0, j = 0;
  while (i < n && j < m) {
    if (a[i] === b[j]) (wynik.push([" ", a[i]]), i++, j++);
    else if (d[i + 1][j] >= d[i][j + 1]) wynik.push(["-", a[i++]]);
    else wynik.push(["+", b[j++]]);
  }
  while (i < n) wynik.push(["-", a[i++]]);
  while (j < m) wynik.push(["+", b[j++]]);
  // długie fragmenty bez zmian zwinięte do 2 linii kontekstu
  const zmiany = wynik.map((w) => w[0] !== " ");
  return wynik.filter((_, k) => zmiany.slice(Math.max(0, k - 2), k + 3).some(Boolean));
}
