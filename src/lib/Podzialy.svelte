<script lang="ts">
  // Uchwyty na granicach paneli: przeciągnij, żeby zmienić szerokość / wysokość; podwójny klik = równe panele.
  // Leżą w odstępach siatki (8 px) nad panelami; proporcje zapamiętuje zestaw (osobno dla każdego układu).
  import { deck } from "./deck.svelte";
  import { t } from "./i18n.svelte";

  let { siatkaEl }: { siatkaEl: HTMLElement | undefined } = $props();

  const ODSTEP = 8; // padding i gap siatki w App.svelte
  const MIN = 140; // najmniejszy panel w px

  const p = $derived(deck.podzial);

  /** Pozycja granicy po elemencie i (w % i px), jak w CSS: padding + część miejsca bez odstępów + odstępy. */
  function pozycja(fr: number[], i: number) {
    const s = fr.reduce((a, b) => a + b, 0);
    const do_i = fr.slice(0, i + 1).reduce((a, b) => a + b, 0) / s;
    return `calc(${ODSTEP}px + (100% - ${2 * ODSTEP + ODSTEP * (fr.length - 1)}px) * ${do_i} + ${ODSTEP * i + ODSTEP / 2 - 3}px)`;
  }

  function ciagnij(e: PointerEvent, os: "kol" | "wier", i: number) {
    if (!siatkaEl) return;
    e.preventDefault();
    const uchwyt = e.currentTarget as HTMLElement;
    uchwyt.setPointerCapture(e.pointerId);
    const r = siatkaEl.getBoundingClientRect();
    const fr = [...p[os]];
    const s = fr.reduce((a, b) => a + b, 0);
    const rozmiar = (os === "kol" ? r.width : r.height) - 2 * ODSTEP - ODSTEP * (fr.length - 1);
    const px = fr.map((f) => (rozmiar * f) / s);
    const poczatek = ODSTEP + px.slice(0, i).reduce((a, b) => a + b, 0) + ODSTEP * i; // początek panelu i
    const para = px[i] + px[i + 1];
    const ruch = (ev: PointerEvent) => {
      const pos = (os === "kol" ? ev.clientX - r.left : ev.clientY - r.top) - poczatek - ODSTEP / 2;
      const nowy = Math.min(Math.max(pos, MIN), para - MIN);
      const suma = fr[i] + fr[i + 1];
      const wynik = [...fr];
      wynik[i] = (suma * nowy) / para;
      wynik[i + 1] = suma - wynik[i];
      deck.ustawPodzial({ ...p, [os]: wynik });
    };
    const koniec = () => {
      uchwyt.removeEventListener("pointermove", ruch);
      uchwyt.removeEventListener("pointerup", koniec);
    };
    uchwyt.addEventListener("pointermove", ruch);
    uchwyt.addEventListener("pointerup", koniec);
  }

  function rowno(os: "kol" | "wier") {
    deck.ustawPodzial({ ...p, [os]: p[os].map(() => 1) });
  }
</script>

{#if !deck.z.pelny}
  {#each p.kol.slice(0, -1) as _, i (i)}
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div class="uchwyt pionowy" style:left={pozycja(p.kol, i)} title={t("Przeciągnij, żeby zmienić szerokość · podwójny klik = równe")}
      onpointerdown={(e) => ciagnij(e, "kol", i)} ondblclick={() => rowno("kol")}></div>
  {/each}
  {#each p.wier.slice(0, -1) as _, i (i)}
    <!-- w układzie 1+2 wiersze dzielą tylko prawą kolumnę -->
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div class="uchwyt poziomy" style:top={pozycja(p.wier, i)} style:left={deck.z.uklad === "1+2" ? pozycja(p.kol, 0) : "0"}
      title={t("Przeciągnij, żeby zmienić wysokość · podwójny klik = równe")}
      onpointerdown={(e) => ciagnij(e, "wier", i)} ondblclick={() => rowno("wier")}></div>
  {/each}
{/if}

<style>
  .uchwyt { position: absolute; z-index: 3; }
  .uchwyt::after { content: ""; position: absolute; border-radius: 2px; background: transparent; transition: background 0.15s; }
  .uchwyt:hover::after { background: var(--akcent); }
  .pionowy { top: 8px; bottom: 8px; width: 6px; cursor: col-resize; }
  .pionowy::after { left: 2px; width: 2px; top: 0; bottom: 0; }
  .poziomy { right: 0; height: 6px; cursor: row-resize; }
  .poziomy::after { top: 2px; height: 2px; left: 8px; right: 8px; }
</style>
