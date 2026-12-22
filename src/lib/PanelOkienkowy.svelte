<script module lang="ts">
  // Wspólne dla wszystkich okien - panel powstaje od nowa przy każdej zmianie sesji, a to ma przetrwać.
  // Gotowy HTML markdownu i policzone zmiany plików (WeakMap: znikają razem z elementem rozmowy).
  const gotowe = new WeakMap<object, { z: string; html: string }>();
  const policzone = new WeakMap<object, [string, string][]>();
  // Niewysłana wiadomość każdej sesji (id sesji -> tekst i załączniki).
  const szkice = new Map<string, { tekst: string; zalaczniki: string[]; obrazy: { typ: string; dane: string }[] }>();
</script>

<script lang="ts">
  // Panel okienkowy: rozmowa z agentem przez ACP zamiast terminala (makieta: PanelOkienkowy.dc.html). Dymki, kroki
  // agenta jako karty (klik rozwija wynik), plan, zmiany plików, prośby o zgodę; na dole pole wiadomości z „@” (pliki
  // projektu) i „/” (polecenia agenta), tryb agenta, zajęty kontekst, Przerwij.
  import { flushSync, onDestroy, tick, untrack } from "svelte";
  import HistoriaRozmow from "./HistoriaRozmow.svelte";
  import DOMPurify from "dompurify";
  import { marked } from "marked";
  import { openUrl } from "@tauri-apps/plugin-opener";
  import Pytania from "./Pytania.svelte";
  import { zarejestrujRozmowe } from "./szukajOkno";
  import { plikZLinku, sciezkaWLinii } from "./sciezki";
  import { writeText } from "@tauri-apps/plugin-clipboard-manager";
  import { open } from "@tauri-apps/plugin-dialog";
  import type { OpcjaAcp } from "./api";
  import { api } from "./api";
  import { deck, type Sesja } from "./deck.svelte";
  import { rozmowa, roznice, tytulKompaktu, type Element } from "./rozmowa.svelte";
  import { i18n, t } from "./i18n.svelte";

  let { s }: { s: Sesja } = $props();
  let historiaOtwarta = $state(false);
  const r = $derived(rozmowa(s.id));

  // panel jest w {#key s.id} - jedna sesja przez całe jego życie
  const idSesji = untrack(() => s.id);
  const szkic = szkice.get(idSesji);
  let tekst = $state(szkic?.tekst ?? "");
  let zalaczniki = $state<string[]>(szkic?.zalaczniki ?? []);
  // obrazy do wiadomości (wklejone Ctrl+V albo wybrane z dysku), jeśli agent je przyjmuje
  let obrazy = $state<{ typ: string; dane: string }[]>(szkic?.obrazy ?? []);
  onDestroy(() => {
    if (tekst || zalaczniki.length || obrazy.length) szkice.set(idSesji, { tekst, zalaczniki: $state.snapshot(zalaczniki), obrazy: $state.snapshot(obrazy) });
    else szkice.delete(idSesji);
  });
  let wiecej = $state(false);
  let lista: HTMLDivElement | undefined = $state();
  let pole: HTMLTextAreaElement | undefined = $state();
  let wDole = true;
  let wysDolu = $state(90);

  // podpowiedzi: „@” = pliki projektu, „/” na początku = polecenia agenta
  let pliki = $state<string[] | null>(null);
  let podpowiedzi = $state<{ rodzaj: "plik" | "polecenie"; slowo: string } | null>(null);
  let wybrana = $state(0);

  const IKONY: Record<string, string> = {
    read: "M6 3h8l4 4v14H6zM14 3v4h4",
    edit: "M4 20h4L19 9l-4-4L4 16zM14 6l4 4",
    delete: "M5 7h14M10 7V4h4v3M7 7l1 13h8l1-13",
    move: "M4 12h16M14 6l6 6-6 6",
    search: "M10 4a6 6 0 1 0 0 12a6 6 0 1 0 0-12zM20 20l-5.6-5.6",
    execute: "M4 5h16v14H4zM8 10l3 2-3 2M13 15h3",
    fetch: "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM3 12h18M12 3c3 3 3 15 0 18M12 3c-3 3-3 15 0 18",
    think: "M9 18h6M10 21h4M12 3a6 6 0 0 0-3.5 10.9V16h7v-2.1A6 6 0 0 0 12 3z",
    switch_mode: "M9 5h10M9 12h10M9 19h10M4 5h1M4 12h1M4 19h1",
    other: "M12 8v8M8 12h8",
  };
  const STATUS: Record<string, [string, string]> = {
    pending: ["…", "szary"],
    in_progress: ["●", "niebieski"],
    completed: ["✓", "zielony"],
    failed: ["✕", "czerwony"],
  };

  /** Ścieżka w projekcie zamiast pełnej (krócej w kartach). */
  function krotko(p: string) {
    const k = s.katalog.replace(/[\\/]+$/, "");
    return p.startsWith(k + "/") || p.startsWith(k + "\\") ? p.slice(k.length + 1) : p;
  }

  // nowa treść - przewiń na dół, jeśli użytkownik był na dole (czyta starsze - nie przeszkadzamy)
  $effect(() => {
    void r?.elementy.length;
    void (r?.elementy.at(-1) as { tekst?: string } | undefined)?.tekst;
    if (!lista || !wDole) return;
    tick().then(() => lista && (lista.scrollTop = lista.scrollHeight));
  });

  function przewinieto() {
    if (!lista) return;
    wDole = lista.scrollHeight - lista.scrollTop - lista.clientHeight < 40;
    if (!wDole && od === null) od = start;
    if (lista.scrollTop < 300 && start > 0) pokazStarsze(PORCJA, "przewiniecie");
  }

  const dopasowane = $derived.by(() => {
    if (!podpowiedzi) return [];
    const q = podpowiedzi.slowo.toLowerCase();
    if (podpowiedzi.rodzaj === "polecenie") {
      return (r?.polecenia ?? []).filter((c) => c.nazwa.toLowerCase().startsWith(q)).slice(0, 8).map((c) => ({ wartosc: c.nazwa, opis: c.opis }));
    }
    return (pliki ?? []).filter((p) => p.toLowerCase().includes(q)).slice(0, 8).map((p) => ({ wartosc: p, opis: "" }));
  });

  async function sprawdzPodpowiedzi() {
    const przed = tekst.slice(0, pole?.selectionStart ?? tekst.length);
    const malpa = przed.match(/(?:^|\s)@([^\s@]*)$/);
    const ukosnik = przed.match(/^\/(\S*)$/);
    if (malpa) {
      podpowiedzi = { rodzaj: "plik", slowo: malpa[1] };
      if (pliki === null) pliki = await api.plikiProjektu(s.katalog).catch(() => []);
    } else if (ukosnik && r?.polecenia.length) podpowiedzi = { rodzaj: "polecenie", slowo: ukosnik[1] };
    else podpowiedzi = null;
    wybrana = 0;
  }

  function wybierz(wartosc: string) {
    if (!podpowiedzi) return;
    const kursor = pole?.selectionStart ?? tekst.length;
    const przed = tekst.slice(0, kursor);
    if (podpowiedzi.rodzaj === "plik") {
      if (!zalaczniki.includes(wartosc)) zalaczniki = [...zalaczniki, wartosc];
      tekst = przed.replace(/@[^\s@]*$/, "") + tekst.slice(kursor);
    } else tekst = `/${wartosc} ` + tekst.slice(kursor);
    podpowiedzi = null;
    pole?.focus();
  }

  async function przyciskMalpy() {
    if (podpowiedzi?.rodzaj === "plik") return (podpowiedzi = null);
    podpowiedzi = { rodzaj: "plik", slowo: "" };
    if (pliki === null) pliki = await api.plikiProjektu(s.katalog).catch(() => []);
  }

  function wyslij() {
    if (!r || r.startuje || s.zakonczona || (!tekst.trim() && !zalaczniki.length && !obrazy.length)) return;
    deck.wyslijOkno(s.id, tekst, zalaczniki, obrazy);
    tekst = "";
    zalaczniki = [];
    obrazy = [];
    podpowiedzi = null;
    wDole = true;
  }

  function klawisz(e: KeyboardEvent) {
    if (podpowiedzi && dopasowane.length) {
      if (e.key === "ArrowDown" || e.key === "ArrowUp") {
        e.preventDefault();
        wybrana = (wybrana + (e.key === "ArrowDown" ? 1 : dopasowane.length - 1)) % dopasowane.length;
        return;
      }
      if (e.key === "Enter" || e.key === "Tab") {
        e.preventDefault();
        wybierz(dopasowane[wybrana].wartosc);
        return;
      }
    }
    if (e.key === "Escape") {
      e.preventDefault();
      if (podpowiedzi) podpowiedzi = null;
      else if (r?.pracuje) api.acpPrzerwij(s.id).catch(() => {});
      return;
    }
    if (e.key === "Enter" && !e.shiftKey) {
      e.preventDefault();
      wyslij();
    }
  }

  // pole rośnie z tekstem (do ~6 linii)
  $effect(() => {
    void tekst;
    if (!pole) return;
    pole.style.height = "auto";
    pole.style.height = Math.min(pole.scrollHeight, 130) + "px";
  });

  function etykietaOpcji(o: { nazwa: string; rodzaj: string }) {
    return { allow_once: t("Zezwól"), allow_always: t("Zawsze w tej sesji"), reject_once: t("Odrzuć"), reject_always: t("Nigdy") }[o.rodzaj] ?? o.nazwa;
  }

  // Rysujemy tylko koniec rozmowy: po zmianie zestawu / widoku panel powstaje od nowa, a długa rozmowa (setki
  // wiadomości z markdownem) rysowana w całości blokowała przełączanie (pomiar: 2 okna × 300 elementów ~360 ms).
  // Starsze dochodzą porcjami przy przewinięciu do góry. `od` = null - okno przesuwa się z nowymi elementami
  // (użytkownik na dole); po przewinięciu w górę początek stoi w miejscu, żeby treść nie skakała.
  const NA_START = 40;
  const PORCJA = 60;
  let od = $state<number | null>(null);
  const wszystkie = $derived(r?.elementy ?? []);
  const start = $derived(Math.min(od ?? Math.max(0, wszystkie.length - NA_START), wszystkie.length));
  const widoczne = $derived(wszystkie.slice(start));

  // Zmiany plików w kartach kroków: porównanie liczone raz na diff (WeakMap - nowy diff od agenta = nowy obiekt),
  // a długie (np. zapis nowego pliku = każda linia) rysowane do MAKS_LINII_DIFFU, reszta na kliknięcie.
  const MAKS_LINII_DIFFU = 60;
  let pelneDiffy = $state<Record<string, boolean>>({});
  function linieDiffu(d: { stary: string | null; nowy: string }) {
    let w = policzone.get(d);
    if (!w) policzone.set(d, (w = roznice(d.stary, d.nowy)));
    return w;
  }

  /** Dorysuj starsze elementy nad obecnymi, bez przesunięcia tego, co widać. */
  let doladowania = $state("");
  function pokazStarsze(ile = PORCJA, powod = "przycisk") {
    if (!lista || start === 0) return;
    if (deck.pomiar) doladowania += `${powod}@${Math.round(lista.scrollTop)}/${lista.scrollHeight}/${lista.clientHeight} `;
    const wysokosc = lista.scrollHeight;
    od = Math.max(0, start - ile);
    flushSync();
    lista.scrollTop += lista.scrollHeight - wysokosc;
  }

  // pasek szukania (lupa, Ctrl+Shift+F) szuka w tej rozmowie - w całej, więc najpierw dorysowuje resztę
  let warstwa: HTMLDivElement | undefined = $state();
  $effect(() => {
    if (lista && warstwa) return zarejestrujRozmowe(s.id, lista, warstwa, () => pokazStarsze(Infinity, "szukanie"));
  });

  // pytania agenta czekające na odpowiedź - okno przyklejone nad polem wiadomości
  const pytania = $derived(r?.elementy.find((e) => e.typ === "pytania"));

  function md(tekst: string, el?: object) {
    const z = i18n.jezyk + "\0" + tekst;
    const byl = el && gotowe.get(el);
    if (byl && byl.z === z) return byl.html;
    const html = mdBezPamieci(tekst);
    if (el) gotowe.set(el, { z, html });
    return html;
  }

  /** Markdown odpowiedzi agenta: sformatowany i oczyszczony (tekst modelu nie może sterować programem). */
  function mdBezPamieci(tekst: string) {
    const html = DOMPurify.sanitize(marked.parse(tekst, { async: false, breaks: true, gfm: true }) as string);
    // `ścieżka/do/pliku` w kodzie - wygląda na plik: klikalna (otwiera podgląd, jeśli plik istnieje)
    return html
      .replace(/<code>([^<]{1,300})<\/code>/g, (cale, w) => (sciezkaWLinii(w, 0) === w.replace(/(:\d+)+$/, "") ? `<code class="plik">${w}</code>` : cale))
      // blok kodu (polecenie, opis wydania...) - przycisk „Kopiuj” w rogu
      .replace(/<pre>/g, `<div class="blok"><button type="button" class="kopiuj-blok" data-kopiuj title="${t("Kopiuj do schowka")}">${t("Kopiuj")}</button><pre>`)
      .replace(/<\/pre>/g, "</pre></div>");
  }

  /** Do schowka + krótkie „Skopiowano ✓” na przycisku. */
  async function kopiuj(tekst: string, przycisk: HTMLElement) {
    await writeText(tekst).catch(() => {});
    // innerHTML - przycisk przy odpowiedzi ma ikonę (svg), nie tekst
    const byl = przycisk.innerHTML;
    przycisk.textContent = t("Skopiowano ✓");
    przycisk.classList.add("skopiowano");
    setTimeout(() => {
      przycisk.innerHTML = byl;
      przycisk.classList.remove("skopiowano");
    }, 1500);
  }

  /** Słowo pod kliknięciem w tekście rozmowy: tekst węzła i pozycja (WebKitGTK: caretRangeFromPoint). */
  function tekstPodKursorem(e: MouseEvent): { tekst: string; poz: number } | null {
    const d = document as Document & { caretPositionFromPoint?: (x: number, y: number) => { offsetNode: Node; offset: number } | null };
    const r = document.caretRangeFromPoint?.(e.clientX, e.clientY);
    const w = r ? { wezel: r.startContainer, poz: r.startOffset } : (() => {
      const p = d.caretPositionFromPoint?.(e.clientX, e.clientY);
      return p ? { wezel: p.offsetNode, poz: p.offset } : null;
    })();
    if (!w || w.wezel.nodeType !== Node.TEXT_NODE) return null;
    return { tekst: w.wezel.nodeValue ?? "", poz: w.poz };
  }

  // linki w odpowiedziach: WWW - przeglądarka, ścieżka pliku - podgląd SwarmDecka (nigdy nawigacja okna programu)
  function klikLinku(e: MouseEvent) {
    // „Kopiuj” przy bloku kodu: treść bloku bez przycisku
    const przycisk = (e.target as HTMLElement).closest<HTMLElement>("[data-kopiuj]");
    if (przycisk) {
      const blok = przycisk.parentElement?.querySelector("pre");
      if (blok) kopiuj(blok.textContent ?? "", przycisk);
      return;
    }
    const a = (e.target as HTMLElement).closest("a");
    if (!a) {
      // ścieżka pliku w treści (zwykły tekst albo `kod`) - jak klik w ścieżkę w terminalu: podgląd SwarmDecka;
      // nie przy zaznaczaniu tekstu i nie w przyciskach / polach
      if ((e.target as HTMLElement).closest("button, input, textarea, select, .linie, pre") || !window.getSelection()?.isCollapsed) return;
      const pod = tekstPodKursorem(e);
      const sciezka = pod && sciezkaWLinii(pod.tekst, Math.min(pod.poz, Math.max(0, pod.tekst.length - 1)));
      if (sciezka) deck.otworzPlikZTerminala(s.id, sciezka);
      return;
    }
    e.preventDefault();
    const href = a.getAttribute("href") ?? "";
    if (/^(https?|mailto):/i.test(href)) openUrl(href).catch(() => {});
    else if (href && !href.startsWith("#")) {
      const { sciezka, linia } = plikZLinku(href);
      if (sciezka) deck.otworzPlikZTerminala(s.id, sciezka, linia);
    }
  }

  // --- obrazy: wklejenie ze schowka (zrzut ekranu) albo plik z dysku
  function wklejanie(e: ClipboardEvent) {
    if (!r?.obrazy) return;
    const pliki = [...(e.clipboardData?.items ?? [])].filter((i) => i.type.startsWith("image/")).map((i) => i.getAsFile()).filter((f): f is File => !!f);
    if (!pliki.length) return;
    e.preventDefault();
    for (const f of pliki) {
      const czytnik = new FileReader();
      czytnik.onload = () => {
        const [naglowek, dane] = String(czytnik.result).split(",", 2);
        obrazy = [...obrazy, { typ: naglowek.slice(5).replace(";base64", "") || f.type, dane }];
      };
      czytnik.readAsDataURL(f);
    }
  }

  async function wybierzObraz() {
    const wybrane = await open({ multiple: true, title: t("Obraz do wiadomości"), filters: [{ name: t("Obrazy"), extensions: ["png", "jpg", "jpeg", "gif", "webp"] }] });
    for (const sciezka of Array.isArray(wybrane) ? wybrane : wybrane ? [wybrane] : []) {
      try {
        const [typ, dane] = await api.obrazBase64(sciezka);
        obrazy = [...obrazy, { typ, dane }];
      } catch (e) {
        r?.info(String(e), "blad");
      }
    }
  }

  // --- opcje sesji od agenta: model, myślenie, tryb na wierzchu; reszta pod „⋯”
  const GLOWNE = ["model", "thought_level", "mode"];
  const opcjeGlowne = $derived((r?.opcje ?? []).filter((o) => GLOWNE.includes(o.category ?? "")).sort((a, b) => GLOWNE.indexOf(a.category ?? "") - GLOWNE.indexOf(b.category ?? "")));
  const opcjeReszta = $derived((r?.opcje ?? []).filter((o) => !GLOWNE.includes(o.category ?? "")));
  const ETYKIETY: Record<string, () => string> = { model: () => t("Model"), thought_level: () => t("Myślenie"), mode: () => t("Tryb") };

  /** Nazwa wybranej wartości (krótko): „Default (recommended)” z opisem „Opus 5.5” -> „Domyślny (Opus 5.5)”. */
  function nazwaWyboru(o: OpcjaAcp) {
    const w = listaOpcji(o).find((x) => x.value === String(o.currentValue));
    if (!w) return String(o.currentValue);
    return w.value === "default" && w.description ? t("Domyślny ({nazwa})", { nazwa: w.description }) : w.name;
  }

  // kontekst rozmowy: ile zostało (tokeny i koszt w dymku)
  const zostalo = $derived(r?.kontekst !== null && r?.kontekst !== undefined ? Math.max(0, 100 - r.kontekst) : null);
  const tys = (n: number) => (n >= 1000 ? `${Math.round(n / 1000)} ${t("tys.")}` : String(n));
  const dymekKontekstu = $derived(
    r?.uzycie
      ? t("Zajęte {uzyte} z {rozmiar} tokenów kontekstu.", { uzyte: tys(r.uzycie.uzyte), rozmiar: tys(r.uzycie.rozmiar) }) +
          (r.uzycie.koszt !== null ? " " + t("Koszt rozmowy: {koszt} $ (przy planie Pro / Max to tylko szacunek).", { koszt: r.uzycie.koszt.toFixed(2) }) : "") +
          " " + t("Gdy kontekst się kończy, agent skraca rozmowę (/compact).")
      : "",
  );

  function listaOpcji(o: OpcjaAcp) {
    return (o.options ?? []).flatMap((x) => ("group" in x ? x.options : [x]));
  }

  async function zmienOpcje(o: OpcjaAcp, wartosc: string | boolean) {
    try {
      const nowe = await api.acpOpcja(s.id, o.id, wartosc);
      // agent zwykle oddaje wszystkie opcje (wybór modelu zmienia np. dostępne poziomy myślenia); pusto - tylko ta
      if (r && Array.isArray(nowe) && nowe.length) r.opcje = nowe;
      else o.currentValue = wartosc;
      // czat Ollama / LiteLLM: wybrany model widać w nagłówku i wraca po ponownym uruchomieniu
      if (o.id === "model" && s.adresCzatu && typeof wartosc === "string") s.model = wartosc;
    } catch (e) {
      r?.info(String(e), "blad");
    }
  }

  /** Ta sama wiadomość jeszcze raz - z plikami i obrazami (obrazy trzymane jako data:...;base64,...). */
  function wyslijPonownie(e: Extract<Element, { typ: "ty" }>) {
    const obrazy = (e.obrazy ?? []).map((u) => {
      const m = u.match(/^data:([^;]+);base64,(.*)$/);
      return m ? { typ: m[1], dane: m[2] } : null;
    }).filter((o): o is { typ: string; dane: string } => !!o);
    deck.wyslijOkno(s.id, e.tekst, e.pliki, obrazy);
  }

  function krokOtwieralny(e: Extract<Element, { typ: "krok" }>) {
    return !!e.tekst || e.diffy.length > 0;
  }

  /** Tytuł kroku podzielony wokół ścieżki pliku („Read /tmp/a.png” -> ["Read ", "/tmp/a.png", ""]) - ścieżka
   *  jest linkiem do podglądu; null = ścieżki nie ma w tytule. */
  function czesciTytulu(e: Extract<Element, { typ: "krok" }>): [string, string, string] | null {
    if (!e.sciezka) return null;
    for (const c of [e.sciezka, krotko(e.sciezka)]) {
      const i = e.tytul.indexOf(c);
      if (i >= 0) return [e.tytul.slice(0, i), c, e.tytul.slice(i + c.length)];
    }
    return null;
  }

  function otworzZKroku(ev: Event, sciezka: string, linia?: number | null) {
    ev.stopPropagation();
    deck.otworzPlikZTerminala(s.id, sciezka, linia ?? null);
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="okno" onpointerdown={() => deck.aktywuj(s.id)}>
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="rozmowa" data-pokazane={widoczne.length} data-wszystkie={wszystkie.length} data-doladowania={doladowania} bind:this={lista} onscroll={przewinieto} onclick={klikLinku}>
    <!-- podświetlenia szukania (rysuje je szukajOkno.ts) -->
    <div class="warstwa" bind:this={warstwa} aria-hidden="true"></div>
    {#if r?.startuje}
      <div class="info">{r.wczytuje ? t("Wczytuję rozmowę…") : t("Uruchamiam agenta…")}</div>
    {/if}
    {#if start > 0}
      <button type="button" class="starsze" onclick={() => pokazStarsze()}>{t("Pokaż wcześniejsze ({n})", { n: start })}</button>
    {/if}
    {#each widoczne as e, i (start + i)}
      {#if e.typ === "ty"}
        <div class="ty">
          {#if e.tekst}
            <div class="wiersz-ty">
              <!-- po najechaniu: kopiuj tekst / wyślij jeszcze raz (np. po błędzie albo przerwaniu) -->
              <span class="akcje-ty">
                <button type="button" title={t("Wyślij ponownie")} aria-label={t("Wyślij ponownie")} onclick={() => wyslijPonownie(e)}>
                  <svg viewBox="0 0 24 24" width="12" height="12" aria-hidden="true"><path d="M20 11a8 8 0 1 0-2.3 5.7" /><path d="M20 4v7h-7" /></svg>
                </button>
                <button type="button" title={t("Kopiuj")} aria-label={t("Kopiuj")} onclick={(ev) => kopiuj(e.tekst, ev.currentTarget)}>
                  <svg viewBox="0 0 24 24" width="12" height="12" aria-hidden="true"><rect x="8" y="8" width="12" height="12" rx="2" /><path d="M16 8V6a2 2 0 0 0-2-2H6a2 2 0 0 0-2 2v8a2 2 0 0 0 2 2h2" /></svg>
                </button>
              </span>
              <div class="dymek">{e.tekst}</div>
            </div>
          {/if}
          {#if e.obrazy?.length}<span class="miniatury">{#each e.obrazy as o, j (j)}<img src={o} alt={t("Obraz {n}", { n: j + 1 })} />{/each}</span>{/if}
          {#if e.pliki.length}<span class="pliki">{e.pliki.map((p) => "@" + p).join(" ")}</span>{/if}
        </div>
      {:else if e.typ === "tekst"}
        {#if e.tekst.trim()}
          {#if e.mysl}<div class="tekst mysl">{e.tekst.trim()}</div>
          {:else}
            <div class="wiadomosc">
              <div class="tekst md">{@html md(e.tekst.trim(), e)}</div>
              <button type="button" class="kopiuj-wiad" title={t("Kopiuj całą odpowiedź (Markdown)")} aria-label={t("Kopiuj całą odpowiedź (Markdown)")} onclick={(ev) => kopiuj(e.tekst.trim(), ev.currentTarget)}>
                <svg viewBox="0 0 24 24" width="12" height="12" aria-hidden="true"><rect x="8" y="8" width="12" height="12" rx="2" /><path d="M16 8V6a2 2 0 0 0-2-2H6a2 2 0 0 0-2 2v8a2 2 0 0 0 2 2h2" /></svg>
              </button>
            </div>
          {/if}
        {/if}
      {:else if e.typ === "krok"}
        {@const st = STATUS[e.status] ?? STATUS.pending}
        {@const cz = czesciTytulu(e)}
        <div class="karta">
          <!-- nie „disabled”: w wyłączonym przycisku nie działałby klik w link ścieżki -->
          <button type="button" class="krok" class:nieaktywny={!krokOtwieralny(e)} aria-disabled={!krokOtwieralny(e)} title={krokOtwieralny(e) ? t("Klik - pokaż / schowaj szczegóły") : ""} onclick={() => krokOtwieralny(e) && (e.otwarty = !e.otwarty)}>
            <svg viewBox="0 0 24 24" width="13" height="13" aria-hidden="true"><path d={IKONY[e.rodzaj] ?? IKONY.other} /></svg>
            <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
            <span class="tytul">{#if cz}{cz[0]}<span class="link-pliku" title={t("Otwórz plik w podglądzie")} onclick={(ev) => otworzZKroku(ev, e.sciezka, e.linia)}>{cz[1]}</span>{cz[2]}{:else if e.rodzaj === "switch_mode" && e.tytul === "Approve Plan"}{t("Plan do zatwierdzenia")}{:else}{e.tytul}{/if}</span>
            {#if e.sciezka && !cz}
              <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
              <span class="sciezka link-pliku" title={t("Otwórz plik w podglądzie")} onclick={(ev) => otworzZKroku(ev, e.sciezka, e.linia)}>{krotko(e.sciezka)}</span>
            {/if}
            <span class="status {st[1]}" class:pulsuje={e.status === "in_progress"}>{st[0]}</span>
            {#if krokOtwieralny(e)}<span class="strzalka">{e.otwarty ? "▾" : "▸"}</span>{/if}
          </button>
          {#if e.otwarty}
            {#each e.diffy as d, j (j)}
              {@const linie = linieDiffu(d)}
              {@const klucz = `${e.id}:${j}`}
              <div class="diff">
                <div class="diff-gora">
                  <span class="sciezka">{krotko(d.sciezka)}</span>
                  {#if d.stary === null}<span class="nowy">{t("nowy plik")}</span>{/if}
                  <button type="button" class="maly" title={t("Otwórz plik w podglądzie")} onclick={() => deck.otworzPlik(d.sciezka)}>{t("Podgląd")}</button>
                </div>
                <div class="linie">
                  {#each pelneDiffy[klucz] ? linie : linie.slice(0, MAKS_LINII_DIFFU) as [znak, l], k (k)}<div class="linia" class:plus={znak === "+"} class:minus={znak === "-"}>{znak} {l}</div>{/each}
                </div>
                {#if linie.length > MAKS_LINII_DIFFU && !pelneDiffy[klucz]}
                  <button type="button" class="reszta-diffu" onclick={() => (pelneDiffy[klucz] = true)}>{t("Pokaż jeszcze {n} linii", { n: linie.length - MAKS_LINII_DIFFU })}</button>
                {/if}
              </div>
            {/each}
            <!-- plan do zatwierdzenia to Markdown (nagłówki, listy) - sformatowany; wynik polecenia zostaje tekstem -->
            {#if e.tekst && e.rodzaj === "switch_mode"}<div class="tekst md plan-md">{@html md(e.tekst, e)}</div>
            {:else if e.tekst}<pre class="wynik">{e.tekst}</pre>{/if}
          {/if}
        </div>
      {:else if e.typ === "plan"}
        <div class="karta plan">
          <span class="naglowek">{t("Plan agenta")}</span>
          {#each e.punkty as p, j (j)}
            <span class="punkt {p.status}"><span class="znak"></span>{p.tresc}</span>
          {/each}
        </div>
      {:else if e.typ === "zgoda"}
        <div class="zgoda">
          <span>{t("Agent prosi o zgodę: {co}", { co: e.tytul })}</span>
          <div class="przyciski">
            {#each e.opcje as o (o.id)}
              <button type="button" class={o.rodzaj} onclick={() => deck.zgodaOkno(s.id, e.numer, o)}>{etykietaOpcji(o)}</button>
            {/each}
          </div>
        </div>
      {:else if e.typ === "pytania"}
        <div class="info czeka">? {t("Agent zadaje pytania - odpowiedz poniżej.")}</div>
      {:else if e.typ === "info"}
        <div class="info {e.rodzaj}">{e.tekst}</div>
      {:else if e.typ === "kompakt"}
        <!-- kompaktowanie rozmowy: streszczenie (to, co agent pamięta z wcześniejszej części) zwinięte -->
        {@const st = STATUS[e.status] ?? (e.status === "cancelled" ? STATUS.failed : STATUS.pending)}
        {@const da = !!(e.streszczenie.trim() || e.blad)}
        <div class="karta kompakt">
          <button type="button" class="krok" class:nieaktywny={!da} aria-disabled={!da} title={da ? t("Klik - pokaż / schowaj streszczenie") : ""} onclick={() => da && (e.otwarty = !e.otwarty)}>
            <svg viewBox="0 0 24 24" width="13" height="13" aria-hidden="true"><path d="M4 4h16M4 20h16M12 7v10M8 10l4-3 4 3M8 14l4 3 4-3" /></svg>
            <span class="tytul">{tytulKompaktu(e.status)}{#if e.blad}: {e.blad}{/if}</span>
            <span class="status {st[1]}" class:pulsuje={e.status === "in_progress"}>{st[0]}</span>
            {#if da}<span class="strzalka">{e.otwarty ? "▾" : "▸"}</span>{/if}
          </button>
          {#if e.otwarty && e.streszczenie.trim()}
            <div class="streszczenie tekst md">{@html md(e.streszczenie.trim(), e)}</div>
          {/if}
        </div>
      {:else if e.typ === "komunikat"}
        <div class="komunikat {e.waga}" role="note">
          <span class="ikona-kom">{e.waga === "error" ? "✕" : e.waga === "warning" ? "⚠" : "ℹ"}</span>
          <span><b>{e.tytul}</b>{#if e.opis}<span class="opis-kom">{e.opis}</span>{/if}</span>
        </div>
      {/if}
    {/each}
    {#if r?.pracuje && r.zgoda === null}
      <div class="info niebieski">● {t("Agent pracuje…")}</div>
    {/if}
  </div>

  {#if pytania?.typ === "pytania"}
    {#key pytania.numer}<Pytania id={s.id} numer={pytania.numer} pytania={pytania.pytania} />{/key}
  {/if}

  {#if podpowiedzi && (dopasowane.length || podpowiedzi.rodzaj === "plik")}
    <div class="podpowiedzi" style:bottom="{wysDolu + 4}px" role="listbox" aria-label={podpowiedzi.rodzaj === "plik" ? t("Dołącz plik") : t("Polecenia agenta")}>
      {#each dopasowane as d, j (d.wartosc)}
        <button type="button" role="option" aria-selected={j === wybrana} class:wybrana={j === wybrana} onmousedown={(ev) => (ev.preventDefault(), wybierz(d.wartosc))}>
          <span class="wartosc">{podpowiedzi.rodzaj === "polecenie" ? "/" : ""}{d.wartosc}</span>{#if d.opis}<span class="opis">{d.opis}</span>{/if}
        </button>
      {:else}
        <span class="pusto">{pliki === null ? t("Wczytuję pliki…") : t("Brak pasujących plików")}</span>
      {/each}
    </div>
  {/if}

  <div class="dol" bind:clientHeight={wysDolu}>
    {#if r?.konto?.stan === "unauthenticated"}
      <!-- agent zgłosił brak logowania: logowanie w terminalu pod panelem, potem kolejna wiadomość już działa -->
      <div class="logowanie">
        <span>{s.zakonczona ? t("Agent nie jest zalogowany - zaloguj się, potem uruchom sesję ponownie.") : t("Agent nie jest zalogowany - zaloguj się, potem wyślij wiadomość jeszcze raz.")}</span>
        {#if deck.polecenieLogowania(s.id)}
          <button type="button" onclick={() => deck.zalogujAgenta(s.id)} title={deck.polecenieLogowania(s.id) ?? ""}>{t("Zaloguj")}</button>
        {/if}
        {#if s.zakonczona}
          <button type="button" class="drugi" onclick={() => deck.uruchomPonownie(s.id)}>{t("Uruchom ponownie")}</button>
        {/if}
      </div>
    {/if}
    {#if zalaczniki.length || obrazy.length}
      <div class="zalaczniki">
        {#each obrazy as o, j (j)}
          <span class="obraz"><img src="data:{o.typ};base64,{o.dane}" alt={t("Obraz {n}", { n: j + 1 })} /><button type="button" aria-label={t("Usuń załącznik")} onclick={() => (obrazy = obrazy.filter((_, k) => k !== j))}>✕</button></span>
        {/each}
        {#each zalaczniki as z (z)}
          <span class="zalacznik">@{z}<button type="button" aria-label={t("Usuń załącznik")} onclick={() => (zalaczniki = zalaczniki.filter((x) => x !== z))}>✕</button></span>
        {/each}
      </div>
    {/if}
    <div class="pole">
      <textarea
        bind:this={pole}
        bind:value={tekst}
        rows="1"
        spellcheck="false"
        disabled={s.zakonczona}
        placeholder={s.zakonczona ? t("Sesja zakończona - uruchom ją ponownie w nagłówku") : t("Napisz do agenta… (@ - plik, / - polecenia agenta)")}
        aria-label={t("Wiadomość do agenta")}
        oninput={sprawdzPodpowiedzi}
        onkeydown={klawisz}
        onpaste={wklejanie}
        onfocus={() => deck.aktywuj(s.id)}
      ></textarea>
      {#if r?.pracuje}
        <button type="button" class="przerwij" title={t("Przerwij pracę agenta (Esc)")} onclick={() => api.acpPrzerwij(s.id).catch(() => {})}>{t("Przerwij")}</button>
      {/if}
      <button type="button" class="wyslij" aria-label={t("Wyślij")} title={t("Wyślij (Enter, nowa linia: Shift+Enter)")} disabled={!r || r.startuje || s.zakonczona} onclick={wyslij}>
        <svg viewBox="0 0 24 24" width="14" height="14" aria-hidden="true"><path d="M12 19V5M6 11l6-6 6 6" /></svg>
      </button>
    </div>
    <div class="opcje">
      {#if r?.historia}
        <span class="kotwica">
          <button type="button" class="maly" class:wlaczony={historiaOtwarta} disabled={r.pracuje} title={r.pracuje ? t("Dostępne, gdy agent skończy") : t("Wcześniejsze rozmowy w tym projekcie")} onclick={() => (historiaOtwarta = !historiaOtwarta)}>
            <svg viewBox="0 0 24 24" width="11" height="11" aria-hidden="true"><path d="M3 12a9 9 0 1 0 3-6.7L3 8" /><path d="M3 3v5h5M12 7v5l3 2" /></svg>{t("Historia")}
          </button>
          {#if historiaOtwarta}<HistoriaRozmow {s} zamknij={() => (historiaOtwarta = false)} />{/if}
        </span>
      {/if}
      <button type="button" class="maly" class:wlaczony={podpowiedzi?.rodzaj === "plik"} title={t("Dołącz plik z projektu")} onclick={przyciskMalpy}>@ {t("plik")}</button>
      {#if r?.obrazy}
        <button type="button" class="maly" title={t("Dołącz obraz z dysku (albo wklej zrzut ekranu Ctrl+V)")} onclick={wybierzObraz}>+ {t("obraz")}</button>
      {/if}
      {#each opcjeGlowne as o (o.id)}
        <label class="tryb" title={o.description ?? o.name}>
          <span>{(ETYKIETY[o.category ?? ""] ?? (() => o.name))()}:</span>
          {#if o.type === "boolean"}
            <input type="checkbox" checked={o.currentValue === true} onchange={(ev) => zmienOpcje(o, ev.currentTarget.checked)} />
          {:else}
            <span class="wybor">{nazwaWyboru(o)}<span class="strzalka">▾</span>
              <select value={String(o.currentValue)} onchange={(ev) => zmienOpcje(o, ev.currentTarget.value)}>
                {#each listaOpcji(o) as w (w.value)}<option value={w.value} title={w.description ?? ""}>{w.name}{w.description && w.value !== "default" ? "" : w.description ? ` (${w.description})` : ""}</option>{/each}
              </select>
            </span>
          {/if}
        </label>
      {/each}
      {#if r && r.tryby.length && !(r.opcje ?? []).some((o) => o.category === "mode")}
        <label class="tryb" title={t("Tryb agenta - kiedy pyta o zgodę")}>
          <span>{t("Tryb")}:</span>
          <span class="wybor">{r.tryby.find((m) => m.id === r?.tryb)?.nazwa ?? r.tryb}<span class="strzalka">▾</span>
            <select value={r.tryb} onchange={(ev) => api.acpTryb(s.id, ev.currentTarget.value).then(() => r && (r.tryb = (ev.target as HTMLSelectElement).value)).catch(() => {})}>
              {#each r.tryby as m (m.id)}<option value={m.id} title={m.opis}>{m.nazwa}</option>{/each}
            </select>
          </span>
        </label>
      {/if}
      {#if opcjeReszta.length}
        <button type="button" class="maly" class:wlaczony={wiecej} title={t("Więcej ustawień agenta")} onclick={() => (wiecej = !wiecej)}>⋯</button>
      {/if}
      <span class="odstep"></span>
      {#if zostalo !== null}
        <span class="kontekst" class:malo={zostalo < 20} class:krytycznie={zostalo < 10} title={dymekKontekstu}>
          <span class="pasek"><span style:width="{100 - zostalo}%"></span></span>{t("zostało {n}%", { n: zostalo })}
        </span>
      {/if}
    </div>
    {#if wiecej && opcjeReszta.length}
      <div class="opcje reszta">
        {#each opcjeReszta as o (o.id)}
          <label class="tryb" title={o.description ?? o.name}>
            <span>{o.name}:</span>
            {#if o.type === "boolean"}
              <input type="checkbox" checked={o.currentValue === true} onchange={(ev) => zmienOpcje(o, ev.currentTarget.checked)} />
            {:else}
              <span class="wybor">{nazwaWyboru(o)}<span class="strzalka">▾</span>
                <select value={String(o.currentValue)} onchange={(ev) => zmienOpcje(o, ev.currentTarget.value)}>
                  {#each listaOpcji(o) as w (w.value)}<option value={w.value} title={w.description ?? ""}>{w.name}</option>{/each}
                </select>
              </span>
            {/if}
          </label>
        {/each}
      </div>
    {/if}
  </div>
</div>

<style>
  .okno { flex: 1; min-height: 0; display: flex; flex-direction: column; position: relative; background: #15181b; }
  .warstwa { position: absolute; left: 0; top: 0; width: 0; height: 0; pointer-events: none; z-index: 2; }
  .warstwa :global(.trafienie) { position: absolute; border-radius: 2px; background: #f0b45355; }
  .warstwa :global(.trafienie.biezace) { background: #f0b45399; outline: 1px solid var(--bursztyn); }
  .rozmowa { position: relative; flex: 1; min-height: 0; overflow: auto; padding: 12px 16px; display: flex; flex-direction: column; gap: 8px; font-size: 13px; line-height: 1.55; }
  .ty { align-self: flex-end; max-width: 78%; display: flex; flex-direction: column; align-items: flex-end; gap: 4px; }
  .wiersz-ty { display: flex; align-items: flex-start; gap: 4px; min-width: 0; }
  .akcje-ty { display: flex; gap: 2px; padding-top: 4px; opacity: 0; flex: none; }
  .wiersz-ty:hover .akcje-ty, .akcje-ty:has(:global(.skopiowano)) { opacity: 1; }
  .akcje-ty button { height: 22px; min-width: 24px; display: grid; place-items: center; padding: 0 4px; border-radius: 5px; border: 1px solid transparent; background: transparent; color: var(--szary); cursor: pointer; }
  .akcje-ty button:hover { border-color: var(--ramka-jasna); background: var(--karta); color: var(--tekst); }
  .akcje-ty button:global(.skopiowano) { color: var(--zielony); font-size: 11px; }
  .akcje-ty svg { fill: none; stroke: currentColor; stroke-width: 2; stroke-linecap: round; stroke-linejoin: round; }
  .dymek { padding: 8px 12px; border-radius: 12px 12px 3px 12px; background: var(--akcent-tlo); border: 1px solid #2b5876; white-space: pre-wrap; overflow-wrap: anywhere; }
  .pliki { color: var(--szary); font-family: var(--mono); font-size: 11px; overflow-wrap: anywhere; }
  .tekst { color: #d5dadf; white-space: pre-wrap; overflow-wrap: anywhere; user-select: text; }
  .tekst.md { white-space: normal; }
  .md :global(p) { margin: 0 0 6px; }
  .md :global(p:last-child) { margin-bottom: 0; }
  .md :global(h1), .md :global(h2), .md :global(h3), .md :global(h4) { margin: 8px 0 4px; font-size: 13.5px; }
  .md :global(ul), .md :global(ol) { margin: 2px 0 6px; padding-left: 20px; }
  .md :global(li) { margin: 1px 0; }
  .md :global(code.plik) { cursor: pointer; }
  .md :global(code.plik:hover) { text-decoration: underline; color: var(--akcent-jasny); }
  .md :global(code) { padding: 1px 4px; border-radius: 4px; background: #ffffff12; font-family: var(--mono); font-size: 12px; }
  .md :global(pre) { margin: 4px 0 8px; padding: 8px 10px; border-radius: 6px; background: #0f1114; overflow: auto; }
  .md :global(.blok) { position: relative; }
  .md :global(.kopiuj-blok) { position: absolute; top: 6px; right: 6px; height: 22px; padding: 0 8px; border-radius: 5px; border: 1px solid var(--ramka-jasna); background: #262a30cc; color: var(--tekst-2); font-family: inherit; font-size: 11px; cursor: pointer; opacity: 0.7; }
  .md :global(.kopiuj-blok:hover) { opacity: 1; color: var(--tekst); }
  .md :global(.kopiuj-blok.skopiowano) { opacity: 1; color: var(--zielony); border-color: #5fd38d66; }
  .wiadomosc { position: relative; }
  .kopiuj-wiad { position: absolute; top: -2px; right: -4px; width: 24px; height: 22px; display: grid; place-items: center; padding: 0; border-radius: 5px; border: 1px solid transparent; background: transparent; color: var(--szary); cursor: pointer; opacity: 0; }
  .wiadomosc:hover .kopiuj-wiad { opacity: 1; }
  .kopiuj-wiad:hover { border-color: var(--ramka-jasna); background: var(--karta); color: var(--tekst); }
  .kopiuj-wiad:global(.skopiowano) { opacity: 1; width: auto; padding: 0 6px; color: var(--zielony); font-size: 11px; }
  .kopiuj-wiad svg { fill: none; stroke: currentColor; stroke-width: 2; stroke-linejoin: round; }
  .md :global(pre code) { padding: 0; background: none; }
  .md :global(a) { color: var(--akcent-jasny); }
  .md :global(table) { border-collapse: collapse; margin: 4px 0 8px; font-size: 12.5px; }
  .md :global(th), .md :global(td) { border: 1px solid #353b43; padding: 3px 8px; text-align: left; }
  .md :global(blockquote) { margin: 4px 0; padding-left: 10px; border-left: 3px solid #353b43; color: var(--tekst-2); }
  .tekst.mysl { color: var(--szary); font-size: 12px; font-style: italic; max-height: 4.8em; overflow: hidden; }
  .karta { border-radius: 8px; border: 1px solid #2c3138; background: var(--tlo); min-width: 0; }
  .krok { width: 100%; display: flex; align-items: center; gap: 8px; min-height: 30px; padding: 4px 10px; border: none; background: transparent; color: #c9cfd6; font-size: 12.5px; text-align: left; cursor: pointer; }
  .krok.nieaktywny { cursor: default; }
  .link-pliku { cursor: pointer; text-decoration: underline dotted #6b737d; text-underline-offset: 3px; }
  .link-pliku:hover { color: var(--akcent-jasny); text-decoration-color: currentColor; }
  .krok svg { flex: none; fill: none; stroke: var(--szary); stroke-width: 2; stroke-linecap: round; stroke-linejoin: round; }
  .tytul { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .sciezka { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-family: var(--mono); font-size: 11.5px; color: var(--tekst-2); }
  .krok .tytul + .status { margin-left: auto; }
  .status { flex: none; font-size: 11.5px; }
  .status.zielony { color: var(--zielony); }
  .status.niebieski { color: var(--akcent); }
  .status.czerwony { color: #f47c84; }
  .status.szary { color: var(--szary); }
  .pulsuje { animation: puls 1.2s ease-in-out infinite; }
  @keyframes puls { 50% { opacity: 0.35; } }
  .strzalka { flex: none; width: 10px; color: var(--szary-2); font-size: 10px; }
  .plan-md { margin: 0 10px 10px; padding: 4px 12px; border-radius: 6px; background: #1f2328; max-height: 60vh; overflow: auto; user-select: text; }
  .wynik { margin: 0 10px 10px; padding: 8px 10px; border-radius: 6px; background: #0f1114; font-family: var(--mono); font-size: 11.5px; line-height: 1.6; color: #c9cfd6; white-space: pre-wrap; overflow-wrap: anywhere; max-height: 260px; overflow: auto; user-select: text; }
  .diff { margin: 0 10px 10px; border-radius: 6px; border: 1px solid #2c3138; overflow: hidden; }
  .diff-gora { display: flex; align-items: center; gap: 8px; height: 28px; padding: 0 6px 0 10px; border-bottom: 1px solid #2c3138; }
  .nowy { color: var(--zielony); font-size: 11px; }
  .linie { padding: 4px 0; font-family: var(--mono); font-size: 11.5px; line-height: 1.6; max-height: 320px; overflow: auto; background: #0f1114; user-select: text; }
  .linia { padding: 0 10px; white-space: pre; color: var(--szary); }
  .linia.plus { color: var(--zielony); background: #5fd38d14; }
  .linia.minus { color: #f47c84; background: #f47c8414; }
  .plan { padding: 8px 12px; display: flex; flex-direction: column; gap: 3px; }
  .plan .naglowek { color: var(--szary); font-size: 11.5px; font-weight: 600; }
  .punkt { display: flex; align-items: center; gap: 8px; font-size: 12.5px; color: var(--tekst-2); }
  .punkt .znak { width: 10px; height: 10px; border-radius: 5px; flex: none; box-sizing: border-box; border: 1.5px solid var(--szary-2); }
  .punkt.in_progress { color: var(--tekst); }
  .punkt.in_progress .znak { border: 2px solid var(--akcent); }
  .punkt.completed { color: var(--szary); text-decoration: line-through; }
  .punkt.completed .znak { border: none; background: var(--zielony); }
  .zgoda { padding: 10px 12px; border-radius: 8px; border: 1px solid #8a6a33; background: #2a2620; display: flex; flex-direction: column; gap: 8px; color: #f0d29a; overflow-wrap: anywhere; }
  .przyciski { display: flex; flex-wrap: wrap; gap: 6px; }
  .przyciski button { height: 28px; padding: 0 12px; border-radius: 6px; font-size: 12px; cursor: pointer; border: 1px solid #8a6a33; background: transparent; color: #f0d29a; }
  .przyciski .allow_once { border: none; background: var(--bursztyn); color: #241a08; font-weight: 700; }
  .przyciski .reject_once, .przyciski .reject_always { border-color: #6b3a3f; color: #f47c84; }
  .logowanie { display: flex; align-items: center; gap: 10px; margin-bottom: 6px; padding: 6px 8px 6px 12px; border-radius: 7px; border: 1px solid #6b5426; background: #2a2418; color: #f3d39a; font-size: 12.5px; }
  .logowanie span { flex: 1; }
  .logowanie button.drugi { background: transparent; border: 1px solid #6b5426; color: #f3d39a; font-weight: 600; }
  .logowanie button { height: 26px; padding: 0 12px; border: none; border-radius: 6px; background: var(--bursztyn); color: #241a08; font-weight: 700; font-size: 12px; cursor: pointer; }
  .kompakt .streszczenie { max-height: 420px; overflow: auto; padding: 6px 14px 10px; border-top: 1px solid var(--ramka); font-size: 12.5px; }
  .komunikat { display: flex; gap: 10px; align-items: flex-start; padding: 8px 12px; border-radius: 8px; border: 1px solid #2f4a5c; background: #18242d; font-size: 12.5px; color: var(--tekst-2); }
  .komunikat.warning { border-color: #6b5426; background: #2a2418; color: #f3d39a; }
  .komunikat.error { border-color: #6b2f35; background: #2a1719; color: #f4b4b9; }
  .komunikat b { font-weight: 600; }
  .opis-kom { display: block; margin-top: 2px; color: inherit; opacity: 0.85; white-space: pre-wrap; overflow-wrap: anywhere; user-select: text; }
  .ikona-kom { flex: none; width: 14px; text-align: center; }
  .reszta-diffu { display: block; width: 100%; border: none; border-top: 1px solid var(--ramka); background: transparent; color: var(--szary); padding: 3px 10px; font-size: 11.5px; text-align: left; cursor: pointer; }
  .reszta-diffu:hover { color: var(--tekst-2); background: #ffffff08; }
  .starsze { align-self: center; flex: none; border: 1px solid var(--ramka); background: transparent; color: var(--szary); border-radius: 6px; padding: 3px 10px; font-size: 11.5px; cursor: pointer; }
  .starsze:hover { color: var(--tekst-2); border-color: var(--ramka-jasna); }
  .info { font-size: 12px; color: var(--szary); white-space: pre-wrap; overflow-wrap: anywhere; }
  .info.ok { color: var(--zielony); }
  .info.nie, .info.blad { color: #f47c84; }
  .info.niebieski { color: var(--akcent); }
  .info.czeka { color: var(--bursztyn); }
  .podpowiedzi { position: absolute; left: 12px; right: 12px; max-width: 420px; max-height: 240px; overflow: auto; padding: 4px; border-radius: 8px; border: 1px solid var(--ramka-jasna); background: var(--karta); box-shadow: 0 10px 30px #0009; display: flex; flex-direction: column; z-index: 3; }
  .podpowiedzi button { display: flex; align-items: center; gap: 10px; min-height: 26px; padding: 0 8px; border: none; border-radius: 5px; background: transparent; color: #c9cfd6; text-align: left; cursor: pointer; }
  .podpowiedzi button.wybrana, .podpowiedzi button:hover { background: #ffffff10; }
  .wartosc { font-family: var(--mono); font-size: 12px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .podpowiedzi .opis { color: var(--szary); font-size: 11.5px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .pusto { color: var(--szary); font-size: 12px; padding: 4px 8px; }
  .dol { flex: none; padding: 8px 10px 10px; border-top: 1px solid #2c3138; background: var(--tlo); display: flex; flex-direction: column; gap: 6px; }
  .zalaczniki { display: flex; flex-wrap: wrap; gap: 4px; }
  .zalacznik { display: flex; align-items: center; gap: 4px; height: 22px; padding: 0 4px 0 8px; border-radius: 5px; background: #ffffff10; font-family: var(--mono); font-size: 11.5px; color: #c9cfd6; }
  .zalacznik button { width: 16px; height: 16px; border: none; background: transparent; color: var(--szary); font-size: 10px; cursor: pointer; }
  .pole { display: flex; align-items: flex-end; gap: 6px; padding: 4px 4px 4px 10px; border-radius: 8px; border: 1px solid var(--ramka-jasna); background: #15181b; }
  .pole:focus-within { border-color: var(--akcent); }
  textarea { flex: 1; min-width: 0; min-height: 28px; max-height: 130px; padding: 5px 0; border: none; outline: none; resize: none; background: transparent; color: var(--tekst); font-family: inherit; font-size: 13px; line-height: 1.4; }
  .wyslij { width: 30px; height: 28px; flex: none; border-radius: 6px; border: none; background: var(--akcent); color: #0b1a24; display: grid; place-items: center; cursor: pointer; }
  .wyslij:disabled { opacity: 0.4; cursor: default; }
  .wyslij svg { fill: none; stroke: currentColor; stroke-width: 2.4; stroke-linecap: round; stroke-linejoin: round; }
  .przerwij { height: 28px; flex: none; padding: 0 12px; border-radius: 6px; border: 1px solid #6b3a3f; background: transparent; color: #f47c84; font-size: 12px; cursor: pointer; }
  .opcje { display: flex; align-items: center; gap: 6px; font-size: 11.5px; flex-wrap: wrap; }
  .opcje.reszta { padding-top: 2px; }
  .wybor { position: relative; display: inline-flex; align-items: center; gap: 4px; height: 22px; padding: 0 6px 0 8px; border-radius: 5px; border: 1px solid var(--ramka-jasna); background: var(--karta); color: #c9cfd6; white-space: nowrap; }
  .wybor:hover { border-color: var(--szary); }
  .wybor:focus-within { border-color: var(--akcent); }
  .strzalka { color: var(--szary); font-size: 9px; }
  .wybor select { position: absolute; inset: 0; width: 100%; height: 100%; opacity: 0; cursor: pointer; border: none; }
  .kontekst { display: inline-flex; align-items: center; gap: 6px; white-space: nowrap; cursor: help; }
  .kontekst .pasek { width: 40px; height: 5px; border-radius: 3px; background: #ffffff14; overflow: hidden; }
  .kontekst .pasek span { display: block; height: 100%; background: var(--akcent); }
  .kontekst.malo { color: var(--bursztyn); }
  .kontekst.malo .pasek span { background: var(--bursztyn); }
  .kontekst.krytycznie { color: #f47c84; }
  .kontekst.krytycznie .pasek span { background: #f47c84; }
  .miniatury { display: flex; gap: 4px; flex-wrap: wrap; justify-content: flex-end; }
  .miniatury img { max-width: 160px; max-height: 110px; border-radius: 6px; border: 1px solid #2b5876; }
  .obraz { position: relative; display: block; }
  .obraz img { height: 44px; border-radius: 5px; border: 1px solid var(--ramka-jasna); display: block; }
  .obraz button { position: absolute; top: -5px; right: -5px; width: 16px; height: 16px; padding: 0; border-radius: 8px; border: none; background: #000c; color: var(--tekst); font-size: 9px; cursor: pointer; }
  .kotwica { position: relative; display: flex; }
  .maly svg { fill: none; stroke: currentColor; stroke-width: 2; stroke-linecap: round; stroke-linejoin: round; margin-right: 4px; vertical-align: -1px; }
  .maly:disabled { opacity: 0.5; cursor: default; }
  .maly { height: 22px; padding: 0 8px; border-radius: 5px; border: 1px solid var(--ramka-jasna); background: var(--karta); color: #c9cfd6; font-size: 11.5px; cursor: pointer; flex: none; }
  .maly.wlaczony { border-color: var(--akcent); background: var(--akcent-tlo); color: var(--akcent-jasny); }
  .tryb { display: flex; align-items: center; gap: 4px; color: var(--szary); }
  .odstep { flex: 1; }
  .kontekst { color: var(--szary); }
</style>
