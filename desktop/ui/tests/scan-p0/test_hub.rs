//! Test copy only. No account, project link, live task or credential.
use super::*;
use serde_json::{json, Value};

fn connected() -> bool {
    std::env::var("DECK_TEST_RECEIVER").as_deref() == Ok("fixture")
}

#[tauri::command(rename = "deck_pairing")]
pub fn test_deck_pairing() -> bool {
    connected()
}

#[tauri::command(rename = "assistant_connection")]
pub fn test_assistant_connection() -> Value {
    if connected() {
        json!({"projects":1,"receiverCheck":"verified","model":"fixture"})
    } else {
        Value::Null
    }
}

#[tauri::command(rename = "snapshot")]
pub fn test_snapshot(state: State<Arc<Desktop>>) -> Value {
    let mut view = serde_json::to_value(super::snapshot(state)).unwrap();
    if connected() {
        view["batch"] = json!([{
            "request":"fixture-1","status":"running",
            "card":{"request":"fixture-1","project":"Studio","ticket":"TEST-1",
                    "phase":"review","text_task":true,"prompt":null,"native":true,
                    "revision":1,"execution":"fixture","activity":[]}
        }]);
    }
    view
}
