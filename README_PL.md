# SwarmDeck

Praca z wieloma agentami AI naraz, bez mylenia okien. SwarmDeck to aplikacja na pulpit, która ustawia
kilka sesji agentów obok siebie w panelach. Każdy panel to prawdziwy terminal z agentem: Claude Code,
OpenAI Codex CLI, dowolne inne polecenie konsolowe albo czat z własnym modelem z
[Ollamy](https://ollama.com) lub routera [LiteLLM](https://github.com/BerriAI/litellm). Każda sesja ma
swój kolor i od razu widać jej stan: **pracuje**, **czeka**, **gotowe** albo **bezczynna**.
Widzisz, który agent czeka na Twoją odpowiedź, i przechodzisz do niego jednym skrótem.

> **Status: 0.5.** Podstawa działa: panele i zestawy z prawdziwymi terminalami, kolory sesji,
> rozpoznawanie stanu, Pulpit, lokalne modele. Kolejne ekrany z projektu są w drodze (patrz [Plan](#plan)).
> Najpierw Linux, później Windows. [Zgłoszenia błędów i uwagi](../../issues) są mile widziane.

![SwarmDeck - panele](screenshots/swarmdeck-panele.png)

## Co już działa

- **Panele z prawdziwymi terminalami** - układy 1, 2, 3, 4 kolumny (na szeroki ekran), 2×2 i 1+2.
  Sesja wyjęta z panelu działa dalej w tle.
- **Kolor każdej sesji** - w nagłówku panelu, na liście sesji i wszędzie indziej, żeby zawsze było wiadomo,
  które okno jest które.
- **Rozpoznawanie stanu** - pracuje / czeka / gotowe / bezczynna, także dla sesji w tle.
  `Ctrl+Tab` przechodzi do następnej czekającej sesji.
- **Panele nigdy nie zmieniają się same.** Sesja z listy wchodzi w panel używany najdawniej i tylko po
  kliknięciu. Przypięty panel nigdy nie jest wymieniany.
- **Dowolny agent** - Claude Code, OpenAI Codex CLI, Gemini CLI, Qwen Code, GitHub Copilot CLI,
  OpenCode, zwykła powłoka albo własne polecenie.
- **Agenci** (Ustawienia → Agenci) - instalowanie, aktualizacja i odinstalowanie agentów bez terminala i bez sudo
  (Claude Code własnym instalatorem, agenci z npm do `~/.local`), z najnowszymi wersjami i kropką
  aktualizacji na zębatce. Każdy agent ma edytowalny profil: polecenie, argumenty, zmienne, wzorce stanu,
  klawisze Zezwól / Odrzuć.

  ![SwarmDeck - agenci](screenshots/swarmdeck-agenci.png)
- **Hooki Claude Code** - Claude Code sam zgłasza wysłane polecenie, prośbę o zgodę, koniec pracy i zmienione
  pliki; SwarmDeck podaje hooki tylko swoim sesjom (`--settings`), Twoje ustawienia Claude zostają nietknięte.
- **Lokalne modele** - wybierz agenta „Ollama” albo „LiteLLM”, podaj adres (IP:port) i dla LiteLLM
  ewentualnie klucz, a potem model z listy. SwarmDeck ma wbudowany czat, więc nic nie trzeba instalować.
  Jeśli masz [LamaDecka](https://github.com/cyryllo/LamaDeck), jego serwery Ollamy i router LiteLLM
  podpowiadają się same.
- **Narzędzia dla lokalnych modeli, z przełącznikami** (jak w LamaDecku): **Pliki** (lista, odczyt, szukanie;
  zapis tylko za Twoją zgodą), **Terminal** (każde polecenie za zgodą, w piaskownicy bubblewrap - zapis tylko
  w katalogu projektu, katalog domowy ukryty, sieć tylko przy włączonym Internecie) i **Internet** (wyszukiwanie
  przez Twój SearXNG albo konto Ollama - w Ustawieniach; SwarmDeck niczego nie instaluje).
- **Drzewo plików i podgląd** - pliki projektu pod listą sesji, kropki w kolorach sesji, które zmieniły plik
  (ostrzeżenie, gdy zmieniły go dwie); podgląd pływający nad panelami: edytor kodu, zmiany (git diff), Markdown
  z klikalnymi polami wyboru, strona, obraz.

  ![SwarmDeck - podgląd pliku](screenshots/swarmdeck-podglad.png)
- **Sesje SSH** - wybierz agenta „SSH (zdalny serwer)” i połączenie z listy (host lub IP, port, użytkownik,
  opcjonalnie klucz; Ustawienia → Połączenia SSH) albo host z Twojego `~/.ssh/config`. Po połączeniu: zwykła
  powłoka, agent na serwerze (np. Claude Code, z rozpoznawaniem stanu) albo własne polecenie, opcjonalnie
  w katalogu na serwerze. **Haseł SwarmDeck nie zapisuje** - gdy serwer o nie zapyta, wpisujesz je w terminalu
  panelu, a sesja pokazuje się jako „czeka”.
- **Nowa sesja** - wybierasz katalog projektu (systemowe okno wyboru folderu albo jeden z ostatnich),
  agenta, kolor i zestaw.
- **Szablony zestawów** - „+” obok kart otwiera cały zestaw z szablonu w katalogu projektu (układ, sesje,
  pinezki); prawy klik na karcie zapisuje zestaw jako szablon; edycja w Ustawieniach → Szablony.
- **Zestawy** - zakładki nad panelami (`Ctrl+1..9`), np. jeden na projekt, każdy z własnym układem, panelami
  i sesjami. Kropka na zakładce = sesja w tym zestawie czeka.
- **Pulpit** (`Ctrl+Shift+D`) - kafelki wszystkich sesji ze wszystkich zestawów: liczniki, które filtrują,
  czekające na górze, ostatnie zadanie, ostatnie linie ekranu, gałąź git, czas w obecnym stanie
  i **Zezwól / Odrzuć** prosto z kafelka.

  ![SwarmDeck - Pulpit](screenshots/swarmdeck-pulpit.png)
- **Ponowne uruchomienie i szukanie** - zakończona sesja startuje jednym kliknięciem (↻, przy SSH „Połącz
  ponownie”); Ctrl+Shift+F szuka w terminalu, także w przewiniętej historii.
- **Jedna sesja** (z Pulpitu albo ikoną □| w nagłówku panelu) - sesja na cały ekran: pliki projektu po lewej,
  podgląd pliku jako kolumna po prawej (szerokość do przeciągnięcia), pasek pozostałych sesji i Zezwól / Odrzuć,
  gdy czeka.
- **Terminal na dole** - ikona terminala w nagłówku panelu (i w jednej sesji) otwiera zwykłą lokalną powłokę
  w katalogu projektu pod agentem; wysokość zmieniasz, przeciągając jej górną krawędź.
- **Przypięte panele zostają na ekranie** - układy z mniejszą liczbą paneli, niż potrzebują przypięte, są wyłączone.
- **Powiadomienia na pulpicie**, gdy sesja zaczyna czekać albo kończy pracę (chyba że właśnie na nią patrzysz):
  co się stało, o co prosi agent albo zadanie, zestaw i agent. Na Linuksie kliknięcie otwiera sesję.
- **Ikona w zasobniku** z kropką, gdy coś czeka; zamknięcie okna minimalizuje SwarmDeck do zasobnika, więc agenci
  pracują dalej (można wyłączyć). Zakończenie programu przy pracujących agentach pyta, czy na pewno.
- **Zmiana rozmiaru paneli** - przeciągnij odstęp między panelami, podwójny klik = równe; zapamiętane w zestawie.
- **Sesje wracają po ponownym uruchomieniu** - zestawy, układy i sesje są zapamiętywane. Sesje Claude Code
  wznawiają swoją rozmowę (każda sesja ma własny identyfikator rozmowy).
- **Polski i angielski** - według języka systemu; zmiana w Ustawieniach (ikona zębatki), tam też
  „O programie” i „Wesprzyj”.

## Plan

- Więcej testów na Windowsie.
- Claude Code na lokalnym modelu (przez Ollamę albo LiteLLM).

## Pobieranie

### Instalacja z repozytorium (Debian, Ubuntu i pochodne)

    curl -fsSLo /tmp/cyryllo-archive-keyring.deb https://deb.cyryllo.pl/cyryllo-archive-keyring.deb
    sudo apt install /tmp/cyryllo-archive-keyring.deb
    sudo apt update && sudo apt install swarmdeck

Kolejne wersje przychodzą ze zwykłą aktualizacją systemu. Pozostałe programy: https://deb.cyryllo.pl

### Paczki

Paczki są na stronie [Wydania](../../releases): `.deb` dla Debiana 12, Ubuntu 22.04 i nowszych oraz instalator
dla Windowsa (`.exe`, jeszcze mało sprawdzony). Ollamy i LiteLLM nie ma w paczce - SwarmDeck łączy się z nimi,
jeśli je masz.

## Jak działa rozpoznawanie stanu

Claude Code sam zgłasza swój stan przez hooki. Dla pozostałych agentów SwarmDeck trzyma kopię ekranu każdej sesji
(także w tle) i kilka razy na sekundę patrzy na jego dolne wiersze. Każdy profil agenta ma wzorce: na przykład pytanie o zgodę oznacza **czeka**, a „esc to interrupt” oznacza
**pracuje**. Gdy agent nie ma wzorców, ruch na ekranie po naciśnięciu Enter oznacza **pracuje**, a cisza po
pracy oznacza **gotowe**.

## Budowanie ze źródeł

Wymagania: [Rust](https://rustup.rs) (stable), Node.js 20+ i
[wymagania Tauri](https://v2.tauri.app/start/prerequisites/). Na Debianie/Ubuntu:

```bash
sudo apt install libwebkit2gtk-4.1-dev build-essential curl wget file libxdo-dev libssl-dev \
  libayatana-appindicator3-dev librsvg2-dev
```

Potem:

```bash
npm install
npx tauri dev                    # uruchomienie z podglądem zmian na żywo
npx tauri build                  # wersja wydana i paczki
cd src-tauri && cargo test       # testy (rozpoznawanie stanu, terminale, czat, listy modeli)
```

Tłumaczenia: `src/lib/jezyki/en.json` (kluczem jest tekst polski); `npm run tlumaczenia` sprawdza, czy każdy
tekst ma tłumaczenie.

`SWARMDECK_DEMO=1` uruchamia pokaz z udawanymi agentami we wszystkich stanach (bez modelu AI).

Zbudowane na [Tauri 2](https://tauri.app), [xterm.js](https://xtermjs.org),
[portable-pty](https://crates.io/crates/portable-pty) i [Svelte 5](https://svelte.dev).

## Wsparcie projektu

Ten program jest darmowy i otwarty, i taki zostanie. Jeśli Ci się przydaje, możesz postawić mi kawę. Wpłaty pomagają opłacić serwery i domeny oraz kupić sprzęt do testów.

[![Postaw mi kawę](https://img.shields.io/badge/Postaw_mi_kaw%C4%99-buycoffee.to-F2A33A?style=for-the-badge)](https://buycoffee.to/cyryllo)

Link: https://buycoffee.to/cyryllo

## Licencja

[GPL-3.0](LICENSE). SwarmDeck to niezależny projekt, niezwiązany z Anthropic, OpenAI, Ollamą ani LiteLLM.
