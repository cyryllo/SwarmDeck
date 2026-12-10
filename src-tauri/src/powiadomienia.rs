//! Powiadomienia na pulpicie Linuksa wprost przez D-Bus (org.freedesktop.Notifications). Bez pośrednika, bo
//! potrzebujemy tokenu aktywacji (sygnał `ActivationToken`, wysyłany tuż przed `ActionInvoked`): na Waylandzie
//! (KDE) okno programu może wejść na wierzch tylko z nim - inaczej klik w powiadomienie najwyżej mruga ikoną na
//! pasku zadań, gdy na wierzchu jest inne okno.

use std::collections::HashMap;
use zbus::blocking::{Connection, MessageIterator};
use zbus::zvariant::Value;

const USLUGA: &str = "org.freedesktop.Notifications";

/// Pokazuje powiadomienie z domyślną akcją; `na_klik(token)` po kliknięciu (token aktywacji, jeśli serwer go dał).
/// Czekanie na klik w osobnym wątku; kończy się, gdy powiadomienie zostanie zamknięte.
pub fn pokaz(tytul: &str, tresc: &str, przycisk: &str, na_klik: impl FnOnce(Option<String>) + Send + 'static) -> Result<(), String> {
    let polaczenie = Connection::session().map_err(|e| e.to_string())?;
    // sygnały subskrybujemy PRZED wysłaniem - szybkiego kliknięcia nie przegapimy
    let regula = zbus::MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .interface(USLUGA)
        .map_err(|e| e.to_string())?
        .build();
    let sygnaly = MessageIterator::for_match_rule(regula, &polaczenie, Some(32)).map_err(|e| e.to_string())?;
    let mut podpowiedzi: HashMap<&str, Value> = HashMap::new();
    // plik .desktop programu - KDE pokazuje przy powiadomieniu właściwą ikonę i nazwę
    podpowiedzi.insert("desktop-entry", Value::from("swarmdeck"));
    let odpowiedz = polaczenie
        .call_method(
            Some(USLUGA),
            "/org/freedesktop/Notifications",
            Some(USLUGA),
            "Notify",
            &("SwarmDeck", 0u32, "swarmdeck", tytul, tresc, vec!["default", przycisk], podpowiedzi, -1i32),
        )
        .map_err(|e| e.to_string())?;
    let id: u32 = odpowiedz.body().deserialize().map_err(|e| e.to_string())?;
    std::thread::spawn(move || {
        let _polaczenie = polaczenie; // połączenie musi żyć, póki czekamy na sygnały
        let mut token: Option<String> = None;
        let mut na_klik = Some(na_klik);
        for wiadomosc in sygnaly {
            let Ok(w) = wiadomosc else { break };
            let naglowek = w.header();
            let Some(nazwa) = naglowek.member() else { continue };
            match nazwa.as_str() {
                "ActivationToken" => {
                    if let Ok((nr, t)) = w.body().deserialize::<(u32, String)>()
                        && nr == id
                    {
                        token = Some(t);
                    }
                }
                "ActionInvoked" => {
                    if let Ok((nr, akcja)) = w.body().deserialize::<(u32, String)>()
                        && nr == id
                        && akcja == "default"
                        && let Some(f) = na_klik.take()
                    {
                        f(token.take());
                        return;
                    }
                }
                "NotificationClosed" => {
                    if let Ok((nr, _)) = w.body().deserialize::<(u32, u32)>()
                        && nr == id
                    {
                        return;
                    }
                }
                _ => {}
            }
        }
    });
    Ok(())
}
