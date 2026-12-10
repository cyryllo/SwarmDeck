<script lang="ts">
  // Menu sesji pod prawym klikiem: na liście sesji, w nagłówku panelu i na kafelku Pulpitu.
  import { deck } from "./deck.svelte";
  import { t } from "./i18n.svelte";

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
</style>
