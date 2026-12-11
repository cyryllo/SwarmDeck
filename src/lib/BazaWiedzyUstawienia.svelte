<script lang="ts">
  // Ustawienia → Baza wiedzy: gdzie jest baza (folder synchronizowany albo NAS), pliki przenoszone do bazy,
  // wspólne instrukcje agentów (WSPOLNE.md), projekty w bazie i konflikty. Zapis od razu przy zmianie.
  import { open } from "@tauri-apps/plugin-dialog";
  import { openPath } from "@tauri-apps/plugin-opener";
  import { onMount } from "svelte";
  import { api, type KonfliktWiedzy, type ProjektBazy, type UstawieniaBazy } from "./api";
  import { deck } from "./deck.svelte";
  import { t } from "./i18n.svelte";
  import { wiedza } from "./wiedza.svelte";

  let u = $state<UstawieniaBazy | null>(null);
  let projekty = $state<ProjektBazy[]>([]);
  let konflikty = $state<KonfliktWiedzy[]>([]);
  let uwagi = $state<string[]>([]);
  let blad = $state("");
  let nowyPlik = $state("");
  let synchronizuje = $state(false);

  const AGENCI = [
    { k: "claude", nazwa: "Claude Code", plik: "~/.claude/CLAUDE.md" },
    { k: "codex", nazwa: "Codex", plik: "~/.codex/AGENTS.md" },
    { k: "gemini", nazwa: "Gemini", plik: "~/.gemini/GEMINI.md" },
  ];

  const baza = $derived(wiedza.ustawienia?.baza ?? null);
  const sync = $derived(wiedza.synchronizacja);

  async function wczytajListy() {
    const katalogi = deck.sesje.filter((s) => !s.ssh).map((s) => s.katalog);
    [projekty, konflikty] = await Promise.all([api.wiedzaProjekty(katalogi).catch(() => []), api.wiedzaKonflikty().catch(() => [])]);
  }

  onMount(() => {
    wiedza.wczytaj().then(() => {
      u = wiedza.ustawienia ? { ...wiedza.ustawienia.ustawienia } : null;
      wczytajListy();
    });
  });

  async function zapisz() {
    if (!u) return;
    blad = "";
    try {
      uwagi = await api.wiedzaZapisz($state.snapshot(u));
    } catch (e) {
      blad = String(e);
    }
    await wiedza.wczytaj();
    wczytajListy();
    wiedza.odswiezWszystkie(deck.sesje.filter((s) => !s.ssh).map((s) => s.katalog));
  }

  async function wybierzFolder() {
    if (!u) return;
    const k = await open({ directory: true, title: t("Folder bazy wiedzy"), defaultPath: u.folder || undefined });
    if (typeof k === "string") {
      u.folder = k;
      zapisz();
    }
  }

  function dodajPlik() {
    const n = nowyPlik.trim().replace(/^\/+/, "");
    nowyPlik = "";
    if (!u || !n || n.includes("..") || u.pliki.includes(n)) return;
    u.pliki.push(n);
    zapisz();
  }

  function usunPlik(p: string) {
    if (!u) return;
    u.pliki = u.pliki.filter((x) => x !== p);
    zapisz();
  }

  function przelaczWspolne(k: string, wl: boolean) {
    if (!u) return;
    u.wspolne = wl ? [...u.wspolne, k] : u.wspolne.filter((x) => x !== k);
    zapisz();
  }

  async function synchronizujTeraz() {
    synchronizuje = true;
    wiedza.synchronizacja = await api.wiedzaSynchronizuj().catch(() => wiedza.synchronizacja);
    synchronizuje = false;
    wczytajListy();
  }

  function czas(s: number) {
    if (!s) return t("jeszcze nie");
    const d = new Date(s * 1000);
    const dzis = new Date().toDateString() === d.toDateString();
    return dzis ? t("dziś {godzina}", { godzina: d.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" }) }) : d.toLocaleString([], { dateStyle: "short", timeStyle: "short" });
  }

  function porownaj(k: KonfliktWiedzy) {
    wiedza.pytania.push({ rodzaj: "konflikt", kopia: k.kopia, oryginal: k.oryginal, nazwa: k.nazwa });
  }

  // po rozstrzygnięciu konfliktu (okno porównania) - odświeżamy listę
  $effect(() => {
    if (wiedza.pytania.length === 0 && u) wczytajListy();
  });

  const krotko = (k: string) => {
    const dom = wiedza.ustawienia?.dom;
    return dom && k.startsWith(dom + "/") ? "~" + k.slice(dom.length) : k;
  };
  const sciezka = (n: string) => (baza ? `${baza}/${n}` : "");
</script>

<div class="tresc">
  <h3>{t("Baza wiedzy")}</h3>
  <p class="szary">{t("Pliki wiedzy projektów, których nie ma w gicie (instrukcje agentów, notatki, TODO, pamięć Claude), leżą w jednym folderze, a w projekcie zostają dowiązania. Folder w Nextcloudzie albo na NAS-ie = ta sama wiedza na każdym komputerze. Projekt rozpoznawany po adresie repozytorium.")}</p>

  {#if !wiedza.dostepna}
    <p class="uwaga">{t("Baza wiedzy działa tylko na Linuksie.")}</p>
  {:else if u}
    <span class="etykieta">{t("Gdzie jest baza")}</span>
    <div class="przelacznik">
      <button type="button" class:wybrany={u.tryb === "folder"} onclick={() => u && ((u.tryb = "folder"), zapisz())}>{t("Folder synchronizowany")} <small>(Nextcloud, Syncthing)</small></button>
      <button type="button" class:wybrany={u.tryb === "nas"} onclick={() => u && ((u.tryb = "nas"), zapisz())}>{t("Zasób na NAS-ie")} <small>(SMB / NFS)</small></button>
    </div>
    <p class="maly">
      {u.tryb === "folder"
        ? t("Pliki są w folderze, który synchronizuje inny program (klient Nextclouda, Syncthing); w projektach dowiązania do nich.")
        : t("SwarmDeck trzyma lokalną kopię i sam synchronizuje ją z NAS-em (przy starcie, co 5 min i po turze agenta) - agenci mają wiedzę także bez dostępu do NAS-a.")}
    </p>

    <span class="etykieta">{u.tryb === "nas" ? t("Folder na NAS-ie (zamontowany)") : t("Folder bazy")}</span>
    <div class="rzad">
      <input class="pole szerokie" bind:value={u.folder} spellcheck="false" placeholder={u.tryb === "nas" ? "/mnt/nas/BazaWiedzy" : "~/Nextcloud/BazaWiedzy"} onchange={zapisz} />
      <button type="button" class="drugi" onclick={wybierzFolder}>{t("Wybierz…")}</button>
      {#if baza && u.tryb === "folder"}<span class="ok">✔ {t("projektów: {n}", { n: projekty.length })}</span>{/if}
    </div>
    {#if u.tryb === "nas" && baza}
      <span class="etykieta">{t("Lokalna kopia")}</span>
      <div class="pole szerokie tylko">{baza}</div>
      <div class="ramka">
        <div class="rzad">
          {#if sync?.dostepny}
            <span class="kropka" style:background="var(--zielony)"></span><b>{t("NAS dostępny")}</b>
            <span class="szary">{t("ostatnia synchronizacja: {czas}", { czas: czas(sync.czas) })}{sync.wyslane || sync.pobrane ? ` · ↑${sync.wyslane} ↓${sync.pobrane}` : ""}</span>
          {:else if sync}
            <span class="kropka" style:background="var(--bursztyn)"></span><b>{t("NAS niedostępny")}</b>
            <span class="szary">{t("pracujesz na lokalnej kopii · ostatnia synchronizacja: {czas}", { czas: czas(sync.czas) })}</span>
          {:else}
            <span class="szary">{t("Jeszcze nie synchronizowano.")}</span>
          {/if}
          <span class="odstep"></span>
          <button type="button" class="drugi" disabled={synchronizuje} onclick={synchronizujTeraz}>{synchronizuje ? t("Synchronizuję…") : t("Synchronizuj teraz")}</button>
        </div>
        {#if sync && !sync.dostepny && sync.oczekujace.length}
          <p class="maly">{t("Zmienione od tamtej pory (wyślę, gdy NAS wróci): {pliki}", { pliki: sync.oczekujace.slice(0, 6).join(", ") + (sync.oczekujace.length > 6 ? "…" : "") })}</p>
        {/if}
        {#if sync?.blad}<p class="maly blad">{sync.blad}</p>{/if}
      </div>
    {/if}

    <span class="etykieta">{t("Pliki przenoszone do bazy")} <span class="szary">({t("gdy są w projekcie")})</span></span>
    <div class="chipy">
      {#each u.pliki as p (p)}
        <span class="chip on">{p}<button type="button" aria-label={t("Usuń")} onclick={() => usunPlik(p)}>×</button></span>
      {/each}
      <button type="button" class="chip" class:on={u.pamiec} onclick={() => u && ((u.pamiec = !u.pamiec), zapisz())} title={t("Pamięć Claude Code tego projektu (~/.claude/projects/…/memory)")}>
        {u.pamiec ? "✓ " : ""}{t("Pamięć Claude")}
      </button>
      <input class="chip nowy" bind:value={nowyPlik} placeholder={t("+ dodaj plik")} spellcheck="false" onkeydown={(e) => e.key === "Enter" && dodajPlik()} onblur={dodajPlik} />
    </div>
    <p class="maly">{t("Nigdy: klucze, .env, .claude/settings.local.json (zależne od komputera). Pliki śledzone przez gita zostają w repozytorium.")}</p>

    <h4>{t("Wspólne instrukcje (WSPOLNE.md)")}</h4>
    <p class="maly">{t("Globalne instrukcje zaznaczonych agentów stają się dowiązaniem do WSPOLNE.md w bazie - te same zasady na każdym komputerze. Obecna treść nie ginie: trafia do WSPOLNE.md.")}</p>
    {#each AGENCI as a (a.k)}
      <label class="zaznacz">
        <input type="checkbox" checked={u.wspolne.includes(a.k)} disabled={!baza} onchange={(e) => przelaczWspolne(a.k, e.currentTarget.checked)} />
        {a.nazwa} <code>{a.plik}</code>
        {#if wiedza.ustawienia?.wspolne_polaczone.includes(a.k)}<span class="fiolet">→ WSPOLNE.md</span>{/if}
      </label>
    {/each}
    {#if baza}
      <div class="rzad">
        <button type="button" class="drugi" onclick={() => ((deck.widok = "panele"), deck.otworzPlik(sciezka("WSPOLNE.md")))}>{t("Edytuj WSPOLNE.md")}</button>
        <button type="button" class="drugi" onclick={() => ((deck.widok = "panele"), deck.otworzPlik(sciezka("INDEX.md")))}>{t("Otwórz INDEX.md")}</button>
        <button type="button" class="drugi" onclick={() => baza && openPath(baza).catch(() => {})}>{t("Otwórz folder")}</button>
      </div>
    {/if}
    {#each uwagi as w (w)}<p class="maly fiolet">{w}</p>{/each}
    {#if blad}<p class="maly blad">{blad}</p>{/if}

    {#if baza}
      <h4>{t("Projekty w bazie")}</h4>
      {#if projekty.length}
        <table>
          <thead><tr><th>{t("Projekt")}</th><th>{t("Repozytorium")}</th><th>{t("Pliki")}</th><th>{t("Na tym komputerze")}</th><th></th></tr></thead>
          <tbody>
            {#each projekty as p (p.nazwa)}
              <tr>
                <td><b>{p.nazwa}</b></td>
                <td><code>{p.repo || "-"}</code></td>
                <td>{p.pliki}</td>
                {#if !p.lokalnie}
                  <td class="szary">{t("brak projektu na tym komputerze")}</td><td></td>
                {:else if p.polaczone >= p.pliki}
                  <td class="ok" title={p.lokalnie}>✔ {t("połączony")} · {krotko(p.lokalnie)}</td><td></td>
                {:else}
                  <td class="uwaga" title={p.lokalnie}>● {t("połączony {n} z {z}", { n: p.polaczone, z: p.pliki })}</td>
                  <td><button type="button" class="drugi maly-przycisk" onclick={() => (wiedza.oknoPolaczenia = p.lokalnie)}>{t("Połącz…")}</button></td>
                {/if}
              </tr>
            {/each}
          </tbody>
        </table>
      {:else}
        <p class="maly">{t("Jeszcze pusto. Projekt dodasz prawym klikiem na sesji → „Połącz z bazą wiedzy…”.")}</p>
      {/if}
      {#each konflikty as k (k.kopia)}
        <div class="konflikt">
          <span>⚠</span>
          <span><b>{t("Konflikt:")}</b> <code>{k.nazwa}</code> - {t("dwa komputery zmieniły plik naraz.")}</span>
          <button type="button" class="drugi maly-przycisk" onclick={() => porownaj(k)}>{t("Porównaj…")}</button>
        </div>
      {/each}
    {/if}
  {/if}
</div>

<style>
  .tresc { flex: 1; min-width: 0; max-width: 900px; padding: 24px 28px; display: flex; flex-direction: column; gap: 8px; overflow: auto; }
  h3 { margin: 0 0 4px; font-size: 22px; }
  h4 { margin: 16px 0 0; font-size: 13.5px; }
  p { margin: 0; line-height: 1.5; }
  .szary { color: var(--szary); font-size: 12px; }
  .maly { color: var(--szary); font-size: 12px; max-width: 760px; }
  .uwaga { color: var(--bursztyn); }
  .ok { color: var(--zielony); font-size: 12px; }
  .blad { color: #f47c84; white-space: pre-wrap; }
  .fiolet { color: #b49cf0; font-size: 12px; }
  .etykieta { color: var(--szary); font-size: 11.5px; margin-top: 10px; }
  .przelacznik { display: flex; width: fit-content; padding: 3px; border-radius: 8px; border: 1px solid var(--ramka); background: #15181b; }
  .przelacznik button { height: 28px; padding: 0 12px; border: none; border-radius: 5px; background: transparent; color: var(--tekst-2); font-size: 12.5px; cursor: pointer; }
  .przelacznik button.wybrany { background: var(--akcent-tlo); color: var(--akcent-jasny); }
  .przelacznik small { color: var(--szary); font-size: 11px; }
  .rzad { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }
  .odstep { flex: 1; }
  .pole { height: 32px; padding: 0 10px; border-radius: 7px; border: 1px solid var(--ramka-jasna); background-color: #15181b; color: var(--tekst); font-family: var(--mono); font-size: 12px; outline: none; display: flex; align-items: center; }
  .pole:focus { border-color: var(--akcent); }
  .szerokie { width: 460px; max-width: 100%; }
  .tylko { color: var(--szary); user-select: text; }
  .drugi { height: 30px; padding: 0 12px; border-radius: 7px; border: 1px solid var(--ramka-jasna); background: #2c3138; font-size: 12.5px; cursor: pointer; }
  .drugi:disabled { opacity: 0.6; cursor: default; }
  .maly-przycisk { height: 26px; font-size: 12px; }
  .ramka { max-width: 760px; margin-top: 6px; padding: 10px 12px; border-radius: 9px; border: 1px solid #353b43; background: #22262b; display: flex; flex-direction: column; gap: 6px; font-size: 12.5px; }
  .kropka { width: 8px; height: 8px; border-radius: 4px; flex: none; }
  .chipy { display: flex; flex-wrap: wrap; gap: 6px; max-width: 760px; }
  .chip { display: inline-flex; align-items: center; gap: 6px; height: 26px; padding: 0 10px; border-radius: 13px; border: 1px solid var(--ramka-jasna); background: #22262b; color: var(--tekst-2); font-size: 12px; font-family: var(--mono); cursor: pointer; }
  .chip.on { border-color: #2f5f7a; background: #1a2d3a; color: #cfe9f8; }
  .chip button { border: none; background: none; padding: 0; color: var(--szary-2); cursor: pointer; font-size: 13px; }
  .chip button:hover { color: #f47c84; }
  .chip.nowy { width: 130px; border-style: dashed; outline: none; cursor: text; font-family: var(--mono); }
  .chip.nowy:focus { border-color: var(--akcent); border-style: solid; }
  .zaznacz { display: flex; align-items: center; gap: 8px; font-size: 12.5px; color: var(--tekst-2); cursor: pointer; width: fit-content; }
  .zaznacz input { accent-color: var(--akcent); margin: 0; }
  code { font-family: var(--mono); font-size: 11.5px; color: var(--szary); }
  table { border-collapse: collapse; width: 100%; max-width: 860px; font-size: 12.5px; margin-top: 4px; }
  th, td { text-align: left; padding: 7px 10px; border-bottom: 1px solid #2a2f35; }
  th { color: var(--szary); font-weight: 500; font-size: 12px; }
  .konflikt { display: flex; align-items: center; gap: 10px; max-width: 840px; margin-top: 8px; padding: 8px 12px; border-radius: 8px; border: 1px solid #6b5426; background: #2e2617; color: #f3d39a; font-size: 12.5px; }
  .konflikt > span:nth-child(2) { flex: 1; }
  .konflikt code { color: #f3d39a; }
</style>
