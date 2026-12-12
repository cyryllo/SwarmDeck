<script lang="ts">
  // Dolny terminal sesji: lokalna powłoka w katalogu projektu (pod terminalem agenta - w panelu i w widoku jednej
  // sesji). Ta sama powłoka w obu miejscach; ✕ ją chowa, ale działa dalej, `exit` ją zamyka.
  import { deck, DOMYSLNA_WYSOKOSC_DOLNEGO, idTerminalaDolnego, type Sesja } from "./deck.svelte";
  import { wepnij } from "./terminale";
  import Szukaj from "./Szukaj.svelte";
  import { t } from "./i18n.svelte";

  let { s, maly = false }: { s: Sesja; maly?: boolean } = $props();
  let kontener: HTMLDivElement | undefined = $state();
  let dolny: HTMLDivElement | undefined = $state();
  const rodzaj = $derived(maly ? "panel" : "sesja");
  // logowanie agenta pokazuje link i kod - wyjątkowo co najmniej pół wysokości
  const wysokosc = $derived(deck.dolnyLogowanie[s.id] ? Math.max(0.5, deck.wysokoscDolnego[rodzaj]) : deck.wysokoscDolnego[rodzaj]);

  /** Przeciąganie górnej krawędzi: wysokość jako część rodzica (panelu / widoku sesji), 10-80%. */
  function ciagnij(e: PointerEvent) {
    const rodzic = dolny?.parentElement;
    if (!rodzic) return;
    e.preventDefault();
    const uchwyt = e.currentTarget as HTMLElement;
    uchwyt.setPointerCapture(e.pointerId);
    const r = rodzic.getBoundingClientRect();
    delete deck.dolnyLogowanie[s.id];
    const ruch = (ev: PointerEvent) => {
      deck.wysokoscDolnego[rodzaj] = Math.min(0.8, Math.max(0.1, (r.bottom - ev.clientY) / r.height));
    };
    const koniec = () => {
      uchwyt.removeEventListener("pointermove", ruch);
      localStorage.setItem("wysokoscDolnego", JSON.stringify(deck.wysokoscDolnego));
    };
    uchwyt.addEventListener("pointermove", ruch);
    uchwyt.addEventListener("pointerup", koniec, { once: true });
  }

  function domyslna() {
    deck.wysokoscDolnego[rodzaj] = DOMYSLNA_WYSOKOSC_DOLNEGO[rodzaj];
    localStorage.setItem("wysokoscDolnego", JSON.stringify(deck.wysokoscDolnego));
  }

  $effect(() => {
    if (kontener) return wepnij(idTerminalaDolnego(s.id), kontener);
  });
</script>

<div class="dolny" bind:this={dolny} style:height="{wysokosc * 100}%">
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="uchwyt" title={t("Przeciągnij, żeby zmienić wysokość · podwójny klik = domyślna")} onpointerdown={ciagnij} ondblclick={domyslna}></div>
  <div class="naglowek">
    <span class="tytul">{t("TERMINAL")}</span>
    <span class="katalog" title={s.katalog}>{s.katalog.replace(/^\/home\/[^/]+/, "~")}</span>
    {#if !maly}<span class="opis">· {t("lokalna powłoka, nie agent")}</span>{/if}
    <span class="odstep"></span>
    <button type="button" class="zamknij" aria-label={t("Schowaj terminal")} title={t("Schowaj terminal (powłoka działa dalej)")} onclick={() => deck.przelaczTerminalDolny(s.id)}>✕</button>
  </div>
  <div class="terminal-dolny" bind:this={kontener}></div>
  {#if deck.szukanie === idTerminalaDolnego(s.id)}<Szukaj id={idTerminalaDolnego(s.id)} />{/if}
</div>

<style>
  .dolny { position: relative; --szukaj-gora: 40px; min-height: 80px; flex: none; display: flex; flex-direction: column; border-top: 1px solid #353b43; background: #0b0d10; }
  /* uchwyt na górnej krawędzi - szerszy niż kreska, łatwiej trafić */
  .uchwyt { position: absolute; left: 0; right: 0; top: -4px; height: 8px; cursor: row-resize; z-index: 2; }
  .uchwyt:hover { background: color-mix(in srgb, var(--akcent) 35%, transparent); }
  .naglowek { height: 28px; flex: none; display: flex; align-items: center; gap: 8px; padding: 0 6px 0 12px; border-bottom: 1px solid #23272c; background: #1a1d21; }
  .tytul { color: var(--szary); font-weight: 600; font-size: 11px; letter-spacing: 0.04em; }
  .katalog { color: #a3abb5; font-family: var(--mono); font-size: 11px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; min-width: 0; }
  .opis { color: #6b737d; font-size: 11px; white-space: nowrap; }
  .odstep { flex: 1; }
  .zamknij { width: 22px; height: 22px; border: none; border-radius: 5px; background: transparent; color: #a3abb5; cursor: pointer; }
  .zamknij:hover { background: #ffffff12; }
  .terminal-dolny { flex: 1; min-height: 0; padding: 6px 0 2px 14px; overflow: hidden; }
</style>
