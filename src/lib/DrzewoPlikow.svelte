<script lang="ts">
  // Drzewo plików projektu aktywnej sesji (pod listą sesji). Katalogi rozwijane na klik (wczytywane leniwie),
  // kropki w kolorach sesji, które zmieniły plik; plik zmieniony na pewno przez dwie sesje = ostrzeżenie.
  import { api, type WpisPliku } from "./api";
  import { deck } from "./deck.svelte";
  import { t } from "./i18n.svelte";
  import { openPath, revealItemInDir } from "@tauri-apps/plugin-opener";

  let { katalog }: { katalog: string } = $props();

  let zawartosc = $state<Record<string, WpisPliku[]>>({});
  let rozwiniete = $state<Set<string>>(new Set());
  let korzen = $state("");
  // menu pod prawym klikiem
  let menu = $state<{ x: number; y: number; w: WpisPliku } | null>(null);
  let potwierdzKosz = $state(false);
  let edytowana = $state<string | null>(null);
  let nowaNazwa = $state("");
  let blad = $state("");

  const rodzic = (p: string) => p.slice(0, Math.max(p.lastIndexOf("/"), p.lastIndexOf("\\")));

  function pokazMenu(e: MouseEvent, w: WpisPliku) {
    e.preventDefault();
    potwierdzKosz = false;
    // menu nie może wyjść poza okno
    menu = { x: Math.min(e.clientX, window.innerWidth - 240), y: Math.min(e.clientY, window.innerHeight - 260), w };
  }

  function zamknijMenu() {
    menu = null;
    potwierdzKosz = false;
  }

  function zacznijZmianeNazwy(w: WpisPliku) {
    edytowana = w.sciezka;
    nowaNazwa = w.nazwa;
    zamknijMenu();
  }

  async function zatwierdzNazwe(w: WpisPliku) {
    if (edytowana !== w.sciezka) return;
    edytowana = null;
    if (!nowaNazwa.trim() || nowaNazwa === w.nazwa) return;
    try {
      const nowa = await api.zmienNazwe(w.sciezka, nowaNazwa);
      if (deck.podglad.sciezka === w.sciezka) deck.podglad.sciezka = nowa; // podgląd idzie za plikiem
      await wczytaj(rodzic(w.sciezka));
    } catch (e) {
      blad = String(e);
      setTimeout(() => (blad = ""), 4000);
    }
  }

  async function doKosza(w: WpisPliku) {
    if (!potwierdzKosz) {
      potwierdzKosz = true;
      return;
    }
    zamknijMenu();
    try {
      await api.doKosza(w.sciezka);
      if (deck.podglad.sciezka === w.sciezka) deck.podglad.otwarty = false;
      await wczytaj(rodzic(w.sciezka));
    } catch (e) {
      blad = String(e);
      setTimeout(() => (blad = ""), 4000);
    }
  }

  function wybierzTekst(el: HTMLInputElement) {
    el.focus();
    // nazwa bez rozszerzenia - najczęściej zmienia się właśnie ją
    const kropka = el.value.lastIndexOf(".");
    el.setSelectionRange(0, kropka > 0 ? kropka : el.value.length);
  }

  async function wczytaj(k: string) {
    try {
      zawartosc[k] = await api.listaPlikow(k);
    } catch {
      zawartosc[k] = [];
    }
  }

  // Nowy katalog projektu - od nowa; potem co kilka sekund odświeżamy otwarte katalogi (agenci dodają pliki).
  $effect(() => {
    const k = katalog;
    zawartosc = {};
    rozwiniete = new Set();
    api.listaPlikow(k).then((lista) => {
      // ścieżki z backendu są kanoniczne - korzeń bierzemy z nich (np. bez „/” na końcu)
      korzen = lista[0] ? lista[0].sciezka.slice(0, lista[0].sciezka.length - lista[0].nazwa.length - 1) : k;
      zawartosc[korzen] = lista;
    }).catch(() => (korzen = k));
    const t = setInterval(() => {
      for (const d of [korzen, ...rozwiniete]) if (d) wczytaj(d);
    }, 4000);
    return () => clearInterval(t);
  });

  function przelacz(w: WpisPliku) {
    if (!w.katalog) {
      deck.otworzPlik(w.sciezka);
      return;
    }
    const r = new Set(rozwiniete);
    if (r.has(w.sciezka)) r.delete(w.sciezka);
    else {
      r.add(w.sciezka);
      wczytaj(w.sciezka);
    }
    rozwiniete = r;
  }

  /** Kolory sesji, które zmieniły plik (dla katalogu: którykolwiek plik w środku). */
  function autorzy(w: WpisPliku): { kolory: string[]; konflikt: boolean } {
    const zm = deck.zmienionePliki;
    const pliki = w.katalog ? Object.values(zm).filter((p) => p.sciezka.startsWith(w.sciezka + "/") || p.sciezka.startsWith(w.sciezka + "\\")) : zm[w.sciezka] ? [zm[w.sciezka]] : [];
    const ids = new Set(pliki.flatMap((p) => [...p.pewne, ...p.niepewne]));
    const kolory = [...ids].map((id) => deck.sesja(id)?.kolor).filter((k): k is string => !!k);
    return { kolory: kolory.slice(0, 3), konflikt: !w.katalog && pliki.some((p) => p.pewne.length > 1) };
  }

  function krotko(k: string) {
    return k.replace(/^\/home\/[^/]+/, "~");
  }
