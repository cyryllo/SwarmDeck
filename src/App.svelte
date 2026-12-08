<script lang="ts">
  import { onMount } from "svelte";
  import { api, type ProfilAgenta } from "./lib/api";
  import { deck, KOLORY_STANU, UKLADY, czySkrotProgramu } from "./lib/deck.svelte";
  import NowaSesja from "./lib/NowaSesja.svelte";
  import Panel from "./lib/Panel.svelte";

  let profile = $state<ProfilAgenta[]>([]);
  let katalogDomowy = $state("");

  const czekajace = $derived(deck.czekajace);

  onMount(() => {
    const odpiecia: Promise<() => void>[] = [
      api.naStan(({ id, stan }) => deck.ustawStan(id, stan)),
      api.naKoniec(({ id, kod }) => deck.zakonczona(id, kod)),
    ];
    (async () => {
      const start = await api.start();
      katalogDomowy = start.katalog_domowy;
      profile = await api.profile();
      if (start.tryb_pokazowy) await pokaz(start.katalog_domowy);
      if (start.widok_pokazowy === "nowa") deck.oknoNowej = true;
    })();
    return () => odpiecia.forEach((p) => p.then((f) => f()));
  });

  // Tryb pokazowy (SWARMDECK_DEMO=1): udawani agenci we wszystkich stanach - do zrzutów i testów bez modelu.
  async function pokaz(dom: string) {
    deck.wybierzUklad("2x2");
    const k = (n: number) => ["#c792ea", "#4fd1c5", "#fb7185", "#facc15", "#60a5fa"][n];
    await deck.nowa({ nazwa: "sklep · backend", profil: "udawany", katalog: dom, kolor: k(0), argumenty: ["Dodaj kody rabatowe i testy.", "praca", "900"] });
    await deck.nowa({ nazwa: "sklep · frontend", profil: "udawany", katalog: dom, kolor: k(1), argumenty: ["Pole na kod rabatowy w koszyku.", "pytanie"] });
    await deck.nowa({ nazwa: "sklep · testy e2e", profil: "udawany", katalog: dom, kolor: k(2), argumenty: ["Napisz testy e2e koszyka.", "gotowe", "2"] });
    // czat z lokalną Ollamą (sama sesja, bez wysyłania pytania - model nie liczy niczego)
    const modele = await api.modele("ollama", "localhost:11434", "").catch(() => [] as string[]);
    await deck.nowa({ nazwa: "Ollama · czat", profil: "ollama", katalog: dom, kolor: k(3), czat: { adres: "localhost:11434", klucz: "", model: modele[0] ?? "brak-modelu" } });
    await deck.nowa({ nazwa: "sklep · płatności", profil: "udawany", katalog: dom, kolor: k(4), argumenty: ["Dodaj płatność BLIK.", "pytanie"] });
    // piąta sesja nie mieści się w 2×2 - wypchnęła najdawniej używaną; wracamy do pierwszych czterech
    deck.otworz(deck.sesje[0].id);
    deck.przypnij(deck.sesje[0].id);
    deck.komunikat = "";
  }

  function klawisze(e: KeyboardEvent) {
    if (!czySkrotProgramu(e)) return;
    e.preventDefault();
    const k = e.key.toLowerCase();
    if (k === "tab") deck.nastepnaCzekajaca();
    else if (k === "m" && deck.aktywna) deck.maksymalizuj(deck.aktywna);
    else if (k === "n") deck.oknoNowej = true;
  }

  function opisSesji(id: string, stan: string) {
    if (deck.przypiete.includes(id) && deck.naPanelu(id)) return `${stan} · przypięta`;
    return `${stan} · ${deck.naPanelu(id) ? "na panelu" : "w tle"}`;
  }
</script>

<svelte:window onkeydowncapture={klawisze} />

