<script lang="ts">
  // Import połączeń z CSV Remote Desktop Managera: podgląd z drzewem grup i polami wyboru, NIC nie zapisuje się bez
  // „Importuj”. Hasła z pliku nie są przenoszone (tylko ostrzeżenie, które połączenia je miały); połączenia, które już
  // są na liście (ten sam rodzaj, adres, użytkownik, port), są odznaczone.
  import { open } from "@tauri-apps/plugin-dialog";
  import { onMount } from "svelte";
  import { api, type Importowane, type Polaczenie } from "./api";
  import { adresPolaczenia } from "./deck.svelte";
  import { t } from "./i18n.svelte";
  import { drzewo, kluczPolaczenia, rodzaj, type Galaz } from "./polaczenia";

  let { istniejace, plik = null, gotowe }: { istniejace: Polaczenie[]; plik?: string | null; gotowe: (nowe: Polaczenie[]) => void } = $props();

  type Pozycja = Importowane & { nr: number; jest: boolean };

  let sciezka = $state("");
  let wczytane = $state<Importowane[]>([]);
  /** „już jest” liczone na bieżąco - lista połączeń mogła się jeszcze wczytywać, gdy plik był gotowy */
  const pozycje = $derived.by((): Pozycja[] => {
    const znane = new Set(istniejace.map(kluczPolaczenia));
    return wczytane.map((x, nr) => {
      const klucz = kluczPolaczenia(x);
      const jest = znane.has(klucz);
      znane.add(klucz); // ten sam serwer dwa razy w pliku - drugi też „już jest”
      return { ...x, nr, jest };
    });
  });
  let pominiete = $state(0);
  let blad = $state("");
  let zaznaczone = $state(new Set<number>());
  let zwiniete = $state(new Set<string>());
  let wczytany = $state(false);

  onMount(() => {
    // plik podany z góry (widok testowy) - bez okna wyboru
    if (plik) wczytaj(plik);
    else wybierzPlik(true);
  });

  async function wybierzPlik(pierwszy = false) {
    const p = await open({ multiple: false, filters: [{ name: "CSV", extensions: ["csv", "CSV"] }] }).catch(() => null);
    if (typeof p !== "string") {
      if (pierwszy) gotowe([]); // bez pliku nie ma czego pokazać
      return;
    }
    await wczytaj(p);
  }

  async function wczytaj(p: string) {
    sciezka = p;
    blad = "";
    try {
      const w = await api.importPolaczenCsv(p);
      wczytane = w.polaczenia;
      pominiete = w.pominiete;
      zaznaczone = new Set(w.polaczenia.map((_, nr) => nr));
      wczytany = true;
    } catch (e) {
      blad = String(e);
      wczytane = [];
      wczytany = false;
    }
  }

  const galaz = $derived(drzewo(pozycje, (x) => x.grupa));
  const zHaslem = $derived(pozycje.filter((x) => x.haslo));
  const ile = (r: string) => pozycje.filter((x) => rodzaj(x) === r).length;
  const liczbaGrup = $derived(new Set(pozycje.map((x) => x.grupa).filter(Boolean)).size);
  const juzSa = $derived(pozycje.filter((x) => x.jest).length);
  /** do importu: zaznaczone i nie na liście */
  const wybrane = $derived(pozycje.filter((x) => zaznaczone.has(x.nr) && !x.jest));

  /** Pozycje gałęzi, które można zaznaczyć (bez tych, które już są). */
  function doWyboru(g: Galaz<Pozycja>): Pozycja[] {
    return [...g.elementy.filter((x) => !x.jest), ...g.galezie.flatMap(doWyboru)];
  }

  function stanGrupy(g: Galaz<Pozycja>): "tak" | "nie" | "czesc" {
    const l = doWyboru(g);
    const z = l.filter((x) => zaznaczone.has(x.nr)).length;
    return z === 0 ? "nie" : z === l.length ? "tak" : "czesc";
  }

  function przelaczGrupe(g: Galaz<Pozycja>) {
    const wszystkie = stanGrupy(g) !== "tak";
    const z = new Set(zaznaczone);
    for (const x of doWyboru(g)) {
      if (wszystkie) z.add(x.nr);
      else z.delete(x.nr);
    }
    zaznaczone = z;
  }

  function przelacz(nr: number) {
    const z = new Set(zaznaczone);
    if (z.has(nr)) z.delete(nr);
    else z.add(nr);
    zaznaczone = z;
  }

  function zwin(sciezka: string) {
    const z = new Set(zwiniete);
    if (z.has(sciezka)) z.delete(sciezka);
    else z.add(sciezka);
    zwiniete = z;
  }

  function importuj() {
    const teraz = Date.now().toString(36);
    const nowe: Polaczenie[] = wybrane.map((x) => ({ id: `p${teraz}${x.nr}`, nazwa: x.nazwa, host: x.host, port: x.port, uzytkownik: x.uzytkownik, klucz: "", rodzaj: rodzaj(x), grupa: x.grupa }));
    gotowe(nowe);
  }
