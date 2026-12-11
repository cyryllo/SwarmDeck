<script lang="ts">
  // Edytor kodu (CodeMirror 6): numery linii, kolorowanie składni wg nazwy pliku, cofanie, szukanie (Ctrl+F),
  // Ctrl+S = zapisz. Treść z zewnątrz (plik zmieniony przez agenta) podmieniana tylko, gdy nie ma naszych zmian.
  import { basicSetup } from "codemirror";
  import { EditorView, keymap } from "@codemirror/view";
  import { Compartment, EditorState } from "@codemirror/state";
  import { LanguageDescription } from "@codemirror/language";
  import { languages } from "@codemirror/language-data";
  import { oneDark } from "@codemirror/theme-one-dark";
  import { onMount } from "svelte";

  let {
    tekst,
    nazwaPliku,
    naZmiane,
    naZapis,
    linia = null,
  }: { tekst: string; nazwaPliku: string; naZmiane: (t: string) => void; naZapis: () => void; linia?: number | null } = $props();

  let kontener: HTMLDivElement;
  let widok: EditorView | undefined;
  const jezyk = new Compartment();

  // kolory programu zamiast tła One Dark (reszta - kolory składni - zostaje)
  const motyw = EditorView.theme(
    {
      "&": { backgroundColor: "#15181b", height: "100%", fontSize: "12px" },
      ".cm-scroller": { fontFamily: '"JetBrains Mono", monospace', lineHeight: "1.6" },
      ".cm-gutters": { backgroundColor: "#15181b", borderRight: "1px solid #2c3138", color: "#6b737d" },
      ".cm-activeLine, .cm-activeLineGutter": { backgroundColor: "#ffffff08" },
    },
    { dark: true },
  );

  onMount(() => {
    widok = new EditorView({
      parent: kontener,
      state: EditorState.create({
        doc: tekst,
        extensions: [
          keymap.of([{ key: "Mod-s", preventDefault: true, run: () => (naZapis(), true) }]),
          basicSetup,
          oneDark,
          motyw,
          jezyk.of([]),
          EditorView.updateListener.of((u) => {
            if (u.docChanged) naZmiane(u.state.doc.toString());
          }),
        ],
      }),
    });
    return () => widok?.destroy();
  });

  // Język wg nazwy pliku (wczytywany leniwie - tylko potrzebny).
  $effect(() => {
    const opis = LanguageDescription.matchFilename(languages, nazwaPliku);
    if (!opis) {
      widok?.dispatch({ effects: jezyk.reconfigure([]) });
      return;
    }
    opis.load().then((j) => widok?.dispatch({ effects: jezyk.reconfigure(j) }));
  });

  // Skok do linii (klik w krok agenta z numerem linii): kursor na początku linii, linia na środku ekranu.
  // Raz na plik + linię - późniejsze zmiany treści (agent dalej pisze) nie przewijają z powrotem.
  let skok = "";
  $effect(() => {
    const [l, t, plik] = [linia, tekst, nazwaPliku];
    const klucz = `${plik}:${l}`;
    if (!widok || !l || skok === klucz || widok.state.doc.lines < l || widok.state.doc.toString() !== t) return;
    skok = klucz;
    const poz = widok.state.doc.line(l).from;
    widok.dispatch({ selection: { anchor: poz }, effects: EditorView.scrollIntoView(poz, { y: "center" }) });
  });

  // Nowa treść z zewnątrz (inny plik albo plik zmieniony na dysku).
  $effect(() => {
    const t = tekst;
    if (widok && widok.state.doc.toString() !== t) {
      widok.dispatch({ changes: { from: 0, to: widok.state.doc.length, insert: t } });
    }
  });
</script>

<div class="edytor" bind:this={kontener}></div>

<style>
  .edytor { height: 100%; min-height: 0; }
  .edytor :global(.cm-editor) { height: 100%; }
  .edytor :global(.cm-editor.cm-focused) { outline: none; }
</style>
