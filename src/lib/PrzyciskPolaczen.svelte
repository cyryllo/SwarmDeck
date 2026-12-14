<script lang="ts">
  // Górny pasek: „Połączenia” - szybkie łączenie z zapisanymi serwerami bez „Nowej sesji”. Lista z grupami (zwinięcie
  // wspólne z Ustawieniami) i szukaniem. RDP / VNC: klik = program pulpitu zdalnego. SSH: klik = od razu sesja w panelu
  // (zwykła powłoka, bieżący zestaw); „⋯” = „Nowa sesja” z tym połączeniem (agent na serwerze, katalog...).
  import { tick } from "svelte";
  import { api, type Polaczenie } from "./api";
  import { adresPolaczenia, deck } from "./deck.svelte";
  import { t } from "./i18n.svelte";
  import { drzewo, nazwaGrupy, polaczPulpit, rodzaj, zapiszZwiniete, zwiniete, type Galaz } from "./polaczenia";

  let { katalogDomowy }: { katalogDomowy: string } = $props();

  let otwarte = $state(false);
  let polaczenia = $state<Polaczenie[]>([]);
  let zapytanie = $state("");
  let zwinieteGrupy = $state(zwiniete());
  let pole: HTMLInputElement | undefined = $state();

  async function otworz() {
    otwarte = !otwarte;
    if (!otwarte) return;
    zapytanie = "";
    zwinieteGrupy = zwiniete();
    const l = await api.polaczeniaSsh().catch(() => null);
    if (l) {
      // hosty z ~/.ssh/config, których nie ma na liście - w osobnej grupie
      const zConfigu = l.z_configu.filter((h) => !l.zapisane.some((z) => z.host === h.polaczenie.host)).map((h) => ({ ...h.polaczenie, host: h.adres, grupa: "~/.ssh/config" }));
      polaczenia = [...l.zapisane, ...zConfigu];
    }
    await tick();
    pole?.focus();
  }

  const zConfigu = $derived(polaczenia.filter((p) => p.grupa === "~/.ssh/config"));
  const zapisane = $derived(drzewo(polaczenia.filter((p) => p.grupa !== "~/.ssh/config"), (p) => p.grupa));
  const znalezione = $derived.by(() => {
    const q = zapytanie.trim().toLowerCase();
    if (!q) return [];
    return polaczenia.filter((p) => `${p.nazwa} ${p.host} ${p.uzytkownik} ${nazwaGrupy(p.grupa)} ${rodzaj(p)}`.toLowerCase().includes(q));
  });

  function przelacz(sciezka: string) {
    const z = new Set(zwinieteGrupy);
    if (z.has(sciezka)) z.delete(sciezka);
    else z.add(sciezka);
    zwinieteGrupy = z;
    zapiszZwiniete(z);
  }

  /** Klik w połączenie: RDP / VNC - program pulpitu zdalnego, SSH - sesja w panelu od razu. */
  function polacz(p: Polaczenie) {
    otwarte = false;
    if (rodzaj(p) !== "ssh") return void polaczPulpit(p);
    deck.nowa({
      nazwa: p.nazwa,
      nazwaAuto: false,
      profil: "ssh",
      katalog: katalogDomowy,
      kolor: deck.nastepnyKolor(),
      ssh: { polaczenie: p.id, katalog: "", agent: null, polecenie: "", adres: adresPolaczenia(p) },
    });
  }

  /** „⋯” przy SSH: Nowa sesja z tym połączeniem - agent na serwerze, katalog, zestaw. */
  function zOpcjami(p: Polaczenie) {
    otwarte = false;
    deck.profilNowej = "ssh";
    deck.polaczenieNowej = p.id;
    deck.oknoNowej = true;
  }

  function klawisz(e: KeyboardEvent) {
    if (e.key === "Escape") {
      e.preventDefault();
      otwarte = false;
    } else if (e.key === "Enter" && znalezione.length) {
      e.preventDefault();
      polacz(znalezione[0]);
    }
  }
</script>

