<script lang="ts">
  // Menu pod prawym klikiem w terminalu (sesja albo dolna powłoka): Kopiuj / Wklej / Zaznacz wszystko / Szukaj.
  import { deck } from "./deck.svelte";
  import { kopiujZaznaczenie, maZaznaczenie, wklej, zaznaczWszystko } from "./terminale";
  import { t } from "./i18n.svelte";

  const menu = $derived(deck.menuTerminala);
  // stan zaznaczenia w chwili otwarcia menu
  const zaznaczone = $derived(menu ? maZaznaczenie(menu.id) : false);

  function zamknij() {
    deck.menuTerminala = null;
  }
</script>

<svelte:window onclick={zamknij} onkeydown={(e) => e.key === "Escape" && zamknij()} onblur={zamknij} />

{#if menu}
  {@const id = menu.id}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
  <div class="menu" role="menu" tabindex="-1" style:left="{menu.x}px" style:top="{menu.y}px" onclick={(e) => e.stopPropagation()}>
    <button type="button" role="menuitem" disabled={!zaznaczone} onclick={() => (kopiujZaznaczenie(id), zamknij())}>{t("Kopiuj")}<kbd>Ctrl+Shift+C</kbd></button>
    <button type="button" role="menuitem" onclick={() => (wklej(id), zamknij())}>{t("Wklej")}<kbd>Ctrl+Shift+V</kbd></button>
    <button type="button" role="menuitem" onclick={() => (zaznaczWszystko(id), zamknij())}>{t("Zaznacz wszystko")}</button>
    <div class="kreska"></div>
    <button type="button" role="menuitem" onclick={() => ((deck.szukanie = id), zamknij())}>{t("Szukaj w terminalu")}<kbd>Ctrl+Shift+F</kbd></button>
  </div>
{/if}

<style>
  .menu { position: fixed; z-index: 30; width: 220px; padding: 6px; border-radius: 9px; border: 1px solid #4a525c; background: var(--karta); box-shadow: 0 12px 30px #000a; display: flex; flex-direction: column; gap: 2px; }
  button { display: flex; align-items: center; gap: 8px; min-height: 30px; padding: 0 10px; border: none; border-radius: 6px; background: transparent; color: var(--tekst); font-size: 12.5px; text-align: left; cursor: pointer; }
  button:hover:not(:disabled) { background: #ffffff10; }
  button:disabled { color: var(--szary-2); cursor: default; }
  kbd { margin-left: auto; color: var(--szary); font-family: inherit; font-size: 11px; }
  .kreska { height: 1px; margin: 3px 4px; background: #353b43; }
</style>
