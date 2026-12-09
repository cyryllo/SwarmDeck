// Sprawdza tłumaczenia interfejsu: każdy tekst z t("...") w src/ musi mieć wpis w src/lib/jezyki/<kod>.json,
// a słownik nie powinien mieć wpisów, których kod już nie używa. Kod wyjścia 1 = brakuje tłumaczeń (CI).
// Użycie: node scripts/tlumaczenia.mjs
import { readFileSync, readdirSync, statSync } from "node:fs";
import { join } from "node:path";

// Teksty tłumaczone przez t(zmienna) - nie da się ich wyczytać z kodu, więc są tu wprost.
const DYNAMICZNE = [
  // stany sesji
  "pracuje", "czeka", "gotowe", "bezczynna", "zakończona",
  // opisy układów (UKLADY w deck.svelte.ts)
  "Jedna sesja", "Dwie kolumny", "Trzy kolumny", "Cztery kolumny - na szeroki ekran", "Siatka 2 na 2", "Duża po lewej, dwie po prawej",
  // sekcje okna Ustawienia (SEKCJE w Ustawienia.svelte)
  "Ogólne", "Agenci", "Szablony", "Połączenia SSH", "Internet", "O programie", "Wesprzyj",
  // widoki podglądu (NAZWY i OPISY w Podglad.svelte)
  "Kod", "Zmiany", "Strona", "Obraz", "Markdown",
  "Kod z numerami linii - też edytor", "Co zmieniło się od ostatniego commita", "Strona jak w przeglądarce",
  "Obraz zmniejszony do panelu", "Markdown sformatowany",
  // ekran Agenci (STANY, filtry, komunikaty po akcji w Agenci.svelte)
  "aktualny", "aktualizacja", "nie zainstalowany", "instaluję…", "własny", "wbudowany",
  "Wszyscy", "Zainstalowani", "Do instalacji",
  "{nazwa} odinstalowany.", "{nazwa} gotowy - wybierz go w „Nowej sesji”.",
  // nazwy agentów z backendu (src-tauri/src/profil.rs)
  "Claude Code", "OpenAI Codex CLI", "Gemini CLI", "Qwen Code", "GitHub Copilot CLI", "OpenCode", "Powłoka (terminal)", "SSH (zdalny serwer)", "Ollama (model lokalny)", "LiteLLM (router modeli)", "Udawany agent (test)",
];

function pliki(katalog) {
  return readdirSync(katalog).flatMap((n) => {
    const p = join(katalog, n);
    return statSync(p).isDirectory() ? pliki(p) : /\.(svelte|ts)$/.test(n) ? [p] : [];
  });
}

const uzyte = new Set(DYNAMICZNE);
for (const p of pliki("src")) {
  const tekst = readFileSync(p, "utf8");
  for (const m of tekst.matchAll(/\bt\(\s*"((?:[^"\\]|\\.)*)"/g)) uzyte.add(JSON.parse(`"${m[1]}"`));
}

let bledy = 0;
for (const plik of readdirSync("src/lib/jezyki").filter((n) => n.endsWith(".json"))) {
  const slownik = JSON.parse(readFileSync(join("src/lib/jezyki", plik), "utf8"));
  const brak = [...uzyte].filter((k) => !(k in slownik));
  const zbedne = Object.keys(slownik).filter((k) => !uzyte.has(k));
  if (brak.length) {
    bledy++;
    console.log(`${plik}: brak ${brak.length} tłumaczeń:`);
    for (const k of brak) console.log(`  ${JSON.stringify(k)}`);
  }
  if (zbedne.length) console.log(`${plik}: nieużywane wpisy (do usunięcia): ${zbedne.map((k) => JSON.stringify(k)).join(", ")}`);
  if (!brak.length) console.log(`${plik}: komplet (${Object.keys(slownik).length} tekstów)`);
}
process.exit(bledy ? 1 : 0);
