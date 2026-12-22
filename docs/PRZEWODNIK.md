# SwarmDeck - instrukcja

SwarmDeck to program do pracy z wieloma agentami AI naraz: Claude Code, OpenAI Codex CLI, Gemini CLI, modelem
z Ollamy i innymi. Każda sesja dostaje swój **kolor** i widać, w jakim jest **stanie**: pracuje, czeka na Ciebie,
skończyła albo stoi bezczynna. Już nie pomylisz okien i nie przegapisz agenta, który czeka na zgodę.

(English version: [GUIDE.md](GUIDE.md))

## Instalacja

### Debian, Ubuntu i pochodne (repozytorium APT)

```bash
curl -fsSLo /tmp/cyryllo-archive-keyring.deb https://deb.cyryllo.pl/cyryllo-archive-keyring.deb
sudo apt install /tmp/cyryllo-archive-keyring.deb
sudo apt update && sudo apt install swarmdeck
```

Kolejne wersje przychodzą ze zwykłą aktualizacją systemu. Paczkę `.deb` (Debian 12, Ubuntu 22.04 i nowsze)
możesz też pobrać ze strony [Wydania](https://github.com/cyryllo/SwarmDeck/releases).

### Linux na ARM (64-bit)

Dla Raspberry Pi 4/5 (system 64-bitowy), serwerów i laptopów ARM: pobierz `swarmdeck_…_arm64.deb` ze strony
[Wydania](https://github.com/cyryllo/SwarmDeck/releases) i zainstaluj przez
`sudo apt install ./swarmdeck_*_arm64.deb`. Repozytorium APT ma tylko paczki amd64, więc nowe wersje nie
przychodzą z aktualizacją systemu - nową paczkę pobierz tak samo. Na Raspberry Pi terminale mogą działać wolniej
niż na PC.

### Windows

Pobierz `SwarmDeck_..._x64-setup.exe` ze strony [Wydania](https://github.com/cyryllo/SwarmDeck/releases)
i uruchom. Nowa wersja instaluje się na starą, a ustawienia i sesje zostają. O nowej wersji program powie sam:
bursztynowa kropka na zębatce i przycisk **Pobierz** w Ustawieniach → O programie.

### macOS (Apple Silicon, wersja próbna)

Pobierz `SwarmDeck_..._aarch64.dmg` ze strony [Wydania](https://github.com/cyryllo/SwarmDeck/releases)
i przeciągnij SwarmDeck do Aplikacji (M1 i nowsze; Maki z procesorem Intel nie są obsługiwane). Program nie jest
podpisany certyfikatem Apple Developer, więc macOS blokuje pierwsze uruchomienie: Ustawienia systemowe →
Prywatność i ochrona → **Otwórz mimo to** albo raz w Terminalu:

```bash
xattr -dr com.apple.quarantine /Applications/SwarmDeck.app
```

Nowa wersja: pobierz nowy `.dmg` i przeciągnij program na stary (ustawienia zostają). O nowej wersji program
powie sam, jak na Windowsie, ale plik `.dmg` jest budowany osobno: może pojawić się później albo nie być w każdej
wersji. Na macOS jeszcze nie: baza wiedzy jest niesprawdzona, czat z lokalnym modelem
nie uruchamia poleceń (jego piaskownica, bubblewrap, jest tylko na Linuksie), a klik w powiadomienie nie otwiera sesji.

### Agenci

SwarmDeck nie zawiera agentów - uruchamia te, które masz. Najprościej zainstalować je w programie:
Ustawienia → **Agenci** (więcej w rozdziale [Agenci](#agenci)).

## Pierwsza sesja

Kliknij **+ Nowa sesja** (u góry z prawej, albo `Ctrl+Shift+N`).

![Nowa sesja](img/pl/nowa-sesja.png)

- **Agent** - kto ma pracować. Na górze listy są zainstalowani agenci, niżej - niezainstalowani (szarzy).
- **Katalog projektu** - folder, w którym agent pracuje. Wybierz go przyciskiem **Wybierz…** albo kliknij
  jeden z ostatnio używanych.
- **Nazwa** - jeśli nic nie wpiszesz, sesja nazwie się np. „sklep · Claude”.
- **Zestaw** - karta nad panelami, do której trafi sesja (patrz [Zestawy](#zestawy)).
- **Kolor** - po nim rozpoznasz sesję wszędzie: w nagłówku panelu, na liście, na Pulpicie i w drzewie plików.

Kliknij **Uruchom** - sesja otworzy się w panelu.

## Trzy widoki

Przyciski u góry z lewej przełączają widok:

- **Pulpit** - kafelki wszystkich sesji ze wszystkich zestawów ([więcej](#pulpit)),
- **Sesja** - jedna sesja na cały ekran, pozostałe na liście z lewej ([więcej](#jedna-sesja)),
- **Panele** - kilka sesji obok siebie, w zestawach (niżej).

## Panele

![Panele](img/pl/panele.png)

Każdy panel to prawdziwy terminal z agentem. W nagłówku panelu:

- **kolor sesji** (pasek z lewej) i **kropka stanu**,
- nazwa, gałąź git (albo katalog), a dla sesji SSH - adres serwera,
- **stan**: **pracuje** (niebieski), **czeka** (bursztynowy - agent pyta o zgodę albo czeka na
  odpowiedź), **gotowe** (zielony - skończył, a Ty jeszcze tego nie widziałeś), **bezczynna** (szary),
- przyciski: **lupa** (szukanie), **terminal** (powłoka na dole panelu), **□|** (ta sesja sama na cały ekran), **pinezka**
  (panel przypięty nigdy nie zostanie wymieniony), **✕** (zakończ sesję - drugi klik potwierdza).

**Prawy klik** na sesji (na liście, w nagłówku panelu albo na kafelku Pulpitu) otwiera menu: **Edytuj sesję…**
(nazwa, kolor, zestaw, a dla lokalnego modelu model i dostęp), otwarcie jej samej na cały ekran i **Przesuń w lewo /
w prawo**. Panele zamienisz też miejscami, przeciągając nagłówek jednego na drugi.

**Układ** wybierasz u góry: 1, 2, 3, 4 kolumny, 2×2 albo 1+2. Granice między panelami da się przeciągać
(podwójny klik = równe). Zestaw ma tyle paneli, ile
sesji (do 4): nowa sesja sama powiększa układ, a układy za małe na sesje zestawu są wyłączone.

**Panele nigdy nie zmieniają się same.** Gdy sesji jest więcej niż paneli, te, których nie widać, pracują dalej w tle. Kliknięcie sesji
na liście po lewej wstawia ją w panel używany najdawniej (ale nigdy w przypięty).

Gdy sesja się zakończy (agent zamknięty, zerwane połączenie SSH), w nagłówku pojawia się **↻** - uruchamia
ją ponownie z tymi samymi ustawieniami. Claude Code wraca wtedy do swojej rozmowy.

**Zwykła powłoka i SSH:** `exit` (albo Ctrl+D) zamyka sesję razem z panelem. Zerwane połączenie i błąd SSH zostają na
ekranie, żeby było widać, co się stało.

### Terminal na dole i szukanie

Ikona terminala w nagłówku otwiera **zwykłą powłokę w katalogu projektu** pod agentem - na szybkie
`git status` czy `npm test`. Wysokość zmienisz, przeciągając jej górną krawędź. **✕** chowa terminal, ale
powłoka działa dalej.

![Terminal w panelu](img/pl/panel-terminal.png)

**Lupa** w nagłówku panelu szuka w jego terminalu, a **Ctrl+Shift+F** w terminalu, w którym ostatnio pisałeś (także w przewiniętej historii): Enter -
następne, Shift+Enter - poprzednie, Esc zamyka.

![Szukanie w terminalu](img/pl/szukaj.png)

## Zestawy

Karty nad panelami to **zestawy** - np. jeden na projekt. Każdy ma własny układ, panele i sesje. `Ctrl+1…9`
przełącza zestawy; kropka na karcie oznacza, że któraś sesja w zestawie czeka. Kolejność kart zmienisz, przeciągając
kartę albo przez jej menu (prawy klik). Podwójny klik na karcie
zmienia nazwę, prawy klik otwiera menu (zmień nazwę, zapisz jako szablon, zamknij zestaw). Nowy zestaw bierze nazwę od projektu
pierwszej sesji, dopóki nie nazwiesz go sam.

**✕** na karcie zamyka zestaw. Pusty znika od razu, a przy zestawie z sesjami program najpierw pokaże ich listę ze stanami
i zapyta - po potwierdzeniu kończy też ich agentów.

### Szablony zestawów

Szablon to gotowy komplet sesji, np. „Claude + Codex + terminal w trzech kolumnach”. Kliknij **+** obok
kart i wybierz szablon - podajesz tylko katalog projektu, a cały zestaw otwiera się sam: układ, sesje na
swoich miejscach, pinezki.

![Nowy zestaw z szablonu](img/pl/szablon.png)

Własny szablon najłatwiej zrobić z gotowego zestawu: ułóż go tak, jak lubisz, a potem prawy klik na karcie →
**Zapisz jako szablon…**.

![Zapis zestawu jako szablonu](img/pl/zapis-szablonu.png)

**Cały obszar pracy naraz:** prawy klik na dowolnej karcie → **Zapisz wszystkie jako szablon…** zapisuje
wszystkie karty razem z katalogami projektów. Taki szablon otwierasz przez **+** bez wybierania katalogu -
wszystkie karty wracają 1:1 (sesje, których katalogu już nie ma, są pominięte).

Szablony zmienisz w Ustawienia → **Szablony** (nazwa, układ, sesje: agent, kolor, przypięta).

![Ustawienia - szablony](img/pl/ustawienia-szablony.png)

## Pulpit

**Pulpit** (`Ctrl+Shift+D`) pokazuje wszystkie sesje ze wszystkich zestawów naraz. Kafelki układają się same:
najpierw czekające (z bursztynową ramką), potem pracujące, gotowe i bezczynne. Na kafelku: zadanie, ostatnie linie ekranu, gałąź git i jak długo sesja jest w obecnym stanie. Liczniki
stanów u góry filtrują kafelki. Gdy agent pyta o zgodę, odpowiesz **Zezwól / Odrzuć** prosto z kafelka.

![Pulpit](img/pl/pulpit.png)

U góry Pulpitu, obok liczników, mały kafel **Claude** pokazuje zużycie limitu 5-godzinnego i tygodniowego planu
Pro / Max (od 80% na bursztynowo); kiedy się odnowią - w dymku. Dane przychodzą z paska stanu Claude Code po każdej odpowiedzi Claude
w którejś sesji. Twój własny pasek stanu Claude Code działa dalej - SwarmDeck go wywołuje.
Obok pokazuje się taki sam kafel **Codex** z limitami planu ChatGPT (dane z sesji Codexa w oknie). Kafel widać tylko
wtedy, gdy masz otwartą sesję tego agenta.

`Ctrl+Tab` skacze do następnej czekającej sesji - z każdego widoku.

## Jedna sesja

Przycisk **Sesja** w górnym pasku pokazuje jedną sesję na cały ekran: tę, którą ostatnio tak oglądałeś, a jeśli takiej
nie ma - aktywną. Konkretną sesję otwiera **□|** (Przejdź do sesji) na kafelku Pulpitu albo w nagłówku panelu.

- po lewej u góry - **wszystkie sesje** zestaw po zestawie, każda ze swoim stanem; otwarta jest podświetlona
  i zostaje na swoim miejscu (kolejność się nie zmienia), czekająca ma bursztynowe tło; klik przeskakuje do sesji,
- pod nimi - **pliki projektu**,
- po prawej - **podgląd pliku** jako kolumna obok terminala (szerokość zmienisz, przeciągając jego lewą
  krawędź),
- **Panele** u góry wraca do zestawu tej sesji,
- na dole - pasek **Zezwól / Odrzuć**, gdy sesja czeka.

![Jedna sesja](img/pl/sesja.png)

## Panel okienkowy

Zamiast terminala sesja może być **rozmową w oknie**. W **Nowej sesji** wybierz Widok: **Okno**. Działa
z agentami mówiącymi ACP (Agent Client Protocol): Claude Code, Codex, Gemini CLI, a także z czatem Ollama / LiteLLM.

- Twoja wiadomość to niebieski dymek z prawej. **@** dołącza plik z projektu, **/** podpowiada polecenia agenta.
  Enter wysyła, Shift+Enter robi nową linię.
- Kroki agenta (czyta, szuka, uruchamia, zmienia) to karty; klik pokazuje wynik. Zmiany pliku widać od razu
  jako różnice (długie - pierwsze 60 linii, reszta po **Pokaż jeszcze … linii**), **Podgląd** otwiera plik.
- **Plan do zatwierdzenia** (tryb planowania Claude Code) jest od razu rozwinięty i sformatowany: nagłówki, listy, kod.
- Prośba o zgodę to bursztynowa karta: **Zezwól**, **Zawsze w tej sesji** albo **Odrzuć** - te same przyciski są
  na Pulpicie.
- Pytania agenta (np. Claude, zanim zacznie pracę) pokazują się **po kolei** w bursztynowym oknie nad polem
  wiadomości: odpowiedzi jako przyciski (cyfry też wybierają), „Inna odpowiedź”, Wstecz / Dalej / Wyślij, Pomiń.
- **Niewysłana wiadomość** z załącznikami zostaje przy swojej sesji - możesz przejść gdzie indziej i wrócić (do
  zamknięcia programu).
- **Długa rozmowa** pokazuje najpierw swój koniec, dzięki czemu przełączanie jest szybkie. Starsze wiadomości dochodzą
  przy przewijaniu w górę albo po **Pokaż wcześniejsze** na samej górze.
- Po skróceniu rozmowy (`/compact` albo samoczynnie) jest w niej karta **Rozmowa skompaktowana**; klik pokazuje
  streszczenie.
- Zrzut ekranu wklejasz **Ctrl+V**, plik obrazu dodaje **+ obraz**.
- Na dole: **Model**, **Myślenie**, **Tryb** (kiedy agent pyta o zgodę), pod „⋯” reszta ustawień agenta; po prawej
  **ile zostało kontekstu** rozmowy (w dymku tokeny i szacowany koszt); **Przerwij** (albo Esc).
- Blok kodu w odpowiedzi ma przycisk **Kopiuj**; całą odpowiedź (Markdown) skopiujesz ikoną, która pojawia się
  po najechaniu.
- **Historia** (na dole, gdy agent to umie - Claude Code, czat Ollama / LiteLLM): wcześniejsze rozmowy w tym projekcie
  z tytułem i datą - klik wczytuje rozmowę w tym samym panelu, **+ Nowa rozmowa** zaczyna od zera.
- Ścieżka pliku w karcie kroku i w odpowiedzi jest linkiem - klik otwiera plik w podglądzie, a gdy agent podał linię
  (albo w tekście jest `plik.rs:42`) - od razu w widoku Kod na tej linii.
- Po najechaniu na swoją wiadomość: **Kopiuj** i **Wyślij ponownie** (np. po błędzie albo przerwaniu).
- Komunikaty agenta (np. „Zbliżasz się do limitu”) to osobne karty w rozmowie. Gdy agent nie jest zalogowany, nad
  polem wiadomości pojawia się pasek z **Zaloguj** - otwiera terminal pod panelem z poleceniem logowania
  (np. `claude /login`); konto widać w dymku nad nazwą agenta w nagłówku.
- Sesja bez wpisanej nazwy dostaje nazwę od tytułu rozmowy, który nadaje agent („projekt · tytuł”).
- **Lupa** szuka w całej rozmowie, także w części, której jeszcze nie widać. Prawy klik na sesji → **Ta sama rozmowa w terminalu** przenosi
  rozmowę do zwykłego terminala - i z powrotem do okna.

Nowa sesja domyślnie startuje w oknie (jeśli agent ma nakładkę okienkową); terminal wybierasz w „Widok”. Widok
zmienisz też później - w **Edytuj sesję…** (prawy klik) i dla każdej sesji szablonu w Ustawienia → **Szablony**.

Claude Code i Codex potrzebują do okna **nakładki** - zainstalujesz ją w Ustawienia → Agenci („Claude Code (ACP)”,
„Codex (ACP)”). Nakładka Claude korzysta z zainstalowanego Claude Code i jego logowania.

![Panel okienkowy](img/pl/okno.png)

## Pliki i podgląd

Pod listą sesji jest **drzewo plików** projektu aktywnej sesji. Kropka w kolorze sesji oznacza, że ta sesja
zmieniła plik; bursztynowy wykrzyknik - że zmieniły go dwie sesje (warto sprawdzić, zanim któraś nadpisze
zmiany drugiej). Prawy klik: otwórz w podglądzie albo w domyślnym programie, pokaż w menedżerze plików, kopiuj ścieżkę, zmień nazwę, do kosza.

Klik w ścieżkę pliku na ekranie agenta (np. link w odpowiedzi Claude Code) też otwiera ją w podglądzie
SwarmDecka - kod w edytorze, obrazy w widoku Obraz.

Klik w plik otwiera **podgląd**: **Kod** (edytor z numerami linii, `Ctrl+S` zapisuje), **Zmiany** (od
ostatniego commita), **Strona** (HTML), **Obraz**, **Markdown** (z klikalnymi polami wyboru). W panelach
podgląd pływa nad terminalami (Esc zamyka); pinezka przypina go jako kolumnę.

![Podgląd pliku](img/pl/podglad.png)

## Baza wiedzy (Linux)

Pliki, których zwykle nie ma w gicie, a które pomagają agentom w pracy - `CLAUDE.md`, `NOTATKI.md`, `TODO.md`,
`AGENTS.md`, `GEMINI.md`, pamięć Claude - mogą leżeć w **jednym folderze dla wszystkich projektów**. W projekcie zostają
dowiązania (symlinki), więc agenci widzą zwykłe pliki. Gdy ten folder jest w Nextcloudzie albo na NAS-ie, ta sama wiedza
jest na każdym komputerze.

![Baza wiedzy](img/pl/ustawienia-wiedza.png)

- **Ustawienia → Baza wiedzy**: wybierz, gdzie jest baza. **Folder synchronizowany** (Nextcloud, Syncthing - lokalny
  folder klienta) albo **zasób na NAS-ie** (zamontowany SMB / NFS). Przy NAS-ie SwarmDeck trzyma lokalną kopię i sam
  ją synchronizuje (przy starcie, co 5 minut i po turze agenta), więc agenci mają wiedzę także bez dostępu do NAS-a.
- **Połączenie projektu**: prawy klik na sesji → **Połącz z bazą wiedzy…**. Okno pokazuje, co stanie się z każdym
  plikiem, zanim cokolwiek przeniesie; pliki śledzone przez gita zostają w repozytorium, a dowiązania trafiają do
  `.gitignore`. Projekt rozpoznawany jest po adresie repozytorium (`origin`), nie po ścieżce.
- **Drugi komputer**: sklonuj repozytorium i otwórz w nim sesję - SwarmDeck sam połączy pliki z bazy (pasek u góry,
  „Cofnij” odłącza). Gdy plik na tym komputerze różni się od bazy, pokaże różnice i zapyta: **Weź z bazy**,
  **Zachowaj lokalny** albo **Pomiń ten plik**. Odrzucona wersja trafia do `.kosz/` w bazie - nic nie ginie.
- **Fioletowa książka** w nagłówku sesji = wiedza projektu jest w bazie (dymek: pliki i stan synchronizacji, klik
  otwiera folder). Bursztynowa = w bazie są kopie konfliktów (np. „conflicted copy” z Nextclouda) - porównasz je
  i wybierzesz wersję w Ustawieniach. W drzewie plików pliki z bazy mają znaczek **⛓ baza**.
- **Wspólne instrukcje**: w głównym folderze bazy jest `WSPOLNE.md` - zaznacz Claude Code / Codex / Gemini, a ich
  globalne instrukcje (`~/.claude/CLAUDE.md` itd.) staną się dowiązaniem do niego. `INDEX.md` to spis projektów
  (część między znacznikami uzupełnia SwarmDeck, resztę możesz pisać sam).
- **Odłącz od bazy wiedzy** (menu sesji) zamienia dowiązania z powrotem w zwykłe pliki; baza zostaje bez zmian.
- Do bazy nie trafiają klucze, `.env` ani `.claude/settings.local.json`. Na Windowsie baza wiedzy jest niedostępna
  (dowiązania wymagałyby trybu dewelopera).

## Sesje SSH

W „Nowej sesji” wybierz agenta **SSH (zdalny serwer)**, potem połączenie z listy zapisanych w programie (hosty
z Twojego `~/.ssh/config` pokażą się po włączeniu tej opcji na dole Ustawienia → Połączenia). **+ Dodaj** zapisuje nowe: nazwa, host lub IP, port, użytkownik, opcjonalnie
klucz.

![Nowa sesja SSH](img/pl/nowa-ssh.png)

- **Po połączeniu**: zwykła powłoka, agent na serwerze (np. Claude Code - z rozpoznawaniem stanu) albo
  własne polecenie; opcjonalnie w katalogu na serwerze.
- **Stan**: długie polecenie (np. `apt upgrade`) jest **gotowe** dopiero, gdy wróci znak zachęty, a pytania takie jak
  `[Y/n]` i hasło `sudo` pokazują się jako **czeka**. Gdy program nie rozpozna Twojego znaku zachęty, uzna polecenie za
  skończone po minucie ciszy na ekranie. Tak samo działa zwykła powłoka.
- `exit` zamyka sesję (patrz [Panele](#panele)).
- **Hasła SwarmDeck nie zapisuje.** Gdy serwer o nie zapyta, wpisujesz je w terminalu (np. z menedżera
  haseł) - sesja pokazuje się wtedy jako **czeka**. Logowanie kluczem albo przez agenta SSH działa samo.
- Połączenia zmienisz w Ustawienia → **Połączenia**. Możesz je układać w **grupy** (pole „Grupa”, podgrupa po
  `\`, np. `Serwery Linux\Testowe`) - lista i „Nowa sesja” pokazują je w zwijanych gałęziach.
- Na tej samej liście trzymasz też **RDP i VNC**. Pulpitu zdalnego nie widać w panelu - **Połącz** otwiera go
  w programie systemu (KRDC, Remmina albo FreeRDP; na Windowsie `mstsc`; na Macu Windows App z App Store dla
  RDP i wbudowane Udostępnianie ekranu dla VNC). Znajdziesz je też w **Ctrl+Shift+K**.
- **Połączenia** w górnym pasku (obok „Przejdź do…”) to najszybsza droga: lista z grupami i szukaniem; klik
  w RDP / VNC otwiera program pulpitu zdalnego, klik w SSH od razu otwiera sesję w panelu (zwykła powłoka),
  a **⋯** przy SSH - „Nową sesję” z tym połączeniem (agent na serwerze, katalog).
- **Importuj z CSV…** wczytuje eksport z Remote Desktop Managera (Eksportuj → CSV): grupy przechodzą jak
  katalogi, haseł import nie przenosi, a połączenia, które już masz, są pomijane. Przed zapisem widzisz drzewo
  grup i wybierasz, co zaimportować.

![Połączenia](img/pl/ustawienia-ssh.png)

![Import połączeń z CSV](img/pl/import-polaczen.png)

## Lokalne modele (Ollama, LiteLLM)

Jako agenta możesz wybrać **Ollamę** albo router **LiteLLM**: podajesz adres (IP:port), dla LiteLLM
ewentualnie klucz, i model z listy. SwarmDeck ma wbudowany czat - niczego nie trzeba instalować poza samą
Ollamą / LiteLLM, z którymi program tylko się łączy. Jeśli masz [LamaDecka](https://github.com/cyryllo/LamaDeck),
jego serwery podpowiadają się same.

![Lokalny model](img/pl/lokalne.png)

Czat z modelem działa w **oknie** (domyślnie) albo w terminalu - wybór „Widok” w „Nowej sesji”. W oknie wygląda jak
rozmowa z Claude Code: odpowiedzi w Markdownie, „myślenie” modelu na szaro, każde narzędzie jako karta kroku (zapis
i zmiana pliku z różnicami), zgoda przyciskami **Zezwól / Zawsze w tej sesji / Odrzuć**, wybór modelu na dole okna,
`/nowa` - nowa rozmowa. Rozmowa wraca po ponownym uruchomieniu SwarmDecka.

Model dostaje narzędzia z **przełącznikami** (w „Nowej sesji” i w nagłówku panelu):

- **Pliki** - lista, odczyt i szukanie w katalogu projektu; zapis tylko za Twoją zgodą,
- **Terminal** - każde polecenie za Twoją zgodą, w piaskownicy (bubblewrap): zapis tylko w katalogu projektu,
  katalog domowy ukryty,
- **Internet** - wyszukiwanie i czytanie stron przez Twój SearXNG albo konto Ollama (Ustawienia →
  **Internet**).

![Ustawienia - internet](img/pl/ustawienia-internet.png)

## Agenci

Ustawienia → **Agenci**: lista agentów konsolowych z wersją, najnowszą wersją i przyciskami
**Zainstaluj / Aktualizuj / Odinstaluj** - bez terminala i bez uprawnień administratora (Claude Code - jego
instalatorem, pozostali przez npm). Kropka na zębatce = któryś agent ma aktualizację.

![Agenci](img/pl/agenci.png)

Klik w agenta otwiera jego **profil**: polecenie, argumenty, zmienne środowiskowe, wzorce stanu (po czym
program poznaje, że agent pracuje albo czeka) i klawisze dla Zezwól / Odrzuć. **Własny agent** to dowolne
polecenie z własnymi wzorcami.

Claude Code zgłasza swój stan sam (hooki) - SwarmDeck dokłada je tylko swoim sesjom, Twoje ustawienia Claude
zostają nietknięte. Pozostałych agentów program rozpoznaje po ekranie.

## Powiadomienia i zasobnik

Gdy sesja zaczyna czekać albo kończy pracę, a Ty na nią nie patrzysz, przychodzi **powiadomienie**: co się
stało, czego dotyczy, zestaw i agent. Na Linuksie i Windowsie kliknięcie wyciąga okno na wierzch i otwiera tę sesję na cały ekran.

Claude Code potrafi sam wrócić do pracy, gdy skończy się coś, co działało w tle. Takie tury powiadamiają tylko wtedy,
gdy agent coś do Ciebie napisał, i najwyżej raz na 3 minuty.

**Ikona w zasobniku** (pszczoła, ta sama co ikona programu) ma bursztynową kropkę, gdy coś czeka. Jej menu pokazuje, ile sesji czeka, pracuje, skończyło i jest
bezczynnych (kolorowe kółka jak na Pulpicie) - klik w stan otwiera Pulpit z samymi sesjami w tym stanie; **Pokaż
SwarmDeck** wyciąga okno na wierzch (na Windowsie liczby także w dymku po najechaniu). Zamknięcie okna (✕) chowa SwarmDeck do zasobnika - agenci
pracują dalej (można to wyłączyć w Ustawienia → Ogólne). Program zamykasz przez **Zakończ** w menu ikony;
jeśli agenci pracują, zapyta, czy na pewno.

![Pytanie przy zakończeniu](img/pl/zakoncz.png)

## Ustawienia

Zębatka u góry z prawej. **Ogólne**: język (polski / angielski), minimalizowanie do zasobnika i
**kopia ustawień** - Eksportuj… / Importuj… zapisuje w jednym pliku szablony, połączenia, agentów, adresy Ollama /
LiteLLM i resztę ustawień. Klucze API trafiają do kopii tylko po zaznaczeniu „Z kluczami API”; import kopii bez kluczy
zostawia klucze, które już masz. Pozostałe sekcje: Agenci, Szablony, Baza wiedzy, Połączenia, Internet, O programie, Wesprzyj.

![Ustawienia](img/pl/ustawienia.png)

Sesje, zestawy i ustawienia wracają po ponownym uruchomieniu. Pliki ustawień: na Linuksie
`~/.config/pl.cyryllo.swarmdeck/`, na Windowsie `%APPDATA%\pl.cyryllo.swarmdeck\`,
na macOS `~/Library/Application Support/pl.cyryllo.swarmdeck/`.

## Skróty klawiszowe

| Skrót | Co robi |
|---|---|
| `Ctrl+Tab` | następna czekająca sesja |
| `Ctrl+1…9` | zestaw 1…9 |
| `Ctrl+Shift+D` | Pulpit / Panele |
| `Ctrl+Shift+N` | nowa sesja |
| `Ctrl+Shift+F` | szukaj w terminalu |
| `Ctrl+Shift+K` | przejdź do… - wpisz kawałek nazwy sesji, zestawu, pliku albo akcji (też przycisk „Przejdź do…” u góry) |
| `Ctrl+S` | zapisz plik w podglądzie |
| `Esc` | zamknij podgląd / szukanie |

## Gdy coś nie działa

- **Agent jest zainstalowany, a SwarmDeck go nie widzi.** Sprawdź, czy polecenie agenta działa w nowym
  oknie terminala (np. `claude --version`). Program zagląda też sam do `~/.local/bin` i (na Windowsie) do
  folderu npm.
- **Stan sesji się nie zgadza** (np. agent pracuje, a widać „gotowe”). Wzorce dla Gemini CLI, Qwen Code,
  Copilot CLI i OpenCode są wstępne - możesz je poprawić w profilu agenta, a najlepiej
  [zgłosić](https://github.com/cyryllo/SwarmDeck/issues), co agent pokazuje na ekranie.
- **Puste albo migające terminale na Linuksie z kartą NVIDIA** - uruchom program z
  `WEBKIT_DISABLE_DMABUF_RENDERER=1`.
- **Przełączanie zestawów trwa długo** - uruchom program z `SWARMDECK_POMIAR=/tmp/swarmdeck-pomiar.log`. Po każdym
  przełączeniu na dolnym pasku i w tym pliku pojawi się czas oraz liczba narysowanych elementów - dołącz to do
  zgłoszenia (w pliku są nazwy zestawów, ale nie ma treści rozmów).
- **Ostrzeżenie `libayatana-appindicator is deprecated`** przy starcie z terminala jest nieszkodliwe - dotyczy
  systemowej biblioteki ikony w zasobniku.
- **Inny problem** - [zgłoś go na GitHubie](https://github.com/cyryllo/SwarmDeck/issues), najlepiej ze
  zrzutem ekranu.
