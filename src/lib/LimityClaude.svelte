<script lang="ts">
  // Kafel na dole Pulpitu: limity planu Claude (Pro / Max) - zużycie limitu 5-godzinnego i tygodniowego, kiedy się
  // odnowią. Dane z paska stanu Claude Code (przychodzą po każdej odpowiedzi Claude w którejś sesji), wspólne dla konta.
  import type { OknoLimitu } from "./api";
  import { deck } from "./deck.svelte";
  import { t } from "./i18n.svelte";

  let { teraz }: { teraz: number } = $props();

  const l = $derived(deck.limity);
  const saClaude = $derived(deck.sesje.some((s) => s.profil === "claude"));

  /** „2 h 14 min”, „3 dni 5 h”, „40 min” - ile zostało do chwili `ms`. */
  function zaIle(ms: number) {
    const min = Math.max(1, Math.round((ms - teraz) / 60000));
    if (min < 60) return t("{n} min", { n: min });
    const h = Math.floor(min / 60);
    if (h < 24) return t("{h} h {m} min", { h, m: min % 60 });
    const d = Math.floor(h / 24);
    return d === 1 ? t("1 dzień {h} h", { h: h % 24 }) : t("{d} dni {h} h", { d, h: h % 24 });
  }

  function okno(o: OknoLimitu | null) {
    if (!o) return null;
    const koniec = o.odnowienie * 1000;
    const odnowiony = koniec > 0 && koniec <= teraz;
    const procent = odnowiony ? 0 : Math.round(o.procent);
    return {
      procent,
      odnowiony,
      poziom: procent >= 95 ? "pelny" : procent >= 80 ? "wysoki" : "",
      opis: odnowiony ? t("odnowiony") : koniec ? t("odnowi się za {czas}", { czas: zaIle(koniec) }) : "",
      kiedy: koniec ? new Date(koniec).toLocaleString() : "",
    };
  }

  const okna = $derived(l ? [
    { nazwa: t("5 h"), dymek: t("Limit sesji (5 godzin)"), o: okno(l.piec_godzin) },
    { nazwa: t("Tydzień"), dymek: t("Limit tygodniowy"), o: okno(l.tydzien) },
  ] : []);

  const wiek = $derived(l ? Math.max(0, Math.round((teraz - l.czas) / 60000)) : 0);
  const zrodlo = $derived(l ? deck.sesja(l.sesja)?.nazwa : undefined);
</script>

{#if l || saClaude}
  <section class="limity" aria-label={t("Limity planu Claude")}>
    <span class="tytul" title={t("Plan Pro / Max - wspólne dla wszystkich sesji Claude. Dane z paska stanu Claude Code, po każdej odpowiedzi.")}>{t("Limity Claude")}</span>
    {#if l}
      {#each okna as w (w.nazwa)}
        {#if w.o}
          <span class="okno" title={w.o.kiedy ? `${w.dymek} · ${t("odnowienie: {kiedy}", { kiedy: w.o.kiedy })}` : w.dymek}>
            <span class="nazwa">{w.nazwa}</span>
            <span class="pasek"><span class="wypelnienie {w.o.poziom}" style:width="{w.o.procent}%"></span></span>
            <b class={w.o.poziom}>{w.o.odnowiony ? "—" : `${w.o.procent}%`}</b>
            <span class="opis">{w.o.opis}</span>
          </span>
        {/if}
      {/each}
      <span class="odstep"></span>
      <span class="wiek" title={zrodlo ? t("Z sesji „{nazwa}”", { nazwa: zrodlo }) : ""}>
        {wiek < 1 ? t("dane z tej chwili") : t("dane sprzed {czas}", { czas: wiek < 60 ? t("{n} min", { n: wiek }) : t("{h} h", { h: Math.floor(wiek / 60) }) })}
      </span>
    {:else}
      <span class="brak">{t("Brak danych - pojawią się po pierwszej odpowiedzi Claude (plan Pro / Max; przy kluczu API limitów planu nie ma).")}</span>
    {/if}
  </section>
{/if}

<style>
  .limity { flex: none; margin-top: auto; display: flex; align-items: center; gap: 22px; min-height: 44px; padding: 8px 16px; border-radius: 10px; background: var(--karta); border: 1px solid #353b43; }
  .tytul { font-size: 12.5px; font-weight: 600; white-space: nowrap; cursor: help; }
  .okno { display: flex; align-items: center; gap: 8px; white-space: nowrap; }
  .nazwa { color: var(--szary); font-size: 12px; }
  .pasek { width: 140px; height: 6px; border-radius: 3px; background: #15181b; overflow: hidden; }
  .wypelnienie { display: block; height: 100%; border-radius: 3px; background: var(--akcent); }
  .wypelnienie.wysoki { background: var(--bursztyn); }
  .wypelnienie.pelny { background: #f47c84; }
  b { font-size: 13px; min-width: 34px; }
  b.wysoki { color: var(--bursztyn); }
  b.pelny { color: #f47c84; }
  .opis, .wiek, .brak { color: var(--szary); font-size: 11.5px; }
  .odstep { flex: 1; }
  .wiek { white-space: nowrap; }
</style>
