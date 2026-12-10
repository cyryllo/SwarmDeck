<script lang="ts">
  // Zwarty kafel u góry Pulpitu, obok liczników stanów: limity planu Claude (Pro / Max) - zużycie limitu 5-godzinnego
  // i tygodniowego; kiedy się odnowią i skąd dane - w dymku. Dane z paska stanu Claude Code (po każdej odpowiedzi
  // Claude w którejś sesji), wspólne dla konta. Tu kiedyś staną też limity innych agentów (np. Codex).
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

  /** Dymek kafla: oba okna z czasem odnowienia, wiek danych i skąd są. */
  const dymek = $derived.by(() => {
    if (!l) return t("Brak danych - pojawią się po pierwszej odpowiedzi Claude (plan Pro / Max; przy kluczu API limitów planu nie ma).");
    const linie = [t("Limity planu Claude (Pro / Max) - wspólne dla wszystkich sesji Claude.")];
    for (const w of okna) if (w.o) linie.push(`${w.dymek}: ${w.o.odnowiony ? t("odnowiony") : `${w.o.procent}%`}${w.o.opis && !w.o.odnowiony ? ` · ${w.o.opis}` : ""}`);
    const czas = wiek < 1 ? t("dane z tej chwili") : t("dane sprzed {czas}", { czas: wiek < 60 ? t("{n} min", { n: wiek }) : t("{h} h", { h: Math.floor(wiek / 60) }) });
    linie.push(zrodlo ? `${czas} · ${t("Z sesji „{nazwa}”", { nazwa: zrodlo })}` : czas);
    return linie.join("\n");
  });
</script>

{#if l || saClaude}
  <!-- zwarty kafel obok liczników stanów: dwa paski z procentami, reszta w dymku -->
  <section class="limity" aria-label={t("Limity planu Claude")} title={dymek}>
    <span class="tytul">Claude</span>
    {#if l}
      <span class="okna">
        {#each okna as w (w.nazwa)}
          {#if w.o}
            <span class="okno">
              <span class="nazwa">{w.nazwa}</span>
              <span class="pasek"><span class="wypelnienie {w.o.poziom}" style:width="{w.o.procent}%"></span></span>
              <b class={w.o.poziom}>{w.o.odnowiony ? "—" : `${w.o.procent}%`}</b>
            </span>
          {/if}
        {/each}
      </span>
    {:else}
      <span class="brak">{t("brak danych")}</span>
    {/if}
  </section>
{/if}

<style>
  .limity { flex: none; height: 48px; box-sizing: border-box; display: flex; align-items: center; gap: 12px; padding: 0 14px; border-radius: 10px; background: var(--karta); border: 1px solid #353b43; cursor: help; }
  .tytul { font-size: 12px; font-weight: 600; white-space: nowrap; }
  .okna { display: flex; flex-direction: column; gap: 3px; }
  .okno { display: flex; align-items: center; gap: 6px; white-space: nowrap; }
  .nazwa { width: 44px; color: var(--szary); font-size: 11px; }
  .pasek { width: 70px; height: 5px; border-radius: 3px; background: #15181b; overflow: hidden; }
  .wypelnienie { display: block; height: 100%; border-radius: 3px; background: var(--akcent); }
  .wypelnienie.wysoki { background: var(--bursztyn); }
  .wypelnienie.pelny { background: #f47c84; }
  b { min-width: 30px; font-size: 11.5px; text-align: right; }
  b.wysoki { color: var(--bursztyn); }
  b.pelny { color: #f47c84; }
  .brak { color: var(--szary); font-size: 11.5px; }
</style>
