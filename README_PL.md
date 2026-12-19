<p align="center"><img src="docs/img/ilustracje/logo.png" alt="SwarmDeck - maskotka: pszczoła w okularach i słuchawkach z laptopem" width="360"></p>

# SwarmDeck

![SwarmDeck - pasieka agentów AI: pszczelarz z pulpitem sterowania wśród uli, które są serwerami z agentami Claude, Gemini i Ollama](docs/img/ilustracje/pasieka.jpg)

Praca z wieloma agentami AI naraz, bez mylenia okien. SwarmDeck stawia każdą sesję agenta - Claude Code,
OpenAI Codex CLI, Gemini CLI, lokalny model z Ollamy, sesję SSH - w panelu z własnym kolorem i od razu widać,
która **pracuje**, która **czeka** na Ciebie, która jest **gotowa**, a która **bezczynna**.

*(English version: [README.md](README.md))*

![SwarmDeck - panele](docs/img/pl/panele.png)

## Możliwości

- **Kolor i stan każdej sesji**, także w tle; `Ctrl+Tab` skacze do następnej czekającej.
- **Panele, które nigdy nie zmieniają się same** - 1-4 kolumny, 2×2, 1+2, z regulowanym rozmiarem
  i pinezką; zestawy jako karty i szablony zestawów (także cały obszar pracy naraz).
- **Panel okienkowy** - rozmowa zamiast terminala (ACP): kroki jako karty, różnice, przyciski Zezwól / Odrzuć,
  historia rozmów; także dla lokalnych modeli.
- **Pulpit** wszystkich sesji z **Zezwól / Odrzuć** prosto z kafelka i limitami planu Claude; powiadomienia
  i ikona w zasobniku.
- **Dowolny agent** - instalacja i aktualizacje z programu, bez terminala i bez sudo.
- **Lokalne modele** (Ollama, LiteLLM) z wbudowanym czatem - w oknie albo w terminalu - który korzysta z plików,
  terminala w piaskownicy i internetu.
- **Szybkie przełączanie** (`Ctrl+Shift+K`) - przejście do dowolnej sesji, zestawu, pliku albo akcji po kawałku nazwy.
- **Sesje SSH** z zapisanej listy w grupach, do tego **RDP / VNC** otwierane w programie pulpitu zdalnego;
  import z Remote Desktop Managera (CSV) - hasła nigdy nie są zapisywane.
- **Baza wiedzy** (Linux) - `CLAUDE.md`, notatki, TODO i pamięć Claude w jednym folderze (Nextcloud, NAS), w projektach
  dowiązania: ta sama wiedza na każdym komputerze.
- **Pliki i podgląd** - kto zmienił który plik, edytor kodu, zmiany, powłoka pod każdym agentem.
- Kopia ustawień (eksport / import), polski i angielski; Linux (także ARM64), Windows i macOS (Apple Silicon, wersja próbna).

## Instalacja

**Debian, Ubuntu i pochodne** (repozytorium APT - aktualizacje przychodzą z aktualizacjami systemu):

```bash
curl -fsSLo /tmp/cyryllo-archive-keyring.deb https://deb.cyryllo.pl/cyryllo-archive-keyring.deb
sudo apt install /tmp/cyryllo-archive-keyring.deb
sudo apt update && sudo apt install swarmdeck
```

**Linux na ARM** (64-bit - Raspberry Pi 4/5, serwery i laptopy ARM): paczka `swarmdeck_…_arm64.deb` ze strony
[Wydania](../../releases) - `sudo apt install ./swarmdeck_*_arm64.deb` (repozytorium APT jest tylko dla amd64).

**Windows**: instalator (`.exe`) ze strony [Wydania](../../releases). Jest tam też paczka `.deb`.

**macOS** (Apple Silicon - M1 i nowsze; wersja próbna, Maki z procesorem Intel nie są obsługiwane): plik `.dmg`
ze strony [Wydania](../../releases) - przeciągnij SwarmDeck do Aplikacji. Program nie jest podpisany certyfikatem
Apple Developer, więc macOS blokuje pierwsze uruchomienie: Ustawienia systemowe → Prywatność i ochrona → „Otwórz
mimo to” albo raz w Terminalu:

```bash
xattr -dr com.apple.quarantine /Applications/SwarmDeck.app
```

## Dokumentacja

- [Instrukcja](docs/PRZEWODNIK.md) - każdy ekran ze zrzutem ([in English](docs/GUIDE.md))
- [Rozwój programu](docs/ROZWOJ.md) - budowanie ze źródeł, testy, jak działa rozpoznawanie stanu
- [Zgłoszenia błędów i pomysły](../../issues)

## Wsparcie projektu

![SwarmDeck - zarządzanie rojem AI: pszczelarz dyryguje rojem agentów, ule dla Claude, Gemini, OpenCode i lokalnych modeli](docs/img/ilustracje/dyrygent.jpg)

Ten program jest darmowy i otwarty, i taki zostanie. Jeśli Ci się przydaje, możesz postawić mi kawę. Wpłaty
pomagają opłacić serwery i domeny oraz kupić sprzęt do testów.

[![Postaw mi kawę](https://img.shields.io/badge/Postaw_mi_kaw%C4%99-buycoffee.to-F2A33A?style=for-the-badge)](https://buycoffee.to/cyryllo)

Link: https://buycoffee.to/cyryllo

## Licencja

[GPL-3.0](LICENSE). SwarmDeck to niezależny projekt, niezwiązany z Anthropic, OpenAI, Google, Ollamą ani
LiteLLM.