{#snippet wiersz(p: Polaczenie, zGrupa = false)}
  {@const r = rodzaj(p)}
  <div class="wiersz">
    <button type="button" class="polacz" title={r === "ssh" ? t("Połącz - sesja w panelu (zwykła powłoka)") : t("Połącz - program pulpitu zdalnego")} onclick={() => polacz(p)}>
      <span class="typ {r}">{r.toUpperCase()}</span>
      <span class="nazwa">{p.nazwa}</span>
      {#if zGrupa && p.grupa}<span class="grupa-w">{p.grupa === "~/.ssh/config" ? "~/.ssh/config" : nazwaGrupy(p.grupa)}</span>{/if}
      <span class="adres">{adresPolaczenia(p)}</span>
    </button>
    {#if r === "ssh"}
      <button type="button" class="opcje" title={t("Nowa sesja z tym połączeniem - agent na serwerze, katalog, zestaw")} aria-label={t("Nowa sesja z tym połączeniem")} onclick={() => zOpcjami(p)}>⋯</button>
    {/if}
  </div>
{/snippet}

{#snippet grupa(g: Galaz<Polaczenie>)}
  {#each g.elementy as p (p.id)}{@render wiersz(p)}{/each}
  {#each g.galezie as podgrupa (podgrupa.sciezka)}
    {@const zwinieta = zwinieteGrupy.has(podgrupa.sciezka)}
    <button type="button" class="naglowek-grupy" onclick={() => przelacz(podgrupa.sciezka)} aria-expanded={!zwinieta}>
      <span class="strzalka">{zwinieta ? "▸" : "▾"}</span>{podgrupa.nazwa}<span class="ile">{podgrupa.ile}</span>
    </button>
    {#if !zwinieta}<div class="wcieta">{@render grupa(podgrupa)}</div>{/if}
  {/each}
{/snippet}

<div class="kotwica">
  <button type="button" class="przycisk" class:otwarte title={t("Połączenia: SSH w panelu, RDP / VNC w programie pulpitu zdalnego")} onclick={otworz}>
    <svg viewBox="0 0 24 24" width="13" height="13" aria-hidden="true"><rect x="3" y="4" width="18" height="12" rx="2" /><path d="M8 20h8M12 16v4" /></svg>
    <span>{t("Połączenia")}</span>
    <span class="daszek">▾</span>
  </button>
  {#if otwarte}
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <div class="tlo" onclick={() => (otwarte = false)}></div>
    <div class="lista" role="dialog" aria-label={t("Połączenia")}>
      <input bind:this={pole} bind:value={zapytanie} onkeydown={klawisz} placeholder={t("Szukaj połączenia…")} spellcheck="false" />
      <div class="przewijana">
        {#if zapytanie.trim()}
          {#each znalezione as p (p.id)}{@render wiersz(p, true)}{:else}<p class="pusto">{t("Nic nie pasuje.")}</p>{/each}
        {:else if polaczenia.length}
          {@render grupa(zapisane)}
          {#if zConfigu.length}
            {@const zwinieta = zwinieteGrupy.has("~/.ssh/config")}
            <button type="button" class="naglowek-grupy" onclick={() => przelacz("~/.ssh/config")} aria-expanded={!zwinieta}>
              <span class="strzalka">{zwinieta ? "▸" : "▾"}</span>~/.ssh/config<span class="ile">{zConfigu.length}</span>
            </button>
            {#if !zwinieta}<div class="wcieta">{#each zConfigu as p (p.id)}{@render wiersz(p)}{/each}</div>{/if}
          {/if}
        {:else}
          <p class="pusto">{t("Brak zapisanych połączeń.")}</p>
        {/if}
      </div>
      <div class="stopka">
        <span>{t("Klik - połącz · ⋯ - z opcjami")}</span>
        <button type="button" class="link" onclick={() => ((otwarte = false), deck.pokazUstawienia("ssh"))}>{t("Zarządzaj…")}</button>
      </div>
    </div>
  {/if}
</div>

<style>
  .kotwica { position: relative; flex: none; }
  .przycisk { height: 30px; display: flex; align-items: center; gap: 7px; padding: 0 9px 0 10px; border-radius: 7px; border: 1px solid var(--ramka); background: #15181b; color: var(--szary); font-size: 12.5px; cursor: pointer; }
  .przycisk:hover, .przycisk.otwarte { border-color: var(--ramka-jasna); color: var(--tekst-2); }
  .przycisk svg { fill: none; stroke: currentColor; stroke-width: 2; stroke-linecap: round; }
  .daszek { font-size: 9px; }
  .tlo { position: fixed; inset: 0; z-index: 30; }
  .lista { position: absolute; right: 0; top: 36px; z-index: 31; width: 440px; border-radius: 10px; background: var(--karta); border: 1px solid #4a525c; box-shadow: 0 18px 50px #000a; display: flex; flex-direction: column; overflow: hidden; }
  input { margin: 8px; height: 30px; padding: 0 10px; border-radius: 7px; border: 1px solid var(--ramka-jasna); background: #15181b; color: var(--tekst); font-size: 12.5px; outline: none; }
  input:focus { border-color: var(--akcent); }
  .przewijana { max-height: 60vh; overflow: auto; padding: 0 6px 6px; }
  .wcieta { margin-left: 14px; }
  .naglowek-grupy { all: unset; cursor: pointer; display: flex; align-items: center; gap: 6px; padding: 6px 6px 3px; color: #c9cfd6; font-weight: 600; font-size: 12px; }
  .naglowek-grupy:hover { color: var(--tekst); }
  .strzalka { width: 10px; color: var(--szary); font-size: 10px; }
  .ile { color: var(--szary); font-weight: 400; font-size: 11px; }
  .wiersz { display: flex; align-items: center; gap: 2px; }
  .polacz { all: unset; cursor: pointer; flex: 1; min-width: 0; display: flex; align-items: center; gap: 8px; height: 30px; padding: 0 8px; border-radius: 6px; font-size: 12.5px; color: var(--tekst-2); }
  .polacz:hover { background: var(--akcent-tlo); color: var(--tekst); }
  .typ { width: 30px; flex: none; text-align: center; font-size: 9.5px; font-weight: 700; letter-spacing: 0.04em; padding: 1px 0; border-radius: 4px; }
  .typ.ssh { background: #1d3a4f; color: #7cc8f0; }
  .typ.rdp { background: #2d2540; color: #b9a2f0; }
  .typ.vnc { background: #213530; color: #7fd6b4; }
  .nazwa { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .grupa-w { color: var(--szary); font-size: 11px; white-space: nowrap; }
  .adres { margin-left: auto; color: var(--szary); font-family: var(--mono); font-size: 11px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; max-width: 45%; }
  .opcje { all: unset; cursor: pointer; width: 26px; height: 26px; border-radius: 6px; text-align: center; color: var(--szary); font-size: 14px; flex: none; }
  .opcje:hover { background: #ffffff10; color: var(--tekst); }
  .pusto { margin: 10px; color: var(--szary); font-size: 12px; }
  .stopka { display: flex; align-items: center; gap: 8px; padding: 7px 12px; border-top: 1px solid var(--ramka); color: var(--szary); font-size: 11.5px; }
  .link { all: unset; cursor: pointer; margin-left: auto; color: var(--akcent-jasny); font-size: 11.5px; }
</style>
