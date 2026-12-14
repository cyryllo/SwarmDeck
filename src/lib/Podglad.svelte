<script lang="ts">
  // Podgląd pliku (jak w LamaDecku): Kod (edytor), Zmiany (diff z gitem), Strona, Obraz, Markdown.
  // Domyślnie pływa nad panelami z prawej (terminale się nie zwężają), Esc zamyka; pinezka = kolumna.
  // W widoku jednej sesji zawsze kolumna obok terminala (`kolumna`) - tam miejsca jest dość.
  // Plik odświeża się sam, gdy agent go zmieni (chyba że masz w nim niezapisane zmiany).
  import { convertFileSrc } from "@tauri-apps/api/core";
  import { openPath, openUrl } from "@tauri-apps/plugin-opener";
  import DOMPurify from "dompurify";
  import { marked } from "marked";
  import { api } from "./api";
  import { deck } from "./deck.svelte";
  import Edytor from "./Edytor.svelte";
  import { t } from "./i18n.svelte";
  import { obrazyLokalne } from "./obrazyMarkdown";

  type Widok = "kod" | "zmiany" | "strona" | "obraz" | "markdown";

  let { kolumna = false }: { kolumna?: boolean } = $props();
  const przypiety = $derived(kolumna || deck.podglad.przypiety);

  // Szerokość kolumny (przypięty / widok jednej sesji) - przeciągana lewa krawędź, zapamiętana w oknie (px).
  let szerokosc = $state<number | null>(Number(localStorage.getItem("szerokoscPodgladu")) || null);
  let sekcja: HTMLElement | undefined = $state();

  function ciagnij(e: PointerEvent) {
    if (!sekcja) return;
    e.preventDefault();
    const uchwyt = e.currentTarget as HTMLElement;
    uchwyt.setPointerCapture(e.pointerId);
    const prawa = sekcja.getBoundingClientRect().right;
    const ruch = (ev: PointerEvent) => {
      szerokosc = Math.round(Math.min(window.innerWidth * 0.7, Math.max(320, prawa - ev.clientX)));
    };
    const koniec = () => {
      uchwyt.removeEventListener("pointermove", ruch);
      if (szerokosc) localStorage.setItem("szerokoscPodgladu", String(szerokosc));
    };
    uchwyt.addEventListener("pointermove", ruch);
    uchwyt.addEventListener("pointerup", koniec, { once: true });
  }

  function domyslnaSzerokosc() {
    szerokosc = null;
    localStorage.removeItem("szerokoscPodgladu");
  }

  const sciezka = $derived(deck.podglad.sciezka);
  const nazwa = $derived(sciezka?.split(/[\\/]/).pop() ?? "");
  const obraz = $derived(/\.(png|jpe?g|gif|webp|bmp|ico|avif|svg)$/i.test(nazwa));
  const widoki = $derived<Widok[]>(
    /\.(md|markdown)$/i.test(nazwa) ? ["markdown", "kod", "zmiany"]
    : /\.html?$/i.test(nazwa) ? ["kod", "zmiany", "strona"]
    : /\.svg$/i.test(nazwa) ? ["obraz", "kod", "zmiany"]
    : obraz ? ["obraz"]
    : ["kod", "zmiany"],
  );
  const NAZWY: Record<Widok, string> = { kod: "Kod", zmiany: "Zmiany", strona: "Strona", obraz: "Obraz", markdown: "Markdown" };
  const OPISY: Record<Widok, string> = {
    kod: "Kod z numerami linii - też edytor",
    zmiany: "Co zmieniło się od ostatniego commita",
    strona: "Strona jak w przeglądarce",
    obraz: "Obraz zmniejszony do panelu",
    markdown: "Markdown sformatowany",
  };

  let widok = $state<Widok>("kod");
  let tekst = $state<string | null>(null); // treść na dysku
  let edycja = $state<string | null>(null); // treść w edytorze (null = bez zmian)
  let binarny = $state(false);
  let rozmiar = $state(0);
  let zmieniony = $state(0); // czas modyfikacji na dysku
  let zmienionyNaDysku = $state(false); // zmiana na dysku przy naszych niezapisanych zmianach
  let diff = $state("");
  let bladDiffu = $state("");
  let komunikat = $state("");

  const kto = $derived(sciezka ? deck.zmienionePliki[sciezka] : undefined);
  const sesjeKto = $derived(kto ? [...kto.pewne, ...kto.niepewne].map((id) => deck.sesja(id)).filter((s) => !!s) : []);
  const nazwySesji = (ids: string[]) => ids.map((id) => deck.sesja(id)?.nazwa).filter(Boolean).join(", ");
  /** Pewne: sesja pracowała sama, gdy plik się zmienił. Niepewne: pracowało kilka naraz - nie wiadomo która. */
  const opisKto = $derived(
    !kto ? ""
    : kto.pewne.length ? t("zmieniony przez {sesje}", { sesje: nazwySesji(kto.pewne) })
    : t("zmieniony, gdy pracowały: {sesje}", { sesje: nazwySesji(kto.niepewne) }),
  );
  const konflikt = $derived(!!kto && kto.pewne.length > 1);
  const brudny = $derived(edycja !== null && edycja !== tekst);

  async function wczytaj(p: string) {
    try {
      const plik = await api.czytajPlik(p);
      tekst = plik.tekst;
      binarny = plik.binarny;
      rozmiar = plik.rozmiar;
      zmieniony = plik.zmieniony;
      edycja = null;
      zmienionyNaDysku = false;
      if (widok === "zmiany") wczytajDiff(p);
    } catch (e) {
      tekst = null;
      komunikat = String(e);
    }
  }

  async function wczytajDiff(p: string) {
    try {
      diff = await api.zmianyPliku(p);
      bladDiffu = "";
    } catch (e) {
      diff = "";
      bladDiffu = String(e);
    }
  }

  // Nowy plik w podglądzie: domyślny widok dla jego rodzaju i wczytanie.
  $effect(() => {
    const p = sciezka;
    if (!p) return;
    // z numerem linii (krok agenta) - od razu kod, nawet dla Markdownu
    widok = deck.podglad.linia && widoki.includes("kod") ? "kod" : widoki[0];
    komunikat = "";
    wczytaj(p);
  });

  // ten sam plik, inna linia - też do widoku Kod
  $effect(() => {
    if (deck.podglad.linia && widoki.includes("kod")) widok = "kod";
  });

  // Plik zmieniony na dysku (np. przez agenta) - wczytaj ponownie, chyba że mamy niezapisane zmiany.
  $effect(() => {
    const p = sciezka;
    if (!p) return;
    const t = setInterval(async () => {
      const czas = await api.czasPliku(p).catch(() => 0);
      if (!czas || czas === zmieniony) return;
      if (brudny) zmienionyNaDysku = true;
      else wczytaj(p);
    }, 1500);
    return () => clearInterval(t);
  });

  async function zapisz() {
    if (!sciezka || edycja === null) return;
    try {
      zmieniony = await api.zapiszPlik(sciezka, edycja);
      tekst = edycja;
      edycja = null;
      zmienionyNaDysku = false;
      komunikat = t("Zapisano.");
      setTimeout(() => (komunikat = ""), 2000);
    } catch (e) {
      komunikat = t("Nie udało się zapisać: {blad}", { blad: String(e) });
    }
  }

  function wybierz(w: Widok) {
    widok = w;
    if (w === "zmiany" && sciezka) wczytajDiff(sciezka);
  }

  // --- Markdown: sformatowany, oczyszczony (DOMPurify - kod z pliku nie może sterować programem),
  //     pola wyboru [ ] / [x] klikalne - zmieniają plik.
  const html = $derived(
    widok === "markdown" && tekst !== null
      ? obrazyLokalne(
          DOMPurify.sanitize(marked.parse(edycja ?? tekst, { async: false }) as string).replace(/(<input[^>]*?) disabled(="")?/g, "$1"),
          sciezka ?? "",
          convertFileSrc,
        )
      : "",
  );
  const ZADANIE = /^(\s*(?:[-*+]|\d+[.)])\s+)\[( |x|X)\]/gm;

  function klikMarkdown(e: MouseEvent) {
    const cel = e.target as HTMLElement;
    const link = cel.closest("a");
    if (link) {
      // linki otwieramy w przeglądarce - inaczej okno programu przeszłoby na tę stronę
      e.preventDefault();
      const href = link.getAttribute("href") ?? "";
      if (/^https?:\/\//.test(href)) openUrl(href).catch(() => {});
      return;
    }
    if (!(cel instanceof HTMLInputElement) || cel.type !== "checkbox") return;
    e.preventDefault();
    const pola = [...(e.currentTarget as HTMLElement).querySelectorAll('input[type="checkbox"]')];
    const ktore = pola.indexOf(cel);
    let i = -1;
    const nowy = (edycja ?? tekst ?? "").replace(ZADANIE, (m, poczatek: string, znak: string) => {
      i++;
      return i === ktore ? `${poczatek}[${znak === " " ? "x" : " "}]` : m;
    });
    edycja = nowy;
    zapisz();
  }

  function zamknij() {
    deck.podglad.otwarty = false;
  }

  function klawisz(e: KeyboardEvent) {
    // Esc zamyka pływający podgląd (tylko gdy fokus jest w podglądzie - w terminalu Esc należy do agenta)
    if (e.key === "Escape" && !e.defaultPrevented && (kolumna || !deck.podglad.przypiety) && !brudny) zamknij();
  }

  function rozmiarCzytelny(b: number) {
    return b < 1024 ? `${b} B` : b < 1048576 ? `${Math.round(b / 1024)} KB` : `${(b / 1048576).toFixed(1)} MB`;
  }

  const sciezkaWzgledna = $derived.by(() => {
    const k = deck.katalogDrzewa;
    return sciezka && k && sciezka.startsWith(k) ? sciezka.slice(k.length).replace(/^[\\/]/, "") : nazwa;
  });
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<section class="podglad" class:przypiety class:kolumna bind:this={sekcja} style:width={przypiety && szerokosc ? `${szerokosc}px` : null} aria-label={t("Podgląd pliku")} onkeydown={klawisz}>
  {#if przypiety}
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div class="uchwyt" title={t("Przeciągnij, żeby zmienić szerokość · podwójny klik = domyślna")} onpointerdown={ciagnij} ondblclick={domyslnaSzerokosc}></div>
  {/if}
  <div class="naglowek">
    <b title={sciezka}>{sciezka ? sciezkaWzgledna : t("Podgląd")}</b>
    {#if sciezka}
      {#each widoki as w (w)}
        <button type="button" class="widok" class:wybrany={widok === w} title={t(OPISY[w])} onclick={() => wybierz(w)}>{t(NAZWY[w])}</button>
      {/each}
    {/if}
    {#if !kolumna}
    <button
      type="button"
      class="ikona"
      class:wlaczona={deck.podglad.przypiety}
      aria-label={t("Przypnij jako kolumnę")}
      title={deck.podglad.przypiety ? t("Odepnij - podgląd znów pływa nad panelami") : t("Przypnij jako kolumnę (terminale się zwężą)")}
      onclick={() => (deck.podglad.przypiety = !deck.podglad.przypiety)}
    >
      <svg viewBox="0 0 24 24" width="14" height="14" aria-hidden="true"><path d="M9 4h6l-1 5 3 3v2H7v-2l3-3z" /><path d="M12 14v6" /></svg>
    </button>
    {/if}
    {#if sciezka}
      <button type="button" class="ikona" aria-label={t("Otwórz w domyślnym programie")} title={t("Otwórz w domyślnym programie")} onclick={() => sciezka && openPath(sciezka).catch(() => {})}>↗</button>
    {/if}
    <button type="button" class="ikona" aria-label={t("Zamknij podgląd")} title={t("Zamknij podgląd")} onclick={zamknij}>✕</button>
  </div>

  {#if !sciezka}
    <div class="pusto">{t("Kliknij plik w drzewie po lewej.")}</div>
  {:else}
    <div class="info">
      {#each sesjeKto as s (s.id)}<span class="kropka" style:background={s.kolor} title={s.nazwa}></span>{/each}
      <span class="opis">
        {opisKto || rozmiarCzytelny(rozmiar)}
        {#if !kolumna}· {deck.podglad.przypiety ? t("przypięty jako kolumna") : t("pływa nad panelami · Esc zamyka")}{/if}
        {#if komunikat}· <span class="komunikat">{komunikat}</span>{/if}
      </span>
      {#if widok === "kod" && tekst !== null}
        <button type="button" class="zapisz" disabled={!brudny} title="Ctrl+S" onclick={zapisz}>{t("Zapisz")}</button>
      {/if}
    </div>
    {#if konflikt}
      <div class="uwaga">{t("Ten plik zmieniły dwie sesje: {sesje}. Sprawdź „Zmiany”, zanim któraś zapisze go znowu.", { sesje: nazwySesji(kto?.pewne ?? []) })}</div>
    {/if}
    {#if zmienionyNaDysku}
      <div class="uwaga">
        {t("Plik zmienił się na dysku, a masz niezapisane zmiany.")}
        <button type="button" onclick={() => sciezka && wczytaj(sciezka)}>{t("Wczytaj z dysku")}</button>
      </div>
    {/if}

    <div class="tresc" class:jasna={widok === "strona"}>
      {#if widok === "obraz"}
        <div class="obraz"><img src="{convertFileSrc(sciezka)}?t={zmieniony}" alt={nazwa} /></div>
      {:else if widok === "strona"}
        <!-- sandbox bez allow-same-origin: skrypty strony nie dostaną się do programu -->
        <iframe title={nazwa} src="{convertFileSrc(sciezka)}?t={zmieniony}" sandbox="allow-scripts allow-forms allow-popups"></iframe>
      {:else if tekst === null}
        <div class="pusto">{binarny ? t("Plik binarny - otwórz go w domyślnym programie (↗).") : t("Plik za duży do podglądu ({rozmiar}).", { rozmiar: rozmiarCzytelny(rozmiar) })}</div>
      {:else if widok === "kod"}
        <Edytor tekst={edycja ?? tekst} nazwaPliku={nazwa} linia={deck.podglad.linia} naZmiane={(t) => (edycja = t)} naZapis={zapisz} />
      {:else if widok === "zmiany"}
        {#if bladDiffu}
          <div class="pusto">{bladDiffu}</div>
        {:else if !diff.trim()}
          <div class="pusto">{t("Brak zmian od ostatniego commita.")}</div>
        {:else}
          <pre class="diff">{#each diff.split("\n") as l, i (i)}<span class:plus={l.startsWith("+") && !l.startsWith("+++")} class:minus={l.startsWith("-") && !l.startsWith("---")} class:naglowek-diffu={l.startsWith("@@")}>{l}
</span>{/each}</pre>
        {/if}
      {:else if widok === "markdown"}
        <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
        <div class="markdown" onclick={klikMarkdown}>{@html html}</div>
      {/if}
    </div>
  {/if}
</section>

<style>
  .podglad {
    position: absolute;
    top: 8px;
    right: 8px;
    bottom: 8px;
    width: min(760px, 58%);
    z-index: 5;
    border: 1px solid #4a525c;
    border-radius: 10px;
    background: var(--karta);
    display: flex;
    flex-direction: column;
    overflow: hidden;
    box-shadow: -18px 0 40px rgba(0, 0, 0, 0.5);
  }
  .podglad.przypiety { position: static; width: min(760px, 45%); flex: none; margin: 8px 8px 8px 0; border-color: #353b43; box-shadow: none; }
  .podglad.kolumna { width: min(640px, 38%); margin: 10px 10px 10px 0; }
  .podglad.przypiety { position: relative; }
  /* uchwyt na lewej krawędzi kolumny (w środku - sekcja ma overflow: hidden) */
  .uchwyt { position: absolute; top: 0; bottom: 0; left: 0; width: 7px; cursor: col-resize; z-index: 3; }
  .uchwyt:hover { background: color-mix(in srgb, var(--akcent) 35%, transparent); }
  .naglowek { display: flex; align-items: center; gap: 6px; padding: 10px 12px; }
  .naglowek b { flex: 1; min-width: 0; font-family: var(--mono); font-size: 12.5px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .widok { padding: 2px 10px; border-radius: 11px; border: 1px solid var(--ramka-jasna); background: transparent; font-size: 11px; cursor: pointer; color: var(--tekst-2); }
  .widok.wybrany { background: var(--akcent); border-color: var(--akcent); color: #0b1a24; font-weight: 600; }
  .ikona { width: 28px; height: 28px; border-radius: 6px; display: grid; place-items: center; cursor: pointer; border: none; background: transparent; color: #a3abb5; }
  .ikona:hover { background: #ffffff12; }
  .ikona svg { fill: none; stroke: currentColor; stroke-width: 2; stroke-linecap: round; stroke-linejoin: round; }
  .ikona.wlaczona { border: 1px solid var(--akcent); background: var(--akcent-tlo); color: var(--akcent-jasny); }
  .info { display: flex; align-items: center; gap: 8px; padding: 0 12px 8px; font-size: 11.5px; color: #a3abb5; }
  .kropka { width: 9px; height: 9px; border-radius: 5px; flex: none; }
  .opis { flex: 1; min-width: 0; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .komunikat { color: var(--zielony); }
  .zapisz { height: 26px; padding: 0 12px; border-radius: 6px; border: none; background: var(--akcent); color: #0b1a24; font-weight: 700; font-size: 12px; cursor: pointer; }
  .zapisz:disabled { opacity: 0.4; cursor: default; }
  .uwaga { margin: 0 12px 8px; padding: 8px 10px; border-radius: 6px; border: 1px solid #8a6a33; background: #2a2620; color: #f0d29a; font-size: 12px; display: flex; align-items: center; gap: 10px; }
  .uwaga button { margin-left: auto; height: 24px; padding: 0 10px; border-radius: 5px; border: 1px solid #8a6a33; background: transparent; color: #f0d29a; cursor: pointer; font-size: 11.5px; }
  .tresc { flex: 1; min-height: 0; margin: 0 12px 12px; border-radius: 8px; overflow: auto; background: #15181b; }
  .tresc.jasna { background: #fff; }
  .pusto { padding: 20px; color: var(--szary); }
  .obraz { height: 100%; display: grid; place-items: center; padding: 12px; background: repeating-conic-gradient(#1d2125 0 25%, #191c20 0 50%) 0 0 / 20px 20px; }
  .obraz img { max-width: 100%; max-height: 100%; object-fit: contain; }
  iframe { width: 100%; height: 100%; border: none; background: #fff; }
  .diff { margin: 0; padding: 10px 12px; font-family: var(--mono); font-size: 12px; line-height: 1.6; color: #c9cfd6; user-select: text; }
  .diff .plus { color: var(--zielony); }
  .diff .minus { color: #f47c84; }
  .diff .naglowek-diffu { color: var(--akcent-jasny); }
  .markdown { padding: 14px 18px; line-height: 1.55; color: var(--tekst-2); user-select: text; }
  .markdown :global(h1), .markdown :global(h2), .markdown :global(h3) { color: var(--tekst); margin: 14px 0 6px; line-height: 1.3; }
  .markdown :global(h1) { font-size: 20px; }
  .markdown :global(h2) { font-size: 16px; }
  .markdown :global(h3) { font-size: 14px; }
  .markdown :global(code) { font-family: var(--mono); font-size: 11.5px; background: #ffffff10; padding: 1px 4px; border-radius: 4px; }
  .markdown :global(pre) { background: #0f1114; padding: 10px; border-radius: 6px; overflow: auto; }
  .markdown :global(pre code) { background: none; padding: 0; }
  .markdown :global(a) { color: var(--akcent-jasny); }
  .markdown :global(img) { max-width: 100%; height: auto; }
  .markdown :global(li:has(> input[type="checkbox"])) { list-style: none; margin-left: -18px; }
  .markdown :global(input[type="checkbox"]) { cursor: pointer; accent-color: var(--akcent); }
  .markdown :global(table) { border-collapse: collapse; }
  .markdown :global(th), .markdown :global(td) { border: 1px solid var(--ramka-jasna); padding: 4px 8px; }
</style>
