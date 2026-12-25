//! 試験に共通の道具。
use lightboard_core::messages::Message;

/// 記録 1 件（`at` は秒）。
pub fn note(
    id: &str,
    heading: &str,
    from: &str,
    to: &str,
    at: i64,
    reply_to: Option<&str>,
) -> Message {
    Message {
        project: "p".to_owned(),
        id: id.to_owned(),
        key: Some("K".to_owned()),
        heading: heading.to_owned(),
        from: from.to_owned(),
        to: to.to_owned(),
        text: format!("【{heading}】本文 {id}"),
        sent_at: at * 1000,
        state: "delivered".to_owned(),
        delivered_at: None,
        via: None,
        deliveries: None,
        reply_to: reply_to.map(str::to_owned),
        to_project: None,
        route_id: None,
        cause_id: None,
        cause_by: None,
        relayed_at: None,
        pm_input_at: None,
        sender: None,
        updated_at: at * 1000,
    }
}
