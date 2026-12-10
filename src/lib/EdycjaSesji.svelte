<script lang="ts">
  // Edycja sesji: nazwa, kolor, zestaw, widok (terminal / okno - ta sama rozmowa), a dla lokalnego modelu dostęp
  // (od razu) i model (sesja startuje od nowa).
  // Agenta i katalogu projektu nie zmieniamy - to byłaby już inna sesja.
  import { onMount, untrack } from "svelte";
  import { api } from "./api";
  import { deck, KOLORY_SESJI, miejsceSesji } from "./deck.svelte";
  import { t } from "./i18n.svelte";

  const s = $derived(deck.sesja(deck.edycjaSesji));
  const profil = $derived(s ? deck.profilSesji(s.id) : undefined);

  // wartości startowe - raz, przy otwarciu okna
  let nazwa = $state(untrack(() => s?.nazwa ?? ""));
  let kolor = $state(untrack(() => s?.kolor ?? KOLORY_SESJI[0]));
  let zestaw = $state(untrack(() => s?.zestaw ?? deck.zestawId));
  let dostep = $state(untrack(() => (s?.dostep ? { ...s.dostep } : undefined)));
  let model = $state(untrack(() => s?.model ?? ""));
  let modele = $state<string[]>([]);
  // widok: terminal / okno - zmiana przenosi tę samą rozmowę (deck.przelaczWidok)
  let okno = $state(untrack(() => !!s?.okno));
  const mozePrzelaczyc = $derived(!!s && deck.czyMozePrzelaczyc(s.id));
  const zmianaWidoku = $derived(!!s && okno !== !!s.okno);

  const czat = $derived(!!s?.adresCzatu);
  const zmianaModelu = $derived(czat && !!model && model !== s?.model);

  onMount(async () => {
    // modele z tego samego źródła (Ollama / LiteLLM) - klucz z zapamiętanych źródeł
    if (!s?.adresCzatu) return;
    const p = deck.profile.find((x) => x.id === s.profil);
    if (!p?.czat) return;
    const klucz = (await api.zrodla().catch(() => [])).find((z) => z.adres === s.adresCzatu)?.klucz ?? "";
    modele = await api.modele(p.czat, s.adresCzatu, klucz).catch(() => []);
    if (model && !modele.includes(model)) modele = [model, ...modele];
  });

  function zamknij() {
    deck.edycjaSesji = null;
  }

  function zapisz(e: SubmitEvent) {
    e.preventDefault();
    if (!s) return;
    deck.zmienSesje(s.id, { nazwa, kolor, zestaw, dostep, model: czat ? model : undefined });
    if (zmianaWidoku && mozePrzelaczyc) deck.przelaczWidok(s.id);
    zamknij();
  }
</script>

