//! 課題 1 つのやりとりの画面。data は作り物。
mod common;

use common::{NOW, answer_fetch, harness};
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use lightboard_app::{App, Effect, Failure, Lang, Notice};
use lightboard_core::messages::Message;
use lightboard_core::tasks::{Left, Thread};

const PATH: &str = "/messages/tasks/R-1";
const API: &str = "/api/tasks/R-1";
const MINUTE: i64 = 60 * 1000;

/// 記録 1 通（`ago` 分前）。
fn note(id: &str, heading: &str, way: (&str, &str), ago: i64, reply_to: Option<&str>) -> Message {
    Message {
        project: "garden".to_owned(),
        id: id.to_owned(),
        key: Some("R-1".to_owned()),
        heading: heading.to_owned(),
        from: way.0.to_owned(),
        to: way.1.to_owned(),
        text: format!("【{heading}】{id} の話\n{id} の続き"),
        sent_at: NOW - ago * MINUTE,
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
        updated_at: NOW - ago * MINUTE,
    }
}

/// 依頼書と成果の往復・待たせている頼み・片道・レビューの往復。
fn messages() -> Vec<Message> {
    let mut review = note("m-5", "ask-review", ("R-1", "R-1.staff"), 20, None);
    let pull = "https://github.com/o/rose/pull/7";
    review.text = format!("【ask-review】{pull} 見てほしい所: 根");
    vec![
        note("m-1", "brief", ("tpm", "R-1"), 300, None),
        note("m-2", "ask-tpm", ("R-1", "tpm"), 200, None),
        note("m-3", "done", ("R-1", "tpm"), 100, Some("m-1")),
        note("m-4", "merged", ("R-1", "tpm"), 50, None),
        review,
        note("m-6", "review", ("R-1.staff", "R-1"), 10, Some("m-5")),
    ]
}

fn thread(messages: Vec<Message>) -> Thread {
    Thread::new("R-1", None, messages, &[], None, &Left::default()).unwrap()
}

fn json(thread: &Thread) -> Result<Vec<u8>, Failure> {
    Ok(serde_json::to_vec(thread).unwrap())
}

fn open(search: &str, thread: &Thread) -> Harness<'static, App> {
    let mut app = App::new(Lang::Ja, PATH, search);
    answer_fetch(&mut app, API, json(thread));
    harness(app)
}

/// 出ている字（上から順）のうち、`part` を含む物。
fn texts(harness: &Harness<'_, App>, part: &str) -> Vec<String> {
    let labels = harness.query_all_by_role(Role::Label);
    let mut found: Vec<(f32, String)> = labels
        .filter_map(|label| Some((label.rect().top(), label.accesskit_node().value()?)))
        .filter(|(_, text)| text.contains(part))
        .collect();
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    found.into_iter().map(|(_, text)| text).collect()
}

/// 全文を開いている記録（全文にだけ、2 行目が在る）。
fn opened(harness: &Harness<'_, App>) -> Vec<String> {
    let full = texts(harness, "\n").into_iter();
    full.map(|text| text.split_once('】').unwrap().1[..3].to_owned())
        .collect()
}

#[test]
fn 往復と片道を_新しい順に並べ_いちばん新しい物を開いておく() {
    let harness = open("", &thread(messages()));
    let heads = texts(&harness, " の話 ");
    let heads: Vec<&str> = heads.iter().map(String::as_str).collect();
    assert_eq!(
        heads,
        [
            "→ m-6 の話 m-6 の続き",
            "m-4 の話 m-4 の続き",
            "m-2 の話 m-2 の続き",
            "m-1 の話 m-1 の続き",
            "→ m-3 の話 m-3 の続き",
        ]
    );
    // 頼みと返事の全文が、続けて出る。
    assert_eq!(opened(&harness), ["m-6"]);
    // link で出した名は、本文の頭に 2 度書かない。
    harness.get_by_role_and_label(Role::Link, "rose#7");
    assert_eq!(texts(&harness, "見てほしい所").len(), 2);
    harness.get_by_label("見てほしい所: 根");
    harness.get_by_label("6 通 ・ 往復 3 ・ 片道 1 ・ 11-23 07:34 – 11-23 12:24");
}

