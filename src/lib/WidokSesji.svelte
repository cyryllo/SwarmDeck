<script lang="ts">
  // Jedna sesja na cały ekran, bez podziału (przejście z Pulpitu). Pasek z innymi sesjami jest w nagłówku okna.
  import { deck, KOLORY_STANU, pytanieAgenta } from "./deck.svelte";
  import { wepnij } from "./terminale";
  import { t } from "./i18n.svelte";

  const s = $derived(deck.sesja(deck.sesjaWidoku));
  const p = $derived(s ? deck.podsumowania[s.id] : undefined);
  const profil = $derived(s ? deck.profilSesji(s.id) : undefined);
  let kontener: HTMLDivElement | undefined = $state();

  $effect(() => {
    if (s && kontener) return wepnij(s.id, kontener);
  });

  function krotko(k: string) {
    return k.replace(/^\/home\/[^/]+/, "~");
  }
</script>

{#if s}
  <section class:czeka={s.stan === "czeka"} aria-label={s.nazwa}>
    <div class="naglowek" style:--kolor={s.kolor}>
      <span class="kropka" class:pulsuje={s.stan === "pracuje"} style:background={KOLORY_STANU[s.stan]}></span>
      <b>{s.nazwa}</b>
      <span class="meta">{krotko(s.katalog)}{p?.galaz ? ` · ${p.galaz}` : ""} · {s.model ?? t(profil?.nazwa ?? s.profil)}</span>
      <span class="odstep"></span>
      <span class="stan" style:color={KOLORY_STANU[s.stan]} style:border-color={KOLORY_STANU[s.stan] + "55"}>{t(s.zakonczona ? "zakończona" : s.stan)}</span>
    </div>
    <div class="terminal" bind:this={kontener}></div>
    {#if s.stan === "czeka"}
      <div class="pytanie">
        <span>{p?.komunikat || pytanieAgenta(p?.linie) ? t("Sesja czeka: {pytanie}", { pytanie: p?.komunikat || pytanieAgenta(p?.linie) }) : t("Sesja czeka.")} {t("Odpowiedz w terminalu albo tutaj.")}</span>
        {#if profil?.zgoda}
          <button type="button" class="zezwol" onclick={() => deck.odpowiedz(s.id, true)}>{t("Zezwól")}</button>
          <button type="button" class="odrzuc" onclick={() => deck.odpowiedz(s.id, false)}>{t("Odrzuć")}</button>
        {/if}
      </div>
    {/if}
  </section>
{/if}

<style>
  section {
    flex: 1;
    min-height: 0;
    margin: 10px;
    display: flex;
    flex-direction: column;
    border-radius: 10px;
    overflow: hidden;
    border: 1px solid var(--ramka);
    background: var(--terminal);
  }
  section.czeka { border-color: #8a6a33; }
  .naglowek {
    height: 44px;
    flex: none;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 0 12px 0 14px;
    border-bottom: 1px solid var(--ramka);
    border-left: 6px solid var(--kolor);
    background: linear-gradient(90deg, color-mix(in srgb, var(--kolor) 20%, transparent), #22262b 55%);
  }
  .naglowek b { font-size: 16px; white-space: nowrap; }
  .meta { color: #a3abb5; font-family: var(--mono); font-size: 12px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; min-width: 0; }
  .kropka { width: 9px; height: 9px; border-radius: 5px; flex: none; }
  .kropka.pulsuje { box-shadow: 0 0 0 3px rgba(61, 174, 233, 0.25); }
  .odstep { flex: 1; }
  .stan { font-size: 12px; padding: 2px 10px; border-radius: 10px; border: 1px solid; white-space: nowrap; }
  .terminal { flex: 1; min-height: 0; padding: 10px 0 4px 16px; overflow: hidden; }
  .pytanie {
    flex: none;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px 16px;
    border-top: 1px solid #8a6a33;
    background: #2a2620;
  }
  .pytanie span { color: #f0d29a; flex: 1; min-width: 0; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .pytanie button { height: 30px; padding: 0 14px; border-radius: 6px; font-size: 12.5px; cursor: pointer; }
  .zezwol { border: none; background: var(--bursztyn); color: #241a08; font-weight: 700; }
  .odrzuc { border: 1px solid #6b3a3f; background: transparent; color: #f47c84; }
</style>
