<script lang="ts">
  // Pasek szukania w terminalu (Ctrl+Shift+F): Enter = następne, Shift+Enter = poprzednie, Esc zamyka.
  // Szuka też w przewiniętej historii terminala.
  import { deck } from "./deck.svelte";
  import { koniecSzukania, szukaj } from "./terminale";
  import { t } from "./i18n.svelte";

  let { id }: { id: string } = $props();
  let tekst = $state("");
  let brak = $state(false);

  function dalej(wstecz = false) {
    brak = !!tekst && !szukaj(id, tekst, wstecz);
  }

  function zamknij() {
    deck.szukanie = null;
    koniecSzukania(id);
  }

  function klawisz(e: KeyboardEvent) {
    if (e.key === "Enter") {
      e.preventDefault();
      dalej(e.shiftKey);
    } else if (e.key === "Escape") {
      e.preventDefault();
      zamknij();
    }
  }

  function focus(el: HTMLInputElement) {
    el.focus();
    el.select();
  }
</script>

<div class="szukaj" class:brak>
  <svg viewBox="0 0 24 24" width="13" height="13" aria-hidden="true"><circle cx="11" cy="11" r="7" /><path d="M20 20l-4-4" /></svg>
  <input bind:value={tekst} use:focus placeholder={deck.sesja(id)?.okno ? t("Szukaj w rozmowie") : t("Szukaj w terminalu")} spellcheck="false" onkeydown={klawisz} oninput={() => dalej()} />
  {#if brak}<span class="nic">{t("brak")}</span>{/if}
  <button type="button" title={t("Poprzednie (Shift+Enter)")} aria-label={t("Poprzednie")} onclick={() => dalej(true)}>↑</button>
  <button type="button" title={t("Następne (Enter)")} aria-label={t("Następne")} onclick={() => dalej()}>↓</button>
  <button type="button" title={t("Zamknij (Esc)")} aria-label={t("Zamknij")} onclick={zamknij}>✕</button>
</div>

<style>
  .szukaj { position: absolute; top: var(--szukaj-gora, 40px); right: 14px; z-index: 4; display: flex; align-items: center; gap: 4px; padding: 4px 4px 4px 10px; border-radius: 8px; border: 1px solid var(--ramka-jasna); background: var(--karta); box-shadow: 0 6px 20px #0008; }
  .szukaj.brak { border-color: #6b3a3f; }
  svg { fill: none; stroke: var(--szary); stroke-width: 2; stroke-linecap: round; flex: none; }
  input { width: 190px; height: 26px; padding: 0 6px; border: none; outline: none; background: transparent; color: var(--tekst); font-family: var(--mono); font-size: 12px; }
  .nic { color: #f47c84; font-size: 11px; }
  button { width: 24px; height: 24px; border: none; border-radius: 5px; background: transparent; color: #a3abb5; cursor: pointer; }
  button:hover { background: #ffffff12; }
</style>
