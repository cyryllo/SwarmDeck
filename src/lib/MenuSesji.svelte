<script lang="ts">
  // Menu sesji pod prawym klikiem: na liście sesji, w nagłówku panelu i na kafelku Pulpitu.
  import { api } from "./api";
  import { deck } from "./deck.svelte";
  import { t } from "./i18n.svelte";
  import { wiedza } from "./wiedza.svelte";

  const menu = $derived(deck.menuSesji);
  const s = $derived(menu ? deck.sesja(menu.id) : undefined);
  const miejsce = $derived(s ? deck.miejscePanelu(s.id) : -1);

  function zamknij() {
    deck.menuSesji = null;
  }
</script>

<svelte:window onclick={zamknij} onkeydown={(e) => e.key === "Escape" && zamknij()} onblur={zamknij} />

{#if menu && s}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
  <div class="menu" role="menu" tabindex="-1" style:left="{menu.x}px" style:top="{menu.y}px" onclick={(e) => e.stopPropagation()}>
    <div class="tytul"><span class="pasek" style:background={s.kolor}></span>{s.nazwa}</div>
    <button type="button" role="menuitem" onclick={() => ((deck.edycjaSesji = s.id), zamknij())}>{t("Edytuj sesję…")}</button>
    <button type="button" role="menuitem" onclick={() => (deck.pokazSesje(s.id), zamknij())}>{t("Otwórz jako jedną sesję")}</button>
    {#if deck.czyMozePrzelaczyc(s.id)}
      <button type="button" role="menuitem" onclick={() => (deck.przelaczWidok(s.id), zamknij())}>{s.okno ? t("Ta sama rozmowa w terminalu") : t("Ta sama rozmowa w oknie")}</button>
    {/if}
    {#if wiedza.dostepna && !s.ssh}
      <div class="kreska"></div>
      <button type="button" role="menuitem" class="fiolet" onclick={() => (wiedza.wlaczona ? (wiedza.oknoPolaczenia = s.katalog) : deck.pokazUstawienia("wiedza"), zamknij())}>
        <svg viewBox="0 0 24 24" width="13" height="13" aria-hidden="true"><path d="M4 5a2 2 0 0 1 2-2h13v16H6a2 2 0 0 0-2 2z" /><path d="M4 21V5" /><path d="M8 7h7" /></svg>{t("Połącz z bazą wiedzy…")}
      </button>
      {#if wiedza.stany[s.katalog]?.pliki.length}
        <button type="button" role="menuitem" title={t("Pliki wrócą do projektu jako zwykłe pliki (kopie z bazy); baza zostaje bez zmian")} onclick={() => (api.wiedzaOdlacz(s.katalog).then(() => wiedza.odswiez(s.katalog)).catch((e) => (deck.komunikat = String(e))), zamknij())}>{t("Odłącz od bazy wiedzy")}</button>
      {/if}
      <div class="kreska"></div>
    {/if}
    {#if miejsce >= 0 && deck.widok === "panele" && s.zestaw === deck.zestawId}
      <button type="button" role="menuitem" disabled={miejsce === 0} onclick={() => (deck.zamienPanele(miejsce, miejsce - 1), zamknij())}>← {t("Przesuń w lewo")}</button>
      <button type="button" role="menuitem" disabled={miejsce >= deck.liczbaPaneli - 1} onclick={() => (deck.zamienPanele(miejsce, miejsce + 1), zamknij())}>{t("Przesuń w prawo")} →</button>
    {/if}
    {#if s.zakonczona}
      <button type="button" role="menuitem" onclick={() => (deck.uruchomPonownie(s.id), zamknij())}>{s.ssh ? t("Połącz ponownie") : t("Uruchom ponownie")}</button>
    {/if}
  </div>
{/if}

<style>
  .menu { position: fixed; z-index: 30; width: 230px; padding: 6px; border-radius: 9px; border: 1px solid #4a525c; background: var(--karta); box-shadow: 0 12px 30px #000a; display: flex; flex-direction: column; gap: 2px; }
  .tytul { display: flex; align-items: center; gap: 8px; padding: 4px 10px 6px; color: var(--szary); font-size: 11.5px; border-bottom: 1px solid #353b43; margin-bottom: 4px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .pasek { width: 4px; height: 14px; border-radius: 2px; flex: none; }
  button { display: flex; align-items: center; min-height: 30px; padding: 0 10px; border: none; border-radius: 6px; background: transparent; color: var(--tekst); font-size: 12.5px; text-align: left; cursor: pointer; }
  button:hover:not(:disabled) { background: #ffffff10; }
  button:disabled { color: var(--szary-2); cursor: default; }
  .kreska { height: 1px; background: #353b43; margin: 2px 4px; }
  .fiolet { gap: 8px; color: #d6c8fa; }
  .fiolet svg { fill: none; stroke: #b49cf0; stroke-width: 2; stroke-linecap: round; stroke-linejoin: round; flex: none; }
</style>
