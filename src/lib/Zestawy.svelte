<script lang="ts">
  // Karty zestawów nad panelami (Ctrl+1..9). Podwójny klik = zmiana nazwy; ✕ = zamknij (pusty od razu, z sesjami -
  // po potwierdzeniu, razem z agentami).
  // Prawy klik na karcie = menu (zmień nazwę, zapisz jako szablon, usuń); „+” = pusty zestaw albo z szablonu.
  import { deck, KOLORY_STANU } from "./deck.svelte";
  import { t } from "./i18n.svelte";

  let edytowany = $state<string | null>(null);
  let nowaNazwa = $state("");
  let menuPlus = $state<{ x: number; y: number } | null>(null);
  let menuKarty = $state<{ x: number; y: number; id: string } | null>(null);

  // przeciąganie karty na inne miejsce
  const TYP = "application/x-swarmdeck-zestaw";
  let celKarty = $state<number | null>(null);

  function nadKarta(e: DragEvent, i: number) {
    if (!e.dataTransfer?.types.includes(TYP)) return;
    e.preventDefault();
    e.dataTransfer.dropEffect = "move";
    celKarty = i;
  }

  function upuscKarte(e: DragEvent, i: number) {
    celKarty = null;
    const skad = Number(e.dataTransfer?.getData(TYP) ?? "");
    if (!e.dataTransfer?.types.includes(TYP) || Number.isNaN(skad)) return;
    e.preventDefault();
    deck.przesunZestaw(skad, i);
  }

  function zamknijMenu() {
    menuPlus = null;
    menuKarty = null;
  }

  function pokazMenuPlus(e: MouseEvent) {
    e.stopPropagation();
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    menuKarty = null;
    menuPlus = menuPlus ? null : { x: Math.min(r.left, window.innerWidth - 320), y: r.bottom + 2 };
  }

  function pokazMenuKarty(e: MouseEvent, id: string) {
    e.preventDefault();
    e.stopPropagation();
    menuPlus = null;
    menuKarty = { x: Math.min(e.clientX, window.innerWidth - 250), y: e.clientY, id };
  }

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
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div
      class="karta"
      class:wybrana={z.id === deck.zestawId}
      class:cel={celKarty === i}
      draggable={edytowany !== z.id}
      ondragstart={(e) => (e.dataTransfer?.setData(TYP, String(i)), e.dataTransfer && (e.dataTransfer.effectAllowed = "move"))}
      ondragover={(e) => nadKarta(e, i)}
      ondragleave={() => (celKarty = null)}
      ondrop={(e) => upuscKarte(e, i)}
    >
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
          oncontextmenu={(e) => pokazMenuKarty(e, z.id)}
        >
          <span class="kolor" style:background={z.kolor}></span>
          {z.nazwa}
          <span class="liczba">{deck.sesjeZestawu(z.id).length}</span>
          {#if deck.czyZestawCzeka(z.id)}<span class="czeka" title={t("Sesja w tym zestawie czeka")}></span>{/if}
          {#if i < 9}<span class="skrot">Ctrl+{i + 1}</span>{/if}
        </button>
        {#if deck.zestawy.length > 1}
          <button type="button" class="usun" title={deck.sesjeZestawu(z.id).length ? t("Zamknij zestaw razem z sesjami…") : t("Usuń pusty zestaw")} aria-label={t("Zamknij zestaw")} onclick={() => deck.poprosOZamkniecieZestawu(z.id)}>✕</button>
        {/if}
      {/if}
    </div>
  {/each}
  <button type="button" class="dodaj" class:otwarte={!!menuPlus} title={t("Nowy zestaw - pusty albo z szablonu")} aria-label={t("Nowy zestaw")} onclick={pokazMenuPlus}>+</button>
</nav>

<svelte:window onclick={zamknijMenu} onkeydown={(e) => e.key === "Escape" && zamknijMenu()} onblur={zamknijMenu} />

{#if menuPlus}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
  <div class="menu szerokie" role="menu" tabindex="-1" style:left="{menuPlus.x}px" style:top="{menuPlus.y}px" onclick={(e) => e.stopPropagation()}>
    <button type="button" role="menuitem" onclick={() => (deck.dodajZestaw(), zamknijMenu())}>{t("Pusty zestaw")}</button>
    {#if deck.szablony.length}
      <div class="kreska"></div>
      <div class="naglowek-menu">{t("Z SZABLONU")}</div>
      {#each deck.szablony as sz (sz.id)}
        <button type="button" role="menuitem" class="szablon" onclick={() => ((deck.oknoSzablonu = { tryb: "otworz", id: sz.id }), zamknijMenu())}>
          <span class="paski">{#each deck.sesjeSzablonu(sz) as s, i (i)}<span style:background={s.kolor}></span>{/each}</span>
          <span class="opis-szablonu"><span>{sz.nazwa}</span><small>{deck.opisSzablonu(sz)}</small></span>
        </button>
      {/each}
    {/if}
    <div class="kreska"></div>
    <button type="button" role="menuitem" class="link" onclick={() => (deck.pokazUstawienia("szablony"), zamknijMenu())}>{t("Zarządzaj szablonami… (Ustawienia)")}</button>
  </div>
{/if}

{#if menuKarty}
  {@const id = menuKarty.id}
  {@const nr = deck.zestawy.findIndex((x) => x.id === id)}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
  <div class="menu" role="menu" tabindex="-1" style:left="{menuKarty.x}px" style:top="{menuKarty.y}px" onclick={(e) => e.stopPropagation()}>
    <button type="button" role="menuitem" onclick={() => (edytuj(id, deck.zestaw(id)?.nazwa ?? ""), zamknijMenu())}>{t("Zmień nazwę")}</button>
    <button type="button" role="menuitem" disabled={!deck.sesjeZestawu(id).length} onclick={() => ((deck.oknoSzablonu = { tryb: "zapisz", zestaw: id }), zamknijMenu())}>{t("Zapisz jako szablon…")}</button>
    <button type="button" role="menuitem" disabled={!deck.sesje.length} title={t("Wszystkie karty z sesjami i katalogami projektów - obszar pracy wróci jednym kliknięciem")} onclick={() => ((deck.oknoSzablonu = { tryb: "zapisz-wszystkie" }), zamknijMenu())}>{t("Zapisz wszystkie jako szablon…")}</button>
    <button type="button" role="menuitem" disabled={nr <= 0} onclick={() => (deck.przesunZestaw(nr, nr - 1), zamknijMenu())}>← {t("Przesuń w lewo")}</button>
    <button type="button" role="menuitem" disabled={nr >= deck.zestawy.length - 1} onclick={() => (deck.przesunZestaw(nr, nr + 1), zamknijMenu())}>{t("Przesuń w prawo")} →</button>
    <button type="button" role="menuitem" class="usun-menu" disabled={deck.zestawy.length < 2} title={deck.zestawy.length < 2 ? t("To jedyny zestaw") : ""} onclick={() => (deck.poprosOZamkniecieZestawu(id), zamknijMenu())}>{deck.sesjeZestawu(id).length ? t("Zamknij zestaw…") : t("Usuń zestaw")}</button>
  </div>
{/if}

{#if deck.pytanieZestawu}
  {@const z = deck.zestaw(deck.pytanieZestawu)}
  {@const sesje = deck.sesjeZestawu(deck.pytanieZestawu)}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="tlo-pytania" onclick={(e) => e.target === e.currentTarget && (deck.pytanieZestawu = null)} onkeydown={(e) => e.key === "Escape" && (deck.pytanieZestawu = null)}>
    <div class="pytanie" role="alertdialog" aria-label={t("Zamknąć zestaw?")}>
      <h2>{t("Zamknąć zestaw „{nazwa}”?", { nazwa: z?.nazwa ?? "" })}</h2>
      <p>{t("Te sesje zostaną zamknięte, a ich agenci zatrzymani:")}</p>
      <ul>
        {#each sesje as s (s.id)}
          <li><span class="pasek" style:background={s.kolor}></span>{s.nazwa}<span class="stan" style:color={s.zakonczona ? "var(--szary-2)" : KOLORY_STANU[s.stan]}>{t(s.zakonczona ? "zakończona" : s.stan)}</span></li>
        {/each}
      </ul>
      <div class="przyciski">
        <!-- svelte-ignore a11y_autofocus -->
        <button type="button" class="anuluj" autofocus onclick={() => (deck.pytanieZestawu = null)}>{t("Anuluj")}</button>
        <button type="button" class="zamknij" onclick={() => deck.pytanieZestawu && deck.zamknijZestaw(deck.pytanieZestawu)}>{t("Zamknij zestaw i sesje ({liczba})", { liczba: sesje.length })}</button>
      </div>
    </div>
  </div>
{/if}

<style>
  .tlo-pytania { position: fixed; inset: 0; background: #0009; display: grid; place-items: center; z-index: 40; }
  .pytanie { width: 460px; padding: 18px 20px; border-radius: 12px; background: var(--karta); border: 1px solid #4a525c; box-shadow: 0 20px 60px #000a; }
  .pytanie h2 { margin: 0 0 8px; font-size: 16px; }
  .pytanie p { margin: 0 0 10px; color: var(--tekst-2); line-height: 1.45; }
  .pytanie ul { list-style: none; margin: 0 0 14px; padding: 0; display: flex; flex-direction: column; gap: 6px; max-height: 50vh; overflow: auto; }
  .pytanie li { display: flex; align-items: center; gap: 8px; font-size: 13px; }
  .pytanie .pasek { width: 4px; height: 16px; border-radius: 2px; flex: none; }
  .pytanie .stan { margin-left: auto; font-size: 12px; }
  .przyciski { display: flex; justify-content: flex-end; gap: 8px; }
  .przyciski button { height: 32px; padding: 0 14px; border-radius: 7px; font-size: 12.5px; cursor: pointer; color: var(--tekst); }
  .anuluj { border: 1px solid var(--ramka-jasna); background: #2c3138; }
  .zamknij { border: 1px solid #6b3a3f; background: #3a1d21; color: #f47c84 !important; font-weight: 600; }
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
  .karta.cel { box-shadow: inset 0 0 0 2px var(--akcent); }
  .karta[draggable="true"] .wybierz { cursor: grab; }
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
  .dodaj:hover, .dodaj.otwarte { color: var(--akcent-jasny); }
  .menu { position: fixed; z-index: 30; width: 230px; padding: 6px; border-radius: 9px; border: 1px solid #4a525c; background: var(--karta); box-shadow: 0 12px 30px #000a; display: flex; flex-direction: column; gap: 2px; }
  .menu.szerokie { width: 310px; }
  .menu button { display: flex; align-items: center; gap: 10px; min-height: 30px; padding: 0 10px; border: none; border-radius: 6px; background: transparent; color: var(--tekst); font-size: 12.5px; text-align: left; cursor: pointer; }
  .menu button:hover:not(:disabled) { background: #ffffff10; }
  .menu button:disabled { color: var(--szary-2); cursor: default; }
  .menu .szablon { min-height: 40px; padding: 4px 10px; }
  .menu .link { color: var(--akcent-jasny); font-size: 12px; }
  .menu .usun-menu:not(:disabled) { color: #f47c84; }
  .kreska { height: 1px; background: #353b43; margin: 4px 2px; }
  .naglowek-menu { padding: 2px 10px 4px; color: var(--szary); font-size: 10.5px; font-weight: 600; letter-spacing: 0.04em; }
  .paski { display: flex; gap: 2px; flex: none; }
  .paski span { width: 6px; height: 18px; border-radius: 2px; }
  .opis-szablonu { display: flex; flex-direction: column; gap: 1px; min-width: 0; }
  .opis-szablonu small { color: var(--szary); font-size: 11px; }
</style>