#[test]
fn ほかの_project_の_tpm_の返事で_頼みが閉じ_送り手と受け手を_project_の名で書く() {
    let place = |project: &str, key: &str, message| Message {
        project: project.to_owned(),
        key: Some(key.to_owned()),
        ..message
    };
    let messages = vec![
        place(
            "-h-garden",
            "R-1",
            note("m-1", "brief", ("tpm", "R-1"), 300, None),
        ),
        place(
            "-h-garden",
            "R-1",
            note("m-2", "ask-other-tpm", ("tpm", "tpm"), 200, None),
        ),
    ];
    // ほかの project の記録に載る返事（課題の記録と別に読む）。
    let replies = [place(
        "-h-orchard",
        "tpm",
        note("m-3", "notify-other-tpm", ("tpm", "tpm"), 100, Some("m-2")),
    )];
    let thread = Thread::new("R-1", None, messages, &replies, None, &Left::default()).unwrap();
    let harness = open("", &thread);
    // 頼みと、その返事が 1 つの往復になり、開いてある。
    assert_eq!(opened(&harness), ["m-2", "m-3"]);
    harness.get_by_label("3 通 ・ 往復 2 ・ 片道 0 ・ 11-23 07:34 – 11-23 10:54");
    assert_eq!(
        texts(&harness, " の TPM → "),
        [
            "garden の TPM → ほかの project の TPM",
            "orchard の TPM → ほかの project の TPM"
        ]
    );
}

#[test]
fn 行を押すと_全文を開き_もう_1_度押すと畳む() {
    let mut harness = open("", &thread(messages()));
    harness.get_by_label("m-4 の話 m-4 の続き").click();
    harness.run();
    assert_eq!(opened(&harness), ["m-6", "m-4"]);
    harness.get_by_label("m-4 の話 m-4 の続き").click();
    harness.run();
    assert_eq!(opened(&harness), ["m-6"]);
    harness.get_by_label("みな畳む").click();
    harness.run();
    assert_eq!(opened(&harness), [""; 0]);
    harness.get_by_label("みな開く").click();
    harness.run();
    assert!(opened(&harness).len() >= 3);
}

#[test]
fn 最新の_1_通が_古い頼みへの返事なら_その行へ送る() {
    let new = |n| note(&format!("new-{n}"), "notify", ("tpm", "R-1"), 9, None);
    let mut many = messages();
    many.extend((0..40).map(new));
    many.push(note("m-7", "answer", ("tpm", "R-1"), 1, Some("m-2")));
    let harness = open("", &thread(many));
    assert_eq!(opened(&harness), ["m-2", "m-7"]);
    let row = harness.get_by_label("→ m-7 の話 m-7 の続き").rect();
    assert!(harness.ctx.content_rect().contains_rect(row), "{row:?}");
}

#[test]
fn 持ち手の行に_誰も持っていなかった長さを出す() {
    // 依頼書に成果が返って 50 分の後に、次の依頼書が来て、30 分で返った。
    let harness = open(
        "",
        &thread(vec![
            note("m-1", "brief", ("tpm", "R-1"), 100, None),
            note("m-2", "done", ("R-1", "tpm"), 90, Some("m-1")),
            note("m-3", "brief", ("tpm", "R-1"), 40, None),
            note("m-4", "done", ("R-1", "tpm"), 10, Some("m-3")),
        ]),
    );
    harness.get_by_label("メンバー 40 分");
    harness.get_by_label("持ち手なし 50 分");
}

#[test]
fn 待たせている頼みを_釦と_url_で見せる() {
    let more = |name: &str, ago| {
        let note = |n| note(&format!("{name}-{n}"), "notify", ("tpm", "R-1"), ago, None);
        (0..40).map(note).collect::<Vec<_>>()
    };
    let many = [more("old", 400), messages(), more("new", 9)].concat();
    let mut harness = open("", &thread(many));
    assert!(texts(&harness, "m-2").is_empty());
    harness.get_by_label("TPMの返事待ち 3 時間 20 分").click();
    harness.run();
    assert!(opened(&harness).contains(&"m-2".to_owned()));
    // 頭に送る。
    let row = harness.get_by_label("m-2 の話 m-2 の続き").rect();
    assert!(row.top() < 260.0, "{row:?}");

    // URL の at は、返事の id でもよい。
    let harness = open("?at=m-3", &thread(messages()));
    assert!(opened(&harness).contains(&"m-1".to_owned()));
}

