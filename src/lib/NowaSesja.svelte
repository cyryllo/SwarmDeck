<script lang="ts">
  import { onMount, untrack } from "svelte";
  import { open } from "@tauri-apps/plugin-dialog";
  import { api, type HostConfigu, type Polaczenie, type ProfilAgenta, type Zrodlo } from "./api";
  import { adresPolaczenia, deck, KOLORY_SESJI } from "./deck.svelte";
  import { t } from "./i18n.svelte";
  import { czesciGrupy, nazwaGrupy, rodzaj as rodzajPolaczenia } from "./polaczenia";

  let { profile, katalogDomowy }: { profile: ProfilAgenta[]; katalogDomowy: string } = $props();

  // Wartości startowe formularza - świadomie tylko raz, przy otwarciu okna.
  let profil = $state(untrack(() => (deck.profilNowej && profile.some((p) => p.id === deck.profilNowej) ? deck.profilNowej : null) ?? profile.find((p) => p.dostepny)?.id ?? profile[0]?.id ?? ""));
  deck.profilNowej = null;
  // połączenie wybrane w Ctrl+Shift+K („nowa sesja w panelu”)
  const polaczenieStartowe = untrack(() => deck.polaczenieNowej);
  deck.polaczenieNowej = null;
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

  // SSH: połączenie z listy (zapisane + hosty z ~/.ssh/config), co uruchomić na serwerze i gdzie. Haseł nie zapisujemy.
  let zapisane = $state<Polaczenie[]>([]);
  let zConfigu = $state<HostConfigu[]>([]);
  let polaczenie = $state("");
  let dodawanie = $state(false);
  let polaczeniaWczytane = $state(false);
  let nowe = $state<Polaczenie>({ id: "", nazwa: "", host: "", port: "22", uzytkownik: "", klucz: "" });
  /** "" = zwykła powłoka, "agent:<id>" = agent na serwerze, "wlasne" = własne polecenie. */
  let poPolaczeniu = $state("");
  let polecenieZdalne = $state("");
  let katalogZdalny = $state("");

  const wybrany = $derived(profile.find((p) => p.id === profil));
  const ssh = $derived(profil === "ssh");
  const wszystkiePolaczenia = $derived([
    // RDP / VNC nie otwierają się w panelu - tylko SSH
    ...zapisane.filter((p) => rodzajPolaczenia(p) === "ssh").map((p) => ({ p, adres: adresPolaczenia(p), configu: false })),
    // host z configu już dodany do listy (ten sam alias) - nie dublujemy
    ...zConfigu.filter((h) => !zapisane.some((z) => z.host === h.polaczenie.host)).map((h) => ({ p: h.polaczenie, adres: adresPolaczenia({ ...h.polaczenie, host: h.adres }), configu: true })),
  ]);
  const wybranePolaczenie = $derived(wszystkiePolaczenia.find((x) => x.p.id === polaczenie));
  /** Lista wyboru: bez grupy na górze, potem grupy alfabetycznie („Serwery Linux › Testowe”). */
  const bezGrupy = $derived(wszystkiePolaczenia.filter((x) => !czesciGrupy(x.p.grupa).length));
  const wGrupach = $derived.by(() => {
    const m = new Map<string, typeof wszystkiePolaczenia>();
    for (const x of wszystkiePolaczenia) {
      const g = nazwaGrupy(x.p.grupa);
      if (g) m.set(g, [...(m.get(g) ?? []), x]);
    }
    return [...m.entries()].sort(([a], [b]) => a.localeCompare(b));
  });
  // agenci, których można uruchomić na serwerze (konsolowi; czat SwarmDecka działa tylko lokalnie)
  const agenciZdalni = $derived(profile.filter((p) => !p.czat && !["powloka", "ssh", "udawany"].includes(p.id)));
  const agentZdalny = $derived(poPolaczeniu.startsWith("agent:") ? poPolaczeniu.slice(6) : null);
  const rodzaj = $derived(wybrany?.czat ?? null);
  const znaneAdresy = $derived(zrodla.filter((z) => z.rodzaj === rodzaj));
  const domyslnaNazwa = $derived(
    ssh
      ? [wybranePolaczenie?.p.nazwa ?? "SSH", agentZdalny && t(profile.find((p) => p.id === agentZdalny)?.nazwa ?? "").split(" ")[0]].filter(Boolean).join(" · ")
      : rodzaj
      ? `${model || t("model")} · ${rodzaj === "litellm" ? "LiteLLM" : "Ollama"}`
      : katalog.trim()
        ? `${katalog.replace(/[\\/]+$/, "").split(/[\\/]/).pop()} · ${t(wybrany?.nazwa ?? "").split(" ")[0]}`
        : t(wybrany?.nazwa ?? ""),
  );
  // Czat bez plików i terminala nie potrzebuje projektu - bez wybranego katalogu startuje w katalogu domowym.
  const katalogPotrzebny = $derived(!rodzaj || dostep.pliki || dostep.terminal);
  // Widok sesji: terminal albo panel okienkowy (ACP) - dla agentów, które go mają; ostatni wybór zapamiętany.
  // domyślnie okno (decyzja użytkownika) - chyba że ostatnio wybrano terminal albo agent nie ma nakładki okienkowej
  let wybranyWidok = $state<boolean | null>(null);
  const okno = $derived(wybranyWidok ?? (localStorage.getItem("widokNowej") !== "terminal" && !!wybrany?.okno_dostepne));
  const maOkno = $derived(!!wybrany?.acp);
  const wOknie = $derived(maOkno && okno);
  const nakladka = $derived(wybrany?.acp?.nakladka ? deck.agenci.find((a) => a.id === wybrany?.acp?.nakladka) : undefined);

  const mozna = $derived(
    !!wybrany?.dostepny &&
      (!wOknie || !!wybrany?.okno_dostepne) &&
      (ssh ? !!wybranePolaczenie && !dodawanie && (poPolaczeniu !== "wlasne" || !!polecenieZdalne.trim()) : (!!katalog.trim() || !katalogPotrzebny) && (!rodzaj || (!!adres.trim() && !!model))),
  );

  onMount(async () => {
    api.ostatnieKatalogi().then((k) => (ostatnie = k)).catch(() => {});
    api.piaskownica().then((p) => (bezPiaskownicy = p)).catch(() => {});
    api.polaczeniaSsh().then((l) => {
      zapisane = l.zapisane;
      zConfigu = l.z_configu;
      polaczenie = (wszystkiePolaczenia.some((x) => x.p.id === polaczenieStartowe) ? polaczenieStartowe : null) ?? bezGrupy[0]?.p.id ?? wszystkiePolaczenia[0]?.p.id ?? "";
      polaczeniaWczytane = true;
    }).catch(() => {});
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

  // bez żadnego połączenia od razu formularz dodawania
  $effect(() => {
    if (ssh && polaczeniaWczytane && !wszystkiePolaczenia.length) untrack(() => (dodawanie = true));
  });

  async function zapiszPolaczenie() {
    if (!nowe.host.trim()) return;
    const p: Polaczenie = { ...nowe, id: `p${Date.now().toString(36)}`, nazwa: nowe.nazwa.trim() || nowe.host.trim(), host: nowe.host.trim(), port: nowe.port.trim(), uzytkownik: nowe.uzytkownik.trim(), klucz: nowe.klucz.trim() };
    zapisane = [...zapisane, p];
    await api.zapiszPolaczeniaSsh($state.snapshot(zapisane)).catch(() => {});
    polaczenie = p.id;
    dodawanie = false;
    nowe = { id: "", nazwa: "", host: "", port: "22", uzytkownik: "", klucz: "" };
  }

  async function wybierzKatalog() {
    const k = await open({ directory: true, title: t("Katalog projektu"), defaultPath: katalog.trim() || ostatnie[0] || katalogDomowy });
    if (typeof k === "string") katalog = k;
  }

  const nazwaKatalogu = $derived(katalog.trim().replace(/[\\/]+$/, "").split(/[\\/]/).pop() || "");
  /** Nazwa nowego zestawu: katalog projektu albo (SSH) nazwa połączenia. */
  const nazwaNowego = $derived(ssh ? (wybranePolaczenie?.p.nazwa ?? "") : nazwaKatalogu);

  function krotko(k: string) {
    return k.replace(/^\/home\/[^/]+/, "~");
  }

  function uruchom(e: SubmitEvent) {
    e.preventDefault();
    if (!mozna) return;
    deck.oknoNowej = false;
    if (maOkno) localStorage.setItem("widokNowej", okno ? "okno" : "terminal");
    deck.nowa({
      okno: wOknie,
      nazwaAuto: !nazwa.trim(),
      nazwa: nazwa.trim() || domyslnaNazwa,
      profil,
      katalog: katalog.trim() || katalogDomowy,
      kolor,
      zestaw: zestaw === "+" ? `+${(ssh ? wybranePolaczenie?.p.nazwa : nazwaKatalogu) || t("Nowy zestaw")}` : zestaw,
      czat: rodzaj ? { adres: adres.trim(), klucz: rodzaj === "litellm" ? klucz.trim() : "", model } : undefined,
      dostep: rodzaj ? { ...dostep, terminal: dostep.terminal && !bezPiaskownicy } : undefined,
      ssh: ssh && wybranePolaczenie
        ? { polaczenie: wybranePolaczenie.p.id, katalog: katalogZdalny.trim(), agent: agentZdalny, polecenie: poPolaczeniu === "wlasne" ? polecenieZdalne.trim() : "", adres: wybranePolaczenie.adres }
        : undefined,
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
      <select bind:value={profil} onchange={() => ((wybranyWidok = null), rodzaj && wypelnijZeZrodla())}>
        <!-- dostępni na górze, niezainstalowani osobno pod spodem (wyszarzeni) -->
        {#each profile.filter((p) => p.dostepny) as p (p.id)}
          <option value={p.id}>{t(p.nazwa)}</option>
        {/each}
        {#if profile.some((p) => !p.dostepny)}
          <optgroup label={t("Niezainstalowane")}>
            {#each profile.filter((p) => !p.dostepny) as p (p.id)}
              <option value={p.id} disabled>{t(p.nazwa)}</option>
            {/each}
          </optgroup>
        {/if}
      </select>
    </label>
    {#if profile.some((p) => !p.dostepny)}
      <button type="button" class="link-agenci" onclick={() => ((deck.oknoNowej = false), deck.pokazUstawienia("agenci"))}>{t("Brakuje agenta? Zainstaluj go w „Agentach” →")}</button>
    {/if}
    {#if maOkno}
      <div class="pole">
        <span>{t("Widok")}</span>
        <div class="przelaczniki">
          <button type="button" class="widok" class:wybrany={!okno} onclick={() => (wybranyWidok = false)} title={t("Agent w zwykłym terminalu - wszystko jak w konsoli")}>
            <svg viewBox="0 0 24 24" width="13" height="13" aria-hidden="true"><path d="M4 5h16v14H4zM8 10l3 2-3 2M13 15h3" /></svg>{t("Terminal")}
          </button>
          <button type="button" class="widok" class:wybrany={okno} onclick={() => (wybranyWidok = true)} title={t("Rozmowa w oknie: dymki, kroki agenta, zmiany plików, zgody przyciskiem (ACP)")}>
            <svg viewBox="0 0 24 24" width="13" height="13" aria-hidden="true"><path d="M3 5h18v14H3zM3 9h18" /></svg>{t("Okno")}
          </button>
        </div>
        {#if wOknie && !wybrany?.okno_dostepne}
          <button type="button" class="link-agenci" onclick={() => ((deck.oknoNowej = false), deck.pokazUstawienia("agenci"))}>
            {nakladka ? t("Do okna potrzebna jest nakładka „{nazwa}” - zainstaluj ją w „Agentach” →", { nazwa: t(nakladka.nazwa) }) : t("Ten agent nie jest gotowy do pracy w oknie.")}
          </button>
        {/if}
      </div>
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

    {#if ssh}
      <div class="pole">
        <span>{t("Połączenie")}</span>
        <div class="rzad">
          <select class="rosnie" bind:value={polaczenie} disabled={!wszystkiePolaczenia.length}>
            {#each bezGrupy as x (x.p.id)}
              <option value={x.p.id}>{x.p.nazwa}{x.configu ? t("  (z ~/.ssh/config)") : ""}</option>
            {/each}
            {#each wGrupach as [g, lista] (g)}
              <optgroup label={g}>
                {#each lista as x (x.p.id)}<option value={x.p.id}>{x.p.nazwa}</option>{/each}
              </optgroup>
            {/each}
          </select>
          <button type="button" class="drugi wybierz" title={t("Dodaj nowe połączenie")} onclick={() => (dodawanie = !dodawanie)}>{t("+ Dodaj")}</button>
        </div>
        {#if wybranePolaczenie && !dodawanie}
          <span class="adres-ssh">{wybranePolaczenie.adres}{wybranePolaczenie.p.klucz ? `  ·  ${t("klucz")} ${wybranePolaczenie.p.klucz.split(/[\\/]/).pop()}` : ""}</span>
        {/if}
        {#if dodawanie}
          <div class="dodawanie">
            <div class="siatka2">
              <label><span>{t("Nazwa")}</span><input bind:value={nowe.nazwa} spellcheck="false" placeholder={nowe.host || t("np. Serwer domowy")} /></label>
              <label><span>{t("Host lub IP")}</span><input bind:value={nowe.host} spellcheck="false" placeholder="192.168.1.20" /></label>
            </div>
            <div class="siatka3">
              <label><span>{t("Port")}</span><input bind:value={nowe.port} spellcheck="false" placeholder="22" /></label>
              <label><span>{t("Użytkownik")}</span><input bind:value={nowe.uzytkownik} spellcheck="false" /></label>
              <label><span>{t("Klucz (opcjonalnie)")}</span><input bind:value={nowe.klucz} spellcheck="false" placeholder="~/.ssh/id_ed25519" /></label>
            </div>
            <div class="klodka">
              <svg viewBox="0 0 24 24" width="15" height="15" aria-hidden="true"><rect x="5" y="11" width="14" height="10" rx="2" /><path d="M8 11V8a4 4 0 0 1 8 0v3" /></svg>
              {t("Hasła SwarmDeck nie zapisuje. Jeśli serwer o nie zapyta, wpiszesz je w terminalu (np. z Bitwardena).")}
            </div>
            <div class="przyciski-male">
              {#if wszystkiePolaczenia.length}<button type="button" class="drugi" onclick={() => (dodawanie = false)}>{t("Anuluj")}</button>{/if}
              <button type="button" class="glowny" disabled={!nowe.host.trim()} onclick={zapiszPolaczenie}>{t("Zapisz połączenie")}</button>
            </div>
          </div>
        {/if}
      </div>
      <div class="siatka2">
        <label>
          <span>{t("Po połączeniu")}</span>
          <select bind:value={poPolaczeniu}>
            <option value="">{t("Zwykła powłoka")}</option>
            {#each agenciZdalni as a (a.id)}<option value="agent:{a.id}">{t("Uruchom agenta: {agent}", { agent: t(a.nazwa) })}</option>{/each}
            <option value="wlasne">{t("Własne polecenie…")}</option>
          </select>
        </label>
        <label>
          <span>{t("Katalog na serwerze (opcjonalnie)")}</span>
          <input bind:value={katalogZdalny} spellcheck="false" placeholder={t("~/projekty/aplikacja")} />
        </label>
      </div>
      {#if poPolaczeniu === "wlasne"}
        <label>
          <span>{t("Polecenie na serwerze")}</span>
          <input bind:value={polecenieZdalne} spellcheck="false" placeholder="htop" />
        </label>
      {/if}
    {:else}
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
    {/if}
    <label>
      <span>{t("Nazwa")}</span>
      <input bind:value={nazwa} placeholder={domyslnaNazwa} spellcheck="false" />
    </label>
    <label>
      <span>{t("Zestaw (karta nad panelami)")}</span>
      <select bind:value={zestaw}>
        {#each deck.zestawy as z (z.id)}<option value={z.id}>{z.nazwa}</option>{/each}
        <option value="+">{t("+ Nowy zestaw")}{nazwaNowego ? ` „${nazwaNowego}”` : ""}</option>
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
      <button type="submit" class="glowny" disabled={!mozna}>{ssh ? t("Połącz") : t("Uruchom")}</button>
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
  .widok { display: flex; align-items: center; gap: 6px; height: 30px; padding: 0 12px; border-radius: 7px; border: 1px solid var(--ramka-jasna); background: #15181b; font-size: 12.5px; color: var(--tekst-2); cursor: pointer; }
  .widok.wybrany { border-color: var(--akcent); background: var(--akcent-tlo); color: var(--akcent-jasny); }
  .widok svg { fill: none; stroke: currentColor; stroke-width: 2; stroke-linecap: round; stroke-linejoin: round; }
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
  .adres-ssh { color: #a3abb5; font-family: var(--mono); font-size: 11.5px; }
  .dodawanie { border: 1px solid var(--akcent); border-radius: 9px; padding: 12px; display: flex; flex-direction: column; gap: 10px; background: #1f2830; }
  .siatka2 { display: grid; grid-template-columns: 1fr 1fr; gap: 10px; }
  .siatka3 { display: grid; grid-template-columns: 70px 1fr 1.3fr; gap: 10px; }
  .siatka2 > label, .siatka3 > label { min-width: 0; }
  .klodka { display: flex; align-items: center; gap: 8px; color: #f0d29a; font-size: 11.5px; line-height: 1.4; }
  .klodka svg { flex: none; fill: none; stroke: var(--bursztyn, #f0b453); stroke-width: 2; }
  .przyciski-male { display: flex; justify-content: flex-end; gap: 8px; }
  .przyciski-male button { height: 28px; padding: 0 12px; border-radius: 6px; font-size: 12px; cursor: pointer; }
  .przyciski { display: flex; justify-content: flex-end; gap: 8px; margin-top: 4px; }
  .przyciski button { height: 32px; padding: 0 14px; border-radius: 7px; font-size: 12.5px; cursor: pointer; }
  .drugi { border: 1px solid var(--ramka-jasna); background: #2c3138; }
  .glowny { border: none; background: var(--akcent); color: #0b1a24; font-weight: 700; }
  .glowny:disabled { opacity: 0.5; cursor: default; }
</style>
