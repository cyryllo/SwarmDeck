<script lang="ts">
  import ZnakWiedzy from "./ZnakWiedzy.svelte";
  // Jedna sesja na cały ekran, bez podziału (z Pulpitu albo przycisku w panelu). Po lewej WSZYSTKIE sesje w stałej
  // kolejności (zestaw po zestawie, jak w kartach) - otwarta zostaje na swoim miejscu, podświetlona, więc po kliknięciu
  // nic się nie przesuwa (prośba użytkownika: w górnym pasku „Inne sesje” przeskakiwały). Pod nimi pliki projektu, klik w plik = podgląd jako kolumna po prawej (obok terminala, nie nad nim);
  // „Terminal” = lokalna powłoka w katalogu projektu na dole (działa dalej po schowaniu).
  import DrzewoPlikow from "./DrzewoPlikow.svelte";
  import Podglad from "./Podglad.svelte";
  import TerminalDolny from "./TerminalDolny.svelte";
  import Szukaj from "./Szukaj.svelte";
  import PanelOkienkowy from "./PanelOkienkowy.svelte";
  import { deck, KOLORY_STANU, miejsceSesji, opisCzasu } from "./deck.svelte";
  import { wepnij } from "./terminale";
  import { t } from "./i18n.svelte";

  const s = $derived(deck.sesja(deck.sesjaWidoku));
  const p = $derived(s ? deck.podsumowania[s.id] : undefined);
  const profil = $derived(s ? deck.profilSesji(s.id) : undefined);
  let kontener: HTMLDivElement | undefined = $state();
  const dolny = $derived(!!s && !!deck.terminalDolny[s.id]);
  // zestawy z sesjami, w kolejności kart; nazwy zestawów tylko, gdy jest ich więcej niż jeden
  const grupy = $derived(deck.zestawy.map((z) => ({ z, sesje: deck.sesjeZestawu(z.id) })).filter((g) => g.sesje.length));

  $effect(() => {
    if (s && kontener) return wepnij(s.id, kontener);
  });

</script>

