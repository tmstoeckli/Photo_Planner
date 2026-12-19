//! SRCH-005 / AI-001 (P5 Etappe 7, ADR-0042): Die KI übersetzt Wünsche in Suchfilter; ihre Antwort wird geprüft.
//! Es gibt kein echtes Modell und keinen Netzzugriff: eine Nachbildung des Servers beantwortet die Anfragen.
#![allow(missing_docs, clippy::unwrap_used)]

use pp_ai::{
    chat_request, interpret, interpret_reply, list_models, AiError, Body, Composition, Endpoint, InterpretRequest,
    Mode, SunRange, Transport,
};
use serde_json::{json, Value};
use std::cell::RefCell;

/// Antwortet mit festem Text und merkt sich, was ihr geschickt wurde.
struct Fake {
    reply: Result<Vec<u8>, String>,
    seen: RefCell<Vec<(String, Vec<u8>)>>,
}

impl Fake {
    fn new(reply: Result<Vec<u8>, String>) -> Self {
        Self {
            reply,
            seen: RefCell::new(Vec::new()),
        }
    }

    fn chat(content: &str) -> Self {
        Self::new(Ok(
            json!({ "choices": [{ "message": { "role": "assistant", "content": content } }] })
                .to_string()
                .into_bytes(),
        ))
    }
}

impl Transport for Fake {
    fn get(&self, url: &str) -> Result<Vec<u8>, String> {
        self.seen.borrow_mut().push((url.to_string(), Vec::new()));
        self.reply.clone()
    }

    fn post_json(&self, url: &str, body: &[u8]) -> Result<Vec<u8>, String> {
        self.seen.borrow_mut().push((url.to_string(), body.to_vec()));
        self.reply.clone()
    }
}

fn request(text: &str) -> InterpretRequest {
    InterpretRequest {
        model: "llama3.2".into(),
        text: text.into(),
        today: "2026-12-19".into(),
        target_labels: vec!["Eiger".into(), "Jungfrau".into()],
    }
}

fn ep() -> Endpoint {
    Endpoint::parse("http://127.0.0.1:11434").unwrap()
}

// ---------- Adresse: nur der eigene Rechner ----------

#[test]
fn only_the_own_machine_is_accepted_as_model_server() {
    for ok in [
        "http://127.0.0.1:11434",
        "http://localhost:1234",
        "http://localhost",
        "http://[::1]:8080",
        "http://127.0.0.1:11434/",
    ] {
        assert!(Endpoint::parse(ok).is_ok(), "{ok}");
    }
    assert_eq!(
        Endpoint::parse("http://127.0.0.1:11434/").unwrap().base(),
        "http://127.0.0.1:11434"
    );
    for bad in [
        "https://127.0.0.1:11434",
        "http://example.org",
        "http://192.168.1.10:11434",
        "http://10.0.0.1",
        "http://127.0.0.1.evil.org:80",
        "http://localhost.evil.org",
        "http://user:pw@127.0.0.1",
        "http://127.0.0.1@evil.org",
        "http://127.0.0.1:11434/v1",
        "http://127.0.0.1:0",
        "http://127.0.0.1:99999",
        "http://127.0.0.1:abc",
        "http://",
        "127.0.0.1:11434",
        "ftp://localhost",
        "http://0.0.0.0:11434",
        "http://[::2]:80",
        "http://evil.org:80/@127.0.0.1",
    ] {
        let e = Endpoint::parse(bad).unwrap_err();
        assert_eq!(e.code(), "E_AI_ENDPOINT", "{bad}");
    }
}

// ---------- Anfrage ----------

#[test]
fn the_request_carries_only_the_wish_the_date_and_target_names() {
    let body: Value = serde_json::from_slice(&chat_request(&request("Vollmond hinter dem Eiger")).unwrap()).unwrap();
    assert_eq!(body["model"], "llama3.2");
    assert_eq!(body["temperature"], 0);
    assert_eq!(body["stream"], false);
    assert_eq!(body["response_format"]["type"], "json_object");
    let user: Value = serde_json::from_str(body["messages"][1]["content"].as_str().unwrap()).unwrap();
    assert_eq!(user["heute"], "2026-12-19");
    assert_eq!(user["ziele"], json!(["Eiger", "Jungfrau"]));
    assert_eq!(user["wunsch"], "Vollmond hinter dem Eiger");
    assert_eq!(user.as_object().unwrap().len(), 3, "sonst nichts aus dem Projekt");
    let system = body["messages"][0]["content"].as_str().unwrap();
    assert!(system.contains("rechnest nichts"));
}

