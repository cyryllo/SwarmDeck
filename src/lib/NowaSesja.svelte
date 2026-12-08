<script lang="ts">
  import { onMount, untrack } from "svelte";
  import { open } from "@tauri-apps/plugin-dialog";
  import { api, type ProfilAgenta, type Zrodlo } from "./api";
  import { deck, KOLORY_SESJI } from "./deck.svelte";
  import { t } from "./i18n.svelte";

  let { profile, katalogDomowy }: { profile: ProfilAgenta[]; katalogDomowy: string } = $props();

  // Wartości startowe formularza - świadomie tylko raz, przy otwarciu okna.
  let profil = $state(untrack(() => profile.find((p) => p.dostepny)?.id ?? profile[0]?.id ?? ""));
  // Katalog projektu trzeba wybrać świadomie (prośba użytkownika) - nie podstawiamy domyślnego.
  let katalog = $state("");
  let ostatnie = $state<string[]>([]);
  let nazwa = $state("");
  let kolor = $state(deck.nastepnyKolor());
  /** Id zestawu albo „+” = nowy zestaw nazwany jak katalog projektu. */
  let zestaw = $state(deck.zestawId);

  // Czat z modelem (Ollama / LiteLLM): adres, klucz, model.
  let zrodla = $state<Zrodlo[]>([]);
  let adres = $state("");
  let klucz = $state("");
  let model = $state("");
  let modele = $state<string[]>([]);
  let laduje = $state(false);
  let bladModeli = $state("");
  // dostęp lokalnego modelu - jak w LamaDecku; terminal tylko z piaskownicą (bwrap)
  let dostep = $state({ pliki: true, terminal: false, internet: false });
  let bezPiaskownicy = $state<string | null>(null);

  const wybrany = $derived(profile.find((p) => p.id === profil));
  const rodzaj = $derived(wybrany?.czat ?? null);
  const znaneAdresy = $derived(zrodla.filter((z) => z.rodzaj === rodzaj));
  const domyslnaNazwa = $derived(
    rodzaj
      ? `${model || t("model")} · ${rodzaj === "litellm" ? "LiteLLM" : "Ollama"}`
      : katalog.trim()
        ? `${katalog.replace(/[\\/]+$/, "").split(/[\\/]/).pop()} · ${t(wybrany?.nazwa ?? "").split(" ")[0]}`
        : t(wybrany?.nazwa ?? ""),
  );
  // Czat bez plików i terminala nie potrzebuje projektu - bez wybranego katalogu startuje w katalogu domowym.
  const katalogPotrzebny = $derived(!rodzaj || dostep.pliki || dostep.terminal);
  const mozna = $derived(!!wybrany?.dostepny && (!!katalog.trim() || !katalogPotrzebny) && (!rodzaj || (!!adres.trim() && !!model)));

  onMount(async () => {
    api.ostatnieKatalogi().then((k) => (ostatnie = k)).catch(() => {});
    api.piaskownica().then((p) => (bezPiaskownicy = p)).catch(() => {});
    zrodla = await api.zrodla().catch(() => []);
    if (rodzaj) wypelnijZeZrodla();
  });

  /** Po zmianie agenta: ostatnio użyty adres tego rodzaju. */
  function wypelnijZeZrodla() {
    const z = znaneAdresy[0];
    adres = z?.adres ?? (rodzaj === "litellm" ? "localhost:4000" : "localhost:11434");
    klucz = z?.klucz ?? "";
    model = z?.model ?? "";
  }

  /** Wpisany adres pasuje do zapamiętanego źródła - podstaw jego klucz. */
  function poZmianieAdresu() {
    const z = znaneAdresy.find((x) => x.adres === adres.trim());
    if (z) klucz = z.klucz;
  }

  // Lista modeli: odśwież po zmianie rodzaju, adresu albo klucza (z małym opóźnieniem przy pisaniu).
  $effect(() => {
    const r = rodzaj, a = adres.trim(), k = klucz;
    if (!r || !a) return;
    const t = setTimeout(() => wczytajModele(r, a, k), 400);
    return () => clearTimeout(t);
  });

  async function wczytajModele(r: "ollama" | "litellm", a: string, k: string) {
    laduje = true;
    bladModeli = "";
    try {
      modele = await api.modele(r, a, k);
      const zapamietany = znaneAdresy.find((z) => z.adres === a)?.model;
      if (!modele.includes(model)) model = zapamietany && modele.includes(zapamietany) ? zapamietany : (modele[0] ?? "");
      if (!modele.length) bladModeli = t("Źródło nie ma żadnych modeli.");
    } catch (e) {
      modele = [];
      model = "";
      bladModeli = String(e);
    } finally {
      laduje = false;
    }
  }

  async function wybierzKatalog() {
    const k = await open({ directory: true, title: t("Katalog projektu"), defaultPath: katalog.trim() || ostatnie[0] || katalogDomowy });
    if (typeof k === "string") katalog = k;
  }

  const nazwaKatalogu = $derived(katalog.trim().replace(/[\\/]+$/, "").split(/[\\/]/).pop() || "");

  function krotko(k: string) {
    return k.replace(/^\/home\/[^/]+/, "~");
  }

  function uruchom(e: SubmitEvent) {
    e.preventDefault();
    if (!mozna) return;
    deck.oknoNowej = false;
    deck.nowa({
      nazwa: nazwa.trim() || domyslnaNazwa,
      profil,
      katalog: katalog.trim() || katalogDomowy,
      kolor,
      zestaw: zestaw === "+" ? `+${nazwaKatalogu || t("Nowy zestaw")}` : zestaw,
      czat: rodzaj ? { adres: adres.trim(), klucz: rodzaj === "litellm" ? klucz.trim() : "", model } : undefined,
      dostep: rodzaj ? { ...dostep, terminal: dostep.terminal && !bezPiaskownicy } : undefined,
    });
  }
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div
  class="tlo"
  onclick={(e) => e.target === e.currentTarget && (deck.oknoNowej = false)}
  onkeydown={(e) => e.key === "Escape" && (deck.oknoNowej = false)}
