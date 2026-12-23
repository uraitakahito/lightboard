//! 誤りの答え。
use axum::http::{HeaderName, StatusCode, header};
use axum::response::{IntoResponse, Response};
use lightboard_core::problem::Problem;
use lightboard_core::text::Text;

/// 誤りの答えを作る。上流の API の誤りと同じ restJson1 の形で、header `X-Amzn-Errortype` に型の名（`kind`）を付ける。
pub fn reply(status: StatusCode, kind: &'static str, why: Text) -> Response {
    let body = serde_json::to_string(&Problem::new(why)).unwrap_or_default();
    (
        status,
        [
            (header::CONTENT_TYPE, "application/json"),
            (HeaderName::from_static("x-amzn-errortype"), kind),
        ],
        body,
    )
        .into_response()
}
