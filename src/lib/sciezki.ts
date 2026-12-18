// Ścieżki plików z terminala i z rozmowy -> plik do podglądu. Czyste funkcje (bez terminala i okna) - działają tak
// samo na Linuksie, macOS i Windowsie („C:\…”, „src\a.rs”, „file:///C:/…”).

/** Słowo-ścieżka obejmujące kolumnę `kol` linii albo null. */
export function sciezkaWLinii(linia: string, kol: number): string | null {
  // „\” - ścieżki Windowsa („docs\img\a.png”, „C:\Users\…”)
  const dozwolone = /[\w.\/\\~+@:-]/;
  if (!dozwolone.test(linia[kol] ?? "")) return null;
  let a = kol, b = kol;
  while (a > 0 && dozwolone.test(linia[a - 1])) a--;
  while (b < linia.length - 1 && dozwolone.test(linia[b + 1])) b++;
  let slowo = linia.slice(a, b + 1).replace(/[.:,;]+$/, "");
  if (/^[a-z]+:\/\//i.test(slowo)) return null; // http://, https://, file:// - nie nasze
  // „plik:12” / „plik:12:5” - numer linii odcinamy (podgląd otwiera plik)
  slowo = slowo.replace(/(:\d+)+$/, "");
  const wygladaNaPlik = /[\\/]/.test(slowo) || /\.[a-z0-9]{1,8}$/i.test(slowo);
  if (!wygladaNaPlik || /^[.\\/]+$/.test(slowo) || /^\d/.test(slowo)) return null;
  return slowo;
}

/** Ścieżka `sciezka` w katalogu projektu (bezwzględna zostaje). Na Windowsie jednolicie „\” - ta sama postać co
 *  w drzewie plików (kropki „kto zmienił”, ścieżka w nagłówku podglądu). */
export function wKatalogu(katalog: string, sciezka: string): string {
  const win = katalog.includes("\\") || /^[a-z]:/i.test(katalog);
  const s = sciezka.replace(/^\.[\\/]/, "");
  const pelna = /^([a-z]:)?[\\/]/i.test(s) ? s : `${katalog.replace(/[\\/]+$/, "")}/${s}`;
  return win ? pelna.replace(/\//g, "\\") : pelna;
}

/** Adres linku z odpowiedzi agenta -> ścieżka pliku i linia: „src/a.rs#L42”, „file:///C:/x/a.md” (-> „C:/x/a.md”). */
export function plikZLinku(href: string): { sciezka: string; linia: number | null } {
  const m = href.match(/#L(\d+)(?:-L?\d+)?$/i);
  let s = href.replace(/#.*$/, "").replace(/^file:\/\/[^/]*/i, "");
  try {
    s = decodeURIComponent(s);
  } catch {
    /* zostaje jak jest */
  }
  return { sciezka: s.replace(/^\/([a-z]:)/i, "$1"), linia: m ? Number(m[1]) : null };
}
