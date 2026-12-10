<script lang="ts">
  // Pytania agenta po kolei (formularz ACP „elicitation”, np. AskUserQuestion z Claude Code): jedno pytanie na raz,
  // odpowiedzi jako przyciski (jeden wybór - od razu dalej), „inna odpowiedź”, Wstecz / Dalej / Wyślij / Pomiń.
  // Przyklejone nad polem wiadomości panelu okienkowego, żeby nie uciekło przy przewijaniu rozmowy.
  import { deck } from "./deck.svelte";
  import type { Pytanie } from "./rozmowa.svelte";
  import { t } from "./i18n.svelte";

  let { id, numer, pytania }: { id: string; numer: number; pytania: Pytanie[] } = $props();

  let krok = $state(0);
  let odp = $state<Record<string, string | string[] | boolean | number>>({});
  let inne = $state<Record<string, string>>({});
  const p = $derived(pytania[krok]);
  const ostatnie = $derived(krok >= pytania.length - 1);

  function odpowiedziane(q: Pytanie) {
    const v = odp[q.klucz];
    return (Array.isArray(v) ? v.length > 0 : v !== undefined && v !== "") || !!(q.inny && inne[q.inny]?.trim());
  }

  function wybierz(q: Pytanie, wartosc: string) {
    if (q.rodzaj === "wiele") {
      const v = (odp[q.klucz] as string[] | undefined) ?? [];
      odp[q.klucz] = v.includes(wartosc) ? v.filter((x) => x !== wartosc) : [...v, wartosc];
      return;
    }
    odp[q.klucz] = odp[q.klucz] === wartosc ? "" : wartosc;
    // jeden wybór - od razu następne pytanie (na ostatnim zostajemy: Wyślij)
    if (odp[q.klucz] && !ostatnie) setTimeout(() => krok++, 160);
  }

  function zaznaczone(q: Pytanie, wartosc: string) {
    const v = odp[q.klucz];
    return Array.isArray(v) ? v.includes(wartosc) : v === wartosc;
  }

  function opis(q: Pytanie) {
    const v = odp[q.klucz];
    const czesci: string[] = [];
    if (Array.isArray(v) ? v.length : v !== undefined && v !== "") {
      czesci.push(Array.isArray(v) ? v.join(", ") : typeof v === "boolean" ? (v ? t("Tak") : t("Nie")) : String(v));
    }
    if (q.inny && inne[q.inny]?.trim()) czesci.push(inne[q.inny].trim());
    return czesci.join(" · ") || t("(bez odpowiedzi)");
  }

  function wyslij() {
    const tresc: Record<string, unknown> = {};
    for (const q of pytania) {
      const v = odp[q.klucz];
      if (Array.isArray(v) ? v.length : v !== undefined && v !== "") tresc[q.klucz] = v;
      if (q.inny && inne[q.inny]?.trim()) tresc[q.inny] = inne[q.inny].trim();
    }
    deck.pytaniaOkno(id, numer, tresc, pytania.map((q) => `${q.tytul}: ${opis(q)}`).join("\n"));
  }

  function klawisz(e: KeyboardEvent) {
    // cyfry wybierają odpowiedź (poza polami tekstowymi)
    if (e.target instanceof HTMLInputElement || e.target instanceof HTMLTextAreaElement) {
      if (e.key === "Enter" && !e.shiftKey) {
        e.preventDefault();
        ostatnie ? wyslij() : krok++;
      }
      return;
    }
    const n = Number(e.key);
    if (p && n >= 1 && n <= p.opcje.length) wybierz(p, p.opcje[n - 1].wartosc);
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<section class="pytania" aria-label={t("Pytania agenta")} onkeydown={klawisz}>
  <div class="gora">
    <b>{t("Pytania agenta")}</b>
    {#if pytania.length > 1}
      <span class="licznik">{t("{n} z {z}", { n: krok + 1, z: pytania.length })}</span>
      <span class="kropki">
        {#each pytania as q, i (q.klucz)}
          <button type="button" class="kropka" class:biezaca={i === krok} class:gotowa={odpowiedziane(q)} aria-label={t("Pytanie {n}", { n: i + 1 })} title={q.tytul} onclick={() => (krok = i)}></button>
        {/each}
      </span>
    {/if}
    <span class="odstep"></span>
    <button type="button" class="link" title={t("Agent dostanie informację, że pominąłeś pytania")} onclick={() => deck.pytaniaOkno(id, numer, null, "")}>{t("Pomiń")}</button>
  </div>

  {#if p}
    <div class="pytanie">
      <span class="tresc">{p.tytul}</span>
      {#if p.opis}<span class="opis">{p.opis}</span>{/if}
      {#if p.rodzaj === "wiele"}<span class="opis">{t("Możesz wybrać kilka.")}</span>{/if}
    </div>

    {#if p.rodzaj === "jeden" || p.rodzaj === "wiele"}
      <div class="opcje">
        {#each p.opcje as o, i (o.wartosc)}
          <button type="button" class="opcja" class:wybrana={zaznaczone(p, o.wartosc)} class:wiele={p.rodzaj === "wiele"} onclick={() => wybierz(p, o.wartosc)}>
            <span class="znak">{p.rodzaj === "wiele" ? (zaznaczone(p, o.wartosc) ? "☑" : "☐") : i + 1}</span>
            <span class="tekst"><span>{o.tytul}</span>{#if o.opis}<small>{o.opis}</small>{/if}</span>
          </button>
        {/each}
      </div>
    {:else if p.rodzaj === "taknie"}
      <div class="opcje rzad">
        <button type="button" class="opcja" class:wybrana={odp[p.klucz] === true} onclick={() => ((odp[p.klucz] = true), !ostatnie && setTimeout(() => krok++, 160))}>{t("Tak")}</button>
        <button type="button" class="opcja" class:wybrana={odp[p.klucz] === false} onclick={() => ((odp[p.klucz] = false), !ostatnie && setTimeout(() => krok++, 160))}>{t("Nie")}</button>
      </div>
    {:else if p.rodzaj === "liczba"}
      <input class="pole" type="number" value={odp[p.klucz] ?? ""} oninput={(e) => (odp[p.klucz] = e.currentTarget.valueAsNumber)} />
    {:else}
      <textarea class="pole" rows="2" value={(odp[p.klucz] as string) ?? ""} oninput={(e) => (odp[p.klucz] = e.currentTarget.value)} placeholder={t("Twoja odpowiedź…")}></textarea>
    {/if}

    {#if p.inny}
      <input class="pole" value={inne[p.inny] ?? ""} oninput={(e) => p.inny && (inne[p.inny] = e.currentTarget.value)} placeholder={p.rodzaj === "wiele" ? t("Inna odpowiedź - dojdzie do zaznaczonych (opcjonalnie)") : t("Inna odpowiedź albo uwaga do wybranej (opcjonalnie)")} />
    {/if}
  {/if}

  <div class="dol">
    <button type="button" class="drugi" disabled={krok === 0} onclick={() => krok--}>← {t("Wstecz")}</button>
    <span class="odstep"></span>
    {#if ostatnie}
      <button type="button" class="glowny" onclick={wyslij}>{t("Wyślij odpowiedzi")}</button>
    {:else}
      <button type="button" class="drugi" onclick={() => krok++}>{t("Dalej")} →</button>
    {/if}
  </div>
</section>

<style>
  .pytania { flex: none; max-height: 62%; overflow: auto; margin: 0 10px 8px; padding: 10px 12px; border-radius: 9px; border: 1px solid #8a6a33; background: #2a2620; display: flex; flex-direction: column; gap: 8px; }
  .gora { display: flex; align-items: center; gap: 8px; color: #f0d29a; font-size: 12.5px; }
  .licznik { color: var(--szary); font-size: 12px; }
  .kropki { display: flex; gap: 4px; }
  .kropka { width: 8px; height: 8px; padding: 0; border-radius: 4px; border: 1px solid #8a6a33; background: transparent; cursor: pointer; }
  .kropka.gotowa { background: #8a6a33; }
  .kropka.biezaca { border-color: var(--bursztyn); background: var(--bursztyn); }
  .odstep { flex: 1; }
  .link { border: none; background: none; padding: 0; color: var(--szary); font-size: 12px; cursor: pointer; text-decoration: underline; }
  .pytanie { display: flex; flex-direction: column; gap: 2px; }
  .tresc { color: var(--tekst); font-size: 14px; font-weight: 600; line-height: 1.4; }
  .opis { color: var(--szary); font-size: 12px; }
  .opcje { display: flex; flex-direction: column; gap: 4px; }
  .opcje.rzad { flex-direction: row; }
  .opcja { display: flex; align-items: center; gap: 10px; min-height: 34px; padding: 5px 10px; border-radius: 7px; border: 1px solid #4a4030; background: #1f1d19; color: var(--tekst-2); font-size: 13px; text-align: left; cursor: pointer; }
  .opcja:hover { border-color: #8a6a33; }
  .opcja.wybrana { border-color: var(--bursztyn); background: #3a301c; color: var(--tekst); }
  .znak { flex: none; width: 18px; height: 18px; border-radius: 5px; display: grid; place-items: center; background: #ffffff12; color: var(--szary); font-size: 11px; }
  .opcja.wiele .znak { background: none; font-size: 15px; }
  .opcja.wybrana .znak { background: var(--bursztyn); color: #241a08; }
  .opcja.wiele.wybrana .znak { background: none; color: var(--bursztyn); }
  .tekst { display: flex; flex-direction: column; min-width: 0; }
  .tekst small { color: var(--szary); font-size: 11.5px; }
  .pole { width: 100%; box-sizing: border-box; min-height: 30px; padding: 6px 10px; border-radius: 7px; border: 1px solid #4a4030; background: #15181b; color: var(--tekst); font-family: inherit; font-size: 13px; outline: none; resize: vertical; }
  .pole:focus { border-color: var(--bursztyn); }
  .dol { display: flex; align-items: center; gap: 8px; }
  .drugi, .glowny { height: 28px; padding: 0 12px; border-radius: 6px; font-size: 12px; cursor: pointer; }
  .drugi { border: 1px solid #4a4030; background: transparent; color: var(--tekst-2); }
  .drugi:disabled { opacity: 0.4; cursor: default; }
  .glowny { border: none; background: var(--bursztyn); color: #241a08; font-weight: 700; }
</style>
