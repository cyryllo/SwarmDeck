<script lang="ts">
  // Okno ustawień (zębatka w nagłówku): Ogólne (język, później inne ustawienia programu), O programie, Wesprzyj.
  import { getVersion } from "@tauri-apps/api/app";
  import { openUrl } from "@tauri-apps/plugin-opener";
  import { onMount, untrack } from "svelte";
  import { i18n, JEZYKI, t, ustawJezyk, type Jezyk } from "./i18n.svelte";
  import { api, type UstawieniaInternetu } from "./api";

  let { zamknij, sekcjaStartowa = "ogolne" }: { zamknij: () => void; sekcjaStartowa?: string } = $props();

  type Sekcja = "ogolne" | "internet" | "o-programie" | "wesprzyj";
  let sekcja = $state<Sekcja>(untrack(() => sekcjaStartowa as Sekcja));
  let wersja = $state("");

  const SEKCJE: { k: Sekcja; nazwa: string }[] = [
    { k: "ogolne", nazwa: "Ogólne" },
    { k: "internet", nazwa: "Internet" },
    { k: "o-programie", nazwa: "O programie" },
    { k: "wesprzyj", nazwa: "Wesprzyj" },
  ];

  // Internet dla lokalnych modeli: wyszukiwarka, z którą SwarmDeck się łączy (niczego nie instaluje).
  let internet = $state<UstawieniaInternetu>({ wyszukiwarka: "searxng", searxng: "http://127.0.0.1:8888", ollama_klucz: "" });
  let wynikSprawdzenia = $state("");
  let sprawdzam = $state(false);

  onMount(() => {
    getVersion().then((v) => (wersja = v)).catch(() => {});
    api.ustawieniaInternetu().then((u) => (internet = u)).catch(() => {});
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

  function otworz(url: string) {
    openUrl(url).catch(() => {});
  }
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="tlo" onclick={(e) => e.target === e.currentTarget && zamknij()} onkeydown={(e) => e.key === "Escape" && zamknij()}>
  <div class="okno" role="dialog" aria-label={t("Ustawienia")}>
    <nav>
      <h2>{t("Ustawienia")}</h2>
      {#each SEKCJE as s (s.k)}
        <button type="button" class:wybrana={sekcja === s.k} onclick={() => (sekcja = s.k)}>{t(s.nazwa)}</button>
      {/each}
    </nav>
    <div class="tresc">
      <button type="button" class="zamknij" aria-label={t("Zamknij")} onclick={zamknij}>✕</button>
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
        <h3>SwarmDeck {wersja}</h3>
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
  </div>
</div>

<style>
  .tlo { position: fixed; inset: 0; background: #0009; display: grid; place-items: center; z-index: 20; }
  .okno {
    width: 620px;
    min-height: 340px;
    display: flex;
    border-radius: 12px;
    background: var(--karta);
    border: 1px solid #353b43;
    box-shadow: 0 20px 60px #000a;
    overflow: hidden;
  }
  nav { width: 170px; flex: none; padding: 16px 10px; background: var(--pasek); border-right: 1px solid var(--ramka); display: flex; flex-direction: column; gap: 2px; }
  h2 { margin: 2px 8px 12px; font-size: 15px; }
  nav button { text-align: left; height: 30px; padding: 0 10px; border: none; border-radius: 6px; background: transparent; color: var(--tekst-2); font-size: 12.5px; cursor: pointer; }
  nav button:hover { background: #ffffff0a; }
  nav button.wybrana { background: var(--akcent-tlo); color: var(--akcent-jasny); font-weight: 600; }
  .tresc { flex: 1; min-width: 0; padding: 18px 22px; position: relative; display: flex; flex-direction: column; gap: 10px; }
  .zamknij { position: absolute; top: 10px; right: 10px; width: 26px; height: 26px; border: none; border-radius: 6px; background: transparent; color: var(--szary); cursor: pointer; }
  .zamknij:hover { background: #ffffff12; color: var(--tekst); }
  h3 { margin: 0 0 4px; font-size: 15px; }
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
  .linki { display: flex; gap: 8px; align-items: center; }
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
  .kawa { align-self: flex-start; height: 34px; padding: 0 16px; border: none; border-radius: 8px; background: #f2a33a; color: #241a08; font-weight: 700; font-size: 13px; cursor: pointer; }
</style>
