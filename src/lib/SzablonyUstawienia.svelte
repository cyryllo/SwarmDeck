<script lang="ts">
  // Ustawienia → Szablony: lista szablonów zestawów, edycja w miejscu (nazwa, układ, sesje: agent, kolor, przypięta),
  // usuwanie z potwierdzeniem. Najszybciej powstają z gotowego zestawu: prawy klik na karcie → „Zapisz jako szablon…”.
  import { deck, KOLORY_SESJI, UKLADY, type Szablon } from "./deck.svelte";
  import { t } from "./i18n.svelte";

  let edytowany = $state<string | null>(null);
  let usuwany = $state<string | null>(null);
  let czasomierz = 0;

  // agenci do wyboru w szablonie (SSH tylko przez zapis zestawu - połączenie wybiera się w Nowej sesji)
  const agenci = $derived(deck.profile.filter((p) => p.id !== "ssh" && p.id !== "udawany"));

  function zapisz() {
    edytowany = null;
    deck.zapiszSzablony();
  }

  function nowy() {
    const sz: Szablon = { id: `sz${Date.now().toString(36)}`, nazwa: t("Nowy szablon"), uklad: "1", sesje: [{ profil: "claude", kolor: KOLORY_SESJI[0], przypieta: false }] };
    deck.szablony = [...deck.szablony, sz];
    edytowany = sz.id;
  }

  function usun(id: string) {
    if (usuwany !== id) {
      usuwany = id;
      clearTimeout(czasomierz);
      czasomierz = window.setTimeout(() => (usuwany = null), 3000);
      return;
    }
    deck.szablony = deck.szablony.filter((s) => s.id !== id);
    usuwany = null;
    deck.zapiszSzablony();
  }

  function dodajSesje(sz: Szablon) {
    const zajete = new Set(sz.sesje.map((s) => s.kolor));
    sz.sesje.push({ profil: "powloka", kolor: KOLORY_SESJI.find((k) => !zajete.has(k)) ?? KOLORY_SESJI[0], przypieta: false });
  }

  /** Agent ma panel okienkowy (ACP) - w szablonie można wybrać Terminal / Okno. */
  function maOkno(profil: string) {
    return !!deck.profile.find((p) => p.id === profil)?.acp;
  }

  function czyCzat(profil: string) {
    return !!deck.profile.find((p) => p.id === profil)?.czat;
  }
</script>