#[test]
fn 探すと_当たる往復だけが残り_往復だけにもできる() {
    let mut harness = open("", &thread(messages()));
    harness.get_by_label("往復だけ").click();
    harness.run();
    assert!(texts(&harness, "m-4").is_empty());
    let find = harness.get_by_role_and_label(Role::TextInput, "本文から探す（/）");
    find.focus();
    harness.run();
    harness.event(egui::Event::Text("m-3".to_owned()));
    harness.run();
    // 返事に当たれば、頼みも出る。
    assert_eq!(texts(&harness, "m-1").len(), 1);
    assert!(texts(&harness, "m-2").is_empty());
}

#[test]
fn 全文と_その往復の_url_を写せる() {
    let mut harness = open("", &thread(messages()));
    harness.state_mut().take_effects();
    harness.get_by_label("ここの URL を写す").click();
    harness.run();
    let effects = harness.state_mut().take_effects();
    let url = format!("{PATH}?project=garden&at=m-5");
    let copied = |effect: &Effect| matches!(effect, Effect::CopyUrl(copied) if *copied == url);
    assert!(effects.iter().any(copied), "{effects:?}");
}

#[test]
fn 新着で読み直しても_開いた行はそのまま() {
    let mut harness = open("", &thread(messages()));
    harness.get_by_label("m-4 の話 m-4 の続き").click();
    harness.run();
    let state = harness.state_mut();
    assert!(state.listening());
    state.take_effects();
    state.noticed(Notice::Event("message-record".to_owned(), String::new()));
    harness.step();
    let mut more = messages();
    more.push(note("m-7", "answer", ("tpm", "R-1"), 1, Some("m-2")));
    answer_fetch(harness.state_mut(), API, json(&thread(more)));
    harness.run();
    harness.get_by_label("→ m-7 の話 m-7 の続き");
    harness.get_by_label("次の依頼待ち");
    assert_eq!(opened(&harness), ["m-6", "m-4"]);
}

#[test]
fn 読めない所と_ほかの_project_の注を出す() {
    let mut data = thread(messages());
    data.partial = true;
    data.unsure = true;
    data.projects.push("orchard".to_owned());
    let mut harness = open("", &data);
    harness.get_by_label_contains("記録を読み切れていません");
    harness.get_by_label("※");
    harness.state_mut().take_effects();
    harness.get_by_label("orchard").click();
    harness.run();
    let effects = harness.state_mut().take_effects();
    let url = format!("{PATH}?project=orchard");
    let pushed = |effect: &Effect| matches!(effect, Effect::Push(pushed) if *pushed == url);
    assert!(effects.iter().any(pushed), "{effects:?}");
}

/// 知らせを受けて読み直した頼みに、`messages` を渡す。
fn renew(harness: &mut Harness<'_, App>, messages: Vec<Message>) {
    let state = harness.state_mut();
    state.take_effects();
    state.noticed(Notice::Event("message-record".to_owned(), String::new()));
    harness.step();
    answer_fetch(harness.state_mut(), API, json(&thread(messages)));
    harness.run();
}

#[test]
fn 先頭で全文を読んでいる時に新着が来ても_読んでいる所は動かない() {
    // 画面より長い課題。
    let old = |n| note(&format!("old-{n}"), "notify", ("tpm", "R-1"), 400, None);
    let long = || (0..40).map(old).chain(messages());
    let mut harness = open("", &thread(long().collect()));
    let reading = |harness: &Harness<'_, App>| {
        let labels = harness.query_all_by_role(Role::Label);
        let whole = |text: String| text.contains("m-6 の話\n");
        let mut whole = labels.filter(|label| label.accesskit_node().value().is_some_and(whole));
        whole.next().unwrap().rect().top()
    };
    let before = reading(&harness);
    let mut more: Vec<Message> = long().collect();
    more.extend((7..10).map(|n| note(&format!("m-{n}"), "notify", ("tpm", "R-1"), 9, None)));
    renew(&mut harness, more.clone());
    assert!((reading(&harness) - before).abs() < 1.0);
    // 見えていない所に足された分は、数で知らせ、押すと見せる。
    harness.get_by_label("● 新着 3 件（見る）").click();
    harness.run();
    assert!(reading(&harness) > before + 50.0);
    assert_eq!(harness.query_all_by_label_contains("新着").count(), 0);

    // 何も開いていなければ、先頭に留まり、足された行を見せる。
    harness.get_by_label("みな畳む").click();
    harness.run();
    let head = |harness: &Harness<'_, App>| texts(harness, " の話 ")[0].clone();
    more.push(note("m-0", "notify", ("tpm", "R-1"), 1, None));
    renew(&mut harness, more);
    assert_eq!(head(&harness), "m-0 の話 m-0 の続き");
    assert_eq!(harness.query_all_by_label_contains("新着").count(), 0);
}

