<script lang="ts">
  // Karty zestawów nad panelami (Ctrl+1..9). Podwójny klik = zmiana nazwy; × na pustym zestawie = usuń.
  import { deck } from "./deck.svelte";
  import { t } from "./i18n.svelte";

  let edytowany = $state<string | null>(null);
  let nowaNazwa = $state("");

  function edytuj(id: string, nazwa: string) {
    edytowany = id;
    nowaNazwa = nazwa;
  }

  function zatwierdz() {
    if (edytowany) deck.zmienNazweZestawu(edytowany, nowaNazwa);
    edytowany = null;
  }

  function wybierzTekst(el: HTMLInputElement) {
    el.focus();
    el.select();
  }
</script>

<nav aria-label={t("Zestawy")}>
  {#each deck.zestawy as z, i (z.id)}
    <div class="karta" class:wybrana={z.id === deck.zestawId}>
      {#if edytowany === z.id}
        <span class="kolor" style:background={z.kolor}></span>
        <input
          bind:value={nowaNazwa}
          use:wybierzTekst
          onblur={zatwierdz}
          onkeydown={(e) => {
            if (e.key === "Enter") zatwierdz();
            if (e.key === "Escape") edytowany = null;
          }}
        />
      {:else}
        <button
          type="button"
          class="wybierz"
          title={t("Zestaw „{nazwa}” - własny układ i sesje. Podwójny klik zmienia nazwę.", { nazwa: z.nazwa })}
          onclick={() => deck.wybierzZestaw(z.id)}
          ondblclick={() => edytuj(z.id, z.nazwa)}
        >
          <span class="kolor" style:background={z.kolor}></span>
          {z.nazwa}
          <span class="liczba">{deck.sesjeZestawu(z.id).length}</span>
          {#if deck.czyZestawCzeka(z.id)}<span class="czeka" title={t("Sesja w tym zestawie czeka")}></span>{/if}
          {#if i < 9}<span class="skrot">Ctrl+{i + 1}</span>{/if}
        </button>
        {#if !deck.sesjeZestawu(z.id).length && deck.zestawy.length > 1}
          <button type="button" class="usun" title={t("Usuń pusty zestaw")} aria-label={t("Usuń zestaw")} onclick={() => deck.usunZestaw(z.id)}>✕</button>
        {/if}
      {/if}
    </div>
  {/each}
  <button type="button" class="dodaj" title={t("Nowy zestaw")} aria-label={t("Nowy zestaw")} onclick={() => deck.dodajZestaw()}>+</button>
</nav>

<style>
  nav {
    height: 38px;
    flex: none;
    display: flex;
    align-items: flex-end;
    gap: 2px;
    padding: 0 14px;
    border-bottom: 1px solid var(--ramka);
  }
  .karta {
    display: flex;
    align-items: center;
    height: 32px;
    border-radius: 8px 8px 0 0;
    border: 1px solid transparent;
    margin-bottom: -1px;
    color: #a3abb5;
  }
  .karta.wybrana { background: var(--karta); color: var(--tekst); border-color: #353b43; border-bottom-color: var(--karta); font-weight: 600; }
  .wybierz {
    display: flex;
    align-items: center;
    gap: 7px;
    height: 100%;
    padding: 0 14px;
    border: none;
    background: transparent;
    font-size: 12.5px;
    font-weight: inherit;
    cursor: pointer;
  }
  .karta:not(.wybrana):hover { color: var(--tekst-2); }
  .kolor { width: 8px; height: 8px; border-radius: 2px; flex: none; }
  .liczba { color: var(--szary); font-size: 11px; font-weight: 400; }
  .czeka { width: 7px; height: 7px; border-radius: 4px; background: var(--bursztyn); }
  .skrot { color: var(--szary-2); font-size: 10.5px; font-weight: 400; }
  .usun { border: none; background: transparent; color: var(--szary-2); cursor: pointer; padding: 0 8px 0 0; font-size: 11px; }
  .usun:hover { color: #f47c84; }
  input {
    width: 140px;
    height: 24px;
    margin: 0 8px 0 6px;
    padding: 0 6px;
    border-radius: 5px;
    border: 1px solid var(--akcent);
    background: #15181b;
    color: var(--tekst);
    font-size: 12.5px;
    outline: none;
  }
  .karta:has(input) { padding-left: 12px; }
  .dodaj { height: 30px; width: 30px; border: none; background: transparent; color: #a3abb5; font-size: 16px; cursor: pointer; }
  .dodaj:hover { color: var(--tekst); }
</style>
