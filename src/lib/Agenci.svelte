<script lang="ts">
  // Ekran „Agenci” (makieta Agenci.dc.html): katalog agentów konsolowych - instalacja, aktualizacja, odinstalowanie
  // bez terminala - oraz profil wybranego agenta (polecenie, argumenty, zmienne, wzorce stanu, klawisze, hooki).
  // Zmiany profilu działają w NOWYCH sesjach. Ollamy / LiteLLM / SearXNG SwarmDeck nie instaluje.
  import { onMount } from "svelte";
  import { api, type ProfilAgenta, type UstawieniaAgentow } from "./api";
  import { deck, nowszaWersja } from "./deck.svelte";
  import { t } from "./i18n.svelte";

  type Filtr = "wszyscy" | "zainstalowani" | "do-instalacji";
  let filtr = $state<Filtr>("wszyscy");
  let wybrany = $state("claude");
  let ustawienia = $state<UstawieniaAgentow>({ profile: {}, wlasne: [] });
  let akcja = $state<{ id: string; log: string[]; trwa: boolean } | null>(null);
  let potwierdzUsun = $state<string | null>(null);
  let komunikat = $state("");
  let blad = $state("");

  const KOLORY: Record<string, string> = {
    claude: "#d97757", codex: "#e8eaed", gemini: "#60a5fa", qwen: "#a78bfa", copilot: "#4fd1c5", aider: "#5fd38d",
    opencode: "#facc15", ollama: "#f6a35b", litellm: "#e879a8", powloka: "#8a929c",
  };
  const kolor = (id: string) => KOLORY[id] ?? "#7cc8f0";

  onMount(() => {
    deck.odswiezAgentow(true);
    api.ustawieniaAgentow().then((u) => (ustawienia = u)).catch(() => {});
  });

  const wlasni = $derived(deck.profile.filter((p) => p.wlasny));
  const wbudowane = $derived(deck.profile.filter((p) => p.czat || p.id === "powloka"));

  type Stan = "ok" | "aktualizacja" | "brak" | "instaluje" | "wlasny" | "wbudowany";
  function stanAgenta(id: string): Stan {
    if (akcja?.trwa && akcja.id === id) return "instaluje";
    const a = deck.agenci.find((x) => x.id === id);
    if (!a) return deck.profile.find((p) => p.id === id)?.wlasny ? "wlasny" : "wbudowany";
    if (!a.zainstalowany) return "brak";
    return nowszaWersja(a.wersja, deck.najnowsze[id]) ? "aktualizacja" : "ok";
  }
  const STANY: Record<Stan, [string, string]> = {
    ok: ["aktualny", "#5fd38d"], aktualizacja: ["aktualizacja", "#f0b453"], brak: ["nie zainstalowany", "#6b737d"],
    instaluje: ["instaluję…", "#3daee9"], wlasny: ["własny", "#7cc8f0"], wbudowany: ["wbudowany", "#5fd38d"],
  };

  const katalog = $derived(
    deck.agenci.filter((a) => {
      const s = stanAgenta(a.id);
      return filtr === "wszyscy" || (filtr === "zainstalowani" ? s !== "brak" : s === "brak");
    }),
  );

  async function wykonaj(id: string, rodzaj: "instaluj" | "aktualizuj" | "odinstaluj") {
    const nazwa = deck.agenci.find((a) => a.id === id)?.nazwa ?? id;
    wybrany = id;
    potwierdzUsun = null;
    akcja = { id, log: [], trwa: true };
    try {
      const kod = await api.akcjaAgenta(id, rodzaj, (l) => akcja && (akcja.log = [...akcja.log.slice(-200), l]));
      komunikat = kod === 0
        ? t(rodzaj === "odinstaluj" ? "{nazwa} odinstalowany." : "{nazwa} gotowy - wybierz go w „Nowej sesji”.", { nazwa })
        : t("Nie udało się (kod {kod}) - szczegóły w przebiegu po prawej.", { kod });
    } catch (e) {
      komunikat = String(e);
    }
    if (akcja) akcja.trwa = false;
    await deck.odswiezAgentow();
  }

  function usun(id: string) {
    if (potwierdzUsun !== id) {
      potwierdzUsun = id;
      return;
    }
    wykonaj(id, "odinstaluj");
  }

  // --- profil wybranego agenta ---
  const profil = $derived<ProfilAgenta | undefined>(deck.profile.find((p) => p.id === wybrany));
  const stanKatalogu = $derived(deck.agenci.find((a) => a.id === wybrany));

  /** Klawisze jako tekst do edycji: „1”, „Esc”, „y Enter”. */
  const naTekst = (k: string | null | undefined) =>
    (k ?? "").replace(/\x1b/g, " Esc ").replace(/\r/g, " Enter ").replace(/\t/g, " Tab ").trim().replace(/\s+/g, " ");
  const zTekstu = (t: string) => t.trim().split(/\s+/).filter(Boolean).map((s) => ({ Esc: "\x1b", Enter: "\r", Tab: "\t" })[s] ?? s).join("");
  const naArgumenty = (a: string[]) => a.map((x) => (/\s/.test(x) ? `"${x}"` : x)).join(" ");

  let forma = $state({ nazwa: "", polecenie: "", argumenty: "", zmienne: "", czeka: [] as string[], pracuje: [] as string[], zgoda: "", odmowa: "", hooki: false, wznawianie: false });
  let nowyCzeka = $state("");
  let nowyPracuje = $state("");

  // nowy wybrany agent (albo odświeżone profile) - formularz od nowa
  $effect(() => {
    const p = profil;
    if (!p) return;
    forma = {
      nazwa: p.nazwa, polecenie: p.polecenie, argumenty: naArgumenty(p.argumenty), zmienne: p.zmienne.join("\n"),
      czeka: [...p.wzorce_czeka], pracuje: [...p.wzorce_pracuje], zgoda: naTekst(p.zgoda), odmowa: naTekst(p.odmowa),
      hooki: p.hooki, wznawianie: p.wznawia,
    };
    blad = "";
  });

  async function zapisz(u: UstawieniaAgentow, info: string) {
    try {
      await api.zapiszUstawieniaAgentow(u);
      ustawienia = u;
      blad = "";
      komunikat = info;
      await deck.odswiezAgentow();
    } catch (e) {
      blad = String(e);
    }
  }

  function zapiszProfil() {
    const p = profil;
    if (!p) return;
    const u: UstawieniaAgentow = JSON.parse(JSON.stringify(ustawienia));
    if (p.wlasny) {
      u.wlasne = u.wlasne.map((w) => (w.id === p.id ? {
        ...w, nazwa: forma.nazwa.trim() || w.nazwa, polecenie: forma.polecenie.trim(), argumenty: forma.argumenty, zmienne: forma.zmienne,
        wzorce_czeka: forma.czeka, wzorce_pracuje: forma.pracuje, zgoda: zTekstu(forma.zgoda), odmowa: zTekstu(forma.odmowa),
      } : w));
    } else {
      u.profile[p.id] = {
        polecenie: forma.polecenie.trim(), argumenty: forma.argumenty, zmienne: forma.zmienne,
        wzorce_czeka: forma.czeka, wzorce_pracuje: forma.pracuje, zgoda: zTekstu(forma.zgoda), odmowa: zTekstu(forma.odmowa),
        hooki: p.id === "claude" ? forma.hooki : null, wznawianie: p.id === "claude" ? forma.wznawianie : null,
      };
    }
    zapisz(u, t("Profil zapisany - działa w nowych sesjach."));
  }

  function przywrocDomyslne() {
    const u: UstawieniaAgentow = JSON.parse(JSON.stringify(ustawienia));
    delete u.profile[wybrany];
    zapisz(u, t("Przywrócono domyślny profil."));
  }

  function dodajWlasnego() {
    const u: UstawieniaAgentow = JSON.parse(JSON.stringify(ustawienia));
    const id = `wlasny-${Date.now().toString(36)}`;
    u.wlasne.push({ id, nazwa: t("Mój agent {n}", { n: u.wlasne.length + 1 }), polecenie: "", argumenty: "", zmienne: "", wzorce_czeka: [], wzorce_pracuje: [], zgoda: "", odmowa: "" });
    wybrany = id;
    filtr = "wszyscy";
    zapisz(u, t("Nowy własny agent - wpisz polecenie i (opcjonalnie) wzorce stanu."));
  }

  function usunWlasnego(id: string) {
    if (potwierdzUsun !== id) {
      potwierdzUsun = id;
      return;
    }
    const u: UstawieniaAgentow = JSON.parse(JSON.stringify(ustawienia));
    u.wlasne = u.wlasne.filter((w) => w.id !== id);
    wybrany = "claude";
    potwierdzUsun = null;
    zapisz(u, t("Własny agent usunięty."));
  }

  function dodajWzorzec(lista: "czeka" | "pracuje") {
    const w = (lista === "czeka" ? nowyCzeka : nowyPracuje).trim();
    if (w && !forma[lista].includes(w)) forma[lista] = [...forma[lista], w];
    if (lista === "czeka") nowyCzeka = "";
    else nowyPracuje = "";
  }

  const edytowalny = $derived(!!profil && !profil.czat);

  // komunikat znika sam po chwili
  $effect(() => {
    if (!komunikat) return;
    const tm = setTimeout(() => (komunikat = ""), 6000);
    return () => clearTimeout(tm);
  });
