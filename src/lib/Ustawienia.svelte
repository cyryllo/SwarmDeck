<script lang="ts">
  // Ekran Ustawień (zębatka w nagłówku), pełny, z sekcjami po lewej: Ogólne (język, później inne ustawienia programu),
  // Agenci (instalacja i profile), Połączenia SSH, Internet (wyszukiwarka lokalnych modeli), O programie, Wesprzyj.
  import { getVersion } from "@tauri-apps/api/app";
  import { openUrl } from "@tauri-apps/plugin-opener";
  import { onMount } from "svelte";
  import { open, save } from "@tauri-apps/plugin-dialog";
  import Agenci from "./Agenci.svelte";
  // ta sama ikona co w menu systemu i na pasku zadań
  import logo from "../../src-tauri/icons/128x128@2x.png";
  import PolaczeniaSsh from "./PolaczeniaSsh.svelte";
  import SzablonyUstawienia from "./SzablonyUstawienia.svelte";
  import BazaWiedzyUstawienia from "./BazaWiedzyUstawienia.svelte";
  import { wiedza } from "./wiedza.svelte";
  import { deck, type SekcjaUstawien } from "./deck.svelte";
  import { i18n, JEZYKI, t, ustawJezyk, type Jezyk } from "./i18n.svelte";
  import { api, type UstawieniaInternetu } from "./api";

  let wersja = $state("");
  const sekcja = $derived(deck.sekcjaUstawien);

  const SEKCJE: { k: SekcjaUstawien; nazwa: string }[] = [
    { k: "ogolne", nazwa: "Ogólne" },
    { k: "agenci", nazwa: "Agenci" },
    { k: "szablony", nazwa: "Szablony" },
    { k: "wiedza", nazwa: "Baza wiedzy" },
    { k: "ssh", nazwa: "Połączenia" },
    { k: "internet", nazwa: "Internet" },
    { k: "o-programie", nazwa: "O programie" },
    { k: "wesprzyj", nazwa: "Wesprzyj" },
  ];

  // Internet dla lokalnych modeli: wyszukiwarka, z którą SwarmDeck się łączy (niczego nie instaluje).
  let internet = $state<UstawieniaInternetu>({ wyszukiwarka: "searxng", searxng: "http://127.0.0.1:8888", ollama_klucz: "" });
  let wynikSprawdzenia = $state("");
  let program = $state({ do_zasobnika: true, hosty_ssh_config: false });
  let sprawdzam = $state(false);

  onMount(() => {
    getVersion().then((v) => (wersja = v)).catch(() => {});
    api.ustawieniaInternetu().then((u) => (internet = u)).catch(() => {});
    api.ustawieniaProgramu().then((u) => (program = u)).catch(() => {});
  });

  function zapiszInternet() {
    wynikSprawdzenia = "";
    api.zapiszUstawieniaInternetu({ ...internet }).catch(() => {});
  }

  async function sprawdz() {
    sprawdzam = true;
    try {
      wynikSprawdzenia = "✔ " + t("działa: {wynik}", { wynik: await api.sprawdzWyszukiwarke({ ...internet }) });
    } catch (e) {
      wynikSprawdzenia = "✗ " + String(e);
    } finally {
      sprawdzam = false;
    }
  }

  // Kopia ustawień: eksport do pliku (klucze API tylko po zaznaczeniu) i import (zastępuje te części, które są w pliku).
  let zKluczami = $state(false);
  let wynikKopii = $state("");

  const CZESCI_KOPII: Record<string, () => string> = {
    program: () => t("ustawienia programu"), agenci: () => t("agenci"), wiedza: () => t("baza wiedzy"), szablony: () => t("szablony"), ssh: () => t("połączenia SSH"),
    zrodla: () => t("adresy Ollama / LiteLLM"), internet: () => t("internet"), katalogi: () => t("ostatnie katalogi"),
  };

  async function eksportuj() {
    wynikKopii = "";
    const data = new Date().toISOString().slice(0, 10);
    const sciezka = await save({ title: t("Eksportuj ustawienia"), defaultPath: `swarmdeck-ustawienia-${data}.json`, filters: [{ name: "JSON", extensions: ["json"] }] });
    if (!sciezka) return;
    try {
      await api.eksportujUstawienia(sciezka, zKluczami, { jezyk: i18n.jezyk });
      wynikKopii = "✔ " + t("zapisano: {plik}", { plik: sciezka });
    } catch (e) {
      wynikKopii = "✗ " + String(e);
    }
  }

  async function importuj() {
    wynikKopii = "";
    const sciezka = await open({ title: t("Importuj ustawienia"), filters: [{ name: "JSON", extensions: ["json"] }] });
    if (typeof sciezka !== "string") return;
    try {
      const w = await api.importujUstawienia(sciezka);
      const j = w.interfejs?.jezyk;
      if (j && JEZYKI.some((x) => x.kod === j) && j !== i18n.jezyk) ustawJezyk(j as Jezyk);
      // odświeżenie tego, co program trzyma w oknie (reszta czytana jest z plików przy każdym użyciu)
      await Promise.all([deck.wczytajSzablony(), deck.odswiezAgentow()]);
      [internet, program] = await Promise.all([api.ustawieniaInternetu().catch(() => internet), api.ustawieniaProgramu().catch(() => program)]);
      wynikKopii = "✔ " + t("przywrócono: {czesci}", { czesci: w.czesci.map((c) => CZESCI_KOPII[c]?.() ?? c).join(", ") });
    } catch (e) {
      wynikKopii = "✗ " + String(e);
    }
  }

  function otworz(url: string) {
    openUrl(url).catch(() => {});
  }