</script>

{#snippet pole(stan: "tak" | "nie" | "czesc")}
  <span class="pole {stan}" aria-hidden="true">{stan === "tak" ? "✓" : stan === "czesc" ? "–" : ""}</span>
{/snippet}

{#snippet grupa(g: Galaz<Pozycja>, poziom: number)}
  {#each g.elementy as x (x.nr)}
    <div class="poz" style:padding-left="{poziom * 20 + 18}px">
      <button type="button" class="wybor" class:jest={x.jest} disabled={x.jest} onclick={() => przelacz(x.nr)}>
        {@render pole(zaznaczone.has(x.nr) && !x.jest ? "tak" : "nie")}
        <span class="typ {rodzaj(x)}">{rodzaj(x).toUpperCase()}</span>
        <span class="nazwa">{x.nazwa}</span>
        {#if x.jest}<span class="dopisek">{t("już jest")}</span>{/if}
        {#if x.haslo}<span class="dopisek haslo">{t("hasło pominięte")}</span>{/if}
        <span class="adres">{adresPolaczenia(x)}</span>
      </button>
    </div>
  {/each}
  {#each g.galezie as podgrupa (podgrupa.sciezka)}
    {@const zwinieta = zwiniete.has(podgrupa.sciezka)}
    {@const stan = stanGrupy(podgrupa)}
    <div class="poz grupa" style:padding-left="{poziom * 20}px">
      <button type="button" class="strzalka" aria-label={zwinieta ? t("Rozwiń") : t("Zwiń")} onclick={() => zwin(podgrupa.sciezka)}>{zwinieta ? "▸" : "▾"}</button>
      <button type="button" class="wybor" disabled={!doWyboru(podgrupa).length} onclick={() => przelaczGrupe(podgrupa)}>
        {@render pole(stan)}<span class="g">{podgrupa.nazwa}</span><span class="ile">{podgrupa.ile}</span>
      </button>
    </div>
    {#if !zwinieta}{@render grupa(podgrupa, poziom + 1)}{/if}
  {/each}
{/snippet}

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="tlo" onclick={(e) => e.target === e.currentTarget && gotowe([])} onkeydown={(e) => e.key === "Escape" && gotowe([])}>
  <div class="okno" role="dialog" aria-label={t("Import połączeń z pliku CSV")}>
    <h3>{t("Import połączeń z pliku CSV")}</h3>
    <p class="opis">{t("Remote Desktop Manager: „Eksportuj → CSV”. Grupy przechodzą tak jak katalogi w RDM.")}</p>
    <div class="plik">
      <span class="sciezka" title={sciezka}>{sciezka || t("Wybierz plik…")}</span>
      <button type="button" class="drugi" onclick={() => wybierzPlik()}>{sciezka ? t("Inny plik…") : t("Wybierz plik…")}</button>
    </div>
    {#if blad}
      <div class="blad">{blad}</div>
    {:else if wczytany}
      <div class="chipy">
        <span class="chip">{ile("ssh")} SSH</span>
        <span class="chip">{ile("rdp")} RDP</span>
        {#if ile("vnc")}<span class="chip">{ile("vnc")} VNC</span>{/if}
        <span class="chip">{t("grupy: {n}", { n: liczbaGrup })}</span>
        {#if juzSa}<span class="chip szary">{t("już na liście: {n}", { n: juzSa })}</span>{/if}
        {#if pominiete}<span class="chip szary" title={t("Wiersze innych rodzajów (np. strony WWW, dane logowania) albo bez adresu")}>{t("pominięte: {n}", { n: pominiete })}</span>{/if}
      </div>
      {#if zHaslem.length}
        <div class="ostrzezenie">{t("Hasła pomijamy - w pliku miały je: {nazwy}. Po imporcie najlepiej usuń ten plik.", { nazwy: zHaslem.map((x) => `„${x.nazwa}”`).join(", ") })}</div>
      {/if}
      <div class="drzewo">
        {#if pozycje.length}
          {@render grupa(galaz, 0)}
        {:else}
          <p class="szary">{t("W pliku nie ma połączeń SSH, RDP ani VNC.")}</p>
        {/if}
      </div>
    {/if}
    <div class="stopka">
      <span class="info">{wczytany ? t("Połączenia o tym samym adresie i użytkowniku są pomijane.") : ""}</span>
      <!-- svelte-ignore a11y_autofocus -->
      <button type="button" class="drugi" autofocus onclick={() => gotowe([])}>{t("Anuluj")}</button>
      <button type="button" class="glowny" disabled={!wybrane.length} onclick={importuj}>{t("Importuj ({n})", { n: wybrane.length })}</button>
    </div>
  </div>
</div>

<style>
  .tlo { position: fixed; inset: 0; background: #0009; display: grid; place-items: center; z-index: 40; }
  .okno { width: 780px; max-height: 88vh; display: flex; flex-direction: column; padding: 18px 20px; border-radius: 12px; background: var(--karta); border: 1px solid #4a525c; box-shadow: 0 20px 60px #000a; }
  h3 { margin: 0 0 4px; font-size: 16px; }
  .opis { margin: 0; color: var(--tekst-2); font-size: 12.5px; }
  .plik { display: flex; gap: 8px; margin: 10px 0; }
  .sciezka { flex: 1; min-width: 0; height: 30px; display: flex; align-items: center; padding: 0 10px; border-radius: 7px; border: 1px solid var(--ramka-jasna); background: #15181b; font-family: var(--mono); font-size: 11.5px; color: #c9cfd6; overflow: hidden; white-space: nowrap; text-overflow: ellipsis; }
  .chipy { display: flex; gap: 6px; flex-wrap: wrap; margin-bottom: 10px; }
  .chip { font-size: 11.5px; padding: 3px 8px; border-radius: 10px; background: #2c3138; color: #c9cfd6; }
  .chip.szary { color: var(--szary); }
  .ostrzezenie { border: 1px solid #6b5326; background: #2b2417; color: #f0d08a; border-radius: 8px; padding: 8px 12px; font-size: 12px; margin-bottom: 8px; }
  .blad { border: 1px solid #6b3a3f; background: #2a1c1f; color: #f47c84; border-radius: 8px; padding: 8px 12px; font-size: 12px; }
  .drzewo { flex: 1; min-height: 120px; max-height: 50vh; overflow: auto; border: 1px solid var(--ramka); border-radius: 8px; background: #1f2227; padding: 6px 8px; }
  .poz { display: flex; align-items: center; gap: 4px; min-height: 27px; }
  .strzalka { all: unset; cursor: pointer; width: 14px; color: var(--szary); font-size: 10px; text-align: center; }
  .wybor { all: unset; cursor: pointer; flex: 1; min-width: 0; display: flex; align-items: center; gap: 8px; font-size: 12.5px; padding: 2px 4px; border-radius: 5px; }
  .wybor:hover:not(:disabled) { background: #ffffff08; }
  .wybor:disabled { cursor: default; }
  .wybor.jest { color: #6c747e; }
  .pole { width: 14px; height: 14px; flex: none; border-radius: 3px; border: 1px solid #59616b; display: grid; place-items: center; font-size: 10px; line-height: 1; }
  .pole.tak { background: var(--akcent); border-color: var(--akcent); color: #0b1a24; }
  .pole.czesc { background: #1d3a4f; border-color: var(--akcent); color: #7cc8f0; }
  .g { font-weight: 600; }
  .ile { color: var(--szary); font-size: 11.5px; }
  .typ { width: 30px; flex: none; text-align: center; font-size: 9.5px; font-weight: 700; letter-spacing: 0.04em; padding: 1px 0; border-radius: 4px; }
  .typ.ssh { background: #1d3a4f; color: #7cc8f0; }
  .typ.rdp { background: #2d2540; color: #b9a2f0; }
  .typ.vnc { background: #213530; color: #7fd6b4; }
  .nazwa { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .dopisek { color: var(--szary); font-size: 11px; flex: none; }
  .dopisek.haslo { color: var(--bursztyn); }
  .adres { margin-left: auto; color: var(--szary); font-family: var(--mono); font-size: 11px; flex: none; }
  .szary { color: var(--szary); font-size: 12px; }
  .stopka { display: flex; align-items: center; gap: 8px; margin-top: 12px; }
  .info { margin-right: auto; color: var(--szary); font-size: 12px; }
  button.drugi, button.glowny { height: 32px; padding: 0 14px; border-radius: 7px; font-size: 12.5px; cursor: pointer; }
  .drugi { border: 1px solid var(--ramka-jasna); background: #2c3138; }
  .glowny { border: none; background: var(--akcent); color: #0b1a24; font-weight: 700; }
  .glowny:disabled { opacity: 0.5; cursor: default; }
</style>
