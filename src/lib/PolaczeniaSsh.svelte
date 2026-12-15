<script lang="ts">
  // Ustawienia → Połączenia: zapisane serwery w grupach (jak katalogi w Remote Desktop Managerze; zwijane, zagnieżdżone),
  // SSH (sesja w panelu) oraz RDP / VNC („Połącz” = program pulpitu zdalnego), edycja w miejscu, usuwanie z
  // potwierdzeniem, import z CSV RDM i hosty z ~/.ssh/config (SwarmDeck go tylko czyta). Haseł nie zapisujemy.
  import { onMount } from "svelte";
  import { api, type HostConfigu, type Polaczenie, type UstawieniaProgramu } from "./api";
  import { adresPolaczenia, deck } from "./deck.svelte";
  import { t } from "./i18n.svelte";
  import ImportPolaczen from "./ImportPolaczen.svelte";
  import { DOMYSLNY_PORT, drzewo, grupaZCzesci, czesciGrupy, polaczPulpit, rodzaj, wszystkieGrupy, zapiszZwiniete, zwiniete, type Galaz } from "./polaczenia";

  let zapisane = $state<Polaczenie[]>([]);
  let zConfigu = $state<HostConfigu[]>([]);
  let edytowane = $state<string | null>(null);
  /** grupa edytowanego połączenia sprzed edycji - w drzewie zostaje w niej do „Zapisz”; inaczej każda wpisana litera
   *  przenosiła wiersz do nowej gałęzi, formularz rysował się od nowa i pole traciło kursor */
  let grupaPrzedEdycja = $state("");
  let usuwane = $state<string | null>(null);
  // widok testowy: import z podanego pliku od razu
  let importuj = $state(!!deck.importPlik);
  let zwinieteGrupy = $state(zwiniete());
  let czasomierz = 0;

  /** hosty z ~/.ssh/config na listach - domyślnie wyłączone (tam bywają wpisy np. dla gita) */
  let program = $state<UstawieniaProgramu | null>(null);

  onMount(() => {
    // zapisy sprzed RDP i grup nie mają tych pól - lista wyboru „Rodzaj” potrzebuje wartości
    api.polaczeniaSsh().then((l) => ((zapisane = l.zapisane.map((p) => ({ ...p, rodzaj: rodzaj(p), grupa: p.grupa ?? "" }))), (zConfigu = l.z_configu))).catch(() => {});
    api.ustawieniaProgramu().then((u) => (program = u)).catch(() => {});
  });

  async function hostyConfigu() {
    if (!program) return;
    await api.zapiszUstawieniaProgramu({ ...program }).catch(() => {});
    zConfigu = (await api.polaczeniaSsh().catch(() => null))?.z_configu ?? [];
  }

  const doDodania = $derived(zConfigu.filter((h) => !zapisane.some((z) => z.host === h.polaczenie.host)));
  const galaz = $derived(drzewo(zapisane, (p) => (p.id === edytowane ? grupaPrzedEdycja : p.grupa)));

  function edytuj(p: Polaczenie) {
    grupaPrzedEdycja = p.grupa ?? "";
    edytowane = p.id;
  }
  // podpowiedzi bez niedokończonego wpisu edytowanego połączenia („S”, „Se”...)
  const grupy = $derived(wszystkieGrupy(zapisane.map((p) => (p.id === edytowane ? { grupa: grupaPrzedEdycja } : p))));

  function zapisz() {
    api.zapiszPolaczeniaSsh($state.snapshot(zapisane)).catch(() => {});
  }

  /** Sesje używające połączenia teraz - kolor znaczka i „2 sesje teraz”. */
  function sesje(id: string) {
    return deck.sesje.filter((s) => s.ssh?.polaczenie === id && !s.zakonczona);
  }

  function dodaj(z?: Polaczenie) {
    const p: Polaczenie = z ? { ...z, id: `p${Date.now().toString(36)}` } : { id: `p${Date.now().toString(36)}`, nazwa: "", host: "", port: "", uzytkownik: "", klucz: "", rodzaj: "ssh", grupa: "" };
    zapisane = [...zapisane, p];
    if (z) zapisz();
    else edytuj(p);
  }

  function zamknijEdycje(p: Polaczenie) {
    p.nazwa = p.nazwa.trim() || p.host.trim();
    p.grupa = grupaZCzesci(czesciGrupy(p.grupa));
    if (rodzaj(p) !== "ssh") p.klucz = "";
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

  function przelacz(sciezka: string) {
    const z = new Set(zwinieteGrupy);
    if (z.has(sciezka)) z.delete(sciezka);
    else z.add(sciezka);
    zwinieteGrupy = z;
    zapiszZwiniete(z);
  }

  function poImporcie(nowe: Polaczenie[]) {
    importuj = false;
    deck.importPlik = null;
    if (!nowe.length) return;
    zapisane = [...zapisane, ...nowe];
    zapisz();
  }
</script>

{#snippet wiersz(p: Polaczenie)}
  {@const uzywa = sesje(p.id)}
  {@const r = rodzaj(p)}
  <div class="wiersz" class:edytowany={edytowane === p.id}>
    <span class="znak" style:background={uzywa[0]?.kolor ?? "#59616b"}></span>
    <span class="typ {r}">{r.toUpperCase()}</span>
    <span class="nazwa" title={p.nazwa}>{p.nazwa || t("Nowe połączenie")}</span>
    <span class="adres">{p.host ? adresPolaczenia(p) : ""}{p.klucz ? `  ·  ${t("klucz")} ${p.klucz.split(/[\\/]/).pop()}` : ""}</span>
    {#if r === "ssh"}
      <span class="uzycie" class:teraz={uzywa.length}>{uzywa.length ? t("sesje teraz: {n}", { n: uzywa.length }) : t("nieużywane")}</span>
    {:else}
      <button type="button" class="polacz" title={t("Otwórz w programie pulpitu zdalnego (KRDC, Remmina, FreeRDP; Windows: mstsc; macOS: Windows App / Udostępnianie ekranu)")} onclick={() => polaczPulpit(p)}>{t("Połącz")}</button>
    {/if}
    <button type="button" class="drugi" onclick={() => (edytowane === p.id ? zamknijEdycje(p) : edytuj(p))}>{t("Edytuj")}</button>
    <button type="button" class="usun" class:pewne={usuwane === p.id} onclick={() => usun(p.id)}>{usuwane === p.id ? t("Na pewno?") : t("Usuń")}</button>
  </div>
  {#if edytowane === p.id}
    <form class="edycja" onsubmit={(e) => (e.preventDefault(), zamknijEdycje(p))}>
      <label><span>{t("Rodzaj")}</span>
        <select bind:value={p.rodzaj}>
          <option value="ssh">SSH</option>
          <option value="rdp">RDP</option>
          <option value="vnc">VNC</option>
        </select>
      </label>
      <label><span>{t("Nazwa")}</span><input bind:value={p.nazwa} spellcheck="false" placeholder={p.host} /></label>
      <!-- svelte-ignore a11y_autofocus -->
      <label><span>{t("Host lub IP")}</span><input bind:value={p.host} spellcheck="false" placeholder="192.168.1.20" autofocus={!p.host} /></label>
      <label><span>{t("Port")}</span><input bind:value={p.port} spellcheck="false" placeholder={DOMYSLNY_PORT[rodzaj(p)]} /></label>
      <label><span>{t("Użytkownik")}</span><input bind:value={p.uzytkownik} spellcheck="false" /></label>
      {#if rodzaj(p) === "ssh"}
        <label><span>{t("Klucz (opcjonalnie)")}</span><input bind:value={p.klucz} spellcheck="false" placeholder="~/.ssh/id_ed25519" /></label>
      {/if}
      <label class="grupa-pole"><span>{t("Grupa (podgrupa po „\\”)")}</span><input bind:value={p.grupa} list="grupy-polaczen" spellcheck="false" placeholder={t("bez grupy")} /></label>
      <button type="submit" class="glowny">{t("Zapisz")}</button>
    </form>
  {/if}
{/snippet}

{#snippet grupa(g: Galaz<Polaczenie>)}
  {#each g.elementy as p (p.id)}{@render wiersz(p)}{/each}
  {#each g.galezie as podgrupa (podgrupa.sciezka)}
    {@const zwinieta = zwinieteGrupy.has(podgrupa.sciezka)}
    <button type="button" class="naglowek-grupy" class:zwinieta onclick={() => przelacz(podgrupa.sciezka)} aria-expanded={!zwinieta}>
      <span class="strzalka">{zwinieta ? "▸" : "▾"}</span>{podgrupa.nazwa}<span class="ile">· {podgrupa.ile}</span>
    </button>
    {#if !zwinieta}
      <div class="wcieta">{@render grupa(podgrupa)}</div>
    {/if}
  {/each}
{/snippet}

<div class="tresc">
  <div class="gora">
    <div>
      <h3>{t("Połączenia")}</h3>
      <p>{t("SSH otwierasz w panelu („Nowa sesja”, agent „SSH”); RDP i VNC - w programie pulpitu zdalnego (KRDC / Remmina, na Windowsie mstsc, na Macu Windows App / Udostępnianie ekranu).")}</p>
    </div>
    <button type="button" class="drugi wysoki" title={t("Eksport CSV z Remote Desktop Managera - grupy przechodzą jak katalogi, hasła nie")} onclick={() => (importuj = true)}>{t("Importuj z CSV…")}</button>
    <button type="button" class="glowny" onclick={() => dodaj()}>{t("+ Dodaj połączenie")}</button>
  </div>
  <div class="klodka">
    <svg viewBox="0 0 24 24" width="15" height="15" aria-hidden="true"><rect x="5" y="11" width="14" height="10" rx="2" /><path d="M8 11V8a4 4 0 0 1 8 0v3" /></svg>
    {t("Hasła SwarmDeck nie zapisuje. Logowanie kluczem albo przez agenta SSH działa samo; o hasło zapyta serwer (SSH w terminalu panelu - sesja pokaże się jako „czeka”) albo program pulpitu zdalnego.")}
  </div>

  <datalist id="grupy-polaczen">
    {#each grupy as g (g)}<option value={g}></option>{/each}
  </datalist>

  <div class="lista">
    {#if zapisane.length}
      {@render grupa(galaz)}
    {:else}
      <p class="szary">{t("Brak zapisanych połączeń.")}</p>
    {/if}
  </div>

  {#if doDodania.length}
    <div class="naglowek-configu">{t("Z PLIKU ~/.ssh/config")}</div>
    <div class="lista">
      {#each doDodania as h (h.polaczenie.id)}
        <div class="wiersz config">
          <span class="typ ssh">SSH</span>
          <span class="nazwa">{h.polaczenie.nazwa}</span>
          <span class="adres">{adresPolaczenia({ ...h.polaczenie, host: h.adres })}{h.polaczenie.klucz ? `  ·  ${t("klucz")} ${h.polaczenie.klucz.split(/[\\/]/).pop()}` : ""}</span>
          <span class="uwaga">{t("widać w „Nowej sesji” - ustawienia z ~/.ssh/config")}</span>
          <button type="button" class="drugi" onclick={() => dodaj(h.polaczenie)}>{t("Dodaj do listy")}</button>
        </div>
      {/each}
    </div>
  {/if}

  {#if program}
    <label class="opcja">
      <input type="checkbox" bind:checked={program.hosty_ssh_config} onchange={hostyConfigu} />
      {t("Pokazuj też hosty z ~/.ssh/config (w Nowej sesji i liście „Połączenia”)")}
    </label>
  {/if}
</div>

{#if importuj}
  <ImportPolaczen istniejace={zapisane} plik={deck.importPlik} gotowe={poImporcie} />
{/if}

<style>
  .tresc { flex: 1; min-width: 0; max-width: 980px; padding: 24px 28px; display: flex; flex-direction: column; gap: 12px; overflow: auto; }
  .gora { display: flex; align-items: flex-end; gap: 8px; }
  .gora > div { flex: 1; }
  h3 { margin: 0; font-size: 22px; }
  p { margin: 4px 0 0; color: var(--tekst-2); }
  .szary { color: var(--szary); font-size: 12px; }
  .klodka { display: flex; align-items: center; gap: 8px; padding: 9px 12px; border-radius: 8px; border: 1px solid #8a6a33; background: #2a2620; color: #f0d29a; font-size: 12px; }
  .klodka svg { flex: none; fill: none; stroke: var(--bursztyn); stroke-width: 2; }
  .lista { display: flex; flex-direction: column; gap: 6px; }
  .wcieta { display: flex; flex-direction: column; gap: 6px; margin-left: 18px; }
  .naglowek-grupy { all: unset; cursor: pointer; display: flex; align-items: center; gap: 6px; padding: 6px 4px 2px; color: #c9cfd6; font-weight: 600; font-size: 12.5px; }
  .naglowek-grupy.zwinieta { color: var(--szary); }
  .naglowek-grupy:hover { color: var(--tekst); }
  .strzalka { width: 10px; color: var(--szary); font-size: 10px; }
  .ile { color: var(--szary); font-weight: 400; font-size: 11.5px; }
  .wiersz { display: flex; align-items: center; gap: 12px; padding: 8px 12px; border-radius: 9px; background: var(--karta); border: 1px solid var(--ramka); }
  .wiersz.edytowany { border-color: var(--akcent); }
  .wiersz.config { background: #22262b; border-style: dashed; border-color: var(--ramka-jasna); }
  .znak { width: 4px; height: 22px; border-radius: 2px; flex: none; }
  .typ { width: 32px; flex: none; text-align: center; font-size: 10px; font-weight: 700; letter-spacing: 0.04em; padding: 2px 0; border-radius: 4px; }
  .typ.ssh { background: #1d3a4f; color: #7cc8f0; }
  .typ.rdp { background: #2d2540; color: #b9a2f0; }
  .typ.vnc { background: #213530; color: #7fd6b4; }
  .nazwa { width: 180px; flex: none; font-weight: 600; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .config .nazwa { font-weight: 400; color: #c9cfd6; }
  .adres { flex: 1; min-width: 0; color: #a3abb5; font-family: var(--mono); font-size: 12px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .config .adres { color: var(--szary); }
  .uzycie { width: 110px; flex: none; color: var(--szary); font-size: 11.5px; text-align: right; }
  .uzycie.teraz { color: var(--zielony); }
  .uwaga { color: #6b737d; font-size: 11.5px; }
  .opcja { display: flex; align-items: center; gap: 8px; margin-top: 6px; color: var(--szary); font-size: 12px; cursor: pointer; }
  .opcja input { width: auto; height: auto; accent-color: var(--akcent); }
  .naglowek-configu { margin-top: 10px; color: var(--szary); font-size: 11px; font-weight: 600; letter-spacing: 0.04em; }
  .edycja { margin: -2px 0 4px 14px; padding: 12px; border-radius: 9px; border: 1px solid var(--akcent); background: #1f2830; display: flex; flex-wrap: wrap; gap: 10px; align-items: flex-end; }
  .edycja label { display: flex; flex-direction: column; gap: 5px; min-width: 0; flex: 1 1 140px; }
  .edycja label:first-child { flex: 0 0 80px; }
  .edycja label.grupa-pole { flex: 2 1 220px; }
  .edycja label > span { color: var(--szary); font-size: 11.5px; }
  input, select { height: 30px; padding: 0 8px; border-radius: 6px; border: 1px solid var(--ramka-jasna); background-color: #15181b; color: var(--tekst); font-family: var(--mono); font-size: 12px; outline: none; min-width: 0; }
  input:focus, select:focus { border-color: var(--akcent); }
  button { height: 28px; padding: 0 12px; border-radius: 6px; font-size: 12px; cursor: pointer; flex: none; }
  .drugi { border: 1px solid var(--ramka-jasna); background: #2c3138; }
  .drugi.wysoki { height: 32px; padding: 0 14px; border-radius: 7px; font-size: 12.5px; }
  .polacz { width: 110px; border: 1px solid #2f5a40; background: #1b2b22; color: var(--zielony); }
  .polacz:hover { background: #21372a; }
  .glowny { border: none; background: var(--akcent); color: #0b1a24; font-weight: 700; height: 32px; padding: 0 14px; border-radius: 7px; font-size: 12.5px; }
  .edycja .glowny { height: 30px; }
  .usun { color: #f47c84; border: 1px solid #6b3a3f; background: transparent; }
  .usun.pewne { background: #3a1d21; }
</style>
