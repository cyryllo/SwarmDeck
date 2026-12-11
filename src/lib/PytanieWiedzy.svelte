<script lang="ts">
  // Porównanie dwóch wersji pliku wiedzy i wybór jednej: plik projektu inny niż w bazie (drugi komputer, „Porównaj…”)
  // albo kopia konfliktu z Nextclouda / NAS-a. Odrzucona wersja trafia do .kosz/ bazy - nic nie ginie.
  import { api } from "./api";
  import { deck } from "./deck.svelte";
  import { t } from "./i18n.svelte";
  import { roznice } from "./rozmowa.svelte";
  import { nazwaPliku, wiedza, type PytanieWiedzy } from "./wiedza.svelte";

  let { p }: { p: PytanieWiedzy } = $props();

  // „-” = wersja lokalna / obecna, „+” = wersja z bazy / z kopii konfliktu
  let linie = $state<[string, string][]>([]);
  let daty = $state<[number, number]>([0, 0]);
  let blad = $state("");
  let pracuje = $state(false);

  const [sciezkaA, sciezkaB] = $derived(p.rodzaj === "plik" ? [p.lokalna, p.wBazie] : [p.oryginal, p.kopia]);

  $effect(() => {
    const [a, b] = [sciezkaA, sciezkaB];
    Promise.all([api.czytajPlik(a).catch(() => null), api.czytajPlik(b).catch(() => null)]).then(([x, y]) => {
      daty = [x?.zmieniony ?? 0, y?.zmieniony ?? 0];
      if (x?.binarny || y?.binarny || (x && x.tekst === null) || (y && y.tekst === null)) {
        linie = [[" ", t("(plik binarny albo za duży do porównania)")]];
        return;
      }
      linie = roznice(x?.tekst ?? "", y?.tekst ?? "");
    });
  });

  function data(ms: number) {
    return ms ? new Date(ms).toLocaleString([], { dateStyle: "short", timeStyle: "short" }) : "-";
  }

  function nastepne() {
    wiedza.pytania.shift();
  }

  async function wybierz(co: "a" | "b" | "pomin") {
    pracuje = true;
    blad = "";
    try {
      if (p.rodzaj === "plik") {
        if (co === "pomin") await api.wiedzaPomin(p.katalog, p.plik);
        else {
          const w = await api.wiedzaPolacz(p.katalog, p.nazwa, [p.plik], { [p.plik]: co === "b" ? "baza" : "lokalny" });
          if (w.bledy.length) throw new Error(w.bledy.join("\n"));
          deck.komunikat = t("Baza wiedzy: połączono {pliki}.", { pliki: nazwaPliku(p.plik) });
        }
        wiedza.odswiez(p.katalog);
      } else if (co !== "pomin") {
        await api.wiedzaRozwiaz(p.kopia, co === "a" ? "obecny" : "kopia");
      }
      nastepne();
    } catch (e) {
      blad = String(e);
    } finally {
      pracuje = false;
    }
  }
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="tlo" onkeydown={(e) => e.key === "Escape" && nastepne()}>
  <div class="okno" role="dialog" aria-label={t("Porównanie wersji")}>
    {#if p.rodzaj === "plik"}
      <h2>{t("Inny {plik} na tym komputerze", { plik: nazwaPliku(p.plik) })}</h2>
      <p class="opis">
        {t("Projekt {projekt} ma lokalną wersję, która różni się od wersji w bazie wiedzy.", { projekt: p.nazwa })}
        <br /><span class="minus">− {t("lokalny")} ({data(daty[0])})</span> · <span class="plus">+ {t("w bazie")} ({data(daty[1])})</span>
      </p>
    {:else}
      <h2>{t("Konflikt w bazie wiedzy")}</h2>
      <p class="opis">
        <code>{p.nazwa}</code> - {t("dwa komputery zmieniły ten plik naraz.")}
        <br /><span class="minus">− {t("obecny")} ({data(daty[0])})</span> · <span class="plus">+ {t("kopia z konfliktu")} ({data(daty[1])})</span>
      </p>
    {/if}
    <div class="diff">
      {#each linie as [znak, linia], i (i)}
        <div class:minus={znak === "-"} class:plus={znak === "+"}>{znak} {linia}</div>
      {:else}
        <div class="szary">{t("Treść jest taka sama.")}</div>
      {/each}
    </div>
    {#if blad}<p class="blad">{blad}</p>{/if}
    <div class="przyciski">
      <button type="button" class="drugi" disabled={pracuje} onclick={() => wybierz("pomin")}>{p.rodzaj === "plik" ? t("Pomiń ten plik") : t("Później")}</button>
      <span class="odstep"></span>
      {#if p.rodzaj === "plik"}
        <button type="button" class="drugi" disabled={pracuje} onclick={() => wybierz("a")}>{t("Zachowaj lokalny")}</button>
        <button type="button" class="glowny" disabled={pracuje} onclick={() => wybierz("b")}>{t("Weź z bazy")}</button>
      {:else}
        <button type="button" class="drugi" disabled={pracuje} onclick={() => wybierz("b")}>{t("Weź kopię z konfliktu")}</button>
        <button type="button" class="glowny" disabled={pracuje} onclick={() => wybierz("a")}>{t("Zachowaj obecny")}</button>
      {/if}
    </div>
    <p class="uwagi">{t("Odrzucona wersja trafia do .kosz/ w bazie - nic nie ginie.")}{wiedza.pytania.length > 1 ? " " + t("Pytań w kolejce: {n}", { n: wiedza.pytania.length - 1 }) : ""}</p>
  </div>
</div>

<style>
  .tlo { position: fixed; inset: 0; background: #0008; display: grid; place-items: center; z-index: 21; }
  .okno { width: 720px; max-height: 90vh; padding: 18px 20px; border-radius: 12px; background: var(--karta); border: 1px solid #353b43; box-shadow: 0 20px 60px #000a; display: flex; flex-direction: column; gap: 12px; }
  h2 { margin: 0; font-size: 15px; }
  .opis { margin: 0; color: var(--szary); font-size: 12px; line-height: 1.7; }
  code { font-family: var(--mono); font-size: 11.5px; color: var(--tekst-2); }
  .diff { flex: 1; min-height: 60px; max-height: 50vh; overflow: auto; padding: 8px 10px; border-radius: 7px; border: 1px solid var(--ramka); background: #15181b; font-family: var(--mono); font-size: 11.5px; line-height: 1.6; white-space: pre-wrap; word-break: break-word; user-select: text; color: var(--tekst-2); }
  .minus { color: #f28b82; }
  .plus { color: var(--zielony); }
  .szary { color: var(--szary); }
  .blad { margin: 0; color: #f47c84; font-size: 12px; white-space: pre-wrap; }
  .przyciski { display: flex; gap: 8px; }
  .odstep { flex: 1; }
  .przyciski button { height: 32px; padding: 0 14px; border-radius: 7px; font-size: 12.5px; cursor: pointer; }
  .drugi { border: 1px solid var(--ramka-jasna); background: #2c3138; }
  .glowny { border: none; background: var(--akcent); color: #0b1a24; font-weight: 700; }
  button:disabled { opacity: 0.5; cursor: default; }
  .uwagi { margin: 0; color: var(--szary-2); font-size: 11.5px; }
</style>