{#if s}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="tlo" onclick={(e) => e.target === e.currentTarget && zamknij()} onkeydown={(e) => e.key === "Escape" && zamknij()}>
    <form class="okno" onsubmit={zapisz}>
      <h2>{t("Edytuj sesję")}</h2>
      <div class="info">
        <span class="pasek" style:background={kolor}></span>
        <span>{t(profil?.nazwa ?? s.profil)}</span>
        <span class="miejsce" title={s.katalog}>{miejsceSesji(s)}</span>
      </div>
      <label>
        <span>{t("Nazwa")}</span>
        <!-- svelte-ignore a11y_autofocus -->
        <input bind:value={nazwa} spellcheck="false" autofocus />
      </label>
      <div class="pole">
        <span>{t("Kolor")}</span>
        <div class="kolory">
          {#each KOLORY_SESJI as k (k)}
            <button type="button" class="kolor" class:wybrany={k === kolor} style:background={k} aria-label="{t("Kolor")} {k}" onclick={() => (kolor = k)}></button>
          {/each}
        </div>
      </div>
      <label>
        <span>{t("Zestaw (karta nad panelami)")}</span>
        <select bind:value={zestaw}>
          {#each deck.zestawy as z (z.id)}<option value={z.id}>{z.nazwa}</option>{/each}
          <option value="+{nazwa.trim() || s.nazwa}">{t("+ Nowy zestaw")}</option>
        </select>
      </label>
      {#if mozePrzelaczyc}
        <div class="pole">
          <span>{t("Widok")}{zmianaWidoku ? ` · ${t("ta sama rozmowa w drugim widoku")}` : ""}</span>
          <div class="przelaczniki">
            <button type="button" class="widok" class:wybrany={!okno} onclick={() => (okno = false)} title={t("Agent w zwykłym terminalu - wszystko jak w konsoli")}>
              <svg viewBox="0 0 24 24" width="13" height="13" aria-hidden="true"><path d="M4 5h16v14H4zM8 10l3 2-3 2M13 15h3" /></svg>{t("Terminal")}
            </button>
            <button type="button" class="widok" class:wybrany={okno} onclick={() => (okno = true)} title={t("Rozmowa w oknie: dymki, kroki agenta, zmiany plików, zgody przyciskiem (ACP)")}>
              <svg viewBox="0 0 24 24" width="13" height="13" aria-hidden="true"><path d="M3 5h18v14H3zM3 9h18" /></svg>{t("Okno")}
            </button>
          </div>
        </div>
      {/if}
      {#if czat}
        <label>
          <span>{t("Model")}{zmianaModelu ? ` · ${t("sesja uruchomi się od nowa")}` : ""}</span>
          <select bind:value={model} disabled={!modele.length}>
            {#each modele.length ? modele : [model] as m (m)}<option value={m}>{m}</option>{/each}
          </select>
        </label>
      {/if}
      {#if dostep}
        <div class="pole">
          <span>{t("Dostęp modelu")}</span>
          <div class="przelaczniki">
            <label class="przelacznik"><input type="checkbox" bind:checked={dostep.pliki} /> {t("Pliki")}</label>
            <label class="przelacznik"><input type="checkbox" bind:checked={dostep.terminal} /> {t("Terminal")}</label>
            <label class="przelacznik"><input type="checkbox" bind:checked={dostep.internet} /> {t("Internet")}</label>
          </div>
        </div>
      {/if}
      <p class="uwaga">{t("Agenta i katalogu projektu nie da się zmienić - do tego utwórz nową sesję.")}</p>
      <div class="przyciski">
        <button type="button" class="drugi" onclick={zamknij}>{t("Anuluj")}</button>
        <button type="submit" class="glowny">{zmianaModelu || zmianaWidoku ? t("Zapisz i uruchom ponownie") : t("Zapisz")}</button>
      </div>
    </form>
  </div>
{/if}

<style>
  .tlo { position: fixed; inset: 0; background: #0009; display: grid; place-items: center; z-index: 20; }
  .okno { width: 460px; padding: 18px 20px; border-radius: 12px; background: var(--karta); border: 1px solid #353b43; box-shadow: 0 20px 60px #000a; display: flex; flex-direction: column; gap: 12px; }
  h2 { margin: 0; font-size: 15px; }
  .info { display: flex; align-items: center; gap: 8px; font-size: 12.5px; color: var(--tekst-2); }
  .info .pasek { width: 4px; height: 16px; border-radius: 2px; flex: none; }
  .miejsce { margin-left: auto; color: var(--szary); font-family: var(--mono); font-size: 11.5px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; min-width: 0; }
  label, .pole { display: flex; flex-direction: column; gap: 5px; }
  label > span, .pole > span { color: var(--szary); font-size: 11.5px; }
  input, select { height: 32px; padding: 0 10px; border-radius: 7px; border: 1px solid var(--ramka-jasna); background-color: #15181b; color: var(--tekst); font-size: 12.5px; outline: none; min-width: 0; }
  input { font-family: var(--mono); }
  input:focus, select:focus { border-color: var(--akcent); }
  .kolory { display: flex; gap: 6px; }
  .kolor { width: 22px; height: 22px; border-radius: 6px; border: 2px solid transparent; cursor: pointer; padding: 0; }
  .kolor.wybrany { border-color: var(--tekst); }
  .przelaczniki { display: flex; gap: 8px; }
  .przelacznik { flex-direction: row; align-items: center; gap: 6px; height: 30px; padding: 0 10px; border-radius: 7px; border: 1px solid var(--ramka-jasna); background: #15181b; font-size: 12.5px; color: var(--tekst-2); cursor: pointer; }
  .przelacznik:has(input:checked) { border-color: var(--akcent); background: var(--akcent-tlo); color: var(--akcent-jasny); }
  .przelacznik input { height: auto; accent-color: var(--akcent); margin: 0; }
  .widok { display: flex; align-items: center; gap: 6px; height: 30px; padding: 0 12px; border-radius: 7px; border: 1px solid var(--ramka-jasna); background: #15181b; font-size: 12.5px; color: var(--tekst-2); cursor: pointer; }
  .widok.wybrany { border-color: var(--akcent); background: var(--akcent-tlo); color: var(--akcent-jasny); }
  .widok svg { fill: none; stroke: currentColor; stroke-width: 2; stroke-linecap: round; stroke-linejoin: round; }
  .uwaga { margin: 0; color: var(--szary-2); font-size: 11px; }
  .przyciski { display: flex; justify-content: flex-end; gap: 8px; margin-top: 4px; }
  .przyciski button { height: 32px; padding: 0 14px; border-radius: 7px; font-size: 12.5px; cursor: pointer; }
  .drugi { border: 1px solid var(--ramka-jasna); background: #2c3138; }
  .glowny { border: none; background: var(--akcent); color: #0b1a24; font-weight: 700; }
</style>
