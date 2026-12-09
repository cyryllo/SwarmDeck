<script lang="ts">
  // Ustawienia → Połączenia SSH: zapisane serwery (edycja w miejscu, usuwanie z potwierdzeniem) i hosty z ~/.ssh/config
  // (SwarmDeck go tylko czyta; „Dodaj do listy” kopiuje host). Haseł nie zapisujemy - pyta o nie serwer w terminalu.
  import { onMount } from "svelte";
  import { api, type HostConfigu, type Polaczenie } from "./api";
  import { adresPolaczenia, deck } from "./deck.svelte";
  import { t } from "./i18n.svelte";

  let zapisane = $state<Polaczenie[]>([]);
  let zConfigu = $state<HostConfigu[]>([]);
  let edytowane = $state<string | null>(null);
  let usuwane = $state<string | null>(null);
  let czasomierz = 0;

  onMount(() => {
    api.polaczeniaSsh().then((l) => ((zapisane = l.zapisane), (zConfigu = l.z_configu))).catch(() => {});
  });

  const doDodania = $derived(zConfigu.filter((h) => !zapisane.some((z) => z.host === h.polaczenie.host)));

  function zapisz() {
    api.zapiszPolaczeniaSsh($state.snapshot(zapisane)).catch(() => {});
  }

  /** Sesje używające połączenia teraz - kolor znaczka i „2 sesje teraz”. */
  function sesje(id: string) {
    return deck.sesje.filter((s) => s.ssh?.polaczenie === id && !s.zakonczona);
  }

  function dodaj(z?: Polaczenie) {
    const p: Polaczenie = z ? { ...z, id: `p${Date.now().toString(36)}` } : { id: `p${Date.now().toString(36)}`, nazwa: "", host: "", port: "22", uzytkownik: "", klucz: "" };
    zapisane = [...zapisane, p];
    if (z) zapisz();
    else edytowane = p.id;
  }

  function zamknijEdycje(p: Polaczenie) {
    p.nazwa = p.nazwa.trim() || p.host.trim();
    // puste nowe połączenie - nic nie zapisujemy
    if (!p.host.trim()) zapisane = zapisane.filter((x) => x.id !== p.id);
    edytowane = null;
    zapisz();
  }

  function usun(id: string) {
    if (usuwane !== id) {
      usuwane = id;
      clearTimeout(czasomierz);
      czasomierz = window.setTimeout(() => (usuwane = null), 3000);
      return;
    }
    zapisane = zapisane.filter((x) => x.id !== id);
    usuwane = null;
    zapisz();
  }
</script>