</script>

{#snippet znak(id: string, nazwa: string, rozmiar: number)}
  <span class="znak" style:width="{rozmiar}px" style:height="{rozmiar}px" style:font-size="{Math.round(rozmiar / 2.3)}px"
    style:color={kolor(id)} style:background="{kolor(id)}22" style:border-color="{kolor(id)}55">{id === "powloka" ? "$" : nazwa[0]}</span>
{/snippet}

{#snippet pigulka(s: Stan)}
  <span class="stan" style:color={STANY[s][1]} style:border-color="{STANY[s][1]}55">{t(STANY[s][0])}</span>
{/snippet}

<div class="agenci">
  <main>
    <div class="gora">
      <div class="tytul">
        <h1>{t("Agenci")}</h1>
        <p>{t("Programy, które SwarmDeck uruchamia w panelach. Instalujesz i aktualizujesz je tutaj, bez terminala.")}</p>
      </div>
      <div class="filtry">
        {#each [["wszyscy", "Wszyscy"], ["zainstalowani", "Zainstalowani"], ["do-instalacji", "Do instalacji"]] as [k, n] (k)}
          <button type="button" class:wybrany={filtr === k} onclick={() => (filtr = k as Filtr)}>{t(n)}</button>
        {/each}
      </div>
      <button type="button" class="drugi" title={t("Dowolne polecenie jako agent - z własnymi wzorcami stanu")} onclick={dodajWlasnego}>{t("+ Własny agent")}</button>
    </div>

    <div class="sekcja">{t("AGENCI KONSOLOWI")}</div>
    <div class="lista">
      {#each katalog as a (a.id)}
        {@const s = stanAgenta(a.id)}
        <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
        <div class="wiersz" class:wybrany={wybrany === a.id} onclick={() => ((wybrany = a.id), (potwierdzUsun = null))}>
          {@render znak(a.id, a.nazwa, 36)}
          <span class="opis" title={a.opis}><b>{a.nazwa}</b><span>{a.opis}</span></span>
          <span class="metoda" title={a.instalacja}>{a.metoda}</span>
          <span class="wersja">{s === "aktualizacja" ? `${a.wersja} → ${deck.najnowsze[a.id]}` : s === "brak" ? (deck.najnowsze[a.id] ?? "") : (a.wersja ?? "")}</span>
          {@render pigulka(s)}
          <span class="akcje">
            {#if s === "brak"}
              {#if a.brakuje}<span class="brakuje" title={a.instalacja}>{a.brakuje}</span>
              {:else}<button type="button" class="glowny" title={a.instalacja} disabled={!!akcja?.trwa} onclick={(e) => (e.stopPropagation(), wykonaj(a.id, "instaluj"))}>{t("Zainstaluj")}</button>{/if}
            {/if}
            {#if s === "aktualizacja"}
              <button type="button" class="aktualizuj" title={a.aktualizacja} disabled={!!akcja?.trwa} onclick={(e) => (e.stopPropagation(), wykonaj(a.id, "aktualizuj"))}>{t("Aktualizuj")}</button>
            {/if}
            {#if s === "ok" || s === "aktualizacja"}
              <button type="button" class="usun" class:potwierdz={potwierdzUsun === a.id} title={a.odinstalowanie} disabled={!!akcja?.trwa}
                onclick={(e) => (e.stopPropagation(), usun(a.id))}>{potwierdzUsun === a.id ? t("Na pewno?") : t("Odinstaluj")}</button>
            {/if}
          </span>
        </div>
      {/each}
      {#each wlasni as p (p.id)}
        <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
        <div class="wiersz" class:wybrany={wybrany === p.id} onclick={() => ((wybrany = p.id), (potwierdzUsun = null))}>
          {@render znak(p.id, p.nazwa, 36)}
          <span class="opis"><b>{p.nazwa}</b><span>{p.polecenie || t("(wpisz polecenie w profilu)")}</span></span>
          <span class="metoda"></span>
          <span class="wersja"></span>
          {@render pigulka("wlasny")}
          <span class="akcje">
            <button type="button" class="usun" class:potwierdz={potwierdzUsun === p.id} onclick={(e) => (e.stopPropagation(), usunWlasnego(p.id))}>{potwierdzUsun === p.id ? t("Na pewno?") : t("Usuń")}</button>
          </span>
        </div>
      {/each}
    </div>

    <div class="sekcja">{t("WBUDOWANE - NIC NIE TRZEBA INSTALOWAĆ")}</div>
    <div class="wbudowane">
      {#each wbudowane as p (p.id)}
        <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
        <div class="wiersz maly" class:wybrany={wybrany === p.id} onclick={() => (wybrany = p.id)}>
          {@render znak(p.id, p.nazwa, 30)}
          <span class="opis"><b>{t(p.nazwa)}</b><span>{p.czat ? t("czat SwarmDecka + pliki, terminal, internet") : t("zwykły terminal w panelu")}</span></span>
        </div>
      {/each}
    </div>
    <div class="przypis">{t("Ollamy, LiteLLM i SearXNG SwarmDeck nie instaluje - tylko się z nimi łączy. Agentów npm instalujemy bez sudo do ~/.local.")}</div>
  </main>

  <aside aria-label={t("Profil agenta")}>
    {#if profil}
      <div class="naglowek">
        {@render znak(profil.id, profil.nazwa, 44)}
        <span class="opis"><b>{t(profil.nazwa)}</b><span>{stanKatalogu ? t("instalacja: {polecenie}", { polecenie: stanKatalogu.instalacja }) : profil.wlasny ? t("dowolne polecenie jako agent") : t("wbudowany w SwarmDeck")}</span></span>
        {@render pigulka(stanAgenta(profil.id))}
      </div>
    {:else if stanKatalogu}
      <div class="naglowek">
        {@render znak(stanKatalogu.id, stanKatalogu.nazwa, 44)}
        <span class="opis"><b>{stanKatalogu.nazwa}</b><span>{t("instalacja: {polecenie}", { polecenie: stanKatalogu.instalacja })}</span></span>
        {@render pigulka(stanAgenta(stanKatalogu.id))}
      </div>
    {/if}

    {#if akcja && akcja.id === wybrany}
      <pre class="log">{#each akcja.log as l, i (i)}<span class:polecenie={l.startsWith("$ ")}>{l}
</span>{/each}{#if akcja.trwa}<span class="trwa">…</span>{/if}</pre>
    {/if}

    <div class="forma">
      {#if profil && edytowalny}
        {#if profil.wlasny}
          <label><span>{t("Nazwa")}</span><input bind:value={forma.nazwa} /></label>
        {/if}
        <label><span>{t("Polecenie")}</span><input class="mono" bind:value={forma.polecenie} spellcheck="false" /></label>
        <label><span>{t("Argumenty (zawsze dodawane)")}</span><input class="mono" bind:value={forma.argumenty} spellcheck="false" placeholder={t("np. --model opus")} /></label>
        <label><span>{t("Zmienne środowiskowe (KLUCZ=wartość, jedna w linii)")}</span><textarea class="mono" rows="2" bind:value={forma.zmienne} spellcheck="false" placeholder="NO_COLOR=0"></textarea></label>

        <div class="pole">
          <span>{t("Rozpoznawanie stanu - tekst na dole ekranu agenta (wyrażenia regularne)")}</span>
          {#each [["czeka", "#f0b453"], ["pracuje", "#3daee9"]] as [lista, k] (lista)}
            {@const l = lista as "czeka" | "pracuje"}
            <div class="wzorce">
              <span class="etykieta" style:color={k}>{t(l)}</span>
              {#each forma[l] as w, i (w + i)}
                <span class="wzorzec {l}">{w}<button type="button" aria-label={t("Usuń")} onclick={() => (forma[l] = forma[l].filter((_, j) => j !== i))}>×</button></span>
              {/each}
              {#if l === "czeka"}
                <input class="mono nowy" bind:value={nowyCzeka} placeholder={t("+ wzorzec")} onkeydown={(e) => e.key === "Enter" && dodajWzorzec("czeka")} />
              {:else}
                <input class="mono nowy" bind:value={nowyPracuje} placeholder={t("+ wzorzec")} onkeydown={(e) => e.key === "Enter" && dodajWzorzec("pracuje")} />
              {/if}
            </div>
          {/each}
          <small>{t("Bez wzorców: pisze po Twoim Enterze = pracuje, cisza = gotowe.")}</small>
        </div>

        <div class="dwie">
          <label><span>{t("„Zezwól” wysyła")}</span><input class="mono" bind:value={forma.zgoda} placeholder="1, y, Enter, Esc" /></label>
          <label><span>{t("„Odrzuć” wysyła")}</span><input class="mono" bind:value={forma.odmowa} placeholder="Esc, n, 2 Enter" /></label>
        </div>

        {#if profil.id === "claude"}
          <label class="opcja"><input type="checkbox" bind:checked={forma.hooki} />
            <span><b>{t("Hooki agenta")}</b><span>{t("Claude Code sam zgłasza: polecenie, prośbę o zgodę, koniec, zmienione pliki")}</span></span></label>
          <label class="opcja"><input type="checkbox" bind:checked={forma.wznawianie} />
            <span><b>{t("Wznawianie rozmów po restarcie")}</b><span>{t("--session-id przy starcie, --resume po ponownym uruchomieniu")}</span></span></label>
        {/if}
      {:else if profil?.czat}
        <p class="info">{t("Czat z lokalnym modelem. Adres, model i klucz podajesz w „Nowej sesji”; dostęp do plików, terminala i internetu - przełącznikami w nagłówku panelu; wyszukiwarkę - w Ustawieniach.")}</p>
      {:else if stanKatalogu && !stanKatalogu.zainstalowany}
        <p class="info">{t("Zainstaluj agenta, żeby edytować jego profil.")}</p>
      {/if}
      {#if blad}<p class="blad">{blad}</p>{/if}
    </div>

    {#if profil && edytowalny}
      <div class="przyciski">
        {#if !profil.wlasny}<button type="button" class="drugi" disabled={!ustawienia.profile[profil.id]} onclick={przywrocDomyslne}>{t("Przywróć domyślne")}</button>{/if}
        <span class="odstep"></span>
        <button type="button" class="glowny" onclick={zapiszProfil}>{t("Zapisz profil")}</button>
      </div>
    {/if}
  </aside>
</div>
{#if komunikat}<div class="komunikat">{komunikat}</div>{/if}

<style>
  .agenci { flex: 1; min-height: 0; min-width: 0; display: flex; }
  main { flex: 1; min-width: 0; padding: 20px 24px; display: flex; flex-direction: column; gap: 12px; overflow: auto; }
  .gora { display: flex; align-items: flex-end; gap: 12px; }
  .tytul { flex: 1; }
  h1 { margin: 0; font-size: 24px; }
  .tytul p { margin: 4px 0 0; color: #a3abb5; }
  .filtry { display: flex; gap: 4px; padding: 3px; border-radius: 8px; background: #15181b; border: 1px solid var(--ramka); }
  .filtry button { height: 26px; padding: 0 10px; border: none; border-radius: 6px; cursor: pointer; font-size: 12px; background: transparent; color: var(--tekst-2); }
  .filtry button.wybrany { background: var(--akcent-tlo); color: var(--akcent-jasny); font-weight: 600; }
  button { cursor: pointer; }
  button:disabled { opacity: 0.45; cursor: default; }
  .drugi { height: 32px; padding: 0 14px; border-radius: 7px; border: 1px solid var(--ramka-jasna); background: #2c3138; font-size: 12.5px; }
  .glowny { height: 28px; padding: 0 12px; border-radius: 6px; border: none; background: var(--akcent); color: #0b1a24; font-weight: 700; font-size: 12px; }
  .przyciski .glowny { height: 32px; padding: 0 14px; font-size: 12.5px; }
  .aktualizuj { height: 28px; padding: 0 12px; border-radius: 6px; border: none; background: var(--bursztyn); color: #241a08; font-weight: 700; font-size: 12px; }
  .usun { height: 28px; padding: 0 12px; border-radius: 6px; border: 1px solid #6b3a3f; background: transparent; color: #f47c84; font-size: 12px; }
  .usun.potwierdz { background: #3a1d21; }
  .sekcja { color: var(--szary); font-size: 11px; font-weight: 600; letter-spacing: 0.04em; margin-top: 4px; }
  .lista { display: flex; flex-direction: column; gap: 6px; }
  .wiersz { display: flex; align-items: center; gap: 12px; padding: 9px 12px; border-radius: 9px; cursor: pointer; background: var(--karta); border: 1px solid #353b43; }
  .wiersz.wybrany { background: var(--akcent-tlo); border-color: var(--akcent); }
  .wiersz.maly { padding: 8px 10px; gap: 10px; background: #22262b; border-color: #30363d; }
  .znak { flex: none; border-radius: 8px; display: grid; place-items: center; font-weight: 700; border: 1px solid; }
  .opis { flex: 1; min-width: 0; display: flex; flex-direction: column; }
  .opis b { font-size: 13.5px; }
  .opis span { color: var(--szary); font-size: 12px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .metoda { width: 56px; color: var(--szary-2); font-family: var(--mono); font-size: 11px; }
  .wersja { width: 150px; text-align: right; font-family: var(--mono); font-size: 11.5px; color: #a3abb5; white-space: nowrap; }
  .stan { font-size: 11px; padding: 1px 8px; border-radius: 9px; white-space: nowrap; min-width: 112px; text-align: center; border: 1px solid; }
  .akcje { display: flex; gap: 6px; width: 210px; justify-content: flex-end; }
  .brakuje { color: var(--bursztyn); font-size: 11.5px; text-align: right; }
  .wbudowane { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 6px; }
  .przypis { margin-top: auto; color: var(--szary-2); font-size: 11.5px; }
  aside { width: min(520px, 40%); flex: none; margin: 12px 12px 12px 0; border: 1px solid #353b43; border-radius: 10px; background: var(--karta); display: flex; flex-direction: column; overflow: hidden; }
  .naglowek { display: flex; align-items: center; gap: 12px; padding: 14px; border-bottom: 1px solid #353b43; }
  .naglowek .opis b { font-size: 16px; }
  .naglowek .opis span { font-family: var(--mono); font-size: 11px; white-space: normal; }
  .log { margin: 10px 14px 0; max-height: 180px; overflow: auto; border-radius: 8px; background: var(--terminal); border: 1px solid var(--ramka); padding: 10px 12px; font-family: var(--mono); font-size: 11.5px; line-height: 1.55; color: #a3abb5; white-space: pre-wrap; user-select: text; }
  .log .polecenie { color: var(--akcent-jasny); }
  .log .trwa { color: var(--akcent); }
  .forma { flex: 1; min-height: 0; overflow: auto; padding: 12px 14px; display: flex; flex-direction: column; gap: 12px; }
  label, .pole { display: flex; flex-direction: column; gap: 5px; }
  label > span, .pole > span { color: var(--szary); font-size: 11.5px; }
  input, textarea { padding: 0 10px; height: 32px; border-radius: 7px; border: 1px solid var(--ramka-jasna); background-color: #15181b; color: var(--tekst); font-size: 12.5px; outline: none; }
  textarea { height: auto; padding: 7px 10px; resize: vertical; }
  .mono { font-family: var(--mono); font-size: 12px; }
  input:focus, textarea:focus { border-color: var(--akcent); }
  .wzorce { display: flex; flex-wrap: wrap; gap: 5px; align-items: center; }
  .etykieta { width: 62px; font-size: 12px; }
  .wzorzec { display: flex; align-items: center; gap: 4px; padding: 2px 4px 2px 8px; border-radius: 6px; font-family: var(--mono); font-size: 11px; border: 1px solid; }
  .wzorzec.czeka { border-color: #8a6a33; background: #2a2620; color: #f0d29a; }
  .wzorzec.pracuje { border-color: #1f4d68; background: #15283a; color: var(--akcent-jasny); }
  .wzorzec button { border: none; background: none; color: inherit; padding: 0 2px; opacity: 0.7; }
  .nowy { height: 24px; width: 130px; font-size: 11px; border-style: dashed; }
  small { color: var(--szary-2); font-size: 11.5px; }
  .dwie { display: grid; grid-template-columns: 1fr 1fr; gap: 10px; }
  .opcja { flex-direction: row; align-items: center; gap: 10px; padding: 8px 10px; border-radius: 8px; border: 1px solid #353b43; background: #1f2328; cursor: pointer; }
  .opcja input { height: auto; accent-color: var(--akcent); margin: 0; }
  .opcja span { display: flex; flex-direction: column; }
  .opcja b { font-weight: 500; font-size: 12.5px; color: var(--tekst); }
  .opcja span span { color: var(--szary); font-size: 11.5px; }
  .info { margin: 0; color: var(--tekst-2); line-height: 1.5; }
  .blad { margin: 0; color: #f47c84; font-size: 12px; }
  .przyciski { display: flex; gap: 8px; padding: 10px 14px; border-top: 1px solid #353b43; }
  .odstep { flex: 1; }
  .komunikat { position: fixed; left: 50%; bottom: 40px; transform: translateX(-50%); padding: 8px 14px; border-radius: 8px; background: var(--karta); border: 1px solid var(--ramka-jasna); box-shadow: 0 8px 24px #0008; font-size: 12.5px; z-index: 10; }
</style>
