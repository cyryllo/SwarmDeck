// Szukanie w rozmowie panelu okienkowego (ten sam pasek co w terminalu: lupa, Ctrl+Shift+F). Trafienia rysujemy
// sami jako półprzezroczyste prostokąty w osobnej warstwie (bez zmieniania DOM-u, którym rządzi Svelte); bieżące -
// mocniej i przewinięte na środek. (CSS Custom Highlight API w WebKitGTK podświetlał całe akapity.)

const kontenery = new Map<string, { el: HTMLElement; warstwa: HTMLElement; rozwin: () => void }>();
let stan: { id: string; tekst: string; trafienia: Range[]; i: number } | null = null;

/** Panel okienkowy zgłasza element z rozmową; `rozwin` dorysowuje od razu całą rozmowę (panel pokazuje tylko jej
 *  koniec, a szukamy we wszystkim). Zwraca funkcję wyrejestrowania. */
export function zarejestrujRozmowe(id: string, el: HTMLElement, warstwa: HTMLElement, rozwin: () => void) {
  const wpis = { el, warstwa, rozwin };
  kontenery.set(id, wpis);
  return () => {
    if (kontenery.get(id) === wpis) kontenery.delete(id);
  };
}

export function maRozmowe(id: string) {
  return kontenery.has(id);
}

function znajdz(el: HTMLElement, tekst: string) {
  const szukane = tekst.toLowerCase();
  const wynik: Range[] = [];
  const chodzik = document.createTreeWalker(el, NodeFilter.SHOW_TEXT);
  for (let w = chodzik.nextNode(); w; w = chodzik.nextNode()) {
    const t = (w.nodeValue ?? "").toLowerCase();
    for (let i = t.indexOf(szukane); i >= 0; i = t.indexOf(szukane, i + szukane.length)) {
      const r = document.createRange();
      r.setStart(w, i);
      r.setEnd(w, i + szukane.length);
      wynik.push(r);
    }
  }
  return wynik;
}

function pokaz(k: { el: HTMLElement; warstwa: HTMLElement }, trafienia: Range[], i: number) {
  const baza = k.el.getBoundingClientRect();
  const prostokaty: string[] = [];
  trafienia.forEach((r, n) => {
    for (const p of r.getClientRects()) {
      const x = p.left - baza.left + k.el.scrollLeft;
      const y = p.top - baza.top + k.el.scrollTop;
      prostokaty.push(`<div class="trafienie${n === i ? " biezace" : ""}" style="left:${x}px;top:${y}px;width:${p.width}px;height:${p.height}px"></div>`);
    }
  });
  k.warstwa.innerHTML = prostokaty.join("");
  const r = trafienia[i].getBoundingClientRect();
  k.el.scrollTop += r.top - baza.top - k.el.clientHeight / 2;
}

/** Następne (albo poprzednie) trafienie w rozmowie sesji `id`; false = nie ma. */
export function szukajWOknie(id: string, tekst: string, wstecz = false) {
  const k = kontenery.get(id);
  if (!k || !tekst) {
    koniecSzukaniaOkna();
    return false;
  }
  // rozmowa mogła urosnąć - trafienia zawsze od nowa, pozycja zostaje
  k.rozwin();
  const trafienia = znajdz(k.el, tekst);
  const i = stan && stan.id === id && stan.tekst === tekst ? stan.i : -1;
  if (!trafienia.length) {
    koniecSzukaniaOkna();
    return false;
  }
  const n = trafienia.length;
  const nowy = wstecz ? (i - 1 + n) % n : (i + 1) % n;
  stan = { id, tekst, trafienia, i: nowy };
  pokaz(k, trafienia, nowy);
  return true;
}

export function koniecSzukaniaOkna() {
  if (stan) {
    const k = kontenery.get(stan.id);
    if (k) k.warstwa.innerHTML = "";
  }
  stan = null;
}
