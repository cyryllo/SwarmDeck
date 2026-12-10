<script lang="ts">
  // Okno szablonu zestawu: „otworz” = wybór katalogu projektu i podgląd sesji, które powstaną (brakujący agent =
  // pominięty); „zapisz” = nazwa nowego szablonu z bieżącego zestawu (układ, pinezki, sesje - bez katalogu).
  // Szablon obszaru pracy (wszystkie zestawy): „otworz” bez wyboru katalogu - lista kart i sesji z ich katalogami;
  // „zapisz-wszystkie” = nazwa szablonu i podgląd wszystkich kart.
  import { onMount } from "svelte";
  import { open } from "@tauri-apps/plugin-dialog";
  import { api } from "./api";
  import { deck, UKLADY } from "./deck.svelte";
  import { t } from "./i18n.svelte";

  let { katalogDomowy }: { katalogDomowy: string } = $props();

  const okno = $derived(deck.oknoSzablonu);
  const szablon = $derived(okno?.tryb === "otworz" ? deck.szablony.find((s) => s.id === okno.id) : undefined);
  const zestaw = $derived(okno?.tryb === "zapisz" ? deck.zestaw(okno.zestaw) : undefined);
  const wszystkie = $derived(okno?.tryb === "zapisz-wszystkie");
  const obszar = $derived(szablon?.obszar);
  /** Szablon obszaru przy otwieraniu: brakujące katalogi (sprawdzane raz) - te sesje będą pominięte. */
  let brakKatalogow = $state<Set<string>>(new Set());
  $effect(() => {
    const kat = (obszar ?? []).flatMap((z) => z.sesje.filter((s) => !s.ssh).map((s) => s.katalog));
    Promise.all([...new Set(kat)].map(async (k) => [k, await api.czyKatalog(k).catch(() => false)] as const)).then(
      (w) => (brakKatalogow = new Set(w.filter(([, jest]) => !jest).map(([k]) => k))),
    );
  });

  function brakObszaru(s: { profil: string; katalog: string; ssh?: unknown }) {
    if (!deck.profile.find((p) => p.id === s.profil)?.dostepny) return t("niezainstalowany - pominięta");
    if (!s.ssh && brakKatalogow.has(s.katalog)) return t("brak katalogu - pominięta");
    return "";
  }

  let katalog = $state("");
  let ostatnie = $state<string[]>([]);
  let nazwa = $state("");
  let otwieram = $state(false);

  onMount(() => {
    api.ostatnieKatalogi().then((k) => (ostatnie = k)).catch(() => {});
    if (zestaw) nazwa = zestaw.nazwa;
    if (okno?.tryb === "zapisz-wszystkie") nazwa = t("Obszar pracy");
  });

  const nazwaKatalogu = $derived(katalog.trim().replace(/[\\/]+$/, "").split(/[\\/]/).pop() || "");

  /** Sesje, które powstaną z szablonu (z uwagą przy niezainstalowanym agencie). */
  const podglad = $derived(
    (szablon?.sesje ?? []).map((s) => {
      const profil = deck.profile.find((p) => p.id === s.profil);
      return { kolor: s.kolor, nazwa: `${nazwaKatalogu || t("katalog")} · ${deck.nazwaAgenta(s)}`, brak: !profil?.dostepny, okno: !!s.okno && !!profil?.okno_dostepne };
    }),
  );

  /** Co zapisze się z zestawu: sesje po kolei i ich miejsca. */
  const doZapisu = $derived.by(() => {
    if (!zestaw) return [];
    const n = UKLADY.find((u) => u.k === zestaw.uklad)?.n ?? 1;
    const naPanelach = zestaw.panele.slice(0, n).filter((id): id is string => !!id);
    const reszta = deck.sesjeZestawu(zestaw.id).map((s) => s.id).filter((id) => !naPanelach.includes(id));
    return [...naPanelach, ...reszta].map((id, i) => {
      const s = deck.sesja(id)!;
      const miejsce = i < naPanelach.length ? t("panel {n}", { n: i + 1 }) : t("w tle");
      return { kolor: s.kolor, nazwa: s.nazwa, miejsce: zestaw.przypiete.includes(id) ? `${miejsce} · ${t("przypięta")}` : miejsce };
    });
  });

  function zamknij() {
    deck.oknoSzablonu = null;
  }

  async function wybierzKatalog() {
    const k = await open({ directory: true, title: t("Katalog projektu"), defaultPath: katalog.trim() || ostatnie[0] || katalogDomowy });
    if (typeof k === "string") katalog = k;
  }

  async function zatwierdz(e: SubmitEvent) {
    e.preventDefault();
    if (okno?.tryb === "zapisz" && zestaw) {
      deck.zapiszJakoSzablon(zestaw.id, nazwa);
      zamknij();
    } else if (wszystkie) {
      deck.zapiszObszarJakoSzablon(nazwa);
      zamknij();
    } else if (szablon?.obszar && !otwieram) {
      otwieram = true;
      const id = szablon.id;
      zamknij();
      await deck.otworzObszar(id);
    } else if (szablon && katalog.trim() && !otwieram) {
      otwieram = true;
      const id = szablon.id;
      zamknij();
      await deck.otworzSzablon(id, katalog.trim());
    }
  }

  function krotko(k: string) {
    return k.replace(/^\/home\/[^/]+/, "~");
  }