>
  <form class="okno" onsubmit={uruchom}>
    <h2>{t("Nowa sesja")}</h2>
    <label>
      <span>{t("Agent")}</span>
      <select bind:value={profil} onchange={() => rodzaj && wypelnijZeZrodla()}>
        {#each profile as p (p.id)}
          <option value={p.id} disabled={!p.dostepny}>{t(p.nazwa)}{p.dostepny ? "" : t(" - nie zainstalowany")}</option>
        {/each}
      </select>
    </label>
    {#if profile.some((p) => !p.dostepny)}
      <button type="button" class="link-agenci" onclick={() => ((deck.oknoNowej = false), deck.pokazUstawienia("agenci"))}>{t("Brakuje agenta? Zainstaluj go w „Agentach” →")}</button>
    {/if}

    {#if rodzaj}
      <div class="rzad">
        <label class="rosnie">
          <span>{rodzaj === "litellm" ? t("Adres routera LiteLLM (IP:port)") : t("Adres Ollamy (IP:port)")}</span>
          <input bind:value={adres} list="znane-adresy" spellcheck="false" onchange={poZmianieAdresu} />
          <datalist id="znane-adresy">
            {#each znaneAdresy as z (z.id)}<option value={z.adres}>{z.nazwa}</option>{/each}
          </datalist>
        </label>
        {#if rodzaj === "litellm"}
          <label class="klucz">
            <span>{t("Klucz (jeśli wymaga)")}</span>
            <input bind:value={klucz} type="password" spellcheck="false" placeholder="sk-..." />
          </label>
        {/if}
      </div>
      <label>
        <span>{t("Model")} {laduje ? t("· wczytuję...") : modele.length ? `· ${modele.length}` : ""}</span>
        <select bind:value={model} disabled={!modele.length}>
          {#each modele as m (m)}<option value={m}>{m}</option>{/each}
        </select>
        {#if bladModeli}<span class="blad">{bladModeli}</span>{/if}
      </label>
      <div class="pole">
        <span>{t("Dostęp modelu (można zmienić w nagłówku panelu)")}</span>
        <div class="przelaczniki">
          <label class="przelacznik" title={t("Lista, odczyt i szukanie w plikach katalogu; zapis i zmiany za Twoją zgodą")}>
            <input type="checkbox" bind:checked={dostep.pliki} /> {t("Pliki")}
          </label>
          <label
            class="przelacznik"
            class:wylaczony={!!bezPiaskownicy}
            title={bezPiaskownicy ? t("Niedostępny: {powod}", { powod: bezPiaskownicy }) : t("Polecenia w piaskownicy (zapis tylko w katalogu projektu), każde za Twoją zgodą")}
          >
            <input type="checkbox" bind:checked={dostep.terminal} disabled={!!bezPiaskownicy} /> {t("Terminal")}
          </label>
          <label class="przelacznik" title={t("Wyszukiwanie i czytanie stron - wyszukiwarka w Ustawieniach (SearXNG albo konto Ollama)")}>
            <input type="checkbox" bind:checked={dostep.internet} /> {t("Internet")}
          </label>
        </div>
      </div>
    {/if}

    <div class="pole">
      <span>{t("Katalog projektu")}{katalogPotrzebny ? "" : t(" (niekonieczny dla czatu)")}</span>
      <div class="rzad">
        <input class="rosnie" bind:value={katalog} spellcheck="false" placeholder={katalogPotrzebny ? t("wybierz katalog projektu") : krotko(katalogDomowy)} />
        <button type="button" class="drugi wybierz" onclick={wybierzKatalog}>{t("Wybierz…")}</button>
      </div>
      {#if ostatnie.length}
        <div class="ostatnie">
          {#each ostatnie.slice(0, 6) as k (k)}
            <button type="button" class:wybrany={k === katalog.trim()} title={k} onclick={() => (katalog = k)}>{krotko(k)}</button>
          {/each}
        </div>
      {/if}
    </div>
    <label>
      <span>{t("Nazwa")}</span>
      <input bind:value={nazwa} placeholder={domyslnaNazwa} spellcheck="false" />
    </label>
    <label>
      <span>{t("Zestaw (karta nad panelami)")}</span>
      <select bind:value={zestaw}>
        {#each deck.zestawy as z (z.id)}<option value={z.id}>{z.nazwa}</option>{/each}
        <option value="+">{t("+ Nowy zestaw")}{nazwaKatalogu ? ` „${nazwaKatalogu}”` : ""}</option>
      </select>
    </label>
    <div class="pole">
      <span>{t("Kolor")}</span>
      <div class="kolory">
        {#each KOLORY_SESJI as k (k)}
          <button type="button" class="kolor" class:wybrany={k === kolor} style:background={k} aria-label="{t("Kolor")} {k}" onclick={() => (kolor = k)}></button>
        {/each}
      </div>
    </div>
    <div class="przyciski">
      <button type="button" class="drugi" onclick={() => (deck.oknoNowej = false)}>{t("Anuluj")}</button>
      <button type="submit" class="glowny" disabled={!mozna}>{t("Uruchom")}</button>
    </div>
  </form>
</div>

<style>
  .tlo { position: fixed; inset: 0; background: #0009; display: grid; place-items: center; z-index: 20; }
  .okno {
    width: 480px;
    padding: 18px 20px;
    border-radius: 12px;
    background: var(--karta);
    border: 1px solid #353b43;
    box-shadow: 0 20px 60px #000a;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  h2 { margin: 0 0 2px; font-size: 15px; }
  label, .pole { display: flex; flex-direction: column; gap: 5px; }
  label > span, .pole > span { color: var(--szary); font-size: 11.5px; }
  .rzad { display: flex; gap: 10px; }
  .rosnie { flex: 1; min-width: 0; }
  .klucz { width: 160px; }
  input, select {
    height: 32px;
    padding: 0 10px;
    border-radius: 7px;
    border: 1px solid var(--ramka-jasna);
    background-color: #15181b; /* nie „background” - zostaje strzałka listy z app.css */
    color: var(--tekst);
    font-size: 12.5px;
    outline: none;
    min-width: 0;
  }
  input { font-family: var(--mono); }
  input:focus, select:focus { border-color: var(--akcent); }
  select:disabled { opacity: 0.6; }
  .link-agenci { align-self: flex-start; margin-top: -6px; border: none; background: none; padding: 0; color: var(--akcent-jasny); font-size: 11.5px; cursor: pointer; }
  .link-agenci:hover { text-decoration: underline; }
  .przelaczniki { display: flex; gap: 8px; }
  .przelacznik { flex-direction: row; align-items: center; gap: 6px; height: 30px; padding: 0 10px; border-radius: 7px; border: 1px solid var(--ramka-jasna); background: #15181b; font-size: 12.5px; color: var(--tekst-2); cursor: pointer; }
  .przelacznik:has(input:checked) { border-color: var(--akcent); background: var(--akcent-tlo); color: var(--akcent-jasny); }
  .przelacznik.wylaczony { opacity: 0.45; cursor: default; }
  .przelacznik input { height: auto; accent-color: var(--akcent); margin: 0; }
  .wybierz { height: 32px; padding: 0 12px; border-radius: 7px; font-size: 12.5px; cursor: pointer; flex: none; }
  .ostatnie { display: flex; flex-wrap: wrap; gap: 5px; }
  .ostatnie button {
    height: 24px;
    padding: 0 8px;
    border-radius: 6px;
    border: 1px solid var(--ramka);
    background: #1d2125;
    color: var(--tekst-2);
    font-family: var(--mono);
    font-size: 11px;
    cursor: pointer;
    max-width: 210px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .ostatnie button:hover { border-color: var(--ramka-jasna); }
  .ostatnie button.wybrany { border-color: var(--akcent); background: var(--akcent-tlo); color: var(--akcent-jasny); }
  .blad { color: #f47c84; font-size: 11.5px; }
  .kolory { display: flex; gap: 6px; }
  .kolor { width: 22px; height: 22px; border-radius: 6px; border: 2px solid transparent; cursor: pointer; }
  .kolor.wybrany { border-color: var(--tekst); }
  .przyciski { display: flex; justify-content: flex-end; gap: 8px; margin-top: 4px; }
  .przyciski button { height: 32px; padding: 0 14px; border-radius: 7px; font-size: 12.5px; cursor: pointer; }
  .drugi { border: 1px solid var(--ramka-jasna); background: #2c3138; }
  .glowny { border: none; background: var(--akcent); color: #0b1a24; font-weight: 700; }
  .glowny:disabled { opacity: 0.5; cursor: default; }
</style>
