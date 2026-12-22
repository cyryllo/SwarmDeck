<script lang="ts">
  import { onMount, tick } from "svelte";
  import { szukajWOknie } from "./lib/szukajOkno";
  import { getVersion } from "@tauri-apps/api/app";
  import { api } from "./lib/api";
  import { deck, KOLORY_STANU, UKLADY, czySkrotProgramu, type SekcjaUstawien } from "./lib/deck.svelte";
  import { i18n, t, zsynchronizujJezyk } from "./lib/i18n.svelte";
  import { polaczPulpit } from "./lib/polaczenia";
  import PrzyciskPolaczen from "./lib/PrzyciskPolaczen.svelte";
  import { rozmowa } from "./lib/rozmowa.svelte";
  import { ostatniTerminal, szukaj, terminal, zaznaczWszystko } from "./lib/terminale";
  import Ustawienia from "./lib/Ustawienia.svelte";
  import NowaSesja from "./lib/NowaSesja.svelte";
  import OknoSzablonu from "./lib/OknoSzablonu.svelte";
  import MenuSesji from "./lib/MenuSesji.svelte";
  import MenuTerminala from "./lib/MenuTerminala.svelte";
  import EdycjaSesji from "./lib/EdycjaSesji.svelte";
  import Panel from "./lib/Panel.svelte";
  import Pulpit from "./lib/Pulpit.svelte";
  import WidokSesji from "./lib/WidokSesji.svelte";
  import Zestawy from "./lib/Zestawy.svelte";
  // maskotka (ikona programu) w górnym pasku - ta sama co na pulpicie i w paczkach
  import logo from "../src-tauri/icons/128x128@2x.png";
  import DrzewoPlikow from "./lib/DrzewoPlikow.svelte";
  import Podglad from "./lib/Podglad.svelte";
  import Podzialy from "./lib/Podzialy.svelte";
  import OknoWiedzy from "./lib/OknoWiedzy.svelte";
  import Przelacznik from "./lib/Przelacznik.svelte";
  import PytanieWiedzy from "./lib/PytanieWiedzy.svelte";
  import { wiedza } from "./lib/wiedza.svelte";

  let katalogDomowy = $state("");
  let siatkaEl: HTMLElement | undefined = $state();
  /** Sesje, które pracują albo czekają, gdy użytkownik kończy program - pytanie, czy na pewno. */
  let pytanieKonca = $state<string[] | null>(null);
  /** Zapisujemy stan dopiero po odtworzeniu poprzedniego (inaczej pusty start nadpisałby zapisane sesje). */
  let moznaZapisywac = $state(false);

  // Zestawy i sesje zapisywane po każdej zmianie (z opóźnieniem) - po ponownym uruchomieniu wracają.
  $effect(() => {
    const json = deck.doZapisu();
    if (!moznaZapisywac) return;
    const czasomierz = setTimeout(() => api.zapiszStan(json).catch(() => {}), 800);
    return () => clearTimeout(czasomierz);
  });

  // ikona w zasobniku: kropka, gdy coś czeka; liczniki stanów w dymku / menu ikony (zakończone - jako bezczynne)
  $effect(() => {
    const l = { pracuje: 0, czeka: 0, gotowe: 0, bezczynna: 0 };
    for (const s of deck.sesje) l[s.zakonczona ? "bezczynna" : s.stan]++;
    api.stanZasobnika(l).catch(() => {});
  });

  /** Adres bez „/”, „/v1” i z http:// - jak w backendzie (zrodla::adres_bazowy). */
  const bazowy = (a: string) => {
    const b = a.trim().replace(/\/+$/, "").replace(/\/v1$/, "");
    return /^https?:\/\//.test(b) ? b : `http://${b}`;
  };

  // baza wiedzy: każda lokalna sesja raz sprawdzana - projekt z bazy łączy się sam (drugi komputer)
  $effect(() => {
    if (!wiedza.wlaczona || !moznaZapisywac) return;
    for (const s of deck.sesje) if (!s.ssh && s.katalog) wiedza.sprawdz(s.katalog);
  });

  const czekajace = $derived(deck.czekajace);
  const sesjeZestawu = $derived(deck.sesjeZestawu(deck.zestawId));

  onMount(() => {
    const odpiecia: Promise<() => void>[] = [
      api.naStan(({ id, stan }) => deck.ustawStan(id, stan)),
      api.naSynchronizacjeWiedzy((s) => (wiedza.synchronizacja = s)),
      api.naKoniec(({ id, kod }) => deck.zakonczona(id, kod)),
      // zasobnik: „Następna czekająca sesja”; klik w powiadomienie: ta sesja w panelu
      api.naNastepnaCzekajaca(() => deck.nastepnaCzekajaca()),
      api.naPulpitZeStanem((stan) => ((deck.filtrPulpitu = stan), deck.pokazPulpit())),
      api.naPytanieZakonczenia((zajete) => (pytanieKonca = zajete)),
      // klik w powiadomienie: sesja sama na cały ekran (jak z Pulpitu) - panele zestawu zostają nietknięte,
      // „Pokaż w panelach” wraca do zestawu
      api.naOtworzSesje((id) => deck.poKlikuPowiadomienia(id)),
      api.naLimity((l) => (deck.limity = l)),
      api.naLimityCodexa((l) => (deck.limityCodexa = l)),
      // nowa rozmowa agenta (np. po /clear) - po restarcie programu wznawiamy właśnie ją
      api.naSesjeAgenta(({ id, sesja }) => {
        const s = deck.sesja(id);
        if (s?.sesjaAgenta && s.sesjaAgenta !== sesja) s.sesjaAgenta = sesja;
      }),
    ];
    // Ostatnie linie ekranu, polecenie i gałąź git - dla Pulpitu, widoku sesji i nagłówków paneli.
    const odswiezanie = setInterval(() => deck.odswiezPodsumowania(), 1500);
    // stan bazy wiedzy (znaczek w nagłówku, konflikty) - rzadko, to tylko kilka odczytów dowiązań
    const odswiezanieWiedzy = setInterval(() => wiedza.odswiezWszystkie(deck.sesje.filter((s) => !s.ssh).map((s) => s.katalog)), 30_000);
    deck.poTurze = () => wiedza.poTurze();
    // kto zmienił które pliki (kropki w drzewie) - rzadziej, bo to `git status` w każdym projekcie
    const odswiezaniePlikow = setInterval(() => deck.odswiezZmienionePliki(), 3000);
    (async () => {
      zsynchronizujJezyk(); // backend dostaje język od razu (komunikaty, czat)
      const start = await api.start();
      katalogDomowy = start.katalog_domowy;
      // zrzuty: język wymuszony w trybie pokazowym (bez zapisywania wyboru)
      if (start.jezyk_pokazowy === "pl" || start.jezyk_pokazowy === "en") {
        i18n.jezyk = start.jezyk_pokazowy;
        zsynchronizujJezyk();
      }
      deck.profile = await api.profile();
      wiedza.wczytaj();
      deck.wczytajSzablony();
      api.limity().then((l) => (deck.limity = l)).catch(() => {});
      api.limityCodexa().then((l) => (deck.limityCodexa = l)).catch(() => {});
      deck.odswiezAgentow(true); // w tle: wersje agentów i najnowsze z sieci (licznik aktualizacji)
      // nowa wersja SwarmDecka (Windows, macOS - na Linuksie apt): przy starcie i co 6 godzin
      getVersion().then((v) => {
        deck.sprawdzWydanie(v);
        setInterval(() => deck.sprawdzWydanie(v), 6 * 3600 * 1000);
      }).catch(() => {});
      deck.pokazowy = start.tryb_pokazowy;
      deck.pomiar = start.pomiar;
      if (start.tryb_pokazowy) await pokaz(start.katalog_pokazowy ?? start.katalog_domowy);
      else {
        const zapis = await api.wczytajStan().catch(() => null);
        if (zapis) {
          // klucze LiteLLM nie leżą w pliku sesji - bierzemy je z zapamiętanych źródeł
          const klucze = Object.fromEntries((await api.zrodla().catch(() => [])).map((z) => [bazowy(z.adres), z.klucz]));
          const kluczePoAdresach: Record<string, string> = {};
          for (const s of JSON.parse(zapis)?.sesje ?? []) if (s.adresCzatu) kluczePoAdresach[s.adresCzatu] = klucze[bazowy(s.adresCzatu)] ?? "";
          await deck.przywroc(zapis, kluczePoAdresach);
        }
        moznaZapisywac = true;
      }
      if (start.widok_pokazowy === "nowa") deck.oknoNowej = true;
      if (start.widok_pokazowy === "nowa-ssh") (deck.profilNowej = "ssh"), (deck.oknoNowej = true);
      if (start.widok_pokazowy?.startsWith("ustawienia")) {
        deck.pokazUstawienia((start.widok_pokazowy.split(":")[1] ?? "ogolne") as SekcjaUstawien);
      }
      if (start.widok_pokazowy === "agenci") deck.pokazUstawienia("agenci");
      // import połączeń z podanego pliku CSV (okno wyboru pliku pominięte), np. import-csv:/tmp/test.csv
      if (start.widok_pokazowy?.startsWith("import-csv:")) {
        deck.importPlik = start.widok_pokazowy.slice(11);
        deck.pokazUstawienia("ssh");
      }
      // „Połącz” przy RDP w Ustawieniach (w pokazie bez uruchamiania programu) i nowa sesja z połączeniem SSH
      if (start.widok_pokazowy === "polacz-rdp") {
        deck.pokazUstawienia("ssh");
        setTimeout(() => polaczPulpit({ id: "p5", nazwa: "AD / DNS", host: "", port: "", uzytkownik: "", klucz: "", rodzaj: "rdp" }), 3000);
      }
      if (start.widok_pokazowy === "nowa-ssh-grupa") (deck.profilNowej = "ssh"), (deck.polaczenieNowej = "p4"), (deck.oknoNowej = true);
      // szablony: okno otwierania / zapis zestawu / otwarcie szablonu z udawanymi agentami (bez prawdziwego Claude)
      if (start.widok_pokazowy === "szablon-okno") setTimeout(() => (deck.oknoSzablonu = { tryb: "otworz", id: deck.szablony[1].id }), 3000);
      if (start.widok_pokazowy === "szablon-zapis") setTimeout(() => (deck.oknoSzablonu = { tryb: "zapisz", zestaw: deck.zestawId }), 3000);
      if (start.widok_pokazowy === "szablon-otworz" && start.katalog_pokazowy) {
        const katalog = start.katalog_pokazowy;
        setTimeout(() => {
          deck.szablony = [...deck.szablony, { id: "pokaz", nazwa: "Pokaz", uklad: "3", sesje: [
            { profil: "udawany", kolor: "#c792ea", przypieta: true }, { profil: "powloka", kolor: "#8fb8ff", przypieta: false },
            { profil: "udawany", kolor: "#4fd1c5", przypieta: false }, { profil: "codex", kolor: "#e8eaed", przypieta: false }] }];
          deck.otworzSzablon("pokaz", katalog);
        }, 3000);
      }
      // szablon obszaru pracy (wszystkie zestawy): okno zapisu / okno otwierania / otwarte (nowe karty) / lista w Ustawieniach
      if (start.widok_pokazowy === "obszar-zapis") setTimeout(() => (deck.oknoSzablonu = { tryb: "zapisz-wszystkie" }), 4000);
      if (start.widok_pokazowy?.startsWith("obszar-") && start.widok_pokazowy !== "obszar-zapis") {
        setTimeout(() => {
          deck.zapiszObszarJakoSzablon(t("Obszar pracy"));
          const id = deck.szablony[deck.szablony.length - 1].id;
          if (start.widok_pokazowy === "obszar-okno") deck.oknoSzablonu = { tryb: "otworz", id };
          if (start.widok_pokazowy === "obszar-otworz") deck.otworzObszar(id);
          if (start.widok_pokazowy === "obszar-ustawienia") deck.pokazUstawienia("szablony");
        }, 4000);
      }
      // klik w ścieżkę pliku na ekranie agenta (jak link Claude Code) -> podgląd SwarmDecka
      if (start.widok_pokazowy === "klik-plik") setTimeout(() => {
        const w = terminal(deck.sesje[0].id);
        if (!w) return;
        w.term.write("\r\n  ⎿ Updated src/lib/api.ts +1 -1 · packaging/ikona.svg\r\n");
        setTimeout(() => {
          const b = w.term.buffer.active;
          for (let r = 0; r < w.term.rows; r++) {
            const l = b.getLine(b.viewportY + r)?.translateToString(false) ?? "";
            const k = l.indexOf("src/lib/api.ts");
            if (k < 0) continue;
            const ekran = w.term.element!.querySelector(".xterm-screen") as HTMLElement;
            const p = ekran.getBoundingClientRect();
            ekran.dispatchEvent(new MouseEvent("mousedown", { bubbles: true, cancelable: true, button: 0,
              clientX: p.left + ((k + 4.5) * p.width) / w.term.cols, clientY: p.top + ((r + 0.5) * p.height) / w.term.rows }));
            break;
          }
        }, 500);
      }, 4000);
      // edycja sesji i menu sesji (zrzuty) / zamiana paneli miejscami
      // zrzut do README i na stronę: panele 2×2 - dwa terminale i dwa panele okienkowe (zgoda z różnicami, pytania)
      // tura zaczęta przez samego agenta (bez naszej wiadomości): tekst + krok, po 4 s zużycie = koniec tury
      // seria tur zaczętych przez agenta (polecenia w tle): sam krok - po cichu; z tekstem - powiadomienie;
      // drugi tekst w ciągu 3 min - po cichu. Pulpit, żeby sesja nie była „widoczna” (wtedy i tak bez powiadomień).
      if (start.widok_pokazowy === "okno-samo-seria" && start.katalog_pokazowy) {
        const katalog = start.katalog_pokazowy;
        setTimeout(async () => {
          const id = await deck.nowa({ nazwa: "serwer · docker", profil: "udawany", katalog, kolor: "#4fd1c5", okno: true });
          deck.pokazPulpit();
          const tura = (n: number, tekst: string) => {
            const r = rozmowa(id);
            if (tekst) r?.zdarzenie({ typ: "update", update: { sessionUpdate: "agent_message_chunk", content: { type: "text", text: tekst } } });
            r?.zdarzenie({ typ: "update", update: { sessionUpdate: "tool_call", toolCallId: `seria-${n}`, title: "ssh dev docker ps", kind: "execute", status: "completed" } });
            setTimeout(() => r?.zdarzenie({ typ: "update", update: { sessionUpdate: "usage_update", used: 1000 * n, size: 200000 } }), 1500);
          };
          setTimeout(() => tura(1, ""), 3000);
          setTimeout(() => tura(2, "Obraz zbudowany, kontener działa."), 6000);
          setTimeout(() => tura(3, "Testy w kontenerze przeszły."), 9000);
        }, 2500);
      }
      // wczytanie długiej rozmowy (udawany agent z UDAWANY_HISTORIA) na Pulpicie: nie może dać „pracuje” ani powiadomienia
      if (start.widok_pokazowy === "okno-wczytaj-dluga" && start.katalog_pokazowy) {
        const katalog = start.katalog_pokazowy;
        setTimeout(async () => {
          const id = await deck.nowa({ nazwa: "serwer · wczytana", profil: "udawany", katalog, kolor: "#4fd1c5", okno: true });
          deck.pokazPulpit();
          setTimeout(() => deck.wznowRozmowe(id, "stara-rozmowa"), 3000);
        }, 2500);
      }
      // pomiar: przełączanie zestawów, gdy w jednym są panele okienkowe z długimi rozmowami (czas do narysowania)
      if (start.widok_pokazowy?.startsWith("pomiar-zestawow") && start.katalog_pokazowy) {
        const katalog = start.katalog_pokazowy;
        const ile = Number(start.widok_pokazowy.split(":")[1] || 150);
        const klatka = () => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
        setTimeout(async () => {
          const sklep = deck.zestawId;
          const pomiar = deck.dodajZestaw("Pomiar");
          const okna = [
            await deck.nowa({ nazwa: "okno 1", profil: "udawany", katalog, kolor: "#4fd1c5", okno: true }),
            await deck.nowa({ nazwa: "okno 2", profil: "udawany", katalog, kolor: "#f6a35b", okno: true }),
          ];
          await new Promise((r) => setTimeout(r, 4000));
          // wariant „tlo”: rozmowy przychodzą, gdy zestaw NIE jest widoczny (jak wczytanie rozmów po starcie programu)
          if (start.widok_pokazowy!.includes(":tlo")) deck.wybierzZestaw(sklep);
          const tekst = "### Zmiany w koszyku\n\nDodałem **kody rabatowe** w `src/koszyk.ts:42` i testy:\n\n- `LATO10` daje 10%\n- `ZIMA20` daje 20%\n- zły kod - komunikat\n\n```ts\nexport function rabat(kod: string, suma: number) {\n  const p = KODY[kod];\n  return p ? suma * (1 - p / 100) : suma;\n}\n```\n\n| kod | rabat |\n|---|---|\n| LATO10 | 10% |\n| ZIMA20 | 20% |\n";
          for (const id of okna) {
            const r = rozmowa(id);
            r?.zdarzenie({ typ: "update", update: { sessionUpdate: "agent_message_chunk", content: { type: "text", text: "Pierwsza wiadomość: SZUKANE-NA-POCZATKU" } } });
            r?.zdarzenie({ typ: "update", update: { sessionUpdate: "tool_call", toolCallId: "k-1", title: "Read README.md", kind: "read", status: "completed" } });
            for (let i = 0; i < ile; i++) {
              r?.zdarzenie({ typ: "update", update: { sessionUpdate: "agent_message_chunk", content: { type: "text", text: tekst } } });
              r?.zdarzenie({ typ: "update", update: { sessionUpdate: "tool_call", toolCallId: `k${i}`, title: `Read ${katalog}/README.md`, kind: "read", status: "completed" } });
              // jak w prawdziwej rozmowie: edycje (fragment pliku) i zapisy nowych plików - karty z rozwiniętymi zmianami
              const linie = (n: number, z: string) => Array.from({ length: n }, (_, k) => `  const pole${k} = licz(${k}, "${k % 7 === 0 ? z : "x"}");`).join("\n");
              if (i % 3 === 0) r?.zdarzenie({ typ: "update", update: { sessionUpdate: "tool_call", toolCallId: `e${i}`, title: `Edit ${katalog}/src/koszyk.ts`, kind: "edit", status: "completed",
                content: [{ type: "diff", path: `${katalog}/src/koszyk.ts`, oldText: linie(60, "a"), newText: linie(60, "b") }] } });
              if (i % 5 === 0) r?.zdarzenie({ typ: "update", update: { sessionUpdate: "tool_call", toolCallId: `w${i}`, title: `Write ${katalog}/src/nowy${i}.ts`, kind: "edit", status: "completed",
                content: [{ type: "diff", path: `${katalog}/src/nowy${i}.ts`, oldText: null, newText: linie(300, "c") }] } });
            }
          }
          await new Promise((r) => setTimeout(r, 3000));
          if (start.widok_pokazowy!.includes(":tlo")) {
            deck.wybierzZestaw(pomiar);
            await new Promise((r) => setTimeout(r, 1500));
            const l = [...document.querySelectorAll<HTMLElement>(".rozmowa")];
            deck.komunikat = `TLO: elementów po pierwszym pokazaniu: ${l.map((x) => x.children.length).join(", ")}, scrollTop: ${l.map((x) => Math.round(x.scrollTop)).join(", ")}`;
            return;
          }
          // wariant „stan”: rozwinięta rozmowa i szkic wiadomości jednej sesji nie mogą przejść do okna drugiej
          if (start.widok_pokazowy!.includes(":stan")) {
            const czekaj = () => new Promise((r) => setTimeout(r, 700));
            const opis = () => `${document.querySelector<HTMLElement>(".rozmowa")?.dataset.pokazane} el., szkic „${document.querySelector<HTMLTextAreaElement>(".okno textarea")?.value}”`;
            deck.pokazSesje(okna[0]);
            await czekaj();
            szukajWOknie(okna[0], "SZUKANE-NA-POCZATKU");
            const pole = document.querySelector<HTMLTextAreaElement>(".okno textarea")!;
            pole.value = "szkic do okna 1";
            pole.dispatchEvent(new Event("input", { bubbles: true }));
            await czekaj();
            const wyniki = [opis()];
            for (const id of [okna[1], okna[0]]) (deck.pokazSesje(id), await czekaj(), wyniki.push(opis()));
            api.pomiarZapisz(`STAN okno 1: ${wyniki[0]} | okno 2: ${wyniki[1]} | znów okno 1: ${wyniki[2]}`);
            return;
          }
          const czasy: Record<string, number[]> = { pomiar: [], sklep: [] };
          for (let i = 0; i < 6; i++) {
            for (const [nazwa, z] of [["sklep", sklep], ["pomiar", pomiar]] as const) {
              const t0 = performance.now();
              deck.wybierzZestaw(z);
              await tick();
              await klatka();
              czasy[nazwa].push(Math.round(performance.now() - t0));
              await new Promise((r) => setTimeout(r, 400));
            }
          }
          const [l1, l2] = [...document.querySelectorAll<HTMLElement>(".rozmowa")];
          const ile1 = () => l1.querySelectorAll(".wiadomosc").length;
          const przed = ile1();
          l1.scrollTop = 0;
          await new Promise((r) => setTimeout(r, 500));
          const po = ile1();
          const znalazl = szukajWOknie(okna[1], "SZUKANE-NA-POCZATKU");
          deck.komunikat = `POMIAR (${ile}×2 el.) -> Pomiar: ${czasy.pomiar.join(", ")} ms | -> Sklep: ${czasy.sklep.join(", ")} ms | przewinięcie: ${przed} -> ${po} wiad., top ${Math.round(l1.scrollTop)} | szukanie: ${znalazl}, wiad. w oknie 2: ${l2.querySelectorAll(".wiadomosc").length}`;
        }, 2500);
      }
      // „exit” w powłoce zamyka sesję (zrzut: sesji „terminal” już nie ma, „terminal 2” z błędnym kodem... zostaje)
      if (start.widok_pokazowy === "powloka-exit" && start.katalog_pokazowy) {
        const katalog = start.katalog_pokazowy;
        setTimeout(async () => {
          const a = await deck.nowa({ nazwa: "terminal exit", profil: "powloka", katalog, kolor: "#4fd1c5" });
          const b = await deck.nowa({ nazwa: "terminal szybki", profil: "powloka", katalog, kolor: "#f0b453" });
          setTimeout(() => api.pisz(b, "exit 3\r"), 1000); // zaraz po starcie - zostaje z komunikatem
          setTimeout(() => api.pisz(a, "exit\r"), 6500);
        }, 1000);
      }
      if (start.widok_pokazowy === "okno-samo" && start.katalog_pokazowy) {
        const katalog = start.katalog_pokazowy;
        setTimeout(async () => {
          const id = await deck.nowa({ nazwa: "sklep · koszyk", profil: "udawany", katalog, kolor: "#4fd1c5", okno: true });
          deck.pokazSesje(id);
          setTimeout(() => {
            const r = rozmowa(id);
            r?.zdarzenie({ typ: "update", update: { sessionUpdate: "agent_message_chunk", content: { type: "text", text: "Zadanie w tle skończyło się - sprawdzam wynik." } } });
            r?.zdarzenie({ typ: "update", update: { sessionUpdate: "tool_call", toolCallId: "sam-1", title: "Czytam wynik.log", kind: "read", status: "completed" } });
            setTimeout(() => r?.zdarzenie({ typ: "update", update: { sessionUpdate: "usage_update", used: 1000, size: 200000 } }), 4000);
          }, 3000);
        }, 2500);
      }
      if (start.widok_pokazowy === "panele-okna" && start.katalog_pokazowy) {
        const katalog = start.katalog_pokazowy;
        const p = (pl: string, ang: string) => (i18n.jezyk === "en" ? ang : pl);
        setTimeout(async () => {
          const a = await deck.nowa({ nazwa: p("sklep · koszyk", "shop · cart"), profil: "udawany", katalog, kolor: "#4fd1c5", okno: true });
          const b = await deck.nowa({ nazwa: p("sklep · magazyn", "shop · stock"), profil: "udawany", katalog, kolor: "#f6a35b", okno: true });
          setTimeout(() => deck.wyslijOkno(a, p("Dodaj plik z kodami rabatowymi.", "Add a file with discount codes."), ["README.md"]), 1200);
          setTimeout(() => deck.wyslijOkno(b, p("Zadaj mi pytania o projekt.", "Ask me questions about the project."), []), 1400);
          deck.otworz(deck.sesje.find((x) => x.ssh)?.id ?? deck.sesje[0].id);
          // aktywna sesja z lokalnym projektem - drzewo plików po lewej
          setTimeout(() => deck.otworz(deck.sesje[0].id), 800);
          deck.komunikat = "";
        }, 2500);
      }
      // kopia testowa: wiadomość do pierwszej sesji w oknie zaraz po starcie (np. wyslij:Opisz projekt)
      if (start.widok_pokazowy?.startsWith("wyslij:")) setTimeout(() => {
        const okno = deck.sesje.find((x) => x.okno);
        if (okno) deck.wyslijOkno(okno.id, start.widok_pokazowy!.slice(7), []);
      }, 6000);
      // szybkie przełączanie z wpisanym tekstem (np. przelacznik:sklep)
      if (start.widok_pokazowy?.startsWith("przelacznik")) setTimeout(async () => {
        deck.przelacznik = true;
        await new Promise((r) => setTimeout(r, 300));
        const pole = document.querySelector<HTMLInputElement>(".szukaj input");
        const q = start.widok_pokazowy!.split(":")[1] ?? "";
        if (pole && q) (pole.value = q), pole.dispatchEvent(new Event("input", { bubbles: true }));
      }, 4000);
      // kopia testowa: lista „Historia” w pierwszej sesji w oknie
      if (start.widok_pokazowy?.startsWith("historia")) setTimeout(() => {
        document.querySelector<HTMLButtonElement>(".kotwica .maly")?.click();
        // historia-wczytaj: klik w drugą (starszą) rozmowę na liście
        if (start.widok_pokazowy === "historia-wczytaj") setTimeout(() => document.querySelectorAll<HTMLButtonElement>(".historia .rozmowa")[1]?.click(), 1500);
      }, 9000);
      if (start.widok_pokazowy === "wiedza-polacz") setTimeout(() => (wiedza.oknoPolaczenia = deck.sesje[deck.sesje.length - 1]?.katalog ?? null), 4000);
      if (start.widok_pokazowy === "edycja") setTimeout(() => (deck.edycjaSesji = deck.sesje[0].id), 3000);
      if (start.widok_pokazowy === "menu-sesji") setTimeout(() => (deck.menuSesji = { x: 980, y: 115, id: deck.sesje[0].id }), 3000);
      if (start.widok_pokazowy === "zamiana") setTimeout(() => deck.zamienPanele(0, 1), 3000);
      if (start.widok_pokazowy === "zestawy-kolejnosc") setTimeout(() => deck.przesunZestaw(1, 0), 3000);
      // okno zaufania do folderu (jak w Claude Code) i „Zezwól” z Pulpitu
      if (start.widok_pokazowy?.startsWith("zaufanie")) {
        setTimeout(async () => {
          const id = await deck.nowa({ nazwa: "zaufanie", profil: "udawany", katalog: start.katalog_pokazowy ?? start.katalog_domowy, kolor: "#e879a8", argumenty: ["Test", "zaufanie"] });
          if (start.widok_pokazowy === "zaufanie-tak") setTimeout(() => deck.odpowiedz(id, true), 2500);
        }, 3000);
      }
      if (start.widok_pokazowy === "nowa-wersja") setTimeout(() => ((deck.nowyProgram = { wersja: "9.9.9", adres: "https://github.com/cyryllo/SwarmDeck/releases/latest" }), deck.pokazUstawienia("o-programie")), 3000);
      if (start.widok_pokazowy === "zakoncz")
        setTimeout(() => (pytanieKonca = deck.sesje.filter((s) => s.stan === "pracuje" || s.stan === "czeka").map((s) => s.id)), 5000);
      if (start.widok_pokazowy === "lokalne") deck.wybierzZestaw(deck.zestawy[1].id);
      // test odświeżania terminali po powrocie z innego zestawu (błąd z 2026-12-09)
      if (start.widok_pokazowy === "powrot") {
        setTimeout(() => deck.wybierzZestaw(deck.zestawy[1].id), 3000);
        setTimeout(() => deck.wybierzZestaw(deck.zestawy[0].id), 5000);
      }
      // podgląd pliku z projektu pokazowego, np. SWARMDECK_DEMO_WIDOK=podglad:README.md
      if (start.widok_pokazowy?.startsWith("podglad:") && start.katalog_pokazowy) {
        const plik = `${start.katalog_pokazowy}/${start.widok_pokazowy.slice(8)}`;
        setTimeout(() => deck.otworzPlik(plik), 3000);
      }
      // zamykanie zestawu z sesjami: pytanie; „zestaw-zamknij-tak” od razu potwierdza
      if (start.widok_pokazowy?.startsWith("zestaw-zamknij")) {
        setTimeout(() => deck.poprosOZamkniecieZestawu(deck.zestawy[0].id), 3000);
        if (start.widok_pokazowy === "zestaw-zamknij-tak") setTimeout(() => deck.zamknijZestaw(deck.zestawy[0].id), 5000);
      }
      // klik w powiadomienie sesji spoza paneli (to samo, co robi prawdziwe powiadomienie)
      if (start.widok_pokazowy === "powiadomienie-klik") setTimeout(() => deck.poKlikuPowiadomienia(deck.sesje[1].id), 3000);
      // pusty zestaw („Zestaw N”) + pierwsza sesja w nim -> karta dostaje nazwę projektu
      if (start.widok_pokazowy === "zestaw-nazwa-projektu" && start.katalog_pokazowy) {
        const katalog = start.katalog_pokazowy;
        setTimeout(async () => {
          const zid = deck.dodajZestaw();
          await deck.nowa({ nazwa: "sesja", profil: "udawany", katalog, kolor: "#4fd1c5", zestaw: zid });
        }, 3000);
      }
      // edycja grupy połączenia litera po literze: pole nie może tracić kursora (wynik w pasku na dole)
      if (start.widok_pokazowy === "grupa-pisanie") {
        deck.pokazUstawienia("ssh");
        setTimeout(async () => {
          const wiersz = [...document.querySelectorAll(".wiersz")].find((w) => w.textContent?.includes("gitlab"));
          [...(wiersz?.querySelectorAll("button") ?? [])].find((b) => b.textContent === t("Edytuj"))?.click();
          await new Promise((r) => setTimeout(r, 300));
          const pole = () => document.querySelector<HTMLInputElement>(".grupa-pole input");
          pole()?.focus();
          const tekst = "Nowa grupa\\Testy";
          for (let i = 1; i <= tekst.length; i++) {
            const p = pole();
            if (!p || document.activeElement !== p) break;
            p.value = tekst.slice(0, i);
            p.dispatchEvent(new Event("input", { bubbles: true }));
            await new Promise((r) => setTimeout(r, 60));
          }
          const p = pole();
          deck.komunikat = `pole: ${p?.value ?? "brak"} · kursor w polu: ${document.activeElement === p ? "tak" : "nie"}`;
        }, 3000);
      }
      // przycisk „Połączenia” w górnym pasku otwarty (lista z grupami); „polaczenia-szukaj:<tekst>” - z wpisanym tekstem
      if (start.widok_pokazowy?.startsWith("polaczenia-lista")) {
        setTimeout(async () => {
          document.querySelector<HTMLButtonElement>(".kotwica .przycisk")?.click();
          const tekst = start.widok_pokazowy!.split(":")[1];
          if (!tekst) return;
          // „polaczenia-lista-klik:<tekst>” - klik w pierwsze znalezione (jak Enter)
          const klik = start.widok_pokazowy!.startsWith("polaczenia-lista-klik");
          await new Promise((r) => setTimeout(r, 500));
          const pole = document.querySelector<HTMLInputElement>(".kotwica input");
          if (pole) (pole.value = tekst), pole.dispatchEvent(new Event("input", { bubbles: true }));
          if (klik) setTimeout(() => document.querySelector<HTMLButtonElement>(".kotwica .polacz")?.click(), 400);
        }, 3000);
      }
      // nowy zestaw z układem 1 i trzy sesje dodawane po kolei: układ ma urosnąć do 3, a 1 i 2 być zablokowane
      if (start.widok_pokazowy === "zestaw-rosnie" && start.katalog_pokazowy) {
        const katalog = start.katalog_pokazowy;
        setTimeout(async () => {
          const zid = deck.dodajZestaw();
          deck.wybierzUklad("1");
          for (const [i, kolor] of ["#4fd1c5", "#f0b453", "#c792ea"].entries()) {
            await deck.nowa({ nazwa: `sesja ${i + 1}`, profil: "udawany", katalog, kolor, zestaw: zid });
          }
        }, 3000);
      }
      if (start.widok_pokazowy === "pulpit") setTimeout(() => deck.pokazPulpit(), 4000);
      if (start.widok_pokazowy === "sesja") setTimeout(() => deck.pokazSesje(deck.sesje[1].id), 4000);
      // przycisk „Sesja” w górnym pasku (jak klik) - otwiera aktywną sesję
      if (start.widok_pokazowy === "przycisk-sesja") setTimeout(() => (deck.aktywuj(deck.sesje[2].id), deck.pokazJednaSesje()), 4000);
      // zakończona sesja (Ctrl+D) -> przycisk „Uruchom ponownie”; „restart-po” od razu go klika
      if (start.widok_pokazowy?.startsWith("restart")) {
        setTimeout(() => api.pisz(deck.sesje[2].id, "\x04"), 3000);
        if (start.widok_pokazowy === "restart-po") setTimeout(() => deck.uruchomPonownie(deck.sesje[2].id), 5000);
      }
      // szukanie w terminalu (jak klik w lupę): pasek + zaznaczone znalezione słowo; „sesja-szukaj:” - w jednej sesji
      if (start.widok_pokazowy?.startsWith("szukaj:") || start.widok_pokazowy?.startsWith("sesja-szukaj:")) {
        const slowo = start.widok_pokazowy.split(":")[1];
        const id = deck.sesje[0].id;
        if (start.widok_pokazowy.startsWith("sesja-")) setTimeout(() => deck.pokazSesje(id), 3000);
        setTimeout(() => (deck.przelaczSzukanie(id), szukaj(id, slowo)), 4000);
      }
      // panel okienkowy z udawanym agentem ACP: wiadomość z @plikiem -> kroki, plan, zmiana pliku, prośba o zgodę
      // (katalog tymczasowy: po „Zezwól” udawany agent zapisuje plik)
      if (start.widok_pokazowy?.startsWith("okno") && start.katalog_pokazowy) {
        const katalog = start.katalog_pokazowy;
        const p = (pl: string, ang: string) => (i18n.jezyk === "en" ? ang : pl);
        setTimeout(async () => {
          const id = await deck.nowa({ nazwa: p("sklep · koszyk", "shop · cart"), profil: "udawany", katalog, kolor: "#4fd1c5", okno: true });
          const pytania = start.widok_pokazowy === "okno-pytania";
          setTimeout(() => deck.wyslijOkno(id, pytania ? p("Zadaj mi pytania o projekt.", "Ask me questions about the project.") : p("Dodaj plik z kodami rabatowymi.", "Add a file with discount codes."), pytania ? [] : ["README.md"]), 1500);
          if (start.widok_pokazowy === "okno-zgoda") setTimeout(() => deck.odpowiedz(id, true), 4500);
          // Pulpit z krokiem o wieloliniowym tytule (długie polecenie) - kafelek nie może się rozciągać
          if (start.widok_pokazowy === "okno-pulpit") setTimeout(() => {
            deck.odpowiedz(id, true);
            setTimeout(() => {
              const polecenie = "python3 - <<'EOF'\n" + Array.from({ length: 40 }, (_, i) => `linia ${i}`).join("\n") + "\nEOF";
              rozmowa(id)?.zdarzenie({ typ: "update", update: { sessionUpdate: "tool_call", toolCallId: "dlugi", title: polecenie, kind: "execute", status: "in_progress" } });
              deck.pokazPulpit();
            }, 2000);
          }, 4000);
          // blok kodu w odpowiedzi + klik „Kopiuj” (zrzut: „Skopiowano ✓”)
          if (start.widok_pokazowy === "okno-kopiuj") setTimeout(() => {
            deck.odpowiedz(id, true);
            setTimeout(() => {
              rozmowa(id)?.zdarzenie({ typ: "update", update: { sessionUpdate: "agent_message_chunk", content: { type: "text", text: "\n\nOpis wydania:\n\n```\n## Sklep 1.2.0\n\nKody rabatowe w koszyku.\n```\n" } } });
              setTimeout(() => (document.querySelector("[data-kopiuj]") as HTMLElement | null)?.click(), 500);
            }, 2000);
          }, 4000);
          // klik w nazwę pliku w odpowiedzi agenta (zwykły tekst) -> podgląd pliku
          if (start.widok_pokazowy === "okno-klik") setTimeout(() => (deck.odpowiedz(id, true), setTimeout(() => {
            const chodzik = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
            for (let w = chodzik.nextNode(); w; w = chodzik.nextNode()) {
              const i = (w.nodeValue ?? "").indexOf("RABAT.md");
              if (i < 0 || !(w.parentElement?.closest(".md"))) continue;
              const r = document.createRange();
              r.setStart(w, i + 2);
              r.setEnd(w, i + 3);
              const k = r.getBoundingClientRect();
              w.parentElement.dispatchEvent(new MouseEvent("click", { bubbles: true, clientX: k.left + 1, clientY: k.top + k.height / 2 }));
              break;
            }
          }, 2500)), 4000);
          // krok „Read <ścieżka>” - klik w ścieżkę w tytule karty -> podgląd pliku
          if (start.widok_pokazowy === "okno-krok") setTimeout(() => {
            const plik = `${katalog}/README.md`;
            rozmowa(id)?.zdarzenie({ typ: "update", update: { sessionUpdate: "tool_call", toolCallId: "czytaj-readme", title: `Read ${plik}`, kind: "read", status: "completed", locations: [{ path: plik, line: 40 }] } });
            setTimeout(() => [...document.querySelectorAll<HTMLElement>(".link-pliku")].at(-1)?.click(), 800);
          }, 4000);
          // plan do zatwierdzenia (jak ExitPlanMode z nakładki Claude) - Markdown sformatowany, karta od razu otwarta
          if (start.widok_pokazowy === "okno-plan") setTimeout(() => {
            const plan = p(
              "## Plan: kody rabatowe w koszyku\n\n### Zmiany\n1. **`src/koszyk.ts`** - pole na kod i przeliczenie sumy\n2. **`RABAT.md`** - lista kodów\n3. Testy w `test/koszyk.test.ts`\n\n### Sprawdzenie\n- `npm test`\n- ręcznie: kod `LATO10` daje 10%",
              "## Plan: discount codes in the cart\n\n### Changes\n1. **`src/cart.ts`** - a code field and the new total\n2. **`RABAT.md`** - the list of codes\n3. Tests in `test/cart.test.ts`\n\n### Checks\n- `npm test`\n- by hand: the code `SUMMER10` gives 10%",
            );
            rozmowa(id)?.zdarzenie({ typ: "update", update: { sessionUpdate: "tool_call", toolCallId: "plan", title: "Approve Plan", kind: "switch_mode", status: "pending",
              content: [{ type: "content", content: { type: "text", text: plan } }] } });
            setTimeout(() => document.querySelector(".plan-md")?.closest(".rozmowa")?.scrollTo({ top: 1e6 }), 300);
          }, 4000);
          // /compact po turze: karta „Rozmowa skompaktowana” z rozwiniętym streszczeniem (nie dymek „od Ciebie”)
          if (start.widok_pokazowy === "okno-kompakt") setTimeout(() => {
            deck.odpowiedz(id, true);
            setTimeout(() => deck.wyslijOkno(id, "/compact", []), 3000);
            setTimeout(() => {
              document.querySelector<HTMLElement>(".kompakt .krok")?.click();
              setTimeout(() => document.querySelector(".kompakt")?.closest(".rozmowa")?.scrollTo({ top: 1e6 }), 200);
            }, 4500);
          }, 4000);
          // agent zgłasza brak logowania - pasek „Zaloguj” nad polem wiadomości
          // „Zaloguj”: wysoki terminal z poleceniem, potem (udawany agent jest zalogowany) pasek i terminal znikają
          if (start.widok_pokazowy === "okno-logowanie-klik") setTimeout(() => {
            rozmowa(id)?.zdarzenie({ typ: "logowanie", status: { state: "unauthenticated" } });
            deck.pokazSesje(id);
            setTimeout(() => deck.zalogujAgenta(id), 500);
          }, 5000);
          // agent nie wystartował bez logowania (udawany z UDAWANY_LOGOWANIE=<plik>): pasek „Zaloguj” + „Uruchom
          // ponownie”; „logowanie” = zapis pliku, potem ponowny start - pasek i terminal znikają
          if (start.widok_pokazowy?.startsWith("okno-logowanie-start:")) setTimeout(() => {
            deck.pokazSesje(id);
            deck.zalogujAgenta(id);
            setTimeout(async () => {
              await api.zapiszPlik(start.widok_pokazowy!.slice(21), "ok");
              document.querySelector<HTMLElement>(".logowanie button.drugi")?.click();
            }, 5000);
          }, 4000);
          if (start.widok_pokazowy === "okno-logowanie") setTimeout(() => (rozmowa(id)?.zdarzenie({ typ: "logowanie", status: { state: "unauthenticated" } }), deck.pokazSesje(id)), 5000);
          // ponowne uruchomienie sesji okienkowej: nowa rozmowa w tym samym panelu + historia wczytana od agenta
          if (start.widok_pokazowy === "okno-restart") setTimeout(() => {
            const x = deck.sesja(id);
            if (x) (x.zakonczona = true), deck.uruchomPonownie(id);
          }, 4000);
          if (start.widok_pokazowy === "okno-szukaj") setTimeout(() => (deck.odpowiedz(id, true), setTimeout(() => ((deck.szukanie = id), szukaj(id, "RABAT")), 1500)), 4000);
        }, 2500);
      }
      // menu pod prawym klikiem w terminalu (po zaznaczeniu tekstu) i klikalny link
      if (start.widok_pokazowy === "menu-terminala") setTimeout(() => {
        const id = deck.sesje[0].id;
        terminal(id)?.term.write("\r\n  Strona: https://cyryllo.github.io/SwarmDeck/\r\n");
        zaznaczWszystko(id);
        deck.menuTerminala = { x: 700, y: 200, id };
      }, 4000);
      if (start.widok_pokazowy === "panele-terminal") setTimeout(() => deck.przelaczTerminalDolny(deck.sesje[0].id), 4000);
      // jedna sesja z plikiem w podglądzie i dolnym terminalem (zrzut)
      if (start.widok_pokazowy?.startsWith("sesja-pelna") && start.katalog_pokazowy) {
        const plik = start.widok_pokazowy.split(":")[1];
        setTimeout(() => {
          deck.pokazSesje(deck.sesje[1].id);
          if (plik) deck.otworzPlik(`${start.katalog_pokazowy}/${plik}`);
          deck.przelaczTerminalDolny(deck.sesje[1].id);
        }, 4000);
      }
      // test przycisku Zezwól: Pulpit, po chwili „klik” w Zezwól przy pierwszej czekającej
      if (start.widok_pokazowy === "zgoda") setTimeout(() => (deck.pokazPulpit(), deck.odpowiedz(deck.sesje[1].id, true)), 4000);
      deck.odswiezPodsumowania();
    })();
    return () => {
      clearInterval(odswiezanie);
      clearInterval(odswiezanieWiedzy);
      clearInterval(odswiezaniePlikow);
      odpiecia.forEach((p) => p.then((f) => f()));
    };
  });

  // Tryb pokazowy (SWARMDECK_DEMO=1): udawani agenci we wszystkich stanach, dwa zestawy - do zrzutów i testów bez modelu.
  async function pokaz(dom: string) {
    // dane pokazowe w języku interfejsu (zrzuty do instrukcji po polsku i po angielsku)
    const en = i18n.jezyk === "en";
    const p = (pl: string, ang: string) => (en ? ang : pl);
    deck.zmienNazweZestawu(deck.zestawId, p("Sklep", "Shop"));
    deck.wybierzUklad("2x2");
    const k = (n: number) => ["#c792ea", "#4fd1c5", "#fb7185", "#facc15", "#60a5fa", "#f6a35b"][n];
    await deck.nowa({ nazwa: p("sklep · backend", "shop · backend"), profil: "udawany", katalog: dom, kolor: k(0), argumenty: [p("Dodaj kody rabatowe i testy.", "Add discount codes and tests."), "praca", "900"] });
    await deck.nowa({ nazwa: p("sklep · frontend", "shop · frontend"), profil: "udawany", katalog: dom, kolor: k(1), argumenty: [p("Pole na kod rabatowy w koszyku.", "A discount code field in the cart."), "pytanie"] });
    await deck.nowa({ nazwa: p("sklep · testy e2e", "shop · e2e tests"), profil: "udawany", katalog: dom, kolor: k(2), argumenty: [p("Napisz testy e2e koszyka.", "Write e2e tests for the cart."), "gotowe", "2"] });
    // pokazana jako sesja SSH (agent na serwerze) - w nagłówku panelu adres serwera zamiast katalogu
    await deck.nowa({ nazwa: p("serwer · płatności", "server · payments"), profil: "udawany", katalog: dom, kolor: k(4), argumenty: [p("Dodaj płatność BLIK.", "Add card payments."), "pytanie"],
      ssh: { polaczenie: "pokaz", katalog: p("~/sklep", "~/shop"), agent: "udawany", polecenie: "", adres: "dev@192.168.1.20" } });
    await deck.nowa({ nazwa: p("sklep · API docs", "shop · API docs"), profil: "udawany", katalog: dom, kolor: k(3), argumenty: [p("Opisz API koszyka.", "Document the cart API."), "praca", "900"] });
    // czat z lokalną Ollamą w osobnym zestawie (sama sesja, bez pytania - model nic nie liczy)
    const modele = await api.modele("ollama", "localhost:11434", "").catch(() => [] as string[]);
    await deck.nowa({ nazwa: p("Ollama · czat", "Ollama · chat"), profil: "ollama", katalog: dom, kolor: k(5), zestaw: p("+Lokalne", "+Local"), czat: { adres: "localhost:11434", klucz: "", model: modele[0] ?? "brak-modelu" }, dostep: { pliki: true, terminal: false, internet: true } });
    // wróć do „Sklepu”: pierwsza sesja przypięta, piąta (API docs) wypchnęła najdawniej używaną w tło
    deck.otworz(deck.sesje[0].id);
    deck.przypnij(deck.sesje[0].id);
    deck.komunikat = "";
  }

  function klawisze(e: KeyboardEvent) {
    // F5 / Ctrl+R przeładowałyby program (i przerwały sesje); w terminalu należą do powłoki (Ctrl+R = historia)
    const przeladuj = e.key === "F5" || ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "r");
    if (przeladuj && !(e.target as HTMLElement | null)?.closest?.(".xterm")) {
      e.preventDefault();
      return;
    }
    if (!czySkrotProgramu(e)) return;
    e.preventDefault();
    const k = e.key.toLowerCase();
    if (k === "tab") deck.nastepnaCzekajaca();
    else if (/^[1-9]$/.test(k)) {
      const z = deck.zestawy[Number(k) - 1];
      if (z) deck.wybierzZestaw(z.id);
    } else if (k === "f") {
      // szukanie w terminalu, który ostatnio miał fokus (Ctrl+F zostaje dla agenta / powłoki - w bashu to „w prawo”)
      // panel okienkowy - szukanie w jego rozmowie
      const id = deck.aktywna && deck.sesja(deck.aktywna)?.okno ? deck.aktywna : ostatniTerminal();
      if (id) deck.szukanie = id;
    } else if (k === "n") deck.oknoNowej = true;
    else if (k === "k") deck.przelacznik = !deck.przelacznik;
    else if (k === "d") deck.widok = deck.widok === "pulpit" ? "panele" : "pulpit";
  }

  // Menu prawego kliku z przeglądarki (WebKitGTK / WebView2) ma „Odśwież” / „Wstecz” - jeden klik przeładowuje
  // program i przerywa wszystkie sesje. Zostaje tylko w polach tekstowych i przy zaznaczeniu (wytnij / kopiuj / wklej).
  function menuPrzegladarki(e: MouseEvent) {
    if (e.defaultPrevented) return; // własne menu (terminal, sesja)
    const cel = e.target as HTMLElement | null;
    if (cel?.closest("input, textarea, [contenteditable='true'], [contenteditable='']")) return;
    if (!window.getSelection()?.isCollapsed) return;
    e.preventDefault();
  }

  // Przeciąganie kart i paneli to HTML5 drag & drop - na Windowsie działa tylko bez obsługi upuszczania plików przez
  // Tauri (dragDropEnabled: false). Wtedy plik upuszczony z menedżera plików otworzyłby się ZAMIAST programu
  // (przeładowanie = przerwane sesje) - plików z zewnątrz nie przyjmujemy nigdzie.
  function plikZZewnatrz(e: DragEvent) {
    if (!e.dataTransfer?.types.includes("Files")) return;
    e.preventDefault();
    e.dataTransfer.dropEffect = "none";
  }

  function opisSesji(id: string, stan: string) {
    const z = deck.zestaw(deck.sesja(id)?.zestaw ?? "");
    if (z?.przypiete.includes(id) && deck.naPanelu(id)) return `${t(stan)} · ${t("przypięta")}`;
    return `${t(stan)} · ${deck.naPanelu(id) ? t("na panelu") : t("w tle")}`;
  }