</script>

{#snippet ikonaOkna()}
  <svg class="okno-ikona" viewBox="0 0 24 24" width="12" height="12" role="img" aria-label={t("w oknie")}><title>{t("w oknie")}</title><path d="M3 5h18v14H3zM3 9h18" /></svg>
{/snippet}

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="tlo" onclick={(e) => e.target === e.currentTarget && zamknij()} onkeydown={(e) => e.key === "Escape" && zamknij()}>
  <form class="okno" onsubmit={zatwierdz}>
    {#if szablon && obszar}
      <h2>{t("Obszar pracy z szablonu")}</h2>
      <div class="szablon">
        <span class="paski">{#each deck.sesjeSzablonu(szablon) as s, i (i)}<span style:background={s.kolor}></span>{/each}</span>
        <span class="opis"><b>{szablon.nazwa}</b><small>{deck.opisSzablonu(szablon)}</small></span>
      </div>
      <div class="pole przewijane">
        <span>{t("Powstaną zestawy z sesjami w zapisanych katalogach:")}</span>
        {#each obszar as z, i (i)}
          <div class="zestaw-obszaru">{z.nazwa}</div>
          {#each z.sesje as s, j (j)}
            {@const brak = brakObszaru(s)}
            <div class="sesja" title={s.ssh ? `ssh ${s.ssh.adres}` : s.katalog}>
              <span class="znak" style:background={s.kolor}></span>
              {#if s.okno && deck.profile.find((x) => x.id === s.profil)?.okno_dostepne}{@render ikonaOkna()}{/if}
              <span class="rosnie">{s.nazwa}</span>
              {#if brak}<span class="uwaga">{brak}</span>{:else}<span class="miejsce">{s.ssh ? s.ssh.adres : krotko(s.katalog)}</span>{/if}
            </div>
          {/each}
        {/each}
      </div>
      <div class="przyciski">
        <button type="button" class="drugi" onclick={zamknij}>{t("Anuluj")}</button>
        <button type="submit" class="glowny" disabled={obszar.every((z) => z.sesje.every((s) => brakObszaru(s)))}>{t("Otwórz")}</button>
      </div>
    {:else if szablon}
      <h2>{t("Nowy zestaw z szablonu")}</h2>
      <div class="szablon">
        <span class="paski">{#each deck.sesjeSzablonu(szablon) as s, i (i)}<span style:background={s.kolor}></span>{/each}</span>
        <span class="opis"><b>{szablon.nazwa}</b><small>{deck.opisSzablonu(szablon)}</small></span>
      </div>
      <div class="pole">
        <span>{t("Katalog projektu - wszystkie sesje zestawu startują w nim")}</span>
        <div class="rzad">
          <input class="rosnie" bind:value={katalog} spellcheck="false" placeholder={t("wybierz katalog projektu")} />
          <button type="button" class="drugi" onclick={wybierzKatalog}>{t("Wybierz…")}</button>
        </div>
        {#if ostatnie.length}
          <div class="ostatnie">
            {#each ostatnie.slice(0, 6) as k (k)}
              <button type="button" class:wybrany={k === katalog.trim()} title={k} onclick={() => (katalog = k)}>{krotko(k)}</button>
            {/each}
          </div>
        {/if}
      </div>
      <div class="pole">
        <span>{nazwaKatalogu ? t("Powstanie zestaw „{nazwa}” z sesjami:", { nazwa: nazwaKatalogu }) : t("Sesje zestawu:")}</span>
        {#each podglad as p, i (i)}
          <div class="sesja"><span class="znak" style:background={p.kolor}></span>{#if p.okno}{@render ikonaOkna()}{/if}<span class="rosnie">{p.nazwa}</span>{#if p.brak}<span class="uwaga">{t("niezainstalowany - pominięta")}</span>{/if}</div>
        {/each}
      </div>
      <div class="przyciski">
        <button type="button" class="drugi" onclick={zamknij}>{t("Anuluj")}</button>
        <button type="submit" class="glowny" disabled={!katalog.trim() || podglad.every((p) => p.brak)}>{t("Otwórz")}</button>
      </div>
    {:else if wszystkie}
      <h2>{t("Zapisz wszystkie zestawy jako szablon")}</h2>
      <label class="pole">
        <span>{t("Nazwa szablonu")}</span>
        <!-- svelte-ignore a11y_autofocus -->
        <input bind:value={nazwa} spellcheck="false" autofocus />
      </label>
      <div class="pole przewijane">
        <span>{t("Zapiszą się wszystkie karty z układami, pinezkami i sesjami - razem z katalogami projektów, więc obszar pracy wróci jednym kliknięciem:")}</span>
        {#each deck.obszarDoZapisu as z, i (i)}
          <div class="zestaw-obszaru">{z.nazwa}</div>
          {#each z.sesje as s, j (j)}
            <div class="sesja" title={s.ssh ? `ssh ${s.ssh.adres}` : s.katalog}><span class="znak" style:background={s.kolor}></span><span class="rosnie">{s.nazwa}</span><span class="miejsce">{s.ssh ? s.ssh.adres : krotko(s.katalog)}</span></div>
          {/each}
        {/each}
      </div>
      <div class="przyciski">
        <button type="button" class="drugi" onclick={zamknij}>{t("Anuluj")}</button>
        <button type="submit" class="glowny" disabled={!nazwa.trim() || !deck.obszarDoZapisu.length}>{t("Zapisz szablon")}</button>
      </div>
    {:else if zestaw}
      <h2>{t("Zapisz zestaw „{nazwa}” jako szablon", { nazwa: zestaw.nazwa })}</h2>
      <label class="pole">
        <span>{t("Nazwa szablonu")}</span>
        <!-- svelte-ignore a11y_autofocus -->
        <input bind:value={nazwa} spellcheck="false" autofocus />
      </label>
      <div class="pole">
        <span>{t("Zapisze się układ, pinezki i sesje (bez katalogu - ten wybierasz przy otwieraniu):")}</span>
        {#each doZapisu as p, i (i)}
          <div class="sesja"><span class="znak" style:background={p.kolor}></span><span class="rosnie">{p.nazwa}</span><span class="miejsce">{p.miejsce}</span></div>
        {/each}
      </div>
      <div class="przyciski">
        <button type="button" class="drugi" onclick={zamknij}>{t("Anuluj")}</button>
        <button type="submit" class="glowny" disabled={!nazwa.trim()}>{t("Zapisz szablon")}</button>
      </div>
    {/if}
  </form>
</div>

<style>
  .tlo { position: fixed; inset: 0; background: #0009; display: grid; place-items: center; z-index: 20; }
  .okno { width: 520px; padding: 18px 20px; border-radius: 12px; background: var(--karta); border: 1px solid #353b43; box-shadow: 0 20px 60px #000a; display: flex; flex-direction: column; gap: 12px; }
  h2 { margin: 0; font-size: 15px; }
  .szablon { display: flex; align-items: center; gap: 10px; padding: 10px 12px; border-radius: 8px; background: #1f2328; border: 1px solid #353b43; }
  .paski { display: flex; gap: 2px; flex: none; }
  .paski span { width: 6px; height: 22px; border-radius: 2px; }
  .opis { display: flex; flex-direction: column; gap: 2px; min-width: 0; }
  .opis small { color: #a3abb5; font-size: 11.5px; }
  .pole { display: flex; flex-direction: column; gap: 5px; }
  .pole > span { color: var(--szary); font-size: 11.5px; }
  .rzad { display: flex; gap: 8px; }
  .rosnie { flex: 1; min-width: 0; }
  input { height: 32px; padding: 0 10px; border-radius: 7px; border: 1px solid var(--ramka-jasna); background-color: #15181b; color: var(--tekst); font-family: var(--mono); font-size: 12.5px; outline: none; }
  input:focus { border-color: var(--akcent); }
  .ostatnie { display: flex; flex-wrap: wrap; gap: 5px; }
  .ostatnie button { height: 24px; padding: 0 8px; border-radius: 6px; border: 1px solid var(--ramka); background: #1d2125; color: var(--tekst-2); font-family: var(--mono); font-size: 11px; cursor: pointer; max-width: 210px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .ostatnie button.wybrany { border-color: var(--akcent); background: var(--akcent-tlo); color: var(--akcent-jasny); }
  .sesja { display: flex; align-items: center; gap: 8px; height: 24px; font-size: 12.5px; }
  .znak { width: 4px; height: 16px; border-radius: 2px; flex: none; }
  .uwaga { color: var(--bursztyn); font-size: 11.5px; }
  .okno-ikona { flex: none; fill: none; stroke: var(--akcent-jasny); stroke-width: 2; }
  .miejsce { color: var(--szary); font-size: 11.5px; font-family: var(--mono); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; max-width: 220px; }
  .przewijane { max-height: 50vh; overflow: auto; }
  .zestaw-obszaru { margin-top: 4px; font-size: 12px; font-weight: 600; color: var(--tekst-2); }
  .przyciski { display: flex; justify-content: flex-end; gap: 8px; margin-top: 4px; }
  button.drugi, button.glowny { height: 32px; padding: 0 14px; border-radius: 7px; font-size: 12.5px; cursor: pointer; flex: none; }
  .drugi { border: 1px solid var(--ramka-jasna); background: #2c3138; }
  .glowny { border: none; background: var(--akcent); color: #0b1a24; font-weight: 700; }
  .glowny:disabled { opacity: 0.5; cursor: default; }
</style>