</script>

<div class="ustawienia">
    <nav aria-label={t("Ustawienia")}>
      <h2>{t("Ustawienia")}</h2>
      {#each SEKCJE.filter((s) => s.k !== "wiedza" || wiedza.dostepna) as s (s.k)}
        <button type="button" class:wybrana={sekcja === s.k} onclick={() => (deck.sekcjaUstawien = s.k)}>
          {t(s.nazwa)}
          {#if s.k === "agenci" && deck.aktualizacje}<span class="licznik" title={t("Dostępne aktualizacje")}>{deck.aktualizacje}</span>{/if}
          {#if s.k === "o-programie" && deck.nowyProgram}<span class="kropka" title={t("Nowa wersja SwarmDecka: {wersja}", { wersja: deck.nowyProgram.wersja })}></span>{/if}
        </button>
      {/each}
    </nav>
    {#if sekcja === "agenci"}
      <Agenci />
    {:else if sekcja === "szablony"}
      <SzablonyUstawienia />
    {:else if sekcja === "ssh"}
      <PolaczeniaSsh />
    {:else if sekcja === "wiedza"}
      <BazaWiedzyUstawienia />
    {:else}
    <div class="tresc">
      {#if sekcja === "ogolne"}
        <h3>{t("Ogólne")}</h3>
        <label>
          <span>{t("Język interfejsu")}</span>
          <!-- svelte-ignore a11y_autofocus -->
          <select value={i18n.jezyk} autofocus onchange={(e) => ustawJezyk(e.currentTarget.value as Jezyk)}>
            {#each JEZYKI as j (j.kod)}<option value={j.kod}>{j.nazwa}</option>{/each}
          </select>
          <small>{t("Nowe sesje czatu z modelem też mówią w tym języku.")}</small>
        </label>
        <label class="opcja-zaznacz">
          <input type="checkbox" bind:checked={program.do_zasobnika} onchange={() => api.zapiszUstawieniaProgramu({ ...program }).catch(() => {})} />
          <span><b>{t("Minimalizuj program do zasobnika przy zamknięciu okna")}</b><span>{t("✕ nie zamyka programu - agenci pracują dalej. Okno wraca po kliknięciu ikony w zasobniku; program zamykasz przez „Zakończ” w menu zasobnika.")}</span></span>
        </label>
        <h4>{t("Kopia ustawień")}</h4>
        <p class="szary">{t("Szablony, połączenia SSH, agenci, adresy Ollama / LiteLLM, internet i ustawienia programu w jednym pliku - na wszelki wypadek albo na inny komputer. Haseł SSH SwarmDeck nie przechowuje. Otwarte sesje zapiszesz jako szablon: prawy klik na karcie → „Zapisz wszystkie jako szablon…”.")}</p>
        <label class="opcja-zaznacz">
          <input type="checkbox" bind:checked={zKluczami} />
          <span><b>{t("Z kluczami API")}</b><span>{t("Klucze LiteLLM, konta Ollama i zmienne agentów typu *_KEY / *_TOKEN. Bez zaznaczenia kopia ich nie zawiera, a import zostawia klucze, które już są na tym komputerze.")}</span></span>
        </label>
        <div class="linki">
          <button type="button" class="drugi" onclick={eksportuj}>{t("Eksportuj…")}</button>
          <button type="button" class="drugi" title={t("Części z pliku zastąpią obecne ustawienia")} onclick={importuj}>{t("Importuj…")}</button>
          {#if wynikKopii}<span class="wynik" class:blad={wynikKopii.startsWith("✗")} title={wynikKopii}>{wynikKopii}</span>{/if}
        </div>
      {:else if sekcja === "internet"}
        <h3>{t("Internet dla lokalnych modeli")}</h3>
        <p class="szary">{t("Czym szuka model z Ollamy / LiteLLM, gdy ma włączony „Internet”. SwarmDeck niczego nie instaluje - łączy się z wyszukiwarką, którą już masz.")}</p>
        <div class="wybor">
          <label class="opcja"><input type="radio" bind:group={internet.wyszukiwarka} value="searxng" onchange={zapiszInternet} /> SearXNG</label>
          <label class="opcja"><input type="radio" bind:group={internet.wyszukiwarka} value="ollama" onchange={zapiszInternet} /> {t("Konto Ollama (wyszukiwanie w sieci)")}</label>
        </div>
        {#if internet.wyszukiwarka === "searxng"}
          <label>
            <span>{t("Adres SearXNG")}</span>
            <input class="pole" bind:value={internet.searxng} spellcheck="false" placeholder="http://127.0.0.1:8888" onchange={zapiszInternet} />
            <small>{t("Np. SearXNG z LamaDecka (domyślnie http://127.0.0.1:8888). Musi mieć włączony format JSON.")}</small>
          </label>
        {:else}
          <label>
            <span>{t("Klucz API Ollama")}</span>
            <input class="pole" type="password" bind:value={internet.ollama_klucz} spellcheck="false" placeholder="..." onchange={zapiszInternet} />
            <small>{t("Klucz z darmowego konta na ollama.com (Ustawienia → Keys).")}
              <button type="button" class="link" onclick={() => otworz("https://ollama.com/settings/keys")}>ollama.com/settings/keys</button></small>
          </label>
        {/if}
        <div class="linki">
          <button type="button" class="drugi" disabled={sprawdzam} onclick={sprawdz}>{sprawdzam ? t("Sprawdzam…") : t("Sprawdź")}</button>
          {#if wynikSprawdzenia}<span class="wynik" class:blad={wynikSprawdzenia.startsWith("✗")}>{wynikSprawdzenia}</span>{/if}
        </div>
      {:else if sekcja === "o-programie"}
        <div class="o-programie">
          <img src={logo} alt="" width="72" height="72" />
          <h3>SwarmDeck <span class="wersja">{wersja}</span></h3>
        </div>
        {#if deck.nowyProgram}
          <!-- nowa wersja na GitHubie (Windows, macOS) - instalator nadpisuje starą wersję, sesje i ustawienia zostają -->
          <div class="nowa-wersja">
            <span><b>{t("Dostępna nowa wersja: {wersja}", { wersja: deck.nowyProgram.wersja })}</b>
              <span>{t("Pobierz nową wersję (Windows: instalator .exe, macOS: .dmg) i zainstaluj ją na starą - ustawienia zostaną.")}</span></span>
            <button type="button" class="pobierz" onclick={() => deck.nowyProgram && otworz(deck.nowyProgram.adres)}>{t("Pobierz")}</button>
          </div>
        {/if}
        <p>{t("Praca z wieloma agentami AI naraz, bez mylenia okien: każda sesja ma swój kolor i widać, która pracuje, która czeka, a która skończyła.")}</p>
        <p class="szary">{t("Licencja GPL-3.0. Niezależny projekt, niezwiązany z Anthropic, OpenAI, Ollamą ani LiteLLM.")}</p>
        <div class="linki">
          <button type="button" class="drugi" onclick={() => otworz("https://github.com/cyryllo/SwarmDeck")}>GitHub</button>
          <button type="button" class="drugi" onclick={() => otworz("https://github.com/cyryllo/SwarmDeck/issues")}>{t("Zgłoś błąd")}</button>
        </div>
        <p class="szary">© 2026 Cyryl Sochacki</p>
      {:else}
        <h3>{t("Wesprzyj projekt")}</h3>
        <p>{t("Ten program jest darmowy i otwarty, i taki zostanie. Jeśli Ci się przydaje, możesz postawić mi kawę. Wpłaty pomagają opłacić serwery i domeny oraz kupić sprzęt do testów.")}</p>
        <button type="button" class="kawa" onclick={() => otworz("https://buycoffee.to/cyryllo")}>☕ {t("Postaw mi kawę")}</button>
        <p class="szary">https://buycoffee.to/cyryllo</p>
      {/if}
    </div>
    {/if}
</div>

<style>
  .ustawienia { flex: 1; min-height: 0; display: flex; }
  .licznik { margin-left: auto; min-width: 18px; height: 18px; padding: 0 5px; border-radius: 9px; background: var(--bursztyn); color: #241a08; font-size: 11px; font-weight: 700; display: grid; place-items: center; }
  nav { width: 200px; flex: none; padding: 16px 10px; background: var(--pasek); border-right: 1px solid var(--ramka); display: flex; flex-direction: column; gap: 2px; }
  h2 { margin: 2px 8px 12px; font-size: 15px; }
  nav button { display: flex; align-items: center; text-align: left; height: 30px; padding: 0 10px; border: none; border-radius: 6px; background: transparent; color: var(--tekst-2); font-size: 12.5px; cursor: pointer; }
  nav button:hover { background: #ffffff0a; }
  nav button.wybrana { background: var(--akcent-tlo); color: var(--akcent-jasny); font-weight: 600; }
  .tresc { flex: 1; min-width: 0; max-width: 760px; padding: 24px 28px; display: flex; flex-direction: column; gap: 10px; overflow: auto; }
  h3 { margin: 0 0 6px; font-size: 22px; }
  p { margin: 0; line-height: 1.5; color: var(--tekst-2); }
  .szary { color: var(--szary); font-size: 12px; }
  label { display: flex; flex-direction: column; gap: 5px; max-width: 260px; }
  label > span { color: var(--szary); font-size: 11.5px; }
  small { color: var(--szary-2); font-size: 11px; }
  select {
    height: 32px;
    padding: 0 10px;
    border-radius: 7px;
    border: 1px solid var(--ramka-jasna);
    background-color: #15181b;
    color: var(--tekst);
    font-size: 12.5px;
    outline: none;
  }
  select:focus { border-color: var(--akcent); }
  .opcja-zaznacz { flex-direction: row; align-items: flex-start; gap: 10px; max-width: 520px; margin-top: 8px; cursor: pointer; }
  .opcja-zaznacz input { margin: 2px 0 0; accent-color: var(--akcent); }
  .opcja-zaznacz span { display: flex; flex-direction: column; gap: 2px; }
  .opcja-zaznacz b { font-weight: 500; font-size: 13px; color: var(--tekst); }
  .opcja-zaznacz span span { color: var(--szary); font-size: 12px; }
  .linki { display: flex; gap: 8px; align-items: center; }
  h4 { margin: 18px 0 0; font-size: 13.5px; }
  .wybor { display: flex; flex-direction: column; gap: 6px; }
  .opcja { flex-direction: row; align-items: center; gap: 8px; max-width: none; color: var(--tekst-2); font-size: 12.5px; cursor: pointer; }
  .opcja input { accent-color: var(--akcent); margin: 0; }
  .pole { height: 32px; padding: 0 10px; border-radius: 7px; border: 1px solid var(--ramka-jasna); background-color: #15181b; color: var(--tekst); font-family: var(--mono); font-size: 12px; outline: none; }
  .pole:focus { border-color: var(--akcent); }
  label:has(.pole) { max-width: 360px; }
  .link { border: none; background: none; padding: 0; color: var(--akcent-jasny); cursor: pointer; font-size: 11px; text-decoration: underline; }
  .wynik { font-size: 12px; color: var(--zielony); min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .wynik.blad { color: #f47c84; }
  .drugi { height: 30px; padding: 0 12px; border-radius: 7px; border: 1px solid var(--ramka-jasna); background: #2c3138; font-size: 12.5px; cursor: pointer; }
  .o-programie { display: flex; align-items: center; gap: 16px; margin-bottom: 4px; }
  .o-programie h3 { margin: 0; }
  .wersja { color: var(--szary); font-weight: 500; font-size: 16px; }
  .kropka { margin-left: auto; width: 8px; height: 8px; border-radius: 4px; background: var(--bursztyn); }
  .nowa-wersja { display: flex; align-items: center; gap: 14px; max-width: 620px; padding: 10px 12px; border-radius: 8px; border: 1px solid #8a6a33; background: #2a2620; }
  .nowa-wersja > span { flex: 1; display: flex; flex-direction: column; gap: 2px; }
  .nowa-wersja b { color: #f0d29a; font-weight: 600; }
  .nowa-wersja span span { color: var(--szary); font-size: 12px; }
  .pobierz { height: 30px; padding: 0 14px; border: none; border-radius: 7px; background: var(--bursztyn); color: #241a08; font-weight: 700; font-size: 12.5px; cursor: pointer; }
  .kawa { align-self: flex-start; height: 34px; padding: 0 16px; border: none; border-radius: 8px; background: #f2a33a; color: #241a08; font-weight: 700; font-size: 13px; cursor: pointer; }
</style>