#[test]
fn bad_input_is_refused_before_anything_is_sent() {
    let fake = Fake::chat("{}");
    for text in ["", "   \n ", &"x".repeat(501)] {
        let e = interpret(&fake, &ep(), &request(text)).unwrap_err();
        assert_eq!(e.code(), "E_AI_INPUT");
    }
    let mut r = request("Vollmond");
    r.model = " ".into();
    assert_eq!(interpret(&fake, &ep(), &r).unwrap_err().code(), "E_AI_INPUT");
    assert!(fake.seen.borrow().is_empty());
}

#[test]
fn control_characters_in_the_wish_become_spaces_and_target_names_are_limited() {
    let mut r = request("Vollmond\nhinter\u{0}dem Eiger");
    r.target_labels = (0..80).map(|i| format!("Ziel {i}")).collect();
    let body: Value = serde_json::from_slice(&chat_request(&r).unwrap()).unwrap();
    let user: Value = serde_json::from_str(body["messages"][1]["content"].as_str().unwrap()).unwrap();
    assert_eq!(user["wunsch"], "Vollmond hinter dem Eiger");
    assert_eq!(user["ziele"].as_array().unwrap().len(), 50);
}

// ---------- Antwort der KI ----------

#[test]
fn a_good_answer_becomes_a_checked_intent() {
    let fake = Fake::chat(
        r#"{"mode":"DATES","body":"moon","target":"Eiger","startDate":"2027-01-01","endDate":"2027-03-31",
        "composition":"ON_TOP","minIlluminationPct":98,"sunRange":"BLUE","distanceMinKm":5,"distanceMaxKm":30,
        "clearInBand":true,"fitInFrame":false,"maxResults":20,"unclear":["Uhrzeit nicht genannt"]}"#,
    );
    let out = interpret(&fake, &ep(), &request("Vollmond hinter dem Eiger im Winter")).unwrap();
    let i = &out.intent;
    assert_eq!(
        (i.mode, i.body, i.composition, i.sun_range),
        (
            Some(Mode::Dates),
            Some(Body::Moon),
            Some(Composition::OnTop),
            Some(SunRange::Blue)
        )
    );
    assert_eq!(i.target.as_deref(), Some("Eiger"));
    assert_eq!(
        (i.start_date.as_deref(), i.end_date.as_deref()),
        (Some("2027-01-01"), Some("2027-03-31"))
    );
    assert_eq!(
        (i.min_illumination_pct, i.distance_min_km, i.distance_max_km),
        (Some(98.0), Some(5.0), Some(30.0))
    );
    assert_eq!(
        (i.clear_in_band, i.fit_in_frame, i.max_results),
        (Some(true), Some(false), Some(20))
    );
    assert_eq!(i.unclear, ["Uhrzeit nicht genannt"]);
    assert!(out.rejected.is_empty() && out.ignored.is_empty());
    assert_eq!(out.model, "llama3.2");
    // Es ging an die richtige Adresse.
    assert_eq!(fake.seen.borrow()[0].0, "http://127.0.0.1:11434/v1/chat/completions");
}