</script>

{#snippet poziom(k: string, glebokosc: number)}
  {#each zawartosc[k] ?? [] as w (w.sciezka)}
    {@const a = autorzy(w)}
    {#if edytowana === w.sciezka}
      <input
        class="zmiana-nazwy"
        style:margin-left="{6 + glebokosc * 14 + 16}px"
        bind:value={nowaNazwa}
        use:wybierzTekst
        onblur={() => zatwierdzNazwe(w)}
        onkeydown={(e) => {
          if (e.key === "Enter") zatwierdzNazwe(w);
          if (e.key === "Escape") edytowana = null;
        }}
      />
    {:else}
    <button
      type="button"
      class="wpis"
      class:wybrany={deck.podglad.otwarty && deck.podglad.sciezka === w.sciezka}
      style:padding-left="{6 + glebokosc * 14}px"
      title={a.konflikt ? t("Ten plik zmieniły dwie sesje") : w.sciezka}
      onclick={() => przelacz(w)}
      oncontextmenu={(e) => pokazMenu(e, w)}
    >
      <span class="strzalka">{w.katalog ? (rozwiniete.has(w.sciezka) ? "▾" : "▸") : ""}</span>
      <span class="nazwa" class:katalog={w.katalog}>{w.nazwa}</span>
      {#if w.baza}<span class="baza" title={t("W bazie wiedzy (dowiązanie)")}>⛓ {t("baza")}</span>{/if}
      {#if a.konflikt}<span class="konflikt">!</span>{/if}
      {#each a.kolory as kolor (kolor)}<span class="kropka" style:background={kolor}></span>{/each}
    </button>
    {/if}
    {#if w.katalog && rozwiniete.has(w.sciezka)}
      {@render poziom(w.sciezka, glebokosc + 1)}
    {/if}
  {/each}
{/snippet}

<div class="drzewo">
  <div class="tytul">
    <span>{t("PLIKI")}</span>
    <span class="katalog-projektu" title={korzen}>{krotko(korzen)}</span>
  </div>
  <div class="lista">
    {@render poziom(korzen, 0)}
  </div>
  {#if blad}<div class="blad">{blad}</div>{/if}
</div>

<svelte:window onclick={zamknijMenu} onkeydown={(e) => e.key === "Escape" && zamknijMenu()} onblur={zamknijMenu} />

{#if menu}
  {@const w = menu.w}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
  <div class="menu" role="menu" tabindex="-1" style:left="{menu.x}px" style:top="{menu.y}px" onclick={(e) => e.stopPropagation()}>
    {#if !w.katalog}
      <button type="button" role="menuitem" onclick={() => (deck.otworzPlik(w.sciezka), zamknijMenu())}>{t("Otwórz w podglądzie")}</button>
    {/if}
    <button type="button" role="menuitem" onclick={() => (openPath(w.sciezka).catch(() => {}), zamknijMenu())}>{t("Otwórz w domyślnym programie")}</button>
    <button type="button" role="menuitem" onclick={() => (revealItemInDir(w.sciezka).catch(() => {}), zamknijMenu())}>{t("Pokaż w menedżerze plików")}</button>
    <button type="button" role="menuitem" onclick={() => (navigator.clipboard?.writeText(w.sciezka).catch(() => {}), zamknijMenu())}>{t("Kopiuj ścieżkę")}</button>
    <div class="kreska"></div>
    <button type="button" role="menuitem" onclick={() => zacznijZmianeNazwy(w)}>{t("Zmień nazwę")}</button>
    <button type="button" role="menuitem" class="usun" onclick={() => doKosza(w)}>{potwierdzKosz ? t("Na pewno do kosza?") : t("Do kosza")}</button>
  </div>
{/if}

<style>
  .drzewo { display: flex; flex-direction: column; min-height: 0; flex: 1; }
  .tytul { display: flex; align-items: center; gap: 6px; padding: 0 6px 4px; }
  .tytul > span:first-child { color: var(--szary); font-size: 11px; font-weight: 600; letter-spacing: 0.04em; }
  .katalog-projektu { flex: 1; min-width: 0; color: #a3abb5; font-family: var(--mono); font-size: 10.5px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .lista { overflow: auto; min-height: 0; flex: 1; }
  .wpis {
    display: flex;
    align-items: center;
    gap: 6px;
    width: 100%;
    height: 24px;
    padding-right: 6px;
    border: none;
    border-radius: 5px;
    background: transparent;
    cursor: pointer;
    font-size: 12px;
    color: var(--tekst-2);
  }
  .wpis:hover { background: #ffffff0a; }
  .wpis.wybrany { background: var(--akcent-tlo); color: var(--tekst); }
  .strzalka { color: var(--szary); width: 10px; font-size: 10px; flex: none; }
  .nazwa { flex: 1; min-width: 0; text-align: left; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .kropka { width: 7px; height: 7px; border-radius: 4px; flex: none; }
  .zmiana-nazwy { height: 24px; width: calc(100% - 30px); padding: 0 6px; border-radius: 5px; border: 1px solid var(--akcent); background: #15181b; color: var(--tekst); font-size: 12px; outline: none; }
  .blad { color: #f47c84; font-size: 11.5px; padding: 4px 6px; }
  .menu { position: fixed; z-index: 30; min-width: 220px; padding: 4px; border-radius: 8px; background: var(--karta); border: 1px solid #4a525c; box-shadow: 0 12px 30px #000a; display: flex; flex-direction: column; }
  .menu button { text-align: left; height: 28px; padding: 0 10px; border: none; border-radius: 5px; background: transparent; color: var(--tekst-2); font-size: 12.5px; cursor: pointer; }
  .menu button:hover { background: var(--akcent-tlo); color: var(--tekst); }
  .menu .usun { color: #f47c84; }
  .menu .usun:hover { background: #3a1d21; color: #f47c84; }
  .menu .kreska { height: 1px; background: var(--ramka); margin: 4px 2px; }
  .baza { flex: none; color: #b49cf0; font-size: 10.5px; white-space: nowrap; }
  .konflikt { width: 14px; height: 14px; border-radius: 7px; background: var(--bursztyn); color: #241a08; font-size: 10px; font-weight: 800; display: grid; place-items: center; flex: none; }
</style>
