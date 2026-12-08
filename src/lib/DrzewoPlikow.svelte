<script lang="ts">
  // Drzewo plików projektu aktywnej sesji (pod listą sesji). Katalogi rozwijane na klik (wczytywane leniwie),
  // kropki w kolorach sesji, które zmieniły plik; plik zmieniony na pewno przez dwie sesje = ostrzeżenie.
  import { api, type WpisPliku } from "./api";
  import { deck } from "./deck.svelte";
  import { t } from "./i18n.svelte";

  let { katalog }: { katalog: string } = $props();

  let zawartosc = $state<Record<string, WpisPliku[]>>({});
  let rozwiniete = $state<Set<string>>(new Set());
  let korzen = $state("");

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
    <button
      type="button"
      class="wpis"
      class:wybrany={deck.podglad.otwarty && deck.podglad.sciezka === w.sciezka}
      style:padding-left="{6 + glebokosc * 14}px"
      title={a.konflikt ? t("Ten plik zmieniły dwie sesje") : w.sciezka}
      onclick={() => przelacz(w)}
    >
      <span class="strzalka">{w.katalog ? (rozwiniete.has(w.sciezka) ? "▾" : "▸") : ""}</span>
      <span class="nazwa" class:katalog={w.katalog}>{w.nazwa}</span>
      {#if a.konflikt}<span class="konflikt">!</span>{/if}
      {#each a.kolory as kolor (kolor)}<span class="kropka" style:background={kolor}></span>{/each}
    </button>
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
</div>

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
  .konflikt { width: 14px; height: 14px; border-radius: 7px; background: var(--bursztyn); color: #241a08; font-size: 10px; font-weight: 800; display: grid; place-items: center; flex: none; }
</style>
