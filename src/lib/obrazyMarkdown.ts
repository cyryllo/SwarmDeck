// Obrazki w podglądzie Markdown: `![](img/a.png)` jest względne do PLIKU .md, a strona programu ma inny adres
// (tauri://localhost, na Windowsie http://tauri.localhost) - bez zamiany obrazek się nie wczyta.

/** Ścieżka pliku na dysku dla `src` obrazka albo null (adres sieciowy, data:, kotwica - zostają bez zmian). */
export function sciezkaObrazu(src: string, plikMd: string): string | null {
  if (!src || src.startsWith("#") || src.startsWith("//")) return null;
  const dysk = /^[a-z]:[\\/]/i.test(src); // C:\… - nie mylić z adresem „c:”
  if (!dysk && /^[a-z][a-z0-9+.-]*:/i.test(src)) return null;
  let s = src.replace(/[?#].*$/, "");
  try {
    s = decodeURIComponent(s);
  } catch {
    /* zostaje jak jest */
  }
  const win = plikMd.includes("\\") || /^[a-z]:/i.test(plikMd);
  const sep = win ? "\\" : "/";
  // bezwzględna ścieżka z dysku zostaje (na Linuksie „/…”, na Windowsie „C:\…” albo „\…”)
  if (dysk || s.startsWith("/") || (win && s.startsWith("\\"))) return win ? s.replace(/\//g, "\\") : s;
  const czesci = plikMd.split(/[\\/]/);
  czesci.pop(); // nazwa pliku .md
  for (const c of s.split(/[\\/]/)) {
    if (c === "" || c === ".") continue;
    if (c === "..") {
      if (czesci.length > 1) czesci.pop();
    } else czesci.push(c);
  }
  return czesci.join(sep);
}

/** Podmienia lokalne obrazki w gotowym (oczyszczonym) HTML na adresy z `naAdres` (convertFileSrc). */
export function obrazyLokalne(html: string, plikMd: string, naAdres: (sciezka: string) => string): string {
  if (!html.includes("<img")) return html;
  const t = document.createElement("template");
  t.innerHTML = html;
  for (const img of t.content.querySelectorAll("img")) {
    const s = sciezkaObrazu(img.getAttribute("src") ?? "", plikMd);
    if (s) img.setAttribute("src", naAdres(s));
  }
  return t.innerHTML;
}
