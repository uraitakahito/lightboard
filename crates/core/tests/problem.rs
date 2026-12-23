//! 誤りの答えの本文。
use lightboard_core::problem::Problem;
use lightboard_core::text::Text;
use serde_json::json;

#[test]
fn 訳の鍵と値と_curl_で読む字を書く() {
    let problem = Problem::new(Text::new("errors-too-slow").with("seconds", 5));
    let body = json!({
        "message": "errors-too-slow (seconds: 5)",
        "why": {"key": "errors-too-slow", "values": {"seconds": 5}},
    });
    assert_eq!(serde_json::to_value(&problem).unwrap(), body);
    assert_eq!(serde_json::from_value::<Problem>(body).unwrap(), problem);
}
