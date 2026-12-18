<script lang="ts">
  // Szybkie przełączanie (Ctrl+Shift+K albo przycisk w górnym pasku): wpisujesz kawałek nazwy -> sesja, zestaw,
  // połączenie (RDP / VNC - program pulpitu zdalnego, SSH - „Nowa sesja” z tym połączeniem), plik projektu aktywnej
  // sesji albo akcja (Nowa sesja, Pulpit, Ustawienia...). Strzałki + Enter, Esc zamyka.
  // Bez wpisanego tekstu: sesje (czekające na górze), potem zestawy.
  import { onMount, tick } from "svelte";
  import { api, type Polaczenie } from "./api";
  import { adresPolaczenia, deck, KOLEJNOSC_STANOW, KOLORY_STANU, miejsceSesji, type SekcjaUstawien } from "./deck.svelte";
  import { t } from "./i18n.svelte";
  import { nazwaGrupy, polaczPulpit, rodzaj } from "./polaczenia";
  import { wKatalogu } from "./sciezki";

  type Pozycja = { klucz: string; grupa: string; nazwa: string; opis: string; kolor?: string; stan?: string; typ?: string; szukaj: string; wybierz: () => void };

  let zapytanie = $state("");
  let wybrana = $state(0);
  let pole: HTMLInputElement | undefined = $state();
  let lista: HTMLDivElement | undefined = $state();
  let pliki = $state<string[]>([]);
  let polaczenia = $state<Polaczenie[]>([]);

  // pliki projektu sesji, w której się pracuje (aktywna; w widoku jednej sesji - ta sesja)
  const katalog = $derived(deck.katalogDrzewa);

  onMount(() => {
    pole?.focus();
    if (katalog) api.plikiProjektu(katalog).then((p) => (pliki = p)).catch(() => {});
    api.polaczeniaSsh().then((l) => (polaczenia = l.zapisane)).catch(() => {});
  });

  function zamknij() {
    deck.przelacznik = false;
  }

  function ustawienia(sekcja: SekcjaUstawien) {
    return () => deck.pokazUstawienia(sekcja);
  }

  const sesje = $derived(
    [...deck.sesje]
      .sort((a, b) => KOLEJNOSC_STANOW.indexOf(a.stan) - KOLEJNOSC_STANOW.indexOf(b.stan))
      .map((s): Pozycja => ({
        klucz: "s" + s.id,
        grupa: t("Sesje"),
        nazwa: s.nazwa,
        opis: `${deck.zestaw(s.zestaw)?.nazwa ?? ""} · ${miejsceSesji(s)}`,
        kolor: s.kolor,
        stan: s.zakonczona ? "bezczynna" : s.stan,
        szukaj: `${s.nazwa} ${deck.zestaw(s.zestaw)?.nazwa ?? ""} ${s.katalog}`,
        wybierz: () => deck.otworz(s.id),
      })),
  );

  const zestawy = $derived(
    deck.zestawy.map((z, i): Pozycja => ({
      klucz: "z" + z.id,
      grupa: t("Zestawy"),
      nazwa: z.nazwa,
      opis: `${t("sesji: {n}", { n: deck.sesjeZestawu(z.id).length })}${i < 9 ? ` · Ctrl+${i + 1}` : ""}`,
      kolor: z.kolor,
      szukaj: z.nazwa,
      wybierz: () => deck.wybierzZestaw(z.id),
    })),
  );

  const akcje = $derived<Pozycja[]>(
    [
      [t("Nowa sesja"), "Ctrl+Shift+N", () => (deck.oknoNowej = true)],
      [t("Pulpit"), "Ctrl+Shift+D", () => deck.pokazPulpit()],
      [t("Panele"), "", () => (deck.widok = "panele")],
      [t("Ustawienia"), "", ustawienia("ogolne")],
      [t("Agenci"), t("Ustawienia"), ustawienia("agenci")],
      [t("Szablony"), t("Ustawienia"), ustawienia("szablony")],
      [t("Baza wiedzy"), t("Ustawienia"), ustawienia("wiedza")],
      [t("Połączenia"), t("Ustawienia"), ustawienia("ssh")],
    ].map(([nazwa, opis, f], i) => ({ klucz: "a" + i, grupa: t("Akcje"), nazwa: nazwa as string, opis: opis as string, szukaj: nazwa as string, wybierz: f as () => void })),
  );

  const polaczeniaPozycje = $derived(
    polaczenia.map((p): Pozycja => {
      const r = rodzaj(p);
      return {
        klucz: "c" + p.id,
        grupa: t("Połączenia"),
        nazwa: p.nazwa,
        typ: r,
        opis: [nazwaGrupy(p.grupa), adresPolaczenia(p), r === "ssh" ? t("nowa sesja w panelu") : t("program pulpitu zdalnego")].filter(Boolean).join(" · "),
        szukaj: `${p.nazwa} ${p.host} ${nazwaGrupy(p.grupa)} ${r}`,
        wybierz: () => {
          if (r !== "ssh") return void polaczPulpit(p);
          deck.profilNowej = "ssh";
          deck.polaczenieNowej = p.id;
          deck.oknoNowej = true;
        },
      };
    }),
  );

  const plikiPozycje = $derived(
    pliki.map((p): Pozycja => ({
      klucz: "p" + p,
      grupa: t("Pliki"),
      nazwa: p.split("/").pop() ?? p,
      opis: p,
      szukaj: p,
      wybierz: () => {
        deck.widok = deck.widok === "sesja" ? "sesja" : "panele";
        deck.otworzPlik(wKatalogu(katalog!, p));
      },
    })),
  );

  /** Dopasowanie: kawałek tekstu (najlepiej na początku słowa) albo - tylko w nazwie - litery po kolei.
   *  Ścieżka i zestaw (`szukaj`) pasują tylko kawałkiem: litery rozrzucone po długiej ścieżce to szum. */
  function ocena(q: string, p: Pozycja): number | null {
    const kawalek = (tekst: string) => {
      const tl = tekst.toLowerCase();
      const i = tl.indexOf(q);
      return i < 0 ? null : 1000 - i * 2 - tl.length * 0.1 + (i === 0 || /[\s/·._-]/.test(tl[i - 1]) ? 200 : 0);
    };
    const wNazwie = kawalek(p.nazwa);
    if (wNazwie !== null) return wNazwie;
    const wReszcie = kawalek(p.szukaj);
    if (wReszcie !== null) return wReszcie - 300;
    const tl = p.nazwa.toLowerCase();
    let poz = 0;
    let przerwy = 0;
    for (const z of q) {
      const j = tl.indexOf(z, poz);
      if (j < 0) return null;
      przerwy += j - poz;
      poz = j + 1;
    }
    return 500 - przerwy - tl.length * 0.1;
  }

  const wyniki = $derived.by(() => {
    const q = zapytanie.trim().toLowerCase();
    if (!q) return [...sesje, ...zestawy];
    const dopasuj = (lista: Pozycja[], maks: number, waga = 0) =>
      lista
        .map((p) => ({ p, o: ocena(q, p) }))
        .filter((x): x is { p: Pozycja; o: number } => x.o !== null)
        .sort((a, b) => b.o - a.o)
        .slice(0, maks)
        .map((x) => ({ ...x, o: x.o + waga }));
    // sesje najważniejsze; potem zestawy, akcje, pliki (plików najwięcej, więc mniej ich pokazujemy)
    return [...dopasuj(sesje, 8, 300), ...dopasuj(zestawy, 4, 200), ...dopasuj(polaczeniaPozycje, 6, 150), ...dopasuj(akcje, 4, 100), ...dopasuj(plikiPozycje, 8)].map((x) => x.p);
  });

  $effect(() => {
    void zapytanie;
    wybrana = 0;
  });

  async function przewin() {
    await tick();
    lista?.querySelector(".wybrana")?.scrollIntoView({ block: "nearest" });
  }

  function klawisz(e: KeyboardEvent) {
    if (e.key === "ArrowDown") {
      e.preventDefault();
      wybrana = Math.min(wybrana + 1, wyniki.length - 1);
      przewin();
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      wybrana = Math.max(wybrana - 1, 0);
      przewin();
    } else if (e.key === "Enter") {
      e.preventDefault();
      wybierz(wyniki[wybrana]);
    } else if (e.key === "Escape") {
      e.preventDefault();
      zamknij();
    }
  }

  function wybierz(p: Pozycja | undefined) {
    if (!p) return;
    zamknij();
    p.wybierz();
  }
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="tlo" onclick={(e) => e.target === e.currentTarget && zamknij()}>
  <div class="okno" role="dialog" aria-label={t("Przejdź do…")}>
    <div class="szukaj">
      <svg viewBox="0 0 24 24" width="15" height="15" aria-hidden="true"><circle cx="11" cy="11" r="7" /><path d="M20 20l-4-4" /></svg>
      <input bind:this={pole} bind:value={zapytanie} onkeydown={klawisz} placeholder={t("Sesja, zestaw, plik albo akcja…")} spellcheck="false" />
      <kbd>Esc</kbd>
    </div>
    <div class="lista" bind:this={lista} role="listbox">
      {#each wyniki as p, i (p.klucz)}
        {#if i === 0 || wyniki[i - 1].grupa !== p.grupa}<div class="grupa">{p.grupa}</div>{/if}
        <button type="button" role="option" aria-selected={i === wybrana} class:wybrana={i === wybrana} onmousemove={() => (wybrana = i)} onclick={() => wybierz(p)}>
          {#if p.kolor}<span class="pasek" style:background={p.kolor}></span>{:else}<span class="pasek pusty"></span>{/if}
          {#if p.stan}<span class="kropka" style:background={KOLORY_STANU[p.stan as keyof typeof KOLORY_STANU]} title={t(p.stan)}></span>{/if}
          {#if p.typ}<span class="typ {p.typ}">{p.typ.toUpperCase()}</span>{/if}
          <span class="nazwa">{p.nazwa}</span>
          <span class="opis">{p.opis}</span>
        </button>
      {:else}
        <div class="pusto">{t("Nic nie pasuje.")}</div>
      {/each}
    </div>
    <div class="stopka">{t("↑↓ wybór · Enter otwórz · Esc zamknij")}</div>
  </div>
</div>

<style>
  .tlo { position: fixed; inset: 0; z-index: 40; background: #0007; display: flex; justify-content: center; align-items: flex-start; padding-top: 12vh; }
  .okno { width: 640px; max-width: calc(100vw - 40px); border-radius: 12px; background: var(--karta); border: 1px solid #4a525c; box-shadow: 0 24px 70px #000b; display: flex; flex-direction: column; overflow: hidden; }
  .szukaj { display: flex; align-items: center; gap: 10px; padding: 0 14px; height: 48px; border-bottom: 1px solid var(--ramka); color: var(--szary); }
  .szukaj svg { fill: none; stroke: currentColor; stroke-width: 2; stroke-linecap: round; flex: none; }
  .szukaj input { flex: 1; min-width: 0; height: 100%; border: none; outline: none; background: transparent; color: var(--tekst); font-size: 15px; font-family: inherit; }
  kbd { font-family: var(--mono); font-size: 10.5px; color: var(--szary); border: 1px solid var(--ramka-jasna); border-radius: 4px; padding: 1px 5px; }
  .lista { max-height: 420px; overflow: auto; padding: 4px 6px 6px; }
  .grupa { padding: 8px 8px 3px; color: var(--szary); font-size: 10.5px; font-weight: 600; letter-spacing: 0.06em; text-transform: uppercase; }
  .lista button { display: flex; align-items: center; gap: 9px; width: 100%; height: 34px; padding: 0 10px 0 6px; border: none; border-radius: 7px; background: transparent; color: var(--tekst-2); font-size: 13px; text-align: left; cursor: pointer; }
  .lista button.wybrana { background: var(--akcent-tlo); color: var(--tekst); }
  .pasek { width: 4px; height: 18px; border-radius: 2px; flex: none; }
  .pasek.pusty { background: transparent; }
  .kropka { width: 8px; height: 8px; border-radius: 4px; flex: none; }
  .typ { width: 30px; flex: none; text-align: center; font-size: 9.5px; font-weight: 700; letter-spacing: 0.04em; padding: 1px 0; border-radius: 4px; }
  .typ.ssh { background: #1d3a4f; color: #7cc8f0; }
  .typ.rdp { background: #2d2540; color: #b9a2f0; }
  .typ.vnc { background: #213530; color: #7fd6b4; }
  .nazwa { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; max-width: 45%; }
  .opis { flex: 1; min-width: 0; color: var(--szary); font-size: 11.5px; font-family: var(--mono); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; text-align: right; }
  .pusto { padding: 16px; color: var(--szary); font-size: 12.5px; text-align: center; }
  .stopka { padding: 6px 14px; border-top: 1px solid var(--ramka); color: var(--szary-2); font-size: 11px; }
</style>
