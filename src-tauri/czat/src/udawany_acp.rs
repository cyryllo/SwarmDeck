//! `swarmdeck-czat --udawany-acp` - udawany agent ACP (Agent Client Protocol) do testów i trybu pokazowego panelu
//! okienkowego, bez prawdziwego modelu. Jedna tura: czyta README.md, pokazuje plan, chce zapisać RABAT.md (prośba
//! o zgodę), po zgodzie zapisuje go przez fs/write_text_file klienta, „uruchamia testy” i kończy. Mówi po polsku
//! albo po angielsku (UDAWANY_JEZYK=en).

use serde_json::{Value, json};
use std::io::{BufRead, Write};
use std::time::Duration;

enum Etap {
    Nic,
    /// czeka na odpowiedź na prośbę o zgodę (id prośby) w turze (id session/prompt)
    Zgoda { prompt: Value, prosba: u64 },
    /// czeka na odpowiedź klienta na zapis pliku
    Zapis { prompt: Value, zapis: u64 },
    /// czeka na odpowiedzi na pytania (elicitation/create)
    Pytania { prompt: Value, prosba: u64 },
}

pub fn uruchom() -> i32 {
    let en = std::env::var("UDAWANY_JEZYK").is_ok_and(|j| j == "en");
    let t = |pl: &'static str, ang: &'static str| if en { ang } else { pl };
    let mut wyjscie = std::io::stdout();
    let mut wyslij = |v: Value| {
        let _ = writeln!(wyjscie, "{v}");
        let _ = wyjscie.flush();
    };
    let pauza = || std::thread::sleep(Duration::from_millis(250));
    let mut sesja = String::from("udawana-1");
    let mut katalog = String::new();
    let mut etap = Etap::Nic;
    let mut nastepne = 1000u64;
    // klient obsługuje karty kompaktowania (session.compaction) - jak nakładka Claude
    let mut kompakt = false;
    for linia in std::io::stdin().lock().lines() {
        let Ok(linia) = linia else { break };
        let Ok(v) = serde_json::from_str::<Value>(linia.trim()) else { continue };
        let id = v.get("id").cloned();
        let aktualizacja = |sesja: &str, u: Value| json!({ "jsonrpc": "2.0", "method": "session/update", "params": { "sessionId": sesja, "update": u } });
        let odp = |id: &Value, r: Value| json!({ "jsonrpc": "2.0", "id": id, "result": r });
        let plik = format!("{}/RABAT.md", katalog.trim_end_matches('/'));
        let Some(metoda) = v.get("method").and_then(Value::as_str) else {
            // odpowiedź klienta na nasze zapytanie
            let nr = id.as_ref().and_then(Value::as_u64);
            match std::mem::replace(&mut etap, Etap::Nic) {
                Etap::Zgoda { prompt, prosba } if nr == Some(prosba) => {
                    let wynik = &v["result"]["outcome"];
                    let zgoda = wynik["outcome"] == "selected" && wynik["optionId"].as_str().is_some_and(|o| o.starts_with("allow"));
                    if zgoda {
                        nastepne += 1;
                        wyslij(json!({ "jsonrpc": "2.0", "id": nastepne, "method": "fs/write_text_file",
                            "params": { "sessionId": sesja, "path": plik, "content": t("# Kody rabatowe\n\n- LATO10 - 10%\n", "# Discount codes\n\n- SUMMER10 - 10%\n") } }));
                        etap = Etap::Zapis { prompt, zapis: nastepne };
                    } else {
                        wyslij(aktualizacja(&sesja, json!({ "sessionUpdate": "tool_call_update", "toolCallId": "c2", "status": "failed" })));
                        wyslij(aktualizacja(&sesja, json!({ "sessionUpdate": "agent_message_chunk", "content": { "type": "text", "text": t("Dobrze, nie zmieniam pliku.", "OK, I won't change the file.") } })));
                        wyslij(odp(&prompt, json!({ "stopReason": if wynik["outcome"] == "cancelled" { "cancelled" } else { "end_turn" } })));
                    }
                }
                Etap::Pytania { prompt, prosba } if nr == Some(prosba) => {
                    let r = &v["result"];
                    let tekst = if r["action"] == "accept" {
                        format!("{} {}", t("Dziękuję, odpowiedzi:", "Thanks, the answers:"), r["content"])
                    } else {
                        t("Pominięto pytania - zrobię po swojemu.", "Questions skipped - I'll decide myself.").to_string()
                    };
                    wyslij(aktualizacja(&sesja, json!({ "sessionUpdate": "agent_message_chunk", "content": { "type": "text", "text": tekst } })));
                    wyslij(odp(&prompt, json!({ "stopReason": if r["action"] == "cancel" { "cancelled" } else { "end_turn" } })));
                }
                Etap::Zapis { prompt, zapis } if nr == Some(zapis) => {
                    wyslij(aktualizacja(&sesja, json!({ "sessionUpdate": "tool_call_update", "toolCallId": "c2", "status": "completed" })));
                    pauza();
                    wyslij(aktualizacja(&sesja, json!({ "sessionUpdate": "tool_call", "toolCallId": "c3", "title": "npm test", "kind": "execute", "status": "completed",
                        "content": [{ "type": "content", "content": { "type": "text", "text": t("✔ 16 testów przeszło", "✔ 16 tests passed") } }] })));
                    wyslij(aktualizacja(&sesja, plan(t, ["completed", "completed", "completed"])));
                    wyslij(aktualizacja(&sesja, json!({ "sessionUpdate": "agent_message_chunk", "content": { "type": "text", "text": t("Gotowe - dodałem RABAT.md, testy przechodzą.", "Done - I added RABAT.md, the tests pass.") } })));
                    wyslij(aktualizacja(&sesja, json!({ "sessionUpdate": "usage_update", "used": 152000, "size": 200000, "cost": { "amount": 0.42, "currency": "USD" } })));
                    wyslij(odp(&prompt, json!({ "stopReason": "end_turn" })));
                }
                inny => etap = inny,
            }
            continue;
        };
        let params = v.get("params").cloned().unwrap_or(Value::Null);
        match metoda {
            "initialize" => {
                kompakt = params["clientCapabilities"]["session"]["compaction"].is_object();
                wyslij(odp(&id.unwrap_or(Value::Null), json!({
                "protocolVersion": 1,
                "agentCapabilities": { "loadSession": true, "promptCapabilities": { "image": true, "audio": false, "embeddedContext": false }, "auth": { "status": {} } },
                "agentInfo": { "name": "udawany", "title": t("Udawany agent", "Fake agent"), "version": "1" },
                "authMethods": [],
            })));
            }
            // test „Zaloguj” przy starcie: bez pliku z UDAWANY_LOGOWANIE agent odmawia jak niezalogowana nakładka
            "session/new" if std::env::var_os("UDAWANY_LOGOWANIE").is_some_and(|p| !std::path::Path::new(&p).exists()) => {
                wyslij(json!({ "jsonrpc": "2.0", "id": id.unwrap_or(Value::Null), "error": { "code": -32000, "message": "Authentication required" } }));
            }
            "session/new" => {
                katalog = params["cwd"].as_str().unwrap_or(".").to_string();
                sesja = format!("udawana-{}", std::process::id());
                wyslij(odp(&id.unwrap_or(Value::Null), json!({ "sessionId": sesja,
                    "configOptions": [
                        { "id": "model", "name": "Model", "category": "model", "type": "select", "currentValue": "default",
                          "options": [{ "value": "default", "name": "Default (recommended)", "description": t("Zwykły", "Regular") }, { "value": "zwykly", "name": t("Zwykły", "Regular") }, { "value": "szybki", "name": t("Szybki", "Fast") }] },
                        { "id": "effort", "name": "Effort", "category": "thought_level", "type": "select", "currentValue": "high",
                          "options": [{ "value": "low", "name": "Low" }, { "value": "high", "name": "High" }] },
                        { "id": "fast", "name": "Fast mode", "category": "speed", "type": "select", "currentValue": "off",
                          "options": [{ "value": "off", "name": "Off" }, { "value": "on", "name": "On" }] },
                    ],
                    "modes": { "currentModeId": "default", "availableModes": [
                    { "id": "default", "name": t("Pytaj o zgodę", "Ask for permission") },
                    { "id": "acceptEdits", "name": t("Zgoda na zmiany plików", "Accept edits") },
                    { "id": "plan", "name": t("Tylko plan", "Plan only") },
                ] } })));
                wyslij(aktualizacja(&sesja, json!({ "sessionUpdate": "available_commands_update", "availableCommands": [
                    { "name": "review", "description": t("Przegląd zmian", "Review changes") },
                    { "name": "compact", "description": t("Skróć rozmowę", "Compact the conversation") },
                ] })));
            }
            // wczytanie poprzedniej rozmowy: historia jako session/update przed odpowiedzią (jak nakładka Claude)
            "session/load" => {
                katalog = params["cwd"].as_str().unwrap_or(".").to_string();
                sesja = params["sessionId"].as_str().unwrap_or("udawana").to_string();
                wyslij(aktualizacja(&sesja, json!({ "sessionUpdate": "user_message_chunk", "content": { "type": "text", "text": t("Poprzednie pytanie", "Earlier question") } })));
                wyslij(aktualizacja(&sesja, json!({ "sessionUpdate": "agent_message_chunk", "content": { "type": "text", "text": t("Poprzednia odpowiedź (wczytana).", "Earlier answer (loaded).") } })));
                // długa rozmowa (UDAWANY_HISTORIA=<liczba tur>) - test wyścigu: wynik startu przed ostatnimi kawałkami
                let tury: usize = std::env::var("UDAWANY_HISTORIA").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
                for i in 0..tury {
                    wyslij(aktualizacja(&sesja, json!({ "sessionUpdate": "user_message_chunk", "content": { "type": "text", "text": format!("Pytanie {i}") } })));
                    wyslij(aktualizacja(&sesja, json!({ "sessionUpdate": "tool_call", "toolCallId": format!("h{i}"), "title": format!("ssh dev docker build #{i}"), "kind": "execute", "status": "completed" })));
                    wyslij(aktualizacja(&sesja, json!({ "sessionUpdate": "agent_message_chunk", "content": { "type": "text", "text": format!("Odpowiedź {i}: {}", "obraz zbudowany, kontener działa. ".repeat(400)) } })));
                }
                wyslij(odp(&id.unwrap_or(Value::Null), json!({ "modes": { "currentModeId": "default", "availableModes": [{ "id": "default", "name": t("Pytaj o zgodę", "Ask for permission") }] } })));
            }
            "session/set_config_option" => {
                wyslij(odp(&id.unwrap_or(Value::Null), json!({ "configOptions": [] })));
            }
            "session/set_mode" => {
                wyslij(odp(&id.unwrap_or(Value::Null), json!({})));
                wyslij(aktualizacja(&sesja, json!({ "sessionUpdate": "current_mode_update", "currentModeId": params["modeId"] })));
            }
            "session/prompt" if params["prompt"].to_string().to_lowercase().contains("pytani") || params["prompt"].to_string().to_lowercase().contains("question") => {
                // pytania jak AskUserQuestion z nakładki Claude: pole question_N (+ question_N_custom - własna odpowiedź)
                let prompt = id.unwrap_or(Value::Null);
                wyslij(aktualizacja(&sesja, json!({ "sessionUpdate": "agent_message_chunk", "content": { "type": "text", "text": t("Mam **dwa pytania**, zanim zacznę:", "I have **two questions** before I start:") } })));
                nastepne += 1;
                let opcja = |a: &str, o: &str| json!({ "const": a, "title": a, "description": o });
                wyslij(json!({ "jsonrpc": "2.0", "id": nastepne, "method": "elicitation/create", "params": {
                    "mode": "form", "sessionId": sesja, "message": t("Odpowiedz na pytania.", "Please answer the questions."),
                    "requestedSchema": { "type": "object", "properties": {
                        "question_0": { "type": "string", "title": t("Kto używa", "Who uses it"), "description": t("Kto używa aplikacji?", "Who uses the app?"),
                            "oneOf": [opcja(t("Obsługa", "Staff"), t("admin, magazynier", "admin, storekeeper")), opcja(t("Członkowie", "Members"), t("rezerwacje maszyn", "machine bookings")), opcja(t("Wszyscy", "Everyone"), t("każdy widzi to, co pozwala jego rola", "each sees what their role allows"))] },
                        "question_0_custom": { "type": "string", "title": "Other" },
                        "question_1": { "type": "array", "title": t("Pierwsza wersja", "First version"), "description": t("Co ma być w pierwszej wersji?", "What goes into the first version?"),
                            "items": { "anyOf": [opcja(t("Skanowanie QR", "QR scanning"), ""), opcja(t("Zdjęcia", "Photos"), ""), opcja(t("Wypożyczenia", "Loans"), ""), opcja(t("Inwentaryzacja", "Stocktaking"), "")] } },
                        "question_1_custom": { "type": "string", "title": "Other" },
                    } } } }));
                etap = Etap::Pytania { prompt, prosba: nastepne };
            }
            // /compact jak w nakładce Claude: karta kompaktowania ze streszczeniem, a bez session.compaction
            // streszczenie przychodzi jako wiadomość użytkownika
            "session/prompt" if params["prompt"].to_string().contains("/compact") => {
                let prompt = id.unwrap_or(Value::Null);
                let streszczenie = t("Rozmowa o kodach rabatowych: dodano RABAT.md, testy przechodzą.", "Conversation about discount codes: RABAT.md added, the tests pass.");
                if kompakt {
                    wyslij(aktualizacja(&sesja, json!({ "sessionUpdate": "compaction_update", "compactionId": "k1", "status": "in_progress" })));
                    pauza();
                    wyslij(aktualizacja(&sesja, json!({ "sessionUpdate": "compaction_update", "compactionId": "k1", "status": "completed",
                        "summary": [{ "type": "text", "text": streszczenie }] })));
                } else {
                    wyslij(aktualizacja(&sesja, json!({ "sessionUpdate": "user_message_chunk", "content": { "type": "text", "text": streszczenie } })));
                }
                wyslij(odp(&prompt, json!({ "stopReason": "end_turn" })));
            }
            // stan logowania (jak nakładka Claude: auth/status) - konto testowe
            "auth/status" => wyslij(odp(&id.unwrap_or(Value::Null), json!({ "state": "authenticated",
                "accounts": [{ "label": t("Konto testowe", "Test account"), "email": "test@example.com", "active": true, "_meta": { "claudeCode": { "plan": "pro" } } }] }))),
            "session/prompt" => {
                let prompt = id.unwrap_or(Value::Null);
                // tytuł rozmowy (session_info_update) i komunikat agenta (notice), jak w nakładce Claude
                wyslij(aktualizacja(&sesja, json!({ "sessionUpdate": "session_info_update", "title": t("Kody rabatowe w koszyku", "Discount codes in the cart") })));
                wyslij(aktualizacja(&sesja, json!({ "sessionUpdate": "notice", "severity": "warning", "title": t("Zbliżasz się do limitu", "Approaching your usage limit"),
                    "description": t("Wykorzystano 82% limitu na 5 godzin.", "82% of the 5-hour limit is used.") })));
                wyslij(aktualizacja(&sesja, json!({ "sessionUpdate": "agent_message_chunk", "content": { "type": "text",
                    "text": t("Sprawdzę projekt i dopiszę plik z kodami rabatowymi.", "I'll check the project and add a file with discount codes.") } })));
                pauza();
                wyslij(aktualizacja(&sesja, json!({ "sessionUpdate": "tool_call", "toolCallId": "c1", "title": t("Czytam README.md", "Reading README.md"), "kind": "read",
                    "status": "completed", "locations": [{ "path": format!("{}/README.md", katalog.trim_end_matches('/')) }] })));
                wyslij(aktualizacja(&sesja, plan(t, ["completed", "in_progress", "pending"])));
                pauza();
                wyslij(aktualizacja(&sesja, json!({ "sessionUpdate": "tool_call", "toolCallId": "c2", "title": format!("{} RABAT.md", t("Zapis", "Write")), "kind": "edit", "status": "pending",
                    "locations": [{ "path": plik }],
                    "content": [{ "type": "diff", "path": plik, "oldText": null, "newText": t("# Kody rabatowe\n\n- LATO10 - 10%\n", "# Discount codes\n\n- SUMMER10 - 10%\n") }] })));
                nastepne += 1;
                wyslij(json!({ "jsonrpc": "2.0", "id": nastepne, "method": "session/request_permission", "params": {
                    "sessionId": sesja,
                    "toolCall": { "toolCallId": "c2", "title": format!("{} RABAT.md", t("Zapis", "Write")), "kind": "edit" },
                    "options": [
                        { "optionId": "allow", "name": "Allow", "kind": "allow_once" },
                        { "optionId": "allow_always", "name": "Always allow", "kind": "allow_always" },
                        { "optionId": "reject", "name": "Reject", "kind": "reject_once" },
                    ] } }));
                etap = Etap::Zgoda { prompt, prosba: nastepne };
            }
            "session/cancel" => {
                if let Etap::Zgoda { prompt, .. } | Etap::Zapis { prompt, .. } | Etap::Pytania { prompt, .. } = std::mem::replace(&mut etap, Etap::Nic) {
                    wyslij(odp(&prompt, json!({ "stopReason": "cancelled" })));
                }
            }
            _ => {
                if let Some(id) = id {
                    wyslij(json!({ "jsonrpc": "2.0", "id": id, "error": { "code": -32601, "message": format!("unsupported: {metoda}") } }));
                }
            }
        }
    }
    0
}

fn plan(t: impl Fn(&'static str, &'static str) -> &'static str, stany: [&str; 3]) -> Value {
    let punkty = [t("Przeczytać projekt", "Read the project"), t("Dopisać RABAT.md", "Add RABAT.md"), t("Uruchomić testy", "Run the tests")];
    json!({ "sessionUpdate": "plan", "entries": punkty.iter().zip(stany).map(|(p, s)| json!({ "content": p, "priority": "medium", "status": s })).collect::<Vec<_>>() })
}
