<script lang="ts">
  import { deck, KOLORY_STANU } from "./deck.svelte";
  import { wepnij } from "./terminale";
  import { t } from "./i18n.svelte";

  let { id, duzy = false }: { id: string | null; duzy?: boolean } = $props();

  const s = $derived(deck.sesja(id));
  const przypieta = $derived(!!s && !!deck.zestaw(s.zestaw)?.przypiete.includes(s.id));
  const galaz = $derived(s ? deck.podsumowania[s.id]?.galaz : null);
  let kontener: HTMLDivElement | undefined = $state();
  let potwierdz = $state(false);
  let czasomierz = 0;

  // Wpięcie terminala tej sesji w panel (terminal żyje dalej, gdy sesja wychodzi z panelu).
  $effect(() => {
    if (id && kontener) return wepnij(id, kontener);
  });

  function katalogKrotko(k: string) {
    return k.replace(/^\/home\/[^/]+/, "~").replace(/^C:\\Users\\[^\\]+/i, "~");
  }

  function zamknij() {
    if (!s) return;
    if (s.zakonczona || potwierdz) {
      deck.usun(s.id);
      return;
    }
    potwierdz = true;
    clearTimeout(czasomierz);
    czasomierz = window.setTimeout(() => (potwierdz = false), 3000);
  }
</script>

{#if s}
  <section
    class="panel"
    class:aktywny={deck.aktywna === s.id}
    class:czeka={s.stan === "czeka"}
    style:grid-row={duzy ? "span 2" : null}
    aria-label={s.nazwa}
  >
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <div class="naglowek" style:--kolor={s.kolor} onclick={() => deck.aktywuj(s.id)}>
      <span class="kropka" class:pulsuje={s.stan === "pracuje"} style:background={KOLORY_STANU[s.stan]}></span>
      <span class="nazwa">{s.nazwa}</span>
      {#if s.model}<span class="model" title={t("Model")}>{s.model}</span>{/if}
      <!-- jak w makiecie: gałąź git; bez gita - katalog (pełna ścieżka w dymku) -->
      <span class="katalog" title={s.katalog}>{galaz ?? katalogKrotko(s.katalog)}</span>
      <span class="odstep"></span>
      <span class="stan" style:color={KOLORY_STANU[s.stan]} style:border-color={KOLORY_STANU[s.stan] + "55"}>
        {t(s.zakonczona ? "zakończona" : s.stan)}
      </span>
      <button
        type="button"
        class="ikona"
        class:wlaczona={przypieta}
        aria-label={t("Przypnij panel")}
        title={przypieta ? t("Przypięty - nigdy nie zostanie wymieniony. Klik odpina.") : t("Przypnij - panel nie będzie wymieniany na inne sesje")}
        onclick={() => deck.przypnij(s.id)}
      >
        <svg viewBox="0 0 24 24" width="13" height="13" aria-hidden="true"><path d="M9 4h6l-1 5 3 3v2H7v-2l3-3z" /><path d="M12 14v6" /></svg>
      </button>
      <button type="button" class="ikona" aria-label={t("Na cały obszar")} title={t("Na cały obszar / z powrotem (Ctrl+Shift+M)")} onclick={() => deck.maksymalizuj(s.id)}>⤢</button>
      <button
        type="button"
        class="ikona"
        class:uwaga={potwierdz}
        aria-label={t("Zakończ sesję")}
        title={s.zakonczona ? t("Usuń sesję") : potwierdz ? t("Kliknij jeszcze raz, żeby zakończyć proces agenta") : t("Zakończ sesję")}
        onclick={zamknij}
      >{potwierdz ? t("Zakończyć?") : "✕"}</button>
    </div>
    <div class="terminal" bind:this={kontener}></div>
  </section>
{:else}
  <section class="panel pusty" style:grid-row={duzy ? "span 2" : null}>
    <button type="button" class="dodaj" onclick={() => (deck.oknoNowej = true)}>{t("+ Nowa sesja")}</button>
    {#if deck.sesjeZestawu(deck.zestawId).some((x) => !deck.naPanelu(x.id))}
      <span class="podpowiedz">{t("albo kliknij sesję z listy po lewej")}</span>
    {/if}
  </section>
{/if}

<style>
  .panel {
    min-width: 0;
    min-height: 0;
    display: flex;
    flex-direction: column;
    border-radius: 8px;
    overflow: hidden;
    border: 1px solid var(--ramka);
    background: var(--terminal);
  }
  .panel.czeka { border-color: #8a6a33; }
  .panel.aktywny { border-color: var(--akcent); }
  .naglowek {
    height: 32px;
    flex: none;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 0 6px 0 10px;
    border-bottom: 1px solid var(--ramka);
    border-left: 4px solid var(--kolor);
    background: linear-gradient(90deg, color-mix(in srgb, var(--kolor) 15%, transparent), #22262b 45%);
  }
  .kropka { width: 8px; height: 8px; border-radius: 4px; flex: none; }
  .kropka.pulsuje { box-shadow: 0 0 0 3px rgba(61, 174, 233, 0.25); }
  .nazwa { font-size: 12.5px; font-weight: 600; white-space: nowrap; }
  .katalog {
    color: var(--szary);
    font-family: var(--mono);
    font-size: 11px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    min-width: 0;
  }
  .model {
    font-family: var(--mono);
    font-size: 11px;
    color: var(--tekst-2);
    padding: 0 6px;
    border-radius: 4px;
    background: #ffffff10;
    white-space: nowrap;
  }
  .odstep { flex: 1; }
  .stan { font-size: 11px; padding: 1px 8px; border-radius: 9px; white-space: nowrap; border: 1px solid; }
  .ikona {
    min-width: 24px;
    height: 24px;
    border: none;
    border-radius: 5px;
    background: transparent;
    color: var(--szary-2);
    font-size: 13px;
    cursor: pointer;
    display: grid;
    place-items: center;
    padding: 0 4px;
  }
  .ikona:hover { background: #ffffff12; color: var(--tekst-2); }
  .ikona svg { fill: none; stroke: currentColor; stroke-width: 2; stroke-linecap: round; stroke-linejoin: round; }
  .ikona.wlaczona { border: 1px solid var(--akcent); background: var(--akcent-tlo); color: var(--akcent-jasny); }
  .ikona.uwaga { color: #f47c84; font-size: 11.5px; }
  .terminal { flex: 1; min-height: 0; padding: 6px 0 2px 10px; overflow: hidden; }
  .pusty {
    align-items: center;
    justify-content: center;
    gap: 8px;
    border-style: dashed;
    border-color: var(--ramka-jasna);
    background: transparent;
  }
  .dodaj {
    height: 32px;
    padding: 0 14px;
    border-radius: 7px;
    border: 1px solid var(--ramka-jasna);
    background: #2c3138;
    font-size: 12.5px;
    cursor: pointer;
  }
  .podpowiedz { color: var(--szary-2); font-size: 11.5px; }
</style>