<div class="aplikacja">
  <header>
    <div class="logo">
      <div class="znak">
        <svg viewBox="0 0 24 24" width="17" height="17" aria-hidden="true"><rect x="3" y="4" width="8" height="16" rx="1.5" /><rect x="13" y="4" width="8" height="7" rx="1.5" /><rect x="13" y="13" width="8" height="7" rx="1.5" /></svg>
      </div>
      <b>SwarmDeck</b>
    </div>
    <span class="etykieta">Układ:</span>
    <div class="uklady">
      {#each UKLADY as u (u.k)}
        <button type="button" title={u.opis} class:wybrany={u.k === deck.uklad && !deck.pelny} onclick={() => deck.wybierzUklad(u.k)}>{u.nazwa}</button>
      {/each}
    </div>
    <div class="odstep"></div>
    <button type="button" class="nowa" title="Nowa sesja (Ctrl+Shift+N)" onclick={() => (deck.oknoNowej = true)}>+ Nowa sesja</button>
  </header>

  <div class="srodek">
    <aside>
      <div class="tytul">SESJE</div>
      {#each deck.sesje as s (s.id)}
        <button
          type="button"
          class="sesja"
          class:aktywna={deck.aktywna === s.id}
          class:w-tle={!deck.naPanelu(s.id)}
          title={deck.naPanelu(s.id) ? "Na panelu" : "Działa w tle - klik wstawi ją w panel używany najdawniej"}
          onclick={() => deck.otworz(s.id)}
        >
          <span class="pasek" style:background={s.kolor}></span>
          <span class="kropka" style:background={KOLORY_STANU[s.stan]}></span>
          <span class="opis">
            <span class="nazwa">{s.nazwa}</span>
            <span class="pod">{s.zakonczona ? "zakończona" : opisSesji(s.id, s.stan)}</span>
          </span>
        </button>
      {:else}
        <div class="pusto">Brak sesji. Kliknij „+ Nowa sesja”.</div>
      {/each}
    </aside>

    <main style={deck.pelny ? "grid-template-columns: 1fr; grid-template-rows: 1fr;" : deck.ukladBiezacy.css}>
      {#each deck.widoczne as id, i (i)}
        <Panel {id} duzy={!deck.pelny && deck.uklad === "1+2" && i === 0} />
      {/each}
    </main>
  </div>

  <footer>
    {#if deck.komunikat}
      <span>{deck.komunikat}</span>
    {:else if czekajace.length}
      <span class="czeka">Czeka: {czekajace.map((s) => s.nazwa).join(", ")}</span>
    {:else}
      <span>Żadna sesja nie czeka.</span>
    {/if}
    <span class="odstep"></span>
    <span>Ctrl+Tab - następna czekająca · Ctrl+Shift+M - na cały obszar · Ctrl+Shift+N - nowa sesja</span>
  </footer>
</div>

{#if deck.oknoNowej && profile.length}
  <NowaSesja {profile} {katalogDomowy} />
{/if}

<style>
  .aplikacja { height: 100%; display: flex; flex-direction: column; }
  header {
    height: 48px;
    flex: none;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 0 14px;
    border-bottom: 1px solid var(--ramka);
    background: var(--pasek);
  }
  .logo { display: flex; align-items: center; gap: 8px; width: 236px; font-size: 14px; }
  .znak { width: 28px; height: 28px; border-radius: 7px; background: var(--akcent-tlo); display: grid; place-items: center; color: var(--akcent-jasny); }
  .znak svg { fill: none; stroke: currentColor; stroke-width: 2; }
  .etykieta { color: var(--szary); font-size: 12px; }
  .uklady { display: flex; gap: 4px; padding: 3px; border-radius: 8px; background: #15181b; border: 1px solid var(--ramka); }
  .uklady button { height: 26px; padding: 0 9px; border: none; border-radius: 6px; cursor: pointer; font-size: 12px; background: transparent; color: var(--tekst-2); }
  .uklady button.wybrany { background: var(--akcent-tlo); color: var(--akcent-jasny); font-weight: 600; }
  .odstep { flex: 1; }
  .nowa { height: 32px; padding: 0 14px; border-radius: 7px; border: none; background: var(--akcent); color: #0b1a24; font-weight: 700; font-size: 12.5px; cursor: pointer; }

  .srodek { flex: 1; min-height: 0; display: flex; }
  aside {
    width: 250px;
    flex: none;
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: 10px;
    background: var(--pasek);
    border-right: 1px solid var(--ramka);
    overflow: auto;
  }
  .tytul { color: var(--szary); font-size: 11px; font-weight: 600; letter-spacing: 0.04em; padding: 0 6px 4px; }
  .sesja {
    display: flex;
    align-items: center;
    gap: 9px;
    width: 100%;
    padding: 5px 8px;
    border: none;
    border-radius: 6px;
    cursor: pointer;
    background: transparent;
    color: var(--tekst);
    text-align: left;
  }
  .sesja:hover { background: #ffffff0a; }
  .sesja.w-tle { color: #a3abb5; }
  .sesja.aktywna { background: var(--akcent-tlo); }
  .pasek { width: 4px; height: 26px; border-radius: 2px; flex: none; }
  .kropka { width: 8px; height: 8px; border-radius: 4px; flex: none; }
  .opis { flex: 1; min-width: 0; }
  .opis .nazwa { display: block; font-size: 12.5px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .opis .pod { display: block; color: var(--szary); font-size: 11px; }
  .pusto { color: var(--szary-2); font-size: 11.5px; padding: 6px; }

  main { flex: 1; min-width: 0; padding: 8px; display: grid; gap: 8px; }

  footer {
    height: 28px;
    flex: none;
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 0 14px;
    border-top: 1px solid var(--ramka);
    background: var(--pasek);
    font-size: 11.5px;
    color: #a3abb5;
  }
  footer .czeka { color: var(--bursztyn); }
</style>