{#if s}
<div class="widok">
  <aside>
    <div class="sesje">
      {#each grupy as g (g.z.id)}
        <div class="tytul">{grupy.length > 1 ? g.z.nazwa.toUpperCase() : t("SESJE")}</div>
        {#each g.sesje as x (x.id)}
          {@const st = x.zakonczona ? "zakonczona" : x.stan}
          <button
            type="button"
            class="sesja {st}"
            class:otwarta={x.id === s.id}
            aria-current={x.id === s.id ? "true" : undefined}
            title={`${x.nazwa} · ${opisCzasu(x, Date.now())}`}
            onclick={() => deck.pokazSesje(x.id)}
            oncontextmenu={(e) => deck.pokazMenuSesji(e, x.id)}
          >
            <span class="pasek" style:background={x.kolor}></span>
            <span class="kropka" class:pulsuje={st === "pracuje" || st === "czeka"} style:background={KOLORY_STANU[x.stan]}></span>
            <span class="opis">
              <span class="nazwa">{x.nazwa}</span>
              <span class="pod" style:color={st === "czeka" || st === "pracuje" ? KOLORY_STANU[x.stan] : undefined}>{t(st === "zakonczona" ? "zakończona" : st)}</span>
            </span>
          </button>
        {/each}
      {/each}
    </div>
    {#if deck.katalogDrzewa}
      <div class="kreska"></div>
      {#key deck.katalogDrzewa}<DrzewoPlikow katalog={deck.katalogDrzewa} />{/key}
    {/if}
  </aside>
  <section class:czeka={s.stan === "czeka"} aria-label={s.nazwa}>
    <div class="naglowek" style:--kolor={s.kolor}>
      <span class="kropka" class:pulsuje={s.stan === "pracuje"} style:background={KOLORY_STANU[s.stan]}></span>
      <b title={s.tytulRozmowy ? `${t("Rozmowa:")} ${s.tytulRozmowy}` : undefined}>{s.nazwa}</b>
      <span class="meta">{miejsceSesji(s)}{p?.galaz ? ` · ${p.galaz}` : ""} · {s.model ?? t(profil?.nazwa ?? s.profil)}</span>
      {#if !s.ssh}<ZnakWiedzy katalog={s.katalog} />{/if}
      <span class="odstep"></span>
      <button
        type="button"
        class="przelacznik"
        class:wlaczony={deck.szukanie === s.id}
        aria-pressed={deck.szukanie === s.id}
        aria-label={t("Szukaj w terminalu")}
        title={s.okno ? t("Szukaj w rozmowie (Ctrl+Shift+F)") : t("Szukaj w terminalu (Ctrl+Shift+F)")}
        onclick={() => deck.przelaczSzukanie(s.id)}
      ><svg viewBox="0 0 24 24" width="13" height="13" aria-hidden="true"><circle cx="11" cy="11" r="7" /><path d="M20 20l-4-4" /></svg></button>
      <button
        type="button"
        class="przelacznik"
        class:wlaczony={dolny}
        aria-pressed={dolny}
        aria-label={t("Terminal")}
        title={dolny ? t("Schowaj terminal (powłoka działa dalej)") : t("Terminal w katalogu projektu - zwykła lokalna powłoka, na dole")}
        onclick={() => deck.przelaczTerminalDolny(s.id)}
      ><svg viewBox="0 0 24 24" width="13" height="13" aria-hidden="true"><rect x="3" y="4" width="18" height="16" rx="2" /><path d="M7 9l3 3-3 3M12 15h5" /></svg></button>
      {#if s.zakonczona}
        <button type="button" class="przelacznik" aria-label={t("Uruchom ponownie")} title={s.ssh ? t("Połącz ponownie") : t("Uruchom ponownie")} onclick={() => deck.uruchomPonownie(s.id)}>
          <svg viewBox="0 0 24 24" width="13" height="13" aria-hidden="true"><path d="M20 11a8 8 0 1 0-2.3 5.7" /><path d="M20 4v7h-7" /></svg>
        </button>
      {/if}
      <span class="stan" style:color={KOLORY_STANU[s.stan]} style:border-color={KOLORY_STANU[s.stan] + "55"}>{t(s.zakonczona ? "zakończona" : s.stan)}</span>
    </div>
    {#if s.okno}
      <!-- key: inna sesja = nowy panel; inaczej szkic wiadomości i przewinięcie przechodziły do okna innego agenta -->
      {#key s.id}<PanelOkienkowy {s} />{/key}
    {:else}
      <div class="terminal" bind:this={kontener}></div>
    {/if}
    {#if deck.szukanie === s.id}<Szukaj id={s.id} />{/if}
    {#if dolny}<TerminalDolny {s} />{/if}
    {#if s.stan === "czeka"}
      <div class="pytanie">
        <!-- tylko nasz tekst po polsku (opis z hooka) - nie pytanie z ekranu agenta, to bywa po angielsku -->
        <span>{p?.komunikat ? t("Sesja czeka: {pytanie}", { pytanie: p.komunikat }) : t("Sesja czeka na Twoją odpowiedź.")} {t("Odpowiedz w terminalu albo tutaj.")}</span>
        {#if profil?.zgoda}
          <button type="button" class="zezwol" onclick={() => deck.odpowiedz(s.id, true)}>{t("Zezwól")}</button>
          <button type="button" class="odrzuc" onclick={() => deck.odpowiedz(s.id, false)}>{t("Odrzuć")}</button>
        {/if}
      </div>
    {/if}
  </section>
  {#if deck.podglad.otwarty && deck.katalogDrzewa}<Podglad kolumna />{/if}
</div>
{/if}

<style>
  .widok { flex: 1; min-height: 0; display: flex; }
  aside { width: 250px; flex: none; display: flex; flex-direction: column; min-height: 0; padding: 12px 10px; background: var(--pasek); border-right: 1px solid var(--ramka); }
  /* lista sesji: najwyżej ~połowa wysokości (dalej przewijana), reszta dla drzewa plików */
  .sesje { flex: none; max-height: 45%; overflow-y: auto; scrollbar-width: thin; display: flex; flex-direction: column; gap: 2px; }
  .tytul { color: var(--szary); font-size: 11px; font-weight: 600; letter-spacing: 0.04em; padding: 6px 6px 4px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .tytul:first-child { padding-top: 0; }
  .sesja { flex: none; display: flex; align-items: center; gap: 9px; width: 100%; padding: 5px 8px; border: none; border-left: 2px solid transparent; border-radius: 6px; cursor: pointer; background: transparent; color: var(--tekst); text-align: left; }
  .sesja:hover { background: #ffffff0a; }
  .sesja.otwarta { background: var(--akcent-tlo); border-left-color: var(--akcent); }
  .sesja.otwarta .nazwa { color: var(--akcent-jasny); font-weight: 600; }
  .sesja.czeka:not(.otwarta) { background: #2a2620; }
  .sesja.bezczynna .kropka, .sesja.zakonczona .kropka { opacity: 0.6; }
  .sesja.bezczynna, .sesja.zakonczona { color: #a3abb5; }
  .sesja .pasek { width: 4px; height: 26px; border-radius: 2px; flex: none; }
  .sesja .kropka.pulsuje { animation: puls-kropki 1.6s ease-in-out infinite; box-shadow: none; }
  @keyframes puls-kropki { 50% { opacity: 0.45; } }
  .opis { flex: 1; min-width: 0; }
  .opis .nazwa { display: block; font-size: 12.5px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .opis .pod { display: block; color: var(--szary); font-size: 11px; }
  .kreska { height: 1px; background: #30363d; margin: 8px 4px; flex: none; }
  section {
    position: relative;
    flex: 1;
    min-width: 0;
    min-height: 0;
    margin: 10px;
    display: flex;
    flex-direction: column;
    border-radius: 10px;
    overflow: hidden;
    border: 1px solid var(--ramka);
    background: var(--terminal);
    /* pasek szukania pod wyższym (44 px) nagłówkiem */
    --szukaj-gora: 52px;
  }
  section.czeka { border-color: #8a6a33; }
  .naglowek {
    height: 44px;
    flex: none;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 0 12px 0 14px;
    border-bottom: 1px solid var(--ramka);
    border-left: 6px solid var(--kolor);
    background: linear-gradient(90deg, color-mix(in srgb, var(--kolor) 20%, transparent), #22262b 55%);
  }
  .naglowek b { font-size: 16px; white-space: nowrap; }
  .meta { color: #a3abb5; font-family: var(--mono); font-size: 12px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; min-width: 0; }
  .kropka { width: 9px; height: 9px; border-radius: 5px; flex: none; }
  .kropka.pulsuje { box-shadow: 0 0 0 3px rgba(61, 174, 233, 0.25); }
  .odstep { flex: 1; }
  .stan { font-size: 12px; padding: 2px 10px; border-radius: 10px; border: 1px solid; white-space: nowrap; }
  .terminal { flex: 1; min-height: 0; padding: 10px 0 4px 16px; overflow: hidden; }
  .przelacznik { display: grid; place-items: center; width: 28px; height: 26px; padding: 0; border-radius: 6px; font-size: 12px; cursor: pointer; border: 1px solid var(--ramka-jasna); background: #2c3138; color: var(--tekst); }
  .przelacznik.wlaczony { border-color: var(--akcent); background: var(--akcent-tlo); color: var(--akcent-jasny); }
  .przelacznik svg { fill: none; stroke: currentColor; stroke-width: 2; stroke-linecap: round; stroke-linejoin: round; }
  .pytanie {
    flex: none;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px 16px;
    border-top: 1px solid #8a6a33;
    background: #2a2620;
  }
  .pytanie span { color: #f0d29a; flex: 1; min-width: 0; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .pytanie button { height: 30px; padding: 0 14px; border-radius: 6px; font-size: 12.5px; cursor: pointer; }
  .zezwol { border: none; background: var(--bursztyn); color: #241a08; font-weight: 700; }
  .odrzuc { border: 1px solid #6b3a3f; background: transparent; color: #f47c84; }
</style>
