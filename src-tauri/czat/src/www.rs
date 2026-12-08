//! Internet dla modelu: wyszukiwanie przez wybraną w Ustawieniach wyszukiwarkę - SearXNG (musi już działać,
//! np. z LamaDecka - SwarmDeck niczego nie instaluje) albo API wyszukiwania konta Ollama (ollama.com, klucz API)
//! - i czytanie stron (tekst bez znaczników).

use regex::Regex;
use serde_json::Value;
use std::io::Read;
use std::sync::OnceLock;
use std::time::Duration;

/// Ile tekstu ze strony trafia do modelu (ok. 5 tys. tokenów).
const ZNAKOW_ZE_STRONY: usize = 20_000;
const MAKS_STRONA: u64 = 3 * 1024 * 1024;

fn agent(czas: u64) -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(czas)))
        .user_agent("Mozilla/5.0 (X11; Linux x86_64) SwarmDeck")
        .build()
        .into()
}

/// Wyniki jako ponumerowana lista (tytuł, adres, fragment) z dopiskiem dla modelu.
fn lista_wynikow(wyniki: &[Value]) -> String {
    let w: Vec<String> = wyniki
        .iter()
        .take(6)
        .enumerate()
        .map(|(i, r)| format!("[{}] {}\n{}\n{}", i + 1, r["title"].as_str().unwrap_or(""), r["url"].as_str().unwrap_or(""), r["content"].as_str().unwrap_or("").trim()))
        .collect();
    if w.is_empty() {
        return "No results.".into();
    }
    format!("{}\n\nUse fetch_page to read a page in full. Cite sources as [1], [2].", w.join("\n\n"))
}

/// Wyszukiwanie przez API konta Ollama (https://docs.ollama.com/web-search).
pub fn szukaj_ollama(klucz: &str, zapytanie: &str) -> Result<String, String> {
    if klucz.trim().is_empty() {
        return Err("web search unavailable - no Ollama API key in SwarmDeck settings".into());
    }
    let mut odp = agent(25)
        .post("https://ollama.com/api/web_search")
        .header("Authorization", &format!("Bearer {}", klucz.trim()))
        .send_json(serde_json::json!({"query": zapytanie, "max_results": 6}))
        .map_err(|e| match e {
            ureq::Error::StatusCode(401 | 403) => "Ollama web search: wrong API key".to_string(),
            e => format!("Ollama web search unavailable: {e}"),
        })?;
    let json: Value = odp.body_mut().read_json().map_err(|e| format!("unexpected answer from Ollama web search: {e}"))?;
    Ok(lista_wynikow(json["results"].as_array().map_or(&[][..], |v| v)))
}

/// Wyszukiwanie przez SearXNG (format JSON musi być włączony - w SearXNG z LamaDecka jest).
pub fn szukaj(searxng: &str, zapytanie: &str) -> Result<String, String> {
    let url = format!("{}/search", crate::adres_bazowy(searxng));
    let json: Value = agent(20)
        .get(&url)
        .query("q", zapytanie)
        .query("format", "json")
        .call()
        .map_err(|e| format!("web search unavailable - SearXNG doesn't answer at {searxng} ({e}). It must be installed and running (e.g. from LamaDeck)."))?
        .body_mut()
        .read_json()
        .map_err(|e| format!("unexpected answer from SearXNG: {e} (is the JSON format enabled?)"))?;
    Ok(lista_wynikow(json["results"].as_array().map_or(&[][..], |v| v)))
}

/// Tekst strony (HTML bez skryptów, stylów i znaczników), przycięty do ZNAKOW_ZE_STRONY.
pub fn pobierz(url: &str) -> Result<String, String> {
    if !url.starts_with("http://") && !url.starts_with("https://") {
        return Err("only http:// and https:// addresses".into());
    }
    let mut odp = agent(25).get(url).call().map_err(|e| e.to_string())?;
    let html = odp.headers().get("content-type").and_then(|v| v.to_str().ok()).is_none_or(|t| t.contains("html"));
    let mut bajty = Vec::new();
    odp.body_mut().as_reader().take(MAKS_STRONA).read_to_end(&mut bajty).map_err(|e| e.to_string())?;
    let tekst = String::from_utf8_lossy(&bajty);
    let mut wynik = if html { html_na_tekst(&tekst) } else { tekst.into_owned() };
    if wynik.chars().count() > ZNAKOW_ZE_STRONY {
        wynik = wynik.chars().take(ZNAKOW_ZE_STRONY).collect::<String>() + "\n[...cut]";
    }
    Ok(wynik)
}

pub fn html_na_tekst(html: &str) -> String {
    static R: OnceLock<[Regex; 5]> = OnceLock::new();
    let [bloki, nowe_linie, znaczniki, puste, spacje] = R.get_or_init(|| {
        [
            Regex::new(r"(?is)<(script|style|noscript|svg|template|head)\b.*?</\s*(script|style|noscript|svg|template|head)\s*>").unwrap(),
            Regex::new(r"(?i)<\s*(br|/p|/div|/li|/tr|/h[1-6]|/section|/article|/header|/footer)\s*/?>").unwrap(),
            Regex::new(r"(?s)<[^>]*>").unwrap(),
            Regex::new(r"\n\s*\n\s*\n+").unwrap(),
            Regex::new(r"[ \t\u{a0}]+").unwrap(),
        ]
    });
    let t = bloki.replace_all(html, " ");
    let t = nowe_linie.replace_all(&t, "\n");
    let t = znaczniki.replace_all(&t, " ");
    let t = encje(&t);
    let t = spacje.replace_all(&t, " ");
    let t: String = t.lines().map(str::trim).collect::<Vec<_>>().join("\n");
    puste.replace_all(&t, "\n\n").trim().to_string()
}

fn encje(t: &str) -> String {
    static R: OnceLock<Regex> = OnceLock::new();
    let r = R.get_or_init(|| Regex::new(r"&(#x[0-9a-fA-F]+|#[0-9]+|[a-zA-Z]+);").unwrap());
    r.replace_all(t, |c: &regex::Captures| {
        let e = &c[1];
        let znak = if let Some(h) = e.strip_prefix("#x") {
            u32::from_str_radix(h, 16).ok().and_then(char::from_u32)
        } else if let Some(d) = e.strip_prefix('#') {
            d.parse().ok().and_then(char::from_u32)
        } else {
            match e {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                "nbsp" => Some(' '),
                _ => None,
            }
        };
        znak.map_or_else(|| c[0].to_string(), |z| z.to_string())
    })
    .into_owned()
}

#[cfg(test)]
mod testy {
    use super::*;

    #[test]
    fn html_bez_skryptow_i_znacznikow() {
        let html = "<html><head><title>T</title><style>p{}</style></head><body><script>alert(1)</script>\
                    <h1>Nagłówek</h1><p>Akapit &amp; więcej&nbsp;tekstu &#8211; koniec</p><ul><li>a</li><li>b</li></ul></body></html>";
        assert_eq!(html_na_tekst(html), "Nagłówek\nAkapit & więcej tekstu – koniec\na\nb");
    }

    #[test]
    fn brak_searxng_to_czytelny_blad() {
        let e = szukaj("127.0.0.1:1", "test").unwrap_err();
        assert!(e.contains("SearXNG"), "{e}");
    }
}