</script>

<svelte:window onkeydowncapture={klawisze} oncontextmenu={menuPrzegladarki} ondragover={plikZZewnatrz} ondrop={plikZZewnatrz} />

<div class="aplikacja">
  <header>
    <div class="logo">
      <img class="znak" src={logo} alt="" width="28" height="28" />
      <b>SwarmDeck</b>
    </div>

    <div class="widoki">
      <button type="button" class:wybrany={deck.widok === "pulpit"} title={t("Wszystkie sesje naraz (Ctrl+Shift+D)")} onclick={() => deck.pokazPulpit()}>
        <svg viewBox="0 0 24 24" width="14" height="14" aria-hidden="true"><rect x="3" y="3" width="7" height="7" rx="1" /><rect x="14" y="3" width="7" height="7" rx="1" /><rect x="3" y="14" width="7" height="7" rx="1" /><rect x="14" y="14" width="7" height="7" rx="1" /></svg>
        {t("Pulpit")}
        {#if czekajace.length}<span class="licznik-czeka">{czekajace.length}</span>{/if}
      </button>
      <button type="button" class:wybrany={deck.widok === "sesja"} title={t("Jedna sesja na cały ekran, pozostałe na liście z lewej")} onclick={() => deck.pokazJednaSesje()}>
        <svg viewBox="0 0 24 24" width="14" height="14" aria-hidden="true"><rect x="3" y="4" width="18" height="16" rx="1" /></svg>
        {t("Sesja")}
      </button>
      <button type="button" class:wybrany={deck.widok === "panele"} title={deck.widok === "sesja" ? t("Wróć do układu z podziałem na panele") : t("Sesje w panelach (Ctrl+Shift+D)")} onclick={() => (deck.widok === "sesja" && deck.sesjaWidoku ? deck.otworz(deck.sesjaWidoku) : (deck.widok = "panele"))}>
      <svg viewBox="0 0 24 24" width="14" height="14" aria-hidden="true"><rect x="3" y="4" width="8" height="16" rx="1" /><rect x="13" y="4" width="8" height="16" rx="1" /></svg>
      {t("Panele")}
    </button>
    </div>
    {#if deck.widok === "panele"}
      <span class="etykieta">{t("Układ:")}</span>
      <div class="uklady">
        {#each UKLADY as u (u.k)}
          {@const zablokowany = u.n < deck.minimumPaneli}
          <button
            type="button"
            title={zablokowany ? t("Za mało paneli na sesje tego zestawu - zamknij, przenieś albo odepnij sesję, żeby wybrać ten układ") : t(u.opis)}
            class:wybrany={u.k === deck.z.uklad}
            disabled={zablokowany}
            onclick={() => deck.wybierzUklad(u.k)}
          >{u.nazwa}</button>
        {/each}
      </div>
    {/if}
    <div class="odstep"></div>
    <PrzyciskPolaczen {katalogDomowy} />
    <button type="button" class="przejdz" title={t("Szybkie przełączanie: sesja, zestaw, plik albo akcja (Ctrl+Shift+K)")} onclick={() => (deck.przelacznik = true)}>
      <svg viewBox="0 0 24 24" width="13" height="13" aria-hidden="true"><circle cx="11" cy="11" r="7" /><path d="M20 20l-4-4" /></svg>
      <span>{t("Przejdź do…")}</span>
      <kbd>Ctrl+Shift+K</kbd>
    </button>
    <button type="button" class="ustawienia" class:wybrany={deck.widok === "ustawienia"} title={[t("Ustawienia"), deck.aktualizacje ? `${t("Dostępne aktualizacje")}: ${deck.aktualizacje}` : "", deck.nowyProgram ? t("Nowa wersja SwarmDecka: {wersja}", { wersja: deck.nowyProgram.wersja }) : ""].filter(Boolean).join(" · ")} aria-label={t("Ustawienia")} onclick={() => (deck.widok === "ustawienia" ? (deck.widok = "panele") : deck.pokazUstawienia())}>
      {#if deck.aktualizacje || deck.nowyProgram}<span class="kropka-aktualizacji"></span>{/if}
      <svg viewBox="0 0 24 24" width="17" height="17" aria-hidden="true"><circle cx="12" cy="12" r="3" /><path d="M19.4 15a1.7 1.7 0 0 0 .3 1.8l.1.1a2 2 0 1 1-2.8 2.8l-.1-.1a1.7 1.7 0 0 0-1.8-.3 1.7 1.7 0 0 0-1 1.5V21a2 2 0 1 1-4 0v-.1a1.7 1.7 0 0 0-1.1-1.5 1.7 1.7 0 0 0-1.8.3l-.1.1a2 2 0 1 1-2.8-2.8l.1-.1a1.7 1.7 0 0 0 .3-1.8 1.7 1.7 0 0 0-1.5-1H3a2 2 0 1 1 0-4h.1a1.7 1.7 0 0 0 1.5-1.1 1.7 1.7 0 0 0-.3-1.8l-.1-.1a2 2 0 1 1 2.8-2.8l.1.1a1.7 1.7 0 0 0 1.8.3H9a1.7 1.7 0 0 0 1-1.5V3a2 2 0 1 1 4 0v.1a1.7 1.7 0 0 0 1 1.5 1.7 1.7 0 0 0 1.8-.3l.1-.1a2 2 0 1 1 2.8 2.8l-.1.1a1.7 1.7 0 0 0-.3 1.8V9a1.7 1.7 0 0 0 1.5 1H21a2 2 0 1 1 0 4h-.1a1.7 1.7 0 0 0-1.5 1z" /></svg>
    </button>
    <button type="button" class="nowa" title={t("Nowa sesja (Ctrl+Shift+N)")} onclick={() => (deck.oknoNowej = true)}>{t("+ Nowa sesja")}</button>
  </header>

  {#if wiedza.pasek}
    <div class="pasek-wiedzy">
      <svg viewBox="0 0 24 24" width="13" height="13" aria-hidden="true"><path d="M4 5a2 2 0 0 1 2-2h13v16H6a2 2 0 0 0-2 2z" /><path d="M4 21V5" /><path d="M8 7h7" /></svg>
      <span>{wiedza.pasek.tekst}</span>
      <button type="button" title={t("Odłącz - pliki wrócą do projektu jako zwykłe pliki")} onclick={() => wiedza.cofnij()}>{t("Cofnij")}</button>
      <button type="button" aria-label={t("Zamknij")} onclick={() => (wiedza.pasek = null)}>✕</button>
    </div>
  {/if}
  {#if deck.widok === "panele"}
    <Zestawy />
    <div class="srodek">
      <aside>
        <div class="tytul">{t("SESJE W ZESTAWIE")}</div>
        {#each sesjeZestawu as s (s.id)}
          <button
            type="button"
            class="sesja"
            class:aktywna={deck.aktywna === s.id}
            class:w-tle={!deck.naPanelu(s.id)}
            title={deck.naPanelu(s.id) ? t("Na panelu") : t("Działa w tle - klik wstawi ją w panel używany najdawniej")}
            onclick={() => deck.otworz(s.id)}
            oncontextmenu={(e) => deck.pokazMenuSesji(e, s.id)}
          >
            <span class="pasek" style:background={s.kolor}></span>
            <span class="kropka" style:background={KOLORY_STANU[s.stan]}></span>
            <span class="opis">
              <span class="nazwa">{s.nazwa}</span>
              <span class="pod">{s.zakonczona ? t("zakończona") : opisSesji(s.id, s.stan)}</span>
            </span>
          </button>
        {:else}
          <div class="pusto">{t("Brak sesji w tym zestawie. Kliknij „+ Nowa sesja”.")}</div>
        {/each}
        {#if deck.katalogDrzewa}
          <div class="kreska"></div>
          {#key deck.katalogDrzewa}<DrzewoPlikow katalog={deck.katalogDrzewa} />{/key}
        {/if}
      </aside>

      <main style={deck.cssSiatki} bind:this={siatkaEl}>
        {#each deck.widoczne as id, i (i)}
          <Panel {id} miejsce={i} duzy={deck.z.uklad === "1+2" && i === 0} />
        {/each}
        <Podzialy {siatkaEl} />
      </main>
      {#if deck.podglad.otwarty}<Podglad />{/if}
    </div>
  {:else if deck.widok === "ustawienia"}
    <Ustawienia />
  {:else if deck.widok === "pulpit"}
    <Pulpit />
  {:else}
    <WidokSesji />
  {/if}

  <footer>
    {#if deck.komunikat}
      <span>{deck.komunikat}</span>
    {:else if czekajace.length}
      <span class="czeka">{t("Czeka:")} {czekajace.map((s) => s.nazwa).join(", ")}</span>
    {:else}
      <span>{t("Żadna sesja nie czeka.")}</span>
    {/if}
    <span class="odstep"></span>
    <span>{t("Ctrl+Tab - następna czekająca · Ctrl+1…9 - zestaw · Ctrl+Shift+D - Pulpit · Ctrl+Shift+F - szukaj w terminalu · Ctrl+Shift+K - przejdź do… · Ctrl+Shift+N - nowa sesja")}</span>
  </footer>
</div>


{#if pytanieKonca}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="tlo-pytania" onclick={(e) => e.target === e.currentTarget && (pytanieKonca = null)} onkeydown={(e) => e.key === "Escape" && (pytanieKonca = null)}>
    <div class="pytanie-konca" role="alertdialog" aria-label={t("Zakończyć SwarmDeck?")}>
      <h2>{t("Zakończyć SwarmDeck?")}</h2>
      <p>{t("Te sesje pracują albo czekają - zakończenie programu zatrzyma ich agentów:")}</p>
      <ul>
        {#each pytanieKonca as id (id)}
          {@const s = deck.sesja(id)}
          {#if s}<li><span class="pasek" style:background={s.kolor}></span>{s.nazwa}<span class="stan-konca" style:color={KOLORY_STANU[s.stan]}>{t(s.stan)}</span></li>{/if}
        {/each}
      </ul>
      <div class="przyciski-konca">
        <!-- svelte-ignore a11y_autofocus -->
        <button type="button" class="anuluj" autofocus onclick={() => (pytanieKonca = null)}>{t("Anuluj")}</button>
        <button type="button" class="zakoncz" onclick={() => api.zakoncz()}>{t("Zakończ mimo to")}</button>
      </div>
    </div>
  </div>
{/if}

<MenuSesji />
{#if deck.przelacznik}<Przelacznik />{/if}
{#if wiedza.oknoPolaczenia}
  {#key wiedza.oknoPolaczenia}<OknoWiedzy katalog={wiedza.oknoPolaczenia} />{/key}
{/if}
{#if wiedza.pytania.length}
  {#key wiedza.pytania[0]}<PytanieWiedzy p={wiedza.pytania[0]} />{/key}
{/if}
<MenuTerminala />
{#if deck.edycjaSesji}
  <EdycjaSesji />
{/if}

{#if deck.oknoSzablonu}
  <OknoSzablonu {katalogDomowy} />
{/if}

{#if deck.oknoNowej && deck.profile.length}
  <NowaSesja profile={deck.profile} {katalogDomowy} />
{/if}

<style>
  .aplikacja { height: 100%; display: flex; flex-direction: column; }
  .tlo-pytania { position: fixed; inset: 0; background: #0009; display: grid; place-items: center; z-index: 40; }
  .pytanie-konca { width: 460px; padding: 18px 20px; border-radius: 12px; background: var(--karta); border: 1px solid #4a525c; box-shadow: 0 20px 60px #000a; }
  .pytanie-konca h2 { margin: 0 0 8px; font-size: 16px; }
  .pytanie-konca p { margin: 0 0 10px; color: var(--tekst-2); line-height: 1.45; }
  .pytanie-konca ul { list-style: none; margin: 0 0 14px; padding: 0; display: flex; flex-direction: column; gap: 6px; }
  .pytanie-konca li { display: flex; align-items: center; gap: 8px; font-size: 13px; }
  .stan-konca { margin-left: auto; font-size: 12px; }
  .pytanie-konca .pasek { height: 16px; }
  .przyciski-konca { display: flex; justify-content: flex-end; gap: 8px; }
  .przyciski-konca button { height: 32px; padding: 0 14px; border-radius: 7px; font-size: 12.5px; cursor: pointer; }
  .anuluj { border: 1px solid var(--ramka-jasna); background: #2c3138; }
  .zakoncz { border: 1px solid #6b3a3f; background: #3a1d21; color: #f47c84; font-weight: 600; }
  header {
    height: 48px;
    flex: none;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 0 14px;
    border-bottom: 1px solid var(--ramka);
    background: var(--pasek);
  }
  .logo { display: flex; align-items: center; gap: 8px; width: 160px; flex: none; font-size: 14px; }
  .znak { width: 28px; height: 28px; flex: none; }
  svg { fill: none; stroke: currentColor; stroke-width: 2; }
  .etykieta { color: var(--szary); font-size: 12px; white-space: nowrap; }
  .widoki { display: flex; gap: 6px; margin-right: 12px; }
  .widoki button {
    display: flex;
    align-items: center;
    gap: 6px;
    height: 32px;
    padding: 0 12px;
    border-radius: 7px;
    border: 1px solid var(--ramka-jasna);
    background: #2c3138;
    font-size: 12.5px;
    cursor: pointer;
    white-space: nowrap;
  }
  .widoki button.wybrany { border-color: var(--akcent); background: var(--akcent-tlo); color: var(--akcent-jasny); }
  .licznik-czeka { min-width: 18px; height: 18px; padding: 0 5px; border-radius: 9px; background: var(--bursztyn); color: #241a08; font-size: 11px; font-weight: 700; display: grid; place-items: center; }
  .uklady { display: flex; gap: 4px; padding: 3px; border-radius: 8px; background: #15181b; border: 1px solid var(--ramka); }
  .uklady button { height: 26px; padding: 0 9px; border: none; border-radius: 6px; cursor: pointer; font-size: 12px; background: transparent; color: var(--tekst-2); }
  .uklady button.wybrany { background: var(--akcent-tlo); color: var(--akcent-jasny); font-weight: 600; }
  .uklady button:disabled { opacity: 0.35; cursor: default; }
  .odstep { flex: 1; }
  .przejdz { height: 30px; display: flex; align-items: center; gap: 8px; padding: 0 8px 0 10px; border-radius: 7px; border: 1px solid var(--ramka); background: #15181b; color: var(--szary); font-size: 12.5px; cursor: pointer; flex: none; }
  .przejdz:hover { border-color: var(--ramka-jasna); color: var(--tekst-2); }
  .przejdz svg { fill: none; stroke: currentColor; stroke-width: 2; stroke-linecap: round; }
  .przejdz kbd { font-family: var(--mono); font-size: 10px; color: var(--szary-2); border: 1px solid var(--ramka-jasna); border-radius: 4px; padding: 0 4px; }
  .ustawienia { width: 32px; height: 32px; flex: none; display: grid; place-items: center; border: none; border-radius: 7px; background: transparent; color: var(--szary); cursor: pointer; }
  .ustawienia:hover { background: #ffffff10; color: var(--tekst); }
  .ustawienia { position: relative; }
  .ustawienia.wybrany { background: var(--akcent-tlo); color: var(--akcent-jasny); }
  .kropka-aktualizacji { position: absolute; top: 5px; right: 5px; width: 8px; height: 8px; border-radius: 4px; background: var(--bursztyn); }
  .nowa { height: 32px; padding: 0 14px; border-radius: 7px; border: none; background: var(--akcent); color: #0b1a24; font-weight: 700; font-size: 12.5px; cursor: pointer; white-space: nowrap; flex: none; }

  .srodek { flex: 1; min-height: 0; display: flex; position: relative; }
  .kreska { height: 1px; background: #30363d; margin: 8px 4px; flex: none; }
  aside {
    width: 250px;
    flex: none;
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: 10px;
    background: var(--pasek);
    border-right: 1px solid var(--ramka);
    overflow: hidden;
  }
  aside > .sesja, aside > .tytul { flex: none; }
  .tytul { color: var(--szary); font-size: 11px; font-weight: 600; letter-spacing: 0.04em; padding: 0 6px 4px; }
  .sesja {
    display: flex;
    align-items: center;
    gap: 9px;
    width: 100%;
    padding: 5px 8px;
    border: none;
    border-radius: 6px;
    cursor: pointer;
    background: transparent;
    color: var(--tekst);
    text-align: left;
  }
  .sesja:hover { background: #ffffff0a; }
  .sesja.w-tle { color: #a3abb5; }
  .sesja.aktywna { background: var(--akcent-tlo); }
  .pasek { width: 4px; height: 26px; border-radius: 2px; flex: none; }
  .kropka { width: 8px; height: 8px; border-radius: 4px; flex: none; }
  .opis { flex: 1; min-width: 0; }
  .opis .nazwa { display: block; font-size: 12.5px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .opis .pod { display: block; color: var(--szary); font-size: 11px; }
  .pusto { color: var(--szary-2); font-size: 11.5px; padding: 6px; }

  main { flex: 1; min-width: 0; padding: 8px; display: grid; gap: 8px; position: relative; }

  footer {
    height: 28px;
    flex: none;
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 0 14px;
    border-top: 1px solid var(--ramka);
    background: var(--pasek);
    font-size: 11.5px;
    color: #a3abb5;
    white-space: nowrap;
    overflow: hidden;
  }
  footer .czeka { color: var(--bursztyn); overflow: hidden; text-overflow: ellipsis; }
  .pasek-wiedzy { flex: none; display: flex; align-items: center; gap: 10px; margin: 6px 14px 0; padding: 6px 8px 6px 12px; border-radius: 7px; border: 1px solid #4a3d74; background: #221d33; color: #d6c8fa; font-size: 12.5px; }
  .pasek-wiedzy svg { fill: none; stroke: #b49cf0; stroke-width: 2; stroke-linecap: round; stroke-linejoin: round; flex: none; }
  .pasek-wiedzy span { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .pasek-wiedzy button { height: 24px; padding: 0 8px; border: none; border-radius: 5px; background: transparent; color: var(--szary); font-size: 12px; cursor: pointer; }
  .pasek-wiedzy button:hover { background: #ffffff10; color: var(--tekst); }
</style>
