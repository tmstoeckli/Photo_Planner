//! Anfrage an das Modell: feste Anweisung, Kontext (heutiges Datum, Namen der Ziele) und der Wunsch.

use crate::{AiError, AiResult};
use serde_json::json;

/// Längster Wunsch [Zeichen].
pub const MAX_TEXT_CHARS: usize = 500;

/// Eingabe der Interpretation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InterpretRequest {
    /// Name des Modells beim Server.
    pub model: String,
    /// Wunsch in Worten.
    pub text: String,
    /// Heutiges Datum (`JJJJ-MM-TT`, lokal), damit «im nächsten Winter» einen Anker hat.
    pub today: String,
    /// Bezeichnungen der Ziele des Projekts (nur Namen), aus denen das Modell eines wählen darf.
    pub target_labels: Vec<String>,
}

const SYSTEM: &str = r#"Du übersetzt Wünsche von Fotografinnen und Fotografen in Suchfilter für eine Planungssoftware (Mond oder Sonne hinter einem Ziel).
Du rechnest nichts und nennst keine Winkel, Uhrzeiten oder Positionen von Himmelskörpern; das macht die Software.
Antworte NUR mit einem JSON-Objekt, ohne Erklärung, mit höchstens diesen Feldern (lasse Felder weg, die der Wunsch nicht festlegt):
- "mode": "DATES" (Termine am Standort) oder "LOCATIONS" (Standorte in einem Gebiet)
- "body": "moon" oder "sun"
- "target": genau eine der Bezeichnungen aus "ziele", falls der Wunsch ein Ziel nennt
- "startDate", "endDate": Kalendertage "JJJJ-MM-TT" (Zeitraum der Suche, Ende einschliesslich)
- "composition": "ON_TOP" (Scheibe sitzt auf dem Ziel), "CENTER" (Scheibenmitte auf dem Ziel) oder "ABOVE" (eine Scheibe darüber)
- "minIlluminationPct": Mindestbeleuchtung des Mondes in Prozent, 0 bis 100 (Vollmond = mindestens 98)
- "sunRange": "ANY", "NIGHT", "ASTRONOMICAL", "NAUTICAL", "BLUE" (blaue Stunde), "CIVIL", "GOLDEN" (goldene Stunde) oder "DAY"
- "distanceMinKm", "distanceMaxKm": Entfernung zum Ziel in Kilometern
- "clearInBand": true, wenn freie Sicht gefordert ist; "fitInFrame": true, wenn die Scheibe ins Bild passen soll
- "maxResults": Zahl der Ergebnisse, 1 bis 200
- "unclear": Liste kurzer Sätze zu allem, was du nicht sicher deuten konntest oder was im Wunsch fehlt (z. B. "Ziel nicht genannt", "Zeitraum unklar")
Erfinde nichts: Was der Wunsch nicht sagt, lässt du weg und nennst es in "unclear". Wähle keine Bezeichnung ausserhalb von "ziele"."#;

/// Baut den Körper der Anfrage (`/v1/chat/completions`, ohne Datenstrom, Temperatur 0, Antwort als JSON-Objekt).
pub fn chat_request(r: &InterpretRequest) -> AiResult<Vec<u8>> {
    let text: String = r.text.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    let text = text.trim();
    if text.is_empty() {
        return Err(AiError::Input("Bitte einen Wunsch eingeben".into()));
    }
    if text.chars().count() > MAX_TEXT_CHARS {
        return Err(AiError::Input(format!(
            "Der Wunsch ist länger als {MAX_TEXT_CHARS} Zeichen"
        )));
    }
    let model = r.model.trim();
    if model.is_empty() || model.chars().count() > 120 || model.chars().any(char::is_control) {
        return Err(AiError::Input(
            "Bitte ein Modell wählen (Name beim Modellserver)".into(),
        ));
    }
    let labels: Vec<String> = r
        .target_labels
        .iter()
        .map(|l| l.chars().filter(|c| !c.is_control()).take(80).collect::<String>())
        .filter(|l| !l.trim().is_empty())
        .take(50)
        .collect();
    let user = json!({ "heute": r.today.chars().take(10).collect::<String>(), "ziele": labels, "wunsch": text });
    let body = json!({
        "model": model,
        "stream": false,
        "temperature": 0,
        "response_format": { "type": "json_object" },
        "messages": [
            { "role": "system", "content": SYSTEM },
            { "role": "user", "content": user.to_string() }
        ]
    });
    serde_json::to_vec(&body).map_err(|e| AiError::Input(e.to_string()))
}