<!-- Terminal / Okno (panel okienkowy, ACP) dla sesji szablonu; zapis - przyciskiem „Zapisz” szablonu -->
{#snippet widok(s: { okno?: boolean })}
  <span class="widok" role="group" aria-label={t("Widok")}>
    <button type="button" class:wybrany={!s.okno} aria-pressed={!s.okno} title={t("Terminal")} onclick={() => (s.okno = false)}>
      <svg viewBox="0 0 24 24" width="13" height="13" aria-hidden="true"><path d="M4 5h16v14H4zM8 10l3 2-3 2M13 15h3" /></svg>
    </button>
    <button type="button" class:wybrany={!!s.okno} aria-pressed={!!s.okno} title={t("Okno (rozmowa zamiast terminala)")} onclick={() => (s.okno = true)}>
      <svg viewBox="0 0 24 24" width="13" height="13" aria-hidden="true"><path d="M3 5h18v14H3zM3 9h18" /></svg>
    </button>
  </span>
{/snippet}

<div class="tresc">
  <div class="gora">
    <div>
      <h3>{t("Szablony zestawów")}</h3>
      <p>{t("Gotowe komplety sesji. Otwierasz je przez „+” obok kart zestawów - katalog projektu wybierasz wtedy.")}</p>
    </div>
    <button type="button" class="glowny" onclick={nowy}>{t("+ Nowy szablon")}</button>
  </div>
  <p class="szary">{t("Najszybciej: ułóż zestaw tak, jak lubisz, i na jego karcie wybierz prawym klikiem „Zapisz jako szablon…”.")}</p>

  <div class="lista">
    {#each deck.szablony as sz (sz.id)}
      <div class="wiersz" class:edytowany={edytowany === sz.id}>
        <span class="paski">{#each deck.sesjeSzablonu(sz) as s, i (i)}<span style:background={s.kolor}></span>{/each}</span>
        <span class="nazwa">{sz.nazwa}</span>
        <span class="opis">{deck.opisSzablonu(sz)}</span>
        <button type="button" class="drugi" onclick={() => (edytowany === sz.id ? zapisz() : (edytowany = sz.id))}>{t("Edytuj")}</button>
        <button type="button" class="usun" class:pewne={usuwany === sz.id} onclick={() => usun(sz.id)}>{usuwany === sz.id ? t("Na pewno?") : t("Usuń")}</button>
      </div>
      {#if edytowany === sz.id && sz.obszar}
        <!-- szablon obszaru pracy: tylko nazwa; karty i sesje zapisuje się na nowo („Zapisz wszystkie jako szablon…”) -->
        <div class="edycja">
          <label><span>{t("Nazwa")}</span><input bind:value={sz.nazwa} spellcheck="false" /></label>
          {#each sz.obszar as z, i (i)}
            <span class="etykieta">{z.nazwa}</span>
            {#each z.sesje as se, j (j)}
              <div class="sesja-obszaru"><span class="znak" style:background={se.kolor}></span>{#if maOkno(se.profil) && !se.ssh}{@render widok(se)}{/if}<span class="rosnie">{se.nazwa}</span><span class="opis">{se.ssh ? se.ssh.adres : se.katalog.replace(/^\/home\/[^/]+/, "~")}</span></div>
            {/each}
          {/each}
          <div class="dol">
            <span class="podpowiedz">{t("Obszar pracy - wszystkie karty z katalogami. Zmienisz go, zapisując na nowo: prawy klik na karcie → „Zapisz wszystkie jako szablon…”.")}</span>
            <button type="button" class="glowny maly" onclick={zapisz}>{t("Zapisz")}</button>
          </div>
        </div>
      {:else if edytowany === sz.id}
        <div class="edycja">
          <div class="siatka">
            <label><span>{t("Nazwa")}</span><input bind:value={sz.nazwa} spellcheck="false" /></label>
            <label><span>{t("Układ")}</span>
              <select bind:value={sz.uklad}>{#each UKLADY as u (u.k)}<option value={u.k}>{u.nazwa} · {t(u.opis).split(" - ")[0]}</option>{/each}</select>
            </label>
          </div>
          <span class="etykieta">{t("Sesje (kolejność = miejsca na panelach)")}</span>
          {#each sz.sesje as s, i (i)}
            <div class="sesja">
              <span class="nr">{i + 1}.</span>
              {#if s.ssh}
                <span class="ssh" title={t("Połączenie SSH z zapisanego zestawu")}>SSH · {s.ssh.adres}</span>
              {:else}
                <select bind:value={s.profil}>
                  {#each agenci as a (a.id)}<option value={a.id}>{t(a.nazwa)}</option>{/each}
                </select>
              {/if}
              {#if maOkno(s.profil) && !s.ssh}{@render widok(s)}{:else}<span></span>{/if}
              <span class="kolory">
                {#each KOLORY_SESJI as k (k)}
                  <button type="button" class="kolor" class:wybrany={k === s.kolor} style:background={k} aria-label="{t("Kolor")} {k}" onclick={() => (s.kolor = k)}></button>
                {/each}
              </span>
              <label class="przypieta"><input type="checkbox" bind:checked={s.przypieta} /> {t("przypięta")}</label>
              <button type="button" class="x" aria-label={t("Usuń sesję z szablonu")} title={t("Usuń sesję z szablonu")} disabled={sz.sesje.length < 2} onclick={() => sz.sesje.splice(i, 1)}>✕</button>
            </div>
            {#if czyCzat(s.profil) && !s.ssh}
              <div class="czat">
                <label><span>{t("Adres (IP:port)")}</span><input bind:value={s.adresCzatu} spellcheck="false" placeholder="localhost:11434" /></label>
                <label><span>{t("Model")}</span><input bind:value={s.model} spellcheck="false" placeholder="qwen3:14b" /></label>
              </div>
            {/if}
          {/each}
          <div class="dol">
            <button type="button" class="drugi" onclick={() => dodajSesje(sz)}>{t("+ Dodaj sesję")}</button>
            <span class="podpowiedz">{t("Nazwy sesji: „katalog · agent”.")}</span>
            <button type="button" class="glowny maly" onclick={zapisz}>{t("Zapisz")}</button>
          </div>
        </div>
      {/if}
    {:else}
      <p class="szary">{t("Brak szablonów.")}</p>
    {/each}
  </div>
</div>

<style>
  .tresc { flex: 1; min-width: 0; max-width: 1040px; padding: 24px 28px; display: flex; flex-direction: column; gap: 12px; overflow: auto; }
  .gora { display: flex; align-items: flex-end; gap: 12px; }
  .gora > div { flex: 1; }
  h3 { margin: 0; font-size: 22px; }
  p { margin: 4px 0 0; color: var(--tekst-2); }
  .szary { margin: 0; color: var(--szary); font-size: 12px; }
  .lista { display: flex; flex-direction: column; gap: 6px; }
  .wiersz { display: flex; align-items: center; gap: 12px; padding: 9px 12px; border-radius: 9px; background: var(--karta); border: 1px solid var(--ramka); }
  .wiersz.edytowany { border-color: var(--akcent); }
  .paski { display: flex; gap: 2px; flex: none; }
  .paski span { width: 6px; height: 22px; border-radius: 2px; }
  .nazwa { width: 260px; flex: none; font-weight: 600; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .opis { flex: 1; min-width: 0; color: #a3abb5; font-size: 12px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .edycja { margin: -2px 0 4px 14px; padding: 12px 14px; border-radius: 9px; border: 1px solid var(--akcent); background: #1f2830; display: flex; flex-direction: column; gap: 10px; }
  .siatka { display: grid; grid-template-columns: 1fr 220px; gap: 10px; }
  label { display: flex; flex-direction: column; gap: 5px; min-width: 0; }
  label > span, .etykieta { color: var(--szary); font-size: 11.5px; }
  input, select { height: 30px; padding: 0 8px; border-radius: 6px; border: 1px solid var(--ramka-jasna); background-color: #15181b; color: var(--tekst); font-size: 12px; outline: none; min-width: 0; }
  input { font-family: var(--mono); }
  input:focus, select:focus { border-color: var(--akcent); }
  .sesja { display: grid; grid-template-columns: 24px 220px 56px 1fr 110px 28px; gap: 8px; align-items: center; }
  .widok { display: inline-flex; flex: none; border: 1px solid var(--ramka-jasna); border-radius: 6px; overflow: hidden; }
  .widok button { width: 27px; height: 24px; display: grid; place-items: center; padding: 0; border: none; background: transparent; color: var(--szary); cursor: pointer; }
  .widok button + button { border-left: 1px solid var(--ramka-jasna); }
  .widok button.wybrany { background: var(--akcent-tlo); color: var(--akcent-jasny); }
  .widok svg { fill: none; stroke: currentColor; stroke-width: 2; stroke-linecap: round; stroke-linejoin: round; }
  .nr { color: var(--szary); font-size: 12px; text-align: right; }
  .ssh { font-family: var(--mono); font-size: 12px; color: #a3abb5; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .kolory { display: flex; gap: 4px; }
  .kolor { width: 18px; height: 18px; border-radius: 5px; border: 2px solid transparent; cursor: pointer; padding: 0; }
  .kolor.wybrany { border-color: var(--tekst); }
  .przypieta { flex-direction: row; align-items: center; gap: 6px; color: var(--tekst-2); font-size: 12px; cursor: pointer; }
  .przypieta input { height: auto; accent-color: var(--akcent); margin: 0; }
  .x { width: 28px; height: 28px; border: none; border-radius: 6px; background: transparent; color: #a3abb5; cursor: pointer; }
  .x:disabled { opacity: 0.3; cursor: default; }
  .czat { display: grid; grid-template-columns: 24px 220px 220px; gap: 8px; }
  .czat label:first-child { grid-column: 2; }
  .dol { display: flex; align-items: center; gap: 8px; }
  .sesja-obszaru { display: flex; align-items: center; gap: 8px; font-size: 12.5px; }
  .sesja-obszaru .znak { width: 4px; height: 16px; border-radius: 2px; flex: none; }
  .sesja-obszaru .rosnie { width: 220px; flex: none; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .sesja-obszaru .opis { font-family: var(--mono); font-size: 11.5px; }
  .podpowiedz { flex: 1; color: #6b737d; font-size: 11.5px; }
  button.drugi, button.usun { height: 28px; padding: 0 12px; border-radius: 6px; font-size: 12px; cursor: pointer; flex: none; }
  .drugi { border: 1px solid var(--ramka-jasna); background: #2c3138; }
  .usun { color: #f47c84; border: 1px solid #6b3a3f; background: transparent; }
  .usun.pewne { background: #3a1d21; }
  .glowny { height: 32px; padding: 0 14px; border: none; border-radius: 7px; background: var(--akcent); color: #0b1a24; font-weight: 700; font-size: 12.5px; cursor: pointer; }
  .glowny.maly { height: 30px; }
</style>
