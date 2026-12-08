// Języki interfejsu. Tekst polski jest kluczem (kod czyta się po polsku), tłumaczenia w jezyki/<kod>.json.
// Brak tłumaczenia = tekst polski (test `npm run tlumaczenia` pilnuje, żeby wszystkie były).
// Zmienne w tekście: t("czeka {czas}", { czas: "2 min" }).
import { invoke } from "@tauri-apps/api/core";
import en from "./jezyki/en.json";

export type Jezyk = "pl" | "en";

export const JEZYKI: { kod: Jezyk; nazwa: string }[] = [
  { kod: "pl", nazwa: "Polski" },
  { kod: "en", nazwa: "English" },
];

const SLOWNIKI: Record<Jezyk, Record<string, string> | null> = { pl: null, en };

function startowy(): Jezyk {
  const zapisany = localStorage.getItem("jezyk");
  if (zapisany === "pl" || zapisany === "en") return zapisany;
  // Pierwsze uruchomienie: język systemu (polski albo angielski dla wszystkich innych).
  return navigator.language.toLowerCase().startsWith("pl") ? "pl" : "en";
}

export const i18n = $state({ jezyk: startowy() });

export function t(tekst: string, zmienne?: Record<string, string | number>) {
  let wynik = SLOWNIKI[i18n.jezyk]?.[tekst] ?? tekst;
  if (zmienne) for (const [k, v] of Object.entries(zmienne)) wynik = wynik.replaceAll(`{${k}}`, String(v));
  return wynik;
}

/** Przekazuje bieżący język do backendu (komunikaty błędów, czat z modelem w nowych sesjach). */
export function zsynchronizujJezyk() {
  document.documentElement.lang = i18n.jezyk;
  invoke("ustaw_jezyk", { jezyk: i18n.jezyk }).catch(() => {});
}

/** Wybór użytkownika - zapamiętany (bez wyboru język idzie za systemem). */
export function ustawJezyk(j: Jezyk) {
  i18n.jezyk = j;
  localStorage.setItem("jezyk", j);
  zsynchronizujJezyk();
}
