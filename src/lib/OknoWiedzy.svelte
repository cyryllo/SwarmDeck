<script lang="ts">
  // „Połącz z bazą wiedzy…” (menu sesji, Ustawienia → Baza wiedzy): najpierw pokazuje, co się stanie z każdym plikiem,
  // dopiero „Połącz” cokolwiek przenosi. Pliki różne od bazy - wybór wersji (albo „Porównaj…”).
  import { api, type CoZPlikiem, type PlanWiedzy, type PozycjaPlanu } from "./api";
  import { deck } from "./deck.svelte";
  import { t } from "./i18n.svelte";
  import { nazwaPliku, wiedza } from "./wiedza.svelte";

  let { katalog }: { katalog: string } = $props();

  let plan = $state<PlanWiedzy | null>(null);
  let nazwa = $state("");
  let blad = $state("");
  let pracuje = $state(false);
  let wybrane = $state<Record<string, boolean>>({});
  let decyzje = $state<Record<string, "baza" | "lokalny">>({});
  let czasomierz = 0;

  const DO_ZROBIENIA: CoZPlikiem[] = ["przenies", "dowiaz", "takie_same", "rozne", "scal"];

  async function wczytaj(n: string | null) {
    try {
      const p = await api.wiedzaPlan(katalog, n);
      blad = "";
      plan = p;
      if (n === null) nazwa = p.nazwa;
      // domyślnie zaznaczone wszystko, co się da połączyć bez wyboru wersji
      wybrane = Object.fromEntries(p.pozycje.map((x) => [x.plik, x.co !== "rozne" && DO_ZROBIENIA.includes(x.co)]));
    } catch (e) {
      blad = String(e);
    }
  }

  $effect(() => {
    wczytaj(null);
  });

  function zmienNazwe() {
    clearTimeout(czasomierz);
    czasomierz = window.setTimeout(() => wczytaj(nazwa), 400);
  }

  function opis(p: PozycjaPlanu): { tekst: string; klasa: string } {
    const ile = p.plik === "pamiec-claude" && p.ile ? ` (${t("plików: {n}", { n: p.ile })})` : "";
    switch (p.co) {
      case "polaczony": return { tekst: t("już połączony"), klasa: "ok" };
      case "przenies": return { tekst: t("przeniosę do bazy, tu zostanie dowiązanie") + ile, klasa: "" };
      case "dowiaz": return { tekst: t("jest w bazie - utworzę dowiązanie") + ile, klasa: "" };
      case "takie_same": return { tekst: t("taki sam jak w bazie - zostanie dowiązanie"), klasa: "" };
      case "rozne": return { tekst: t("inny niż w bazie - wybierz wersję"), klasa: "uwaga" };
      case "scal": return { tekst: t("jest tu i w bazie - połączę (inne wersje obok jako konflikt)") + ile, klasa: "" };
      case "w_gicie": return { tekst: t("jest w gicie - zostaje w repozytorium"), klasa: "szary" };
      case "zajety": return { tekst: t("to dowiązanie gdzie indziej - pomijam"), klasa: "szary" };
      default: return { tekst: t("nie ma ani tu, ani w bazie"), klasa: "szary" };
    }
  }

  function porownaj(p: PozycjaPlanu) {
    if (!plan) return;
    wiedza.pytania.push({ rodzaj: "plik", katalog, nazwa: plan.nazwa, plik: p.plik, lokalna: p.lokalna, wBazie: p.w_bazie });
    wiedza.oknoPolaczenia = null;
  }

  async function polacz() {
    if (!plan) return;
    pracuje = true;
    try {
      const pliki = plan.pozycje.filter((p) => wybrane[p.plik] && (p.co !== "rozne" || decyzje[p.plik])).map((p) => p.plik);
      const w = await api.wiedzaPolacz(katalog, nazwa, pliki, { ...decyzje });
      if (w.bledy.length) {
        blad = w.bledy.join("\n");
        await wczytaj(nazwa);
        return;
      }
      deck.komunikat = t("Baza wiedzy: połączono {pliki}.", { pliki: w.polaczone.map(nazwaPliku).join(", ") || "-" });
      wiedza.oknoPolaczenia = null;
      wiedza.odswiez(katalog);
    } catch (e) {
      blad = String(e);
    } finally {
      pracuje = false;
    }
  }

  const ileDoPolaczenia = $derived(plan?.pozycje.filter((p) => wybrane[p.plik] && (p.co !== "rozne" || decyzje[p.plik])).length ?? 0);
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="tlo" onclick={(e) => e.target === e.currentTarget && (wiedza.oknoPolaczenia = null)} onkeydown={(e) => e.key === "Escape" && (wiedza.oknoPolaczenia = null)}>
  <div class="okno" role="dialog" aria-label={t("Połącz z bazą wiedzy")}>
    <h2>
      <span class="ksiazka"><svg viewBox="0 0 24 24" width="13" height="13" aria-hidden="true"><path d="M4 5a2 2 0 0 1 2-2h13v16H6a2 2 0 0 0-2 2z" /><path d="M4 21V5" /><path d="M8 7h7" /></svg></span>
      {t("Połącz z bazą wiedzy")}{plan ? ` - ${plan.nazwa}` : ""}
    </h2>
    {#if plan}
      <p class="opis">
        {#if plan.repo}{t("Repozytorium")} <code>{plan.repo}</code>{:else}{t("Bez repozytorium git - projekt rozpoznawany po nazwie katalogu")}{/if}
        → <code>{plan.folder}</code>
        {#if plan.w_bazie}<br /><span class="ok">{t("Ten projekt już jest w bazie (np. z innego komputera).")}</span>{/if}
      </p>
      <label class="pole">
        <span>{t("Nazwa w bazie")}</span>
        <input bind:value={nazwa} oninput={zmienNazwe} disabled={plan.w_bazie} spellcheck="false" />
      </label>
      <div class="lista">
        {#each plan.pozycje.filter((x) => x.co !== "brak") as p (p.plik)}
          {@const o = opis(p)}
          {@const mozna = DO_ZROBIENIA.includes(p.co)}
          <div class="wiersz" class:wylaczony={!mozna && p.co !== "polaczony"}>
            <input type="checkbox" bind:checked={wybrane[p.plik]} disabled={!mozna} aria-label={nazwaPliku(p.plik)} />
            <span class="plik">{nazwaPliku(p.plik)}</span>
            <span class="co {o.klasa}">{o.tekst}</span>
            {#if p.co === "rozne"}
              <select bind:value={decyzje[p.plik]} onchange={() => (wybrane[p.plik] = true)}>
                <option value={undefined}>{t("wybierz…")}</option>
                <option value="baza">{t("weź z bazy")}</option>
                <option value="lokalny">{t("zachowaj lokalny")}</option>
              </select>
              <button type="button" class="maly" onclick={() => porownaj(p)}>{t("Porównaj…")}</button>
            {:else if p.gitignore}
              <span class="uwaga">{t("dopiszę do .gitignore")}</span>
            {:else if p.plik === "pamiec-claude" && mozna}
              <span class="ok">{t("poza repo")}</span>
            {/if}
          </div>
        {/each}
      </div>
      <p class="uwagi">{t("Wpis w INDEX.md dodam sam. Odrzucone wersje trafiają do .kosz/ w bazie - nic nie ginie. Odłączenie przywraca zwykłe pliki.")}</p>
    {/if}
    {#if blad}<p class="blad">{blad}</p>{/if}
    <div class="przyciski">
      <button type="button" class="drugi" onclick={() => (wiedza.oknoPolaczenia = null)}>{t("Anuluj")}</button>
      <button type="button" class="glowny" disabled={!plan || pracuje || !ileDoPolaczenia} onclick={polacz}>{t("Połącz")}</button>
    </div>
  </div>
</div>

<style>
  .tlo { position: fixed; inset: 0; background: #0009; display: grid; place-items: center; z-index: 20; }
  .okno { width: 680px; max-height: 90vh; overflow: auto; padding: 18px 20px; border-radius: 12px; background: var(--karta); border: 1px solid #353b43; box-shadow: 0 20px 60px #000a; display: flex; flex-direction: column; gap: 12px; }
  h2 { margin: 0; font-size: 15px; display: flex; align-items: center; gap: 8px; }
  .ksiazka { width: 22px; height: 22px; display: grid; place-items: center; border-radius: 5px; background: #2a2340; color: #b49cf0; }
  .ksiazka svg { fill: none; stroke: currentColor; stroke-width: 2; stroke-linecap: round; stroke-linejoin: round; }
  .opis { margin: 0; color: var(--szary); font-size: 12px; line-height: 1.6; user-select: text; }
  code { font-family: var(--mono); font-size: 11.5px; color: var(--tekst-2); }
  .pole { display: flex; flex-direction: column; gap: 5px; }
  .pole > span { color: var(--szary); font-size: 11.5px; }
  input:not([type="checkbox"]), select { height: 30px; padding: 0 10px; border-radius: 7px; border: 1px solid var(--ramka-jasna); background-color: #15181b; color: var(--tekst); font-size: 12.5px; outline: none; }
  input:not([type="checkbox"]) { font-family: var(--mono); }
  input:focus, select:focus { border-color: var(--akcent); }
  input:disabled { color: var(--szary); }
  select { height: 26px; font-size: 12px; padding: 0 6px; }
  .lista { display: flex; flex-direction: column; gap: 5px; }
  .wiersz { display: flex; align-items: center; gap: 10px; min-height: 34px; padding: 4px 10px; border-radius: 7px; background: #1f2227; font-size: 12.5px; }
  .wiersz.wylaczony { opacity: 0.55; }
  .wiersz input[type="checkbox"] { accent-color: var(--akcent); margin: 0; }
  .plik { width: 140px; flex: none; font-family: var(--mono); font-size: 12px; }
  .co { flex: 1; color: var(--szary); min-width: 0; }
  .ok { color: var(--zielony); }
  .uwaga { color: var(--bursztyn); }
  .szary { color: var(--szary-2); }
  .co.uwaga { color: var(--bursztyn); }
  .maly { height: 26px; padding: 0 10px; border-radius: 6px; border: 1px solid var(--ramka-jasna); background: #2c3138; font-size: 12px; cursor: pointer; }
  .uwagi { margin: 0; color: var(--szary-2); font-size: 11.5px; }
  .blad { margin: 0; color: #f47c84; font-size: 12px; white-space: pre-wrap; user-select: text; }
  .przyciski { display: flex; justify-content: flex-end; gap: 8px; }
  .przyciski button { height: 32px; padding: 0 14px; border-radius: 7px; font-size: 12.5px; cursor: pointer; }
  .drugi { border: 1px solid var(--ramka-jasna); background: #2c3138; }
  .glowny { border: none; background: var(--akcent); color: #0b1a24; font-weight: 700; }
  .glowny:disabled { opacity: 0.5; cursor: default; }
</style>