#[test]
fn 見えていない頼みに返事が付いたら_数で知らせ_押すと見せる() {
    let newer = |n| note(&format!("new-{n}"), "notify", ("tpm", "R-1"), 9, None);
    let mut long: Vec<Message> = messages().into_iter().chain((0..40).map(newer)).collect();
    let mut harness = open("", &thread(long.clone()));
    assert!(texts(&harness, "m-2").is_empty());
    long.push(note("m-7", "answer", ("tpm", "R-1"), 1, Some("m-2")));
    renew(&mut harness, long);
    harness.get_by_label("● 新着 1 件（見る）").click();
    harness.run();
    harness.get_by_label("→ m-7 の話 m-7 の続き");
    assert_eq!(harness.query_all_by_label_contains("新着").count(), 0);
}

#[test]
fn 名指した行が絞りに残らなければ_絞りを外して見せる() {
    let mut harness = open("", &thread(messages()));
    let find = harness.get_by_role_and_label(Role::TextInput, "本文から探す（/）");
    find.focus();
    harness.run();
    harness.event(egui::Event::Text("どこにも無い字".to_owned()));
    harness.run();
    harness.get_by_label("合う記録はありません");
    harness.get_by_label("TPMの返事待ち 3 時間 20 分").click();
    harness.run();
    assert!(opened(&harness).contains(&"m-2".to_owned()));
    // 残る絞りは、外さない。
    harness.get_by_label("往復だけ").click();
    harness.run();
    harness.get_by_label("TPMの返事待ち 3 時間 20 分").click();
    harness.run();
    assert!(texts(&harness, "m-4").is_empty());
}

#[test]
fn 返事の先の無いまま済んだ頼みと_メンバーが閉じた頼みは_待ちにしない() {
    let project = "garden";
    let messages = vec![
        note("m-1", "ask-tpm", ("R-1", "tpm"), 300, None),
        note("m-2", "notify", ("tpm", "R-1"), 290, None),
        note("m-3", "merged", ("R-1", "tpm"), 200, None),
        note("m-4", "brief", ("tpm", "R-1"), 100, None),
    ];
    let left = Left::new([(project, "R-1", Some(NOW - 40 * MINUTE))]);
    let thread = Thread::new("R-1", None, messages, &[], None, &left).unwrap();
    let harness = open("", &thread);
    harness.get_by_label("済み");
    // 返しが返事だったかは分からないので、頼みの行には出さず、長さも言わない（計では、返しが来た時までを数える）。
    harness.get_by_label("返事は分からない（済んだと見た）");
    assert_eq!(harness.query_all_by_label_contains("→ m-2").count(), 0);
    harness.get_by_label("TPM 10 分");
    // 居なくなった時まで（行と、球の持ち手の行）。
    harness.get_by_label("メンバーが閉じた");
    assert_eq!(
        harness.query_all_by_label("メンバー 1 時間 0 分").count(),
        2
    );
    assert_eq!(harness.query_all_by_label("返事待ち").count(), 0);
}

#[test]
fn 後の依頼書の成果で済んだ依頼書は_その成果を出す() {
    let harness = open(
        "",
        &thread(vec![
            note("m-1", "brief", ("tpm", "R-1"), 300, None),
            note("m-2", "brief", ("tpm", "R-1"), 200, None),
            note("m-3", "done", ("R-1", "tpm"), 100, Some("m-2")),
        ]),
    );
    harness.get_by_label("（済んだと見た）");
    assert_eq!(harness.query_all_by_label_contains("→ m-3").count(), 2);
}
