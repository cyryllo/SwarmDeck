<script lang="ts">
  // „Historia” w dolnym pasku okna: wcześniejsze rozmowy agenta w tym projekcie (ACP session/list) - klik wczytuje
  // rozmowę w tym samym panelu (session/load); „Nowa rozmowa” zaczyna od zera. Lista od agenta: Claude Code
  // pokazuje swoje rozmowy z terminala i okna, czat Ollama / LiteLLM - zapisane rozmowy SwarmDecka.
  import { onMount } from "svelte";
  import { api } from "./api";
  import { deck, type Sesja } from "./deck.svelte";
  import { t } from "./i18n.svelte";

  let { s, zamknij }: { s: Sesja; zamknij: () => void } = $props();

  type Rozmowa = { sessionId: string; title?: string | null; updatedAt?: string | null };
  let lista = $state<Rozmowa[] | null>(null);
  let blad = $state("");

  onMount(() => {
    api.acpRozmowy(s.id).then((l) => (lista = l)).catch((e) => ((blad = String(e)), (lista = [])));
  });

  function kiedy(iso?: string | null) {
    if (!iso) return "";
    const d = new Date(iso);
    if (Number.isNaN(d.getTime())) return "";
    const dzis = new Date();
    const wczoraj = new Date(dzis.getTime() - 86_400_000);
    const godzina = d.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
    if (d.toDateString() === dzis.toDateString()) return t("dziś {godzina}", { godzina });
    if (d.toDateString() === wczoraj.toDateString()) return t("wczoraj {godzina}", { godzina });
    return d.toLocaleDateString([], { day: "numeric", month: "short", year: d.getFullYear() === dzis.getFullYear() ? undefined : "numeric" });
  }

  function wybierz(id: string | null) {
    zamknij();
    if (id !== s.sesjaAgenta) deck.wznowRozmowe(s.id, id);
  }
</script>

<svelte:window onkeydown={(e) => e.key === "Escape" && zamknij()} />

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="tlo" onclick={zamknij}></div>
<div class="historia" role="dialog" aria-label={t("Historia rozmów")}>
  <div class="tytul">{t("Rozmowy w tym projekcie")}</div>
  <button type="button" class="nowa" onclick={() => wybierz(null)}>+ {t("Nowa rozmowa")}</button>
  <div class="lista">
    {#if lista === null}
      <div class="pusto">{t("Wczytuję…")}</div>
    {:else}
      {#each lista as r (r.sessionId)}
        {@const ta = r.sessionId === s.sesjaAgenta}
        <button type="button" class="rozmowa" class:ta onclick={() => wybierz(r.sessionId)} title={ta ? t("Ta rozmowa") : t("Wczytaj tę rozmowę w tym panelu")}>
          <span class="nazwa">{r.title?.trim() || t("(bez tytułu)")}</span>
          <span class="kiedy">{ta ? t("ta rozmowa") : kiedy(r.updatedAt)}</span>
        </button>
      {:else}
        <div class="pusto">{blad || t("Brak wcześniejszych rozmów.")}</div>
      {/each}
    {/if}
  </div>
</div>

<style>
  .tlo { position: fixed; inset: 0; z-index: 14; }
  .historia { position: absolute; left: 0; bottom: calc(100% + 6px); z-index: 15; width: 440px; max-width: calc(100vw - 40px); padding: 6px; border-radius: 9px; border: 1px solid #4a525c; background: var(--karta); box-shadow: 0 12px 30px #000a; display: flex; flex-direction: column; gap: 2px; }
  .tytul { padding: 4px 8px 6px; color: var(--szary); font-size: 11px; font-weight: 600; letter-spacing: 0.04em; text-transform: uppercase; }
  .lista { max-height: 320px; overflow: auto; display: flex; flex-direction: column; gap: 2px; }
  button { display: flex; align-items: center; gap: 10px; min-height: 30px; padding: 0 10px; border: none; border-radius: 6px; background: transparent; color: var(--tekst-2); font-size: 12.5px; text-align: left; cursor: pointer; }
  button:hover { background: #ffffff10; color: var(--tekst); }
  .nowa { color: var(--akcent-jasny); }
  .rozmowa.ta { background: var(--akcent-tlo); color: var(--tekst); }
  .nazwa { flex: 1; min-width: 0; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .kiedy { flex: none; color: var(--szary); font-size: 11.5px; }
  .pusto { padding: 10px; color: var(--szary); font-size: 12px; }
</style>
