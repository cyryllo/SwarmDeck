<script lang="ts">
  import { deck, KOLORY_STANU, miejsceSesji } from "./deck.svelte";
  import TerminalDolny from "./TerminalDolny.svelte";
  import Szukaj from "./Szukaj.svelte";
  import PanelOkienkowy from "./PanelOkienkowy.svelte";
  import { wepnij } from "./terminale";
  import { t } from "./i18n.svelte";

  let { id, duzy = false, miejsce = -1 }: { id: string | null; duzy?: boolean; miejsce?: number } = $props();

  // Zmiana kolejności paneli: nagłówek przeciągnięty na inny panel (też pusty) = zamiana miejscami.
  const TYP = "application/x-swarmdeck-panel";
  let cel = $state(false);

  function zacznijPrzeciaganie(e: DragEvent) {
    if (!e.dataTransfer || miejsce < 0) return;
    e.dataTransfer.setData(TYP, String(miejsce));
    e.dataTransfer.effectAllowed = "move";
  }

  function nadPanelem(e: DragEvent) {
    if (!e.dataTransfer?.types.includes(TYP)) return;
    e.preventDefault();
    e.dataTransfer.dropEffect = "move";
    cel = true;
  }

  function upusc(e: DragEvent) {
    cel = false;
    const skad = Number(e.dataTransfer?.getData(TYP) ?? "");
    if (!e.dataTransfer?.types.includes(TYP) || Number.isNaN(skad)) return;
    e.preventDefault();
    deck.zamienPanele(skad, miejsce);
  }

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
    class:cel
    style:grid-row={duzy ? "span 2" : null}
    aria-label={s.nazwa}
    ondragover={nadPanelem}
    ondragleave={() => (cel = false)}
    ondrop={upusc}
  >
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <div
      class="naglowek"
      style:--kolor={s.kolor}
      draggable="true"
      title={t("Przeciągnij na inny panel, żeby zamienić je miejscami · prawy klik - menu sesji")}
      onclick={() => deck.aktywuj(s.id)}
      oncontextmenu={(e) => deck.pokazMenuSesji(e, s.id)}
      ondragstart={zacznijPrzeciaganie}
    >
      <span class="kropka" class:pulsuje={s.stan === "pracuje"} style:background={KOLORY_STANU[s.stan]}></span>
      <span class="nazwa">{s.nazwa}</span>
      {#if s.okno}
        <span class="rodzaj" title={t("Panel okienkowy - agent przez ACP")}><svg viewBox="0 0 24 24" width="11" height="11" aria-hidden="true"><path d="M3 5h18v14H3zM3 9h18" /></svg>{t(deck.profilSesji(s.id)?.nazwa ?? s.profil)}</span>
      {/if}
      {#if s.model}<span class="model" title={t("Model")}>{s.model}</span>{/if}
      {#if s.dostep}
        <!-- przełączniki dostępu lokalnego modelu - zmiana działa od następnego kroku modelu -->
        <span class="dostep">
          {#each [["pliki", "Pliki", "M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"], ["terminal", "Terminal", "M4 5h16v14H4zM8 10l3 2-3 2M13 15h3"], ["internet", "Internet", "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM3 12h18M12 3c3 3 3 15 0 18M12 3c-3 3-3 15 0 18"]] as [k, nazwa, sciezka] (k)}
            {@const wl = s.dostep[k as "pliki" | "terminal" | "internet"]}
            <button
              type="button"
              class="dostep-przycisk"
              class:wlaczony={wl}
              aria-pressed={wl}
              title={`${t(nazwa)}: ${wl ? t("włączony - klik wyłącza") : t("wyłączony - klik włącza")}`}
              onclick={(e) => (e.stopPropagation(), deck.przelaczDostep(s.id, k as "pliki" | "terminal" | "internet"))}
            ><svg viewBox="0 0 24 24" width="13" height="13" aria-hidden="true"><path d={sciezka} /></svg></button>
          {/each}
        </span>
      {/if}
      <!-- jak w makiecie: gałąź git; bez gita - katalog (pełna ścieżka w dymku); SSH - użytkownik@host:katalog -->
      {#if s.ssh}
        <span class="katalog ssh" title={`ssh ${miejsceSesji(s)}`}>{miejsceSesji(s)}</span>
      {:else}
        <span class="katalog" title={s.katalog}>{galaz ?? miejsceSesji(s)}</span>
      {/if}
      <span class="odstep"></span>
      <span class="stan" style:color={KOLORY_STANU[s.stan]} style:border-color={KOLORY_STANU[s.stan] + "55"}>
        {t(s.zakonczona ? "zakończona" : s.stan)}
      </span>
      <button
        type="button"
        class="ikona"
        class:wlaczona={deck.szukanie === s.id}
        aria-label={t("Szukaj w terminalu")}
        aria-pressed={deck.szukanie === s.id}
        title={s.okno ? t("Szukaj w rozmowie (Ctrl+Shift+F)") : t("Szukaj w terminalu (Ctrl+Shift+F)")}
        onclick={() => deck.przelaczSzukanie(s.id)}
      >
        <svg viewBox="0 0 24 24" width="13" height="13" aria-hidden="true"><circle cx="11" cy="11" r="7" /><path d="M20 20l-4-4" /></svg>
      </button>
      {#if deck.czyMozePrzelaczyc(s.id)}
        <!-- ta sama rozmowa w drugim widoku (okno <-> terminal) -->
        <button type="button" class="ikona" aria-label={s.okno ? t("Ta sama rozmowa w terminalu") : t("Ta sama rozmowa w oknie")} title={s.okno ? t("Ta sama rozmowa w terminalu") : t("Ta sama rozmowa w oknie")} onclick={() => deck.przelaczWidok(s.id)}>
          <svg viewBox="0 0 24 24" width="13" height="13" aria-hidden="true"><path d={s.okno ? "M4 5h16v14H4zM8 10l3 2-3 2M13 15h3" : "M3 5h18v14H3zM3 9h18"} /></svg>
        </button>
      {/if}
      <button
        type="button"
        class="ikona"
        class:wlaczona={!!deck.terminalDolny[s.id]}
        aria-label={t("Terminal")}
        aria-pressed={!!deck.terminalDolny[s.id]}
        title={deck.terminalDolny[s.id] ? t("Schowaj terminal (powłoka działa dalej)") : t("Terminal w katalogu projektu - zwykła lokalna powłoka, na dole")}
        onclick={() => deck.przelaczTerminalDolny(s.id)}
      >
        <svg viewBox="0 0 24 24" width="13" height="13" aria-hidden="true"><rect x="3" y="4" width="18" height="16" rx="2" /><path d="M7 9l3 3-3 3M12 15h5" /></svg>
      </button>
      <button
        type="button"
        class="ikona"
        aria-label={t("Otwórz jako jedną sesję")}
        title={t("Otwórz samą tę sesję na cały ekran - z plikami po lewej i podglądem po prawej")}
        onclick={() => deck.pokazSesje(s.id)}
      >
        <svg viewBox="0 0 24 24" width="13" height="13" aria-hidden="true"><rect x="3" y="4" width="18" height="16" rx="2" /><path d="M9 4v16" /></svg>
      </button>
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
      {#if s.zakonczona}
        <button type="button" class="ikona" aria-label={t("Uruchom ponownie")} title={s.ssh ? t("Połącz ponownie") : t("Uruchom ponownie")} onclick={() => deck.uruchomPonownie(s.id)}>
          <svg viewBox="0 0 24 24" width="13" height="13" aria-hidden="true"><path d="M20 11a8 8 0 1 0-2.3 5.7" /><path d="M20 4v7h-7" /></svg>
        </button>
      {/if}
      <button
        type="button"
        class="ikona"
        class:uwaga={potwierdz}
        aria-label={t("Zakończ sesję")}
        title={s.zakonczona ? t("Usuń sesję") : potwierdz ? t("Kliknij jeszcze raz, żeby zakończyć proces agenta") : t("Zakończ sesję")}
        onclick={zamknij}
      >{potwierdz ? t("Zakończyć?") : "✕"}</button>
    </div>
    {#if s.okno}
      <PanelOkienkowy {s} />
    {:else}
      <div class="terminal" bind:this={kontener}></div>
    {/if}
    {#if deck.szukanie === s.id}<Szukaj id={s.id} />{/if}
    {#if deck.terminalDolny[s.id]}<TerminalDolny {s} maly />{/if}
  </section>
{:else}
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <section class="panel pusty" class:cel style:grid-row={duzy ? "span 2" : null} ondragover={nadPanelem} ondragleave={() => (cel = false)} ondrop={upusc}>
    <button type="button" class="dodaj" onclick={() => (deck.oknoNowej = true)}>{t("+ Nowa sesja")}</button>
    {#if deck.sesjeZestawu(deck.zestawId).some((x) => !deck.naPanelu(x.id))}
      <span class="podpowiedz">{t("albo kliknij sesję z listy po lewej")}</span>
    {/if}
  </section>
{/if}

<style>
  .panel.cel { outline: 2px dashed var(--akcent); outline-offset: -2px; }
  .naglowek[draggable="true"] { cursor: grab; }
  .panel {
    position: relative;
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
  /* SSH: adres serwera jako znaczek - od razu widać, że ten terminal jest zdalny */
  .katalog.ssh { color: var(--tekst-2); padding: 1px 6px; border-radius: 4px; background: #ffffff10; }
  .model {
    font-family: var(--mono);
    font-size: 11px;
    color: var(--tekst-2);
    padding: 0 6px;
    border-radius: 4px;
    background: #ffffff10;
    white-space: nowrap;
  }
  .dostep { display: flex; gap: 2px; }
  .rodzaj { display: flex; align-items: center; gap: 4px; padding: 1px 6px; border-radius: 4px; background: #ffffff10; color: var(--tekst-2); font-size: 11px; white-space: nowrap; }
  .rodzaj svg { fill: none; stroke: currentColor; stroke-width: 2; }
  .dostep-przycisk { width: 22px; height: 20px; display: grid; place-items: center; border-radius: 5px; border: 1px solid transparent; background: transparent; color: var(--szary-2); cursor: pointer; padding: 0; }
  .dostep-przycisk svg { fill: none; stroke: currentColor; stroke-width: 2; stroke-linecap: round; stroke-linejoin: round; }
  .dostep-przycisk.wlaczony { border-color: #3daee955; background: var(--akcent-tlo); color: var(--akcent-jasny); }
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
