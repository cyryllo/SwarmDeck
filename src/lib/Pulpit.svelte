<script lang="ts">
  // Pulpit: kafelki WSZYSTKICH sesji (ze wszystkich zestawów) - najpierw czekające.
  import type { StanSesji } from "./api";
  import { deck, KOLEJNOSC_STANOW, KOLORY_STANU, opisCzasu, miejsceSesji } from "./deck.svelte";
  import { t } from "./i18n.svelte";

  let filtr = $state<StanSesji | null>(null);
  let teraz = $state(Date.now());

  $effect(() => {
    const t = setInterval(() => (teraz = Date.now()), 5000);
    return () => clearInterval(t);
  });

  const kafle = $derived(
    deck.sesje
      .filter((s) => !filtr || s.stan === filtr)
      .sort((a, b) => KOLEJNOSC_STANOW.indexOf(a.stan) - KOLEJNOSC_STANOW.indexOf(b.stan) || a.odKiedy - b.odKiedy),
  );

</script>

<main>
  <div class="gora">
    <div class="tytul">
      <h1>{t("Pulpit")}</h1>
      <p>{t("Wszystkie sesje naraz - najpierw czekające.")}</p>
    </div>
    {#each KOLEJNOSC_STANOW as st (st)}
      <button type="button" class="licznik" class:wybrany={filtr === st} title={t("Pokaż tylko: {stan}", { stan: t(st) })} onclick={() => (filtr = filtr === st ? null : st)}>
        <span class="kropka" style:background={KOLORY_STANU[st]}></span>
        <b>{deck.sesje.filter((s) => s.stan === st).length}</b>
        <span>{t(st)}</span>
      </button>
    {/each}
  </div>

  <div class="kafle">
    {#each kafle as s (s.id)}
      {@const p = deck.podsumowania[s.id]}
      {@const profil = deck.profilSesji(s.id)}
      {@const czeka = s.stan === "czeka"}
      <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
      <article class:czeka aria-label={s.nazwa} oncontextmenu={(e) => deck.pokazMenuSesji(e, s.id)}>
        <div class="pasek" style:background={s.kolor}></div>
        <div class="tresc">
          <div class="naglowek">
            <span class="kropka" class:pulsuje={s.stan === "pracuje"} style:background={KOLORY_STANU[s.stan]}></span>
            <b class="nazwa">{s.nazwa}</b>
            <span class="stan" style:color={KOLORY_STANU[s.stan]} style:border-color={KOLORY_STANU[s.stan] + "55"}>{t(s.zakonczona ? "zakończona" : s.stan)}</span>
          </div>
          <div class="meta">
            {miejsceSesji(s)}{p?.galaz ? ` · ${p.galaz}` : ""} · {s.model ?? t(profil?.nazwa ?? s.profil)} · {opisCzasu(s, teraz)}
          </div>
          <div class="zadanie">{p?.polecenie || t("(brak zadania)")}</div>
          <!-- Ostatnie wiersze ekranu: kroki agenta albo (gdy czeka) jego pytanie. -->
          <div class="ekran" class:pytanie={czeka}>
            {#each p?.linie ?? [] as l, i (i)}<div>{l}</div>{/each}
          </div>
          <div class="przyciski">
            {#if czeka && profil?.zgoda}
              <button type="button" class="zezwol" onclick={() => deck.odpowiedz(s.id, true)}>{t("Zezwól")}</button>
              <button type="button" class="odrzuc" onclick={() => deck.odpowiedz(s.id, false)}>{t("Odrzuć")}</button>
            {/if}
            <span class="odstep"></span>
            <button type="button" class="drugi" title={t("Pokaż w zestawie „{nazwa}”", { nazwa: deck.zestaw(s.zestaw)?.nazwa ?? "" })} onclick={() => deck.otworz(s.id)}>{t("W panelach")}</button>
            <button type="button" class="drugi" title={t("Otwiera tę sesję w jednym oknie, bez podziału")} onclick={() => deck.pokazSesje(s.id)}>{t("Przejdź do sesji")}</button>
          </div>
        </div>
      </article>
    {:else}
      <div class="pusto">{filtr ? t("Żadna sesja nie jest w stanie „{stan}”.", { stan: t(filtr) }) : t("Brak sesji. Kliknij „+ Nowa sesja”.")}</div>
    {/each}
  </div>
</main>

<style>
  main { flex: 1; min-height: 0; overflow: auto; padding: 20px 24px; display: flex; flex-direction: column; gap: 16px; }
  .gora { display: flex; align-items: flex-end; gap: 12px; }
  .tytul { flex: 1; }
  h1 { margin: 0; font-size: 24px; }
  .tytul p { margin: 4px 0 0; color: #a3abb5; }
  .licznik {
    display: flex;
    align-items: center;
    gap: 8px;
    height: 48px;
    padding: 0 14px;
    border-radius: 10px;
    cursor: pointer;
    background: var(--karta);
    border: 1px solid #353b43;
  }
  .licznik.wybrany { background: var(--akcent-tlo); border-color: var(--akcent); }
  .licznik b { font-size: 22px; }
  .licznik span:last-child { color: #a3abb5; font-size: 12px; }
  .kropka { width: 9px; height: 9px; border-radius: 5px; flex: none; }
  .kropka.pulsuje { box-shadow: 0 0 0 3px rgba(61, 174, 233, 0.25); }
  .kafle { display: grid; grid-template-columns: repeat(auto-fill, minmax(400px, 1fr)); gap: 14px; align-content: start; }
  article {
    display: flex;
    flex-direction: column;
    border-radius: 10px;
    overflow: hidden;
    min-height: 240px;
    background: var(--karta);
    border: 1px solid #353b43;
  }
  article.czeka { border-color: #8a6a33; }
  .pasek { height: 5px; flex: none; }
  .tresc { padding: 12px 14px 14px; display: flex; flex-direction: column; gap: 8px; flex: 1; min-width: 0; }
  .naglowek { display: flex; align-items: center; gap: 8px; }
  .nazwa { font-size: 14px; flex: 1; min-width: 0; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .stan { font-size: 11px; padding: 1px 8px; border-radius: 9px; border: 1px solid; white-space: nowrap; }
  .meta { color: var(--szary); font-family: var(--mono); font-size: 11px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .zadanie { font-size: 12.5px; line-height: 1.45; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .ekran {
    background: #15181b;
    border-radius: 6px;
    padding: 7px 9px;
    font-family: var(--mono);
    font-size: 11px;
    line-height: 1.55;
    color: #a3abb5;
    min-height: 48px;
    border: 1px solid transparent;
  }
  .ekran div { white-space: pre; overflow: hidden; text-overflow: ellipsis; }
  .ekran.pytanie { border-color: #8a6a33; background: #2a2620; color: #f0d29a; }
  .przyciski { display: flex; gap: 6px; margin-top: auto; }
  .przyciski button { height: 28px; padding: 0 12px; border-radius: 6px; font-size: 12px; cursor: pointer; }
  .zezwol { border: none; background: var(--bursztyn); color: #241a08; font-weight: 700; }
  .odrzuc { border: 1px solid #6b3a3f; background: transparent; color: #f47c84; }
  .drugi { border: 1px solid var(--ramka-jasna); background: #2c3138; }
  .odstep { flex: 1; }
  .pusto { color: var(--szary); padding: 20px 0; }
</style>