#[test]
fn what_the_wish_does_not_say_stays_missing() {
    let out = interpret_reply(r#"{"body":"sun","unclear":["Ziel nicht genannt","Zeitraum fehlt"]}"#).unwrap();
    assert_eq!(out.intent.body, Some(Body::Sun));
    assert!(out.intent.target.is_none() && out.intent.start_date.is_none() && out.intent.mode.is_none());
    assert_eq!(out.intent.unclear.len(), 2);
    // null und leere Texte zählen als «nicht gesagt», nicht als Wert.
    let out = interpret_reply(r#"{"target":null,"startDate":null,"minIlluminationPct":null,"target2":""}"#).unwrap();
    assert!(out.intent.target.is_none() && out.rejected.is_empty());
}

#[test]
fn the_ai_cannot_deliver_angles_positions_or_times_they_are_ignored_and_reported() {
    let out = interpret_reply(
        r#"{"body":"moon","azimuthDeg":271.4,"elevationDeg":3.2,"moonriseUtc":"2027-01-02T16:05:00Z","position":{"lat":46.5}}"#,
    )
    .unwrap();
    assert_eq!(out.intent.body, Some(Body::Moon));
    assert_eq!(out.ignored, ["azimuthDeg", "elevationDeg", "moonriseUtc", "position"]);
    // Nichts davon steckt in der geprüften Absicht.
    let json = serde_json::to_string(&out.intent).unwrap();
    for word in ["271", "azimuth", "elevation", "moonrise", "46.5"] {
        assert!(!json.contains(word), "{word}");
    }
}

#[test]
fn invalid_values_are_dropped_one_by_one_and_named() {
    let out = interpret_reply(
        r#"{"mode":"EVERYWHERE","body":"moon","startDate":"2027-02-30","endDate":"morgen","composition":"LEFT",
        "minIlluminationPct":140,"sunRange":"CUSTOM","distanceMinKm":-3,"distanceMaxKm":9999,"clearInBand":"ja",
        "fitInFrame":1,"maxResults":0,"unclear":"alles"}"#,
    )
    .unwrap();
    let i = &out.intent;
    assert_eq!(i.body, Some(Body::Moon), "Gültiges bleibt");
    assert!(i.mode.is_none() && i.start_date.is_none() && i.end_date.is_none() && i.composition.is_none());
    assert!(
        i.min_illumination_pct.is_none()
            && i.sun_range.is_none()
            && i.distance_min_km.is_none()
            && i.distance_max_km.is_none()
    );
    assert!(i.clear_in_band.is_none() && i.fit_in_frame.is_none() && i.max_results.is_none() && i.unclear.is_empty());
    for field in [
        "mode",
        "startDate",
        "endDate",
        "composition",
        "minIlluminationPct",
        "sunRange",
        "distanceMinKm",
        "distanceMaxKm",
        "clearInBand",
        "fitInFrame",
        "maxResults",
        "unclear",
    ] {
        assert!(
            out.rejected.iter().any(|r| r.starts_with(&format!("{field}:"))),
            "{field}: {:?}",
            out.rejected
        );
    }
}

#[test]
fn dates_must_exist_and_make_sense_together() {
    let ok = interpret_reply(r#"{"startDate":"2028-02-29","endDate":"2028-03-01"}"#).unwrap();
    assert_eq!(ok.intent.start_date.as_deref(), Some("2028-02-29"), "Schaltjahr");
    assert!(interpret_reply(r#"{"startDate":"2027-02-29"}"#)
        .unwrap()
        .intent
        .start_date
        .is_none());
    for bad in [
        "1899-12-31",
        "2201-01-01",
        "2027-13-01",
        "2027-00-10",
        "27-01-01",
        "2027/01/01",
        "2027-1-1",
    ] {
        let out = interpret_reply(&json!({ "startDate": bad }).to_string()).unwrap();
        assert!(out.intent.start_date.is_none() && out.rejected.len() == 1, "{bad}");
    }
    // Ende vor Beginn und mehr als zehn Jahre: das Ende fällt weg, der Beginn bleibt.
    let out = interpret_reply(r#"{"startDate":"2027-05-01","endDate":"2027-04-01"}"#).unwrap();
    assert_eq!(
        (out.intent.start_date.as_deref(), out.intent.end_date.as_deref()),
        (Some("2027-05-01"), None)
    );
    let out = interpret_reply(r#"{"startDate":"2027-05-01","endDate":"2040-01-01"}"#).unwrap();
    assert!(out.intent.end_date.is_none() && out.rejected[0].contains("10 Jahre"));
    let out = interpret_reply(r#"{"distanceMinKm":40,"distanceMaxKm":10}"#).unwrap();
    assert!(out.intent.distance_min_km.is_none() && out.intent.distance_max_km.is_none());
}

#[test]
fn spelling_variants_of_the_allowed_words_are_accepted_but_nothing_else() {
    let out = interpret_reply(r#"{"mode":"dates","body":"Moon","composition":"on top","sunRange":"golden"}"#).unwrap();
    assert_eq!(out.intent.mode, Some(Mode::Dates));
    assert_eq!(out.intent.body, Some(Body::Moon));
    assert_eq!(out.intent.composition, Some(Composition::OnTop));
    assert_eq!(out.intent.sun_range, Some(SunRange::Golden));
    assert!(out.rejected.is_empty());
}

#[test]
fn json_wrapped_in_text_or_a_code_fence_is_still_read() {
    let wrapped = "Hier ist das Ergebnis:\n```json\n{\"body\":\"sun\"}\n```\nViel Erfolg!";
    assert_eq!(interpret_reply(wrapped).unwrap().intent.body, Some(Body::Sun));
}

#[test]
fn an_answer_that_is_no_object_is_an_error_not_a_guess() {
    for bad in ["", "Das kann ich nicht.", "[1,2]", "{kaputt", "{\"a\":", "null", "}{"] {
        assert_eq!(interpret_reply(bad).unwrap_err().code(), "E_AI_RESPONSE", "{bad}");
    }
}

#[test]
fn text_fields_are_cleaned_and_limited() {
    let long = "x".repeat(300);
    let out = interpret_reply(
        &json!({ "target": format!("Eiger\u{0}\n{long}"), "unclear": [long, "", 5, "ok"] }).to_string(),
    )
    .unwrap();
    assert_eq!(out.intent.target.as_ref().unwrap().chars().count(), 120);
    assert!(!out.intent.target.as_ref().unwrap().contains('\u{0}'));
    assert_eq!(out.intent.unclear.len(), 2);
    assert_eq!(out.intent.unclear[0].chars().count(), 200);
    let many = json!({ "unclear": (0..30).map(|i| format!("Punkt {i}")).collect::<Vec<_>>() });
    assert_eq!(interpret_reply(&many.to_string()).unwrap().intent.unclear.len(), 10);
}

// ---------- Server ----------

#[test]
fn server_errors_and_missing_text_are_reported_plainly() {
    let down = Fake::new(Err("Connection refused".into()));
    let e = interpret(&down, &ep(), &request("Vollmond")).unwrap_err();
    assert_eq!(e.code(), "E_AI_UNREACHABLE");
    assert!(e.to_string().contains("Connection refused"));
    let api_error = Fake::new(Ok(br#"{"error":{"message":"model 'x' not found"}}"#.to_vec()));
    let e = interpret(&api_error, &ep(), &request("Vollmond")).unwrap_err();
    assert_eq!(e.code(), "E_AI_UNREACHABLE");
    assert!(e.to_string().contains("not found"));
    for body in [
        &b"nicht json"[..],
        br#"{"choices":[]}"#,
        br#"{"choices":[{"message":{"content":5}}]}"#,
    ] {
        let e = interpret(&Fake::new(Ok(body.to_vec())), &ep(), &request("Vollmond")).unwrap_err();
        assert_eq!(e.code(), "E_AI_RESPONSE", "{}", String::from_utf8_lossy(body));
    }
}

#[test]
fn models_are_listed_sorted_without_duplicates_and_without_junk() {
    let fake = Fake::new(Ok(json!({ "data": [{ "id": "qwen2.5" }, { "id": "llama3.2" }, { "id": "llama3.2" }, { "id": "" }, { "id": 5 }, { "name": "x" }] })
        .to_string()
        .into_bytes()));
    assert_eq!(list_models(&fake, &ep()).unwrap(), ["llama3.2", "qwen2.5"]);
    assert_eq!(fake.seen.borrow()[0].0, "http://127.0.0.1:11434/v1/models");
    assert_eq!(
        list_models(&Fake::new(Err("refused".into())), &ep())
            .unwrap_err()
            .code(),
        "E_AI_UNREACHABLE"
    );
    assert!(matches!(
        list_models(&Fake::new(Ok(b"[]".to_vec())), &ep()),
        Err(AiError::Response(_))
    ));
}
