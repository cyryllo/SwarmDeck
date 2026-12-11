<script lang="ts">
  // Fioletowa książka w nagłówku sesji: wiedza projektu (CLAUDE.md, notatki, pamięć Claude) jest w bazie wiedzy.
  // Bursztynowa - w folderze projektu w bazie są kopie konfliktów. Klik otwiera folder projektu w bazie.
  import { openPath } from "@tauri-apps/plugin-opener";
  import { t } from "./i18n.svelte";
  import { nazwaPliku, wiedza } from "./wiedza.svelte";

  let { katalog }: { katalog: string } = $props();

  const stan = $derived(wiedza.stany[katalog]);

  function czas(s: number) {
    return new Date(s * 1000).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
  }

  const dymek = $derived.by(() => {
    if (!stan?.folder) return "";
    const linie = [`${t("Wiedza w bazie")} - ${stan.folder}`, stan.pliki.map(nazwaPliku).join(", ")];
    const s = wiedza.synchronizacja;
    if (wiedza.ustawienia?.ustawienia.tryb === "nas" && s) {
      linie.push(s.dostepny ? t("NAS: zsynchronizowane {czas}", { czas: czas(s.czas) }) : t("NAS niedostępny - pracujesz na lokalnej kopii"));
    }
    if (stan.konflikty) linie.push(t("Konflikty w bazie: {n} - Ustawienia → Baza wiedzy", { n: stan.konflikty }));
    linie.push(t("Klik - otwórz folder w bazie"));
    return linie.join("\n");
  });
</script>

{#if stan?.pliki.length && stan.folder}
  <button
    type="button"
    class="znak"
    class:konflikt={stan.konflikty > 0}
    title={dymek}
    aria-label={t("Wiedza w bazie")}
    onclick={(e) => (e.stopPropagation(), openPath(stan.folder!).catch(() => {}))}
  >
    <svg viewBox="0 0 24 24" width="13" height="13" aria-hidden="true"><path d="M4 5a2 2 0 0 1 2-2h13v16H6a2 2 0 0 0-2 2z" /><path d="M4 21V5" /><path d="M8 7h7" /></svg>
  </button>
{/if}

<style>
  .znak { width: 22px; height: 22px; flex: none; display: grid; place-items: center; border: none; border-radius: 5px; background: #2a2340; color: #b49cf0; cursor: pointer; padding: 0; }
  .znak:hover { background: #352b52; color: #d6c8fa; }
  .znak.konflikt { background: #3a2f1a; color: var(--bursztyn); }
  .znak svg { fill: none; stroke: currentColor; stroke-width: 2; stroke-linecap: round; stroke-linejoin: round; }
</style>