<div class="tresc">
  <div class="gora">
    <div>
      <h3>{t("Połączenia SSH")}</h3>
      <p>{t("Serwery, z którymi łączysz się w panelach. Wybierasz je w „Nowej sesji” (agent „SSH”).")}</p>
    </div>
    <button type="button" class="glowny" onclick={() => dodaj()}>{t("+ Dodaj połączenie")}</button>
  </div>
  <div class="klodka">
    <svg viewBox="0 0 24 24" width="15" height="15" aria-hidden="true"><rect x="5" y="11" width="14" height="10" rx="2" /><path d="M8 11V8a4 4 0 0 1 8 0v3" /></svg>
    {t("Hasła SwarmDeck nie zapisuje. Logowanie kluczem albo przez agenta SSH działa samo; o hasło zapyta serwer w terminalu panelu - sesja pokaże się wtedy jako „czeka”.")}
  </div>

  <div class="lista">
    {#each zapisane as p (p.id)}
      {@const uzywa = sesje(p.id)}
      <div class="wiersz" class:edytowany={edytowane === p.id}>
        <span class="znak" style:background={uzywa[0]?.kolor ?? "#8a929c"}></span>
        <span class="nazwa">{p.nazwa || t("Nowe połączenie")}</span>
        <span class="adres">{p.host ? adresPolaczenia(p) : ""}{p.klucz ? `  ·  ${t("klucz")} ${p.klucz.split(/[\\/]/).pop()}` : ""}</span>
        <span class="uzycie">{uzywa.length ? t("sesje teraz: {n}", { n: uzywa.length }) : t("nieużywane")}</span>
        <button type="button" class="drugi" onclick={() => (edytowane === p.id ? zamknijEdycje(p) : (edytowane = p.id))}>{t("Edytuj")}</button>
        <button type="button" class="usun" class:pewne={usuwane === p.id} onclick={() => usun(p.id)}>{usuwane === p.id ? t("Na pewno?") : t("Usuń")}</button>
      </div>
      {#if edytowane === p.id}
        <form class="edycja" onsubmit={(e) => (e.preventDefault(), zamknijEdycje(p))}>
          <label><span>{t("Nazwa")}</span><input bind:value={p.nazwa} spellcheck="false" placeholder={p.host} /></label>
          <!-- svelte-ignore a11y_autofocus -->
          <label><span>{t("Host lub IP")}</span><input bind:value={p.host} spellcheck="false" placeholder="192.168.1.20" autofocus={!p.host} /></label>
          <label><span>{t("Port")}</span><input bind:value={p.port} spellcheck="false" placeholder="22" /></label>
          <label><span>{t("Użytkownik")}</span><input bind:value={p.uzytkownik} spellcheck="false" /></label>
          <label><span>{t("Klucz (opcjonalnie)")}</span><input bind:value={p.klucz} spellcheck="false" placeholder="~/.ssh/id_ed25519" /></label>
          <button type="submit" class="glowny">{t("Zapisz")}</button>
        </form>
      {/if}
    {:else}
      <p class="szary">{t("Brak zapisanych połączeń.")}</p>
    {/each}
  </div>

  {#if doDodania.length}
    <div class="naglowek-configu">{t("Z PLIKU ~/.ssh/config")}</div>
    <div class="lista">
      {#each doDodania as h (h.polaczenie.id)}
        <div class="wiersz config">
          <span class="nazwa">{h.polaczenie.nazwa}</span>
          <span class="adres">{adresPolaczenia({ ...h.polaczenie, host: h.adres })}{h.polaczenie.klucz ? `  ·  ${t("klucz")} ${h.polaczenie.klucz.split(/[\\/]/).pop()}` : ""}</span>
          <span class="uwaga">{t("widać w „Nowej sesji” - ustawienia z ~/.ssh/config")}</span>
          <button type="button" class="drugi" onclick={() => dodaj(h.polaczenie)}>{t("Dodaj do listy")}</button>
        </div>
      {/each}
    </div>
  {/if}
</div>

<style>
  .tresc { flex: 1; min-width: 0; max-width: 980px; padding: 24px 28px; display: flex; flex-direction: column; gap: 12px; overflow: auto; }
  .gora { display: flex; align-items: flex-end; gap: 12px; }
  .gora > div { flex: 1; }
  h3 { margin: 0; font-size: 22px; }
  p { margin: 4px 0 0; color: var(--tekst-2); }
  .szary { color: var(--szary); font-size: 12px; }
  .klodka { display: flex; align-items: center; gap: 8px; padding: 9px 12px; border-radius: 8px; border: 1px solid #8a6a33; background: #2a2620; color: #f0d29a; font-size: 12px; }
  .klodka svg { flex: none; fill: none; stroke: var(--bursztyn); stroke-width: 2; }
  .lista { display: flex; flex-direction: column; gap: 6px; }
  .wiersz { display: flex; align-items: center; gap: 12px; padding: 9px 12px; border-radius: 9px; background: var(--karta); border: 1px solid var(--ramka); }
  .wiersz.edytowany { border-color: var(--akcent); }
  .wiersz.config { background: #22262b; border-style: dashed; border-color: var(--ramka-jasna); }
  .znak { width: 4px; height: 26px; border-radius: 2px; flex: none; }
  .nazwa { width: 170px; flex: none; font-weight: 600; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .config .nazwa { font-weight: 400; color: #c9cfd6; }
  .adres { flex: 1; min-width: 0; color: #a3abb5; font-family: var(--mono); font-size: 12px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .config .adres { color: var(--szary); }
  .uzycie { width: 120px; flex: none; color: var(--szary); font-size: 11.5px; }
  .uwaga { color: #6b737d; font-size: 11.5px; }
  .naglowek-configu { margin-top: 10px; color: var(--szary); font-size: 11px; font-weight: 600; letter-spacing: 0.04em; }
  .edycja { margin: -2px 0 4px 14px; padding: 12px; border-radius: 9px; border: 1px solid var(--akcent); background: #1f2830; display: grid; grid-template-columns: 1.2fr 1.4fr 80px 1fr 1.4fr auto; gap: 10px; align-items: end; }
  .edycja label { display: flex; flex-direction: column; gap: 5px; min-width: 0; }
  .edycja label > span { color: var(--szary); font-size: 11.5px; }
  input { height: 30px; padding: 0 8px; border-radius: 6px; border: 1px solid var(--ramka-jasna); background-color: #15181b; color: var(--tekst); font-family: var(--mono); font-size: 12px; outline: none; min-width: 0; }
  input:focus { border-color: var(--akcent); }
  button { height: 28px; padding: 0 12px; border-radius: 6px; font-size: 12px; cursor: pointer; flex: none; }
  .drugi { border: 1px solid var(--ramka-jasna); background: #2c3138; }
  .glowny { border: none; background: var(--akcent); color: #0b1a24; font-weight: 700; height: 32px; padding: 0 14px; border-radius: 7px; font-size: 12.5px; }
  .edycja .glowny { height: 30px; }
  .usun { color: #f47c84; border: 1px solid #6b3a3f; background: transparent; }
  .usun.pewne { background: #3a1d21; }
</style>
