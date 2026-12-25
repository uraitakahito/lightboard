//! メッセージの画面。data は作り物。
mod common;

use common::{answer_fetch, harness};
use egui::accesskit::Role;
use egui::{Event, Key, Modifiers, OutputCommand};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use lightboard_app::{App, Effect, Failure, Fetch, Lang, Notice};
use lightboard_core::messages::{Count, Counts, Message, Messages};
use lightboard_core::section::Section;
use lightboard_core::text::Text;

const API: &str = "/api/messages";

fn message(id: &str) -> Message {
    Message {
        project: "garden".to_owned(),
        id: id.to_owned(),
        key: Some("T-7.review".to_owned()),
        heading: "request".to_owned(),
        from: "herdr:rose".to_owned(),
        to: "herdr:tulip".to_owned(),
        text: format!("本文 {id}"),
        sent_at: 1_795_300_000_000,
        state: "delivered".to_owned(),
        delivered_at: None,
        via: None,
        deliveries: None,
        reply_to: None,
        to_project: None,
        route_id: None,
        cause_id: None,
        cause_by: None,
        relayed_at: None,
        pm_input_at: None,
        sender: None,
        updated_at: 1_795_300_000_000,
    }
}

fn counts(waiting: i64) -> Counts {
    let count = |value: &str, count| Count {
        value: value.to_owned(),
        count,
    };
    Counts {
        states: vec![count("waiting", waiting), count("delivered", 40)],
        projects: vec![count("garden", 30), count("orchard", 12)],
    }
}

fn answer(messages: Vec<Message>, next: Option<&str>) -> Messages {
    Messages {
        messages,
        next: next.map(str::to_owned),
        counts: Some(Section::Ready(counts(2))),
    }
}

fn json(answer: &Messages) -> Result<Vec<u8>, Failure> {
    Ok(serde_json::to_vec(answer).unwrap())
}

/// `search` の画面を開き、`url` の読みに `answer` を渡す。
fn open(search: &str, url: &str, answer: &Messages) -> Harness<'static, App> {
    let mut app = App::new(Lang::Ja, "/messages", search);
    answer_fetch(&mut app, url, json(answer));
    harness(app)
}

fn count(harness: &Harness<'_, App>, label: &str) -> usize {
    harness.query_all_by_label(label).count()
}

fn pushed(harness: &mut Harness<'_, App>) -> Option<String> {
    harness.run();
    let effects = harness.state_mut().take_effects();
    effects.into_iter().find_map(|effect| match effect {
        Effect::Push(url) => Some(url),
        _ => None,
    })
}

#[test]
fn 行に_状態と_渡した時と_本文を出す() {
    let mut full = message("m-1");
    full.delivered_at = Some(1_795_300_060_000);
    full.via = Some("wake".to_owned());
    full.deliveries = Some(3);
    let mut waiting = message("m-2");
    waiting.state = "waiting".to_owned();
    waiting.via = Some("by-hand".to_owned());
    waiting.key = None;
    // 決まりの後に足された状態は、字のまま出す。
    let mut unknown = message("m-3");
    unknown.state = "paused".to_owned();
    let harness = open("", API, &answer(vec![full, waiting, unknown], None));
    for label in [
        "本文 m-1",
        "届いた 2026-11-22 07:27:40",
        "渡した時: 起こした",
        "渡し直し 2 度",
        "渡した時: by-hand",
        "paused",
        "これより古い記録はありません",
    ] {
        assert_eq!(count(&harness, label), 1, "{label}");
    }
    assert_eq!(count(&harness, "2026-11-22 07:26:40"), 3);
    assert_eq!(count(&harness, "まだ届いていない"), 1);
    harness.get_by_label("まだ届いていない 2");
    assert_eq!(count(&harness, "T-7.review"), 2);
    assert_eq!(harness.state().status()["messages"], "ready");
}

/// ほかの project の TPM メンバーへの頼みと返事（記録では、どちらも tpm → tpm）と、同じ project の TPM どうしの知らせ。
fn to_other_tpm() -> Messages {
    let tpm = |id: &str, project: &str, key: &str, heading: &str| Message {
        project: project.to_owned(),
        key: Some(key.to_owned()),
        heading: heading.to_owned(),
        from: "tpm".to_owned(),
        to: "tpm".to_owned(),
        ..message(id)
    };
    let count = |value: &str| Count {
        value: value.to_owned(),
        count: 1,
    };
    Messages {
        messages: vec![
            tpm("m-1", "-h-garden", "T-7", "ask-other-tpm"),
            tpm("m-2", "-h-orchard", "tpm", "notify-other-tpm"),
            tpm("m-3", "-h-garden", "T-7", "notify"),
        ],
        next: None,
        counts: Some(Section::Ready(Counts {
            states: vec![count("delivered")],
            projects: vec![count("-h-garden"), count("-h-orchard")],
        })),
    }
}

#[test]
fn ほかの_project_の_tpm_へ送った物は_記録の_project_の_tpm_から_ほかの_project_の_tpm_へと書く() {
    let mut japanese = open("", API, &to_other_tpm());
    for (label, n) in [
        ("ほかの TPM に頼む", 1),
        ("ほかの TPM への知らせ", 1),
        // project の名は、候補に共通の頭を省く。
        ("garden の TPM", 1),
        ("orchard の TPM", 1),
        ("ほかの project の TPM", 2),
        // 同じ project の TPM どうしの知らせは、記録の名のまま（2 つ）。課題の Key を付けずに返した物の Key の tpm（1 つ）。
        ("tpm", 3),
    ] {
        assert_eq!(count(&japanese, label), n, "{label}");
    }
    // 押すと、記録の名で絞る。
    japanese.get_by_label("garden の TPM").click();
    assert_eq!(pushed(&mut japanese).as_deref(), Some("/messages?from=tpm"));

    let mut app = App::new(Lang::En, "/messages", "");
    answer_fetch(&mut app, API, json(&to_other_tpm()));
    let english = harness(app);
    for (label, n) in [
        ("Ask another TPM", 1),
        ("Notice to another TPM", 1),
        ("garden TPM", 1),
        ("another project's TPM", 2),
    ] {
        assert_eq!(count(&english, label), n, "{label}");
    }
}

#[test]
fn director_との見出しは_director_の側を_director_と書き_前の見出しは今までどおり() {
    let tpm = |id: &str, project: &str, heading: &str| Message {
        project: project.to_owned(),
        key: Some("tpm".to_owned()),
        heading: heading.to_owned(),
        from: "tpm".to_owned(),
        to: "tpm".to_owned(),
        ..message(id)
    };
    let messages = Messages {
        messages: vec![
            tpm("m-1", "-h-garden", "ask-director"),
            tpm("m-2", "-h-hq", "director-notify"),
            tpm("m-3", "-h-hq", "instruct"),
            tpm("m-4", "-h-orchard", "report-director"),
            tpm("m-5", "-h-garden", "ask-other-tpm"),
        ],
        next: None,
        counts: Some(Section::Ready(Counts {
            states: Vec::new(),
            projects: ["-h-garden", "-h-hq", "-h-orchard"]
                .map(|value| Count {
                    value: value.to_owned(),
                    count: 1,
                })
                .into(),
        })),
    };
    let japanese = open("", API, &messages);
    for (label, n) in [
        ("Director に頼む", 1),
        ("Director からの答え・知らせ", 1),
        ("Director の指示", 1),
        ("Director への答え・知らせ", 1),
        ("ほかの TPM に頼む", 1),
        // 上へ送る物（ask-director・report-director）は受け手、下へ送る物（instruct・director-notify）は送り手が Director。
        ("Director", 4),
        ("garden の TPM", 2),
        ("orchard の TPM", 1),
        ("ほかの project の TPM", 3),
    ] {
        assert_eq!(count(&japanese, label), n, "{label}");
    }
    let mut app = App::new(Lang::En, "/messages", "");
    answer_fetch(&mut app, API, json(&messages));
    let english = harness(app);
    for (label, n) in [
        ("Ask the Director", 1),
        ("Answer or notice from the Director", 1),
        ("Instruction from the Director", 1),
        ("Answer or notice to the Director", 1),
        ("Director", 4),
    ] {
        assert_eq!(count(&english, label), n, "{label}");
    }
}

#[test]
fn 長い本文は_頭だけを見せて_開くと全部() {
    let mut long = message("m-1");
    long.text = format!("始まり\n{}\n終わり", "x".repeat(300));
    let whole = long.text.clone();
    let head = format!("始まり {}…", "x".repeat(116));
    let mut harness = open("", API, &answer(vec![long], None));
    harness.get_by_label(&head);
    assert_eq!(count(&harness, &whole), 0);
    harness.get_by_label("全部を見る").click();
    harness.run();
    harness.get_by_label(&whole);
    harness.get_by_label("畳む").click();
    harness.run();
    assert_eq!(count(&harness, &whole), 0);
}

#[test]
fn 候補と_行の名で絞り_外せる() {
    let one = answer(vec![message("m-1")], None);
    let mut harness = open("", API, &one);
    harness.get_by_label("orchard 12").click();
    assert_eq!(
        pushed(&mut harness).as_deref(),
        Some("/messages?project=orchard")
    );

    // 今の条件に重ねる。
    let search = "?state=delivered&project=garden";
    let url = "/api/messages?project=garden&state=delivered";
    let mut harness = open(search, url, &one);
    harness.get_by_label("herdr:rose").click();
    assert_eq!(
        pushed(&mut harness).as_deref(),
        Some("/messages?project=garden&from=herdr:rose&state=delivered")
    );

    // 選んである候補をもう 1 度押すと、外れる。
    let mut harness = open("?state=delivered", "/api/messages?state=delivered", &one);
    harness.get_by_label("届いた 40").click();
    assert_eq!(pushed(&mut harness).as_deref(), Some("/messages"));

    // 列に候補の無い絞りは、上の帯に出し、押すと外れる。
    let search = "?to=herdr:tulip&key=T-7.review&state=delivered";
    let url = "/api/messages?key=T-7.review&to=herdr:tulip&state=delivered";
    let mut harness = open(search, url, &one);
    harness.get_by_label("Key: T-7.review ×");
    harness.get_by_label("受け手: herdr:tulip ×").click();
    assert_eq!(
        pushed(&mut harness).as_deref(),
        Some("/messages?key=T-7.review&state=delivered")
    );
    let mut harness = open("?q=x", "/api/messages?q=x", &one);
    harness.get_by_label("絞り込みを外す").click();
    assert_eq!(pushed(&mut harness).as_deref(), Some("/messages"));
}

#[test]
fn 今の絞りの候補が答えに無ければ_0_件で出す() {
    let none = answer(Vec::new(), None);
    let search = "?project=meadow&state=expired";
    let url = "/api/messages?project=meadow&state=expired";
    let mut harness = open(search, url, &none);
    harness.get_by_label("合うメッセージはありません");
    harness.get_by_label("期限切れ 0");
    harness.get_by_label("meadow 0").click();
    assert_eq!(
        pushed(&mut harness).as_deref(),
        Some("/messages?state=expired")
    );
}

#[test]
fn 知らない引数と_知らない状態は_聞かない() {
    // callboard で開けた URL は、そのまま開ける。
    let search = "?state=done&utm=1&to=%20&project=garden";
    open(
        search,
        "/api/messages?project=garden",
        &answer(vec![], None),
    );
}

#[test]
fn まだ届いていない数を_題と_上の帯に出す() {
    let mut app = App::new(Lang::Ja, "/messages", "?to=herdr:tulip");
    let one = answer(vec![message("m-1")], None);
    answer_fetch(&mut app, "/api/messages?to=herdr:tulip", json(&one));
    let title = "まだ届いていない 2 件 ・ メッセージ · lightboard";
    assert!(
        app.take_effects()
            .contains(&Effect::Title(title.to_owned()))
    );
    let mut harness = harness(app);
    // ほかの絞りは外して、置き場の全部から。
    harness.get_by_label("まだ届いていない 2 件").click();
    assert_eq!(
        pushed(&mut harness).as_deref(),
        Some("/messages?state=waiting")
    );
}

fn fetched(harness: &mut Harness<'_, App>) -> Vec<Fetch> {
    let effects = harness.state_mut().take_effects();
    let fetches = effects.into_iter().filter_map(|effect| match effect {
        Effect::Fetch(fetch) => Some(fetch),
        _ => None,
    });
    fetches.collect()
}

#[test]
fn ほかの画面に移ったら_続きは読まない() {
    let page = |from: usize| (from..from + 50).map(|n| message(&format!("m-{n}")));
    let first = answer(page(0).collect(), Some("n1"));
    let mut harness = open("", API, &first);
    harness.key_press(Key::End);
    harness.run();
    let asked = fetched(&mut harness);
    assert_eq!(asked.len(), 1, "{asked:?}");
    harness.state_mut().moved("/four-keys/", "");
    harness.run();
    fetched(&mut harness);
    let more = answer(page(50).collect(), Some("n2"));
    harness.state_mut().answered(asked[0].id, json(&more));
    harness.run();
    assert_eq!(fetched(&mut harness), []);
}

#[test]
fn 読み直しで候補だけが読めない時は_前の候補を残す() {
    let mut harness = open("", API, &answer(vec![message("m-1")], None));
    harness.state_mut().reload();
    let failed = Messages {
        counts: Some(Section::Failed(Text::new("upstream-unreachable"))),
        ..answer(vec![message("m-1")], None)
    };
    answer_fetch(harness.state_mut(), API, json(&failed));
    harness.run();
    harness.get_by_label("つながりません");
    harness.get_by_label("届いた 40");
    harness.get_by_label("まだ届いていない 2 件");
}

#[test]
fn callboard_の続きの_url_は_初めから見せる() {
    let rows = answer(vec![message("m-1")], None);
    let harness = open(
        "?project=garden&at=6d65",
        "/api/messages?project=garden",
        &rows,
    );
    // 候補の列も、新着の知らせも在る。
    harness.get_by_label("届いた 40");
    assert!(harness.state().listening());
}

#[test]
fn 課題ごとの_link_は_選んだ_project_を運ぶ() {
    let rows = answer(vec![message("m-1")], None);
    let mut harness = open("?project=garden", "/api/messages?project=garden", &rows);
    harness.get_by_label("課題ごと").click();
    let tasks = "/messages/tasks?project=garden";
    assert_eq!(pushed(&mut harness).as_deref(), Some(tasks));
}

#[test]
fn 本文の中の_link_は_開いても_探していても押せる() {
    let mut long = message("m-1");
    long.text = format!(
        "{}\nhttps://github.com/o/rose/pull/7 を見て",
        "x".repeat(300)
    );
    let mut harness = open("", API, &answer(vec![long], None));
    let link = |harness: &Harness<'_, App>| {
        harness.get_by_role_and_label(Role::Link, "rose#7");
    };
    link(&harness);
    harness.get_by_label("全部を見る").click();
    harness.run();
    link(&harness);
    harness.get_by_label("畳む").click();
    harness.run();
    find(&mut harness, "を見て");
    link(&harness);
}

#[test]
fn 短い本文は_改行のまま_みな出す() {
    let mut short = message("m-1");
    short.text = "1 行目\n2 行目".to_owned();
    let harness = open("", API, &answer(vec![short], None));
    harness.get_by_label("1 行目\n2 行目");
    assert_eq!(count(&harness, "全部を見る"), 0);
}

#[test]
fn 下まで送ると_続きを読む() {
    let page = |from: usize| (from..from + 50).map(|n| message(&format!("m-{n}")));
    let mut harness = open(
        "?to=b",
        "/api/messages?to=b",
        &answer(page(0).collect(), Some("n1")),
    );
    assert_eq!(fetched(&mut harness), []);
    harness.key_press(Key::End);
    harness.run();
    let asked = fetched(&mut harness);
    // 1 度だけ聞く。
    assert_eq!(asked.len(), 1, "{asked:?}");
    assert_eq!(asked[0].url, "/api/messages?to=b&at=n1");
    harness.get_by_label("本文 m-49");

    // 読めなければ、訳と「読み直す」。
    harness
        .state_mut()
        .answered(asked[0].id, Err(Failure::Unreachable));
    harness.run();
    assert_eq!(fetched(&mut harness), []);
    harness
        .get_by_role_and_label(Role::Button, "読み直す")
        .click();
    harness.run();
    let asked = fetched(&mut harness);
    assert_eq!(asked.len(), 1, "{asked:?}");

    // 読む間に入った記録で、頭が 1 つ重なる。見ていた行は動かない。
    let before = harness.get_by_label("本文 m-49").rect().top();
    let more = Messages {
        counts: None,
        ..answer(page(49).collect(), None)
    };
    harness.state_mut().answered(asked[0].id, json(&more));
    harness.run();
    assert_eq!(count(&harness, "本文 m-49"), 1);
    let after = harness.get_by_label("本文 m-49").rect().top();
    assert!((before - after).abs() < 1.0, "{before} → {after}");
    harness.key_press(Key::End);
    harness.run();
    harness.get_by_label("本文 m-98");
    harness.get_by_label("これより古い記録はありません");
    assert_eq!(fetched(&mut harness), []);
}

#[test]
fn 絞り込みの列は_候補を読む前に開いても_縮まない() {
    let mut app = App::new(Lang::Ja, "/messages", "");
    let effects = app.take_effects();
    let mut harness = harness(app);
    let fetch = effects.into_iter().find_map(|effect| match effect {
        Effect::Fetch(fetch) if fetch.url == API => Some(fetch.id),
        _ => None,
    });
    let one = json(&answer(vec![message("m-1")], None));
    harness.state_mut().answered(fetch.unwrap(), one);
    harness.run();
    let choice = harness.get_by_label("届いた 40").rect();
    assert!(choice.width() > 200.0, "{choice:?}");
}

#[test]
fn 候補だけが読めない時は_一覧を出し_列に訳を出す() {
    let failed = Messages {
        counts: Some(Section::Failed(Text::new("upstream-unreachable"))),
        ..answer(vec![message("m-1")], None)
    };
    let harness = open("", API, &failed);
    harness.get_by_label("本文 m-1");
    harness.get_by_label("つながりません");
}

const FIND: &str = "名と本文を探す";

/// `/` を打つ。ブラウザでは、字と鍵が、この順で同じ 1 枚に届く。
fn slash(harness: &mut Harness<'_, App>) {
    let key = Event::Key {
        key: Key::Slash,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    };
    let events = [Event::Text("/".to_owned()), key];
    harness.input_mut().events.extend(events);
    harness.run();
}

/// 探す欄に打つ。
fn find(harness: &mut Harness<'_, App>, text: &str) {
    slash(harness);
    harness.event(Event::Text(text.to_owned()));
    harness.run();
}

#[test]
fn 打つと_読んだ記録をその場で絞り_enter_で全部から探す() {
    let mut other = message("m-2");
    other.text = "Bulb の植え方".to_owned();
    let mut sender = message("m-3");
    sender.from = "bulb-1".to_owned();
    let rows = vec![message("m-1"), other, sender];
    let mut harness = open(
        "?state=delivered",
        "/api/messages?state=delivered",
        &answer(rows, Some("n1")),
    );
    harness.state_mut().take_effects();
    find(&mut harness, "bulb");
    harness.get_by_label("本文 m-3");
    assert_eq!(count(&harness, "本文 m-1"), 0);
    // 大文字と小文字は、message-records と同じく分ける（Enter の後で、見つけた行が消えない）。
    assert_eq!(count(&harness, "Bulb の植え方"), 0);
    harness.get_by_label("読んだ 3 件のうち 1 件。Enter で、すべての記録から探します。");
    // 絞っている間は、足が見えても、続きを読まない。
    assert_eq!(harness.state_mut().take_effects(), []);
    harness.key_press(Key::Enter);
    assert_eq!(
        pushed(&mut harness).as_deref(),
        Some("/messages?state=delivered&q=bulb")
    );
}

#[test]
fn ほかの絞りを押しても_打ちかけの字は残る() {
    let mut harness = open("", API, &answer(vec![message("m-1")], None));
    find(&mut harness, "m-1");
    harness.state_mut().moved("/messages", "?state=delivered");
    harness.run();
    let field = harness.get_by_role_and_label(Role::TextInput, FIND);
    assert_eq!(field.value().as_deref(), Some("m-1"));
    // 外す時は、打ちかけの字も消す。
    harness.get_by_label("絞り込みを外す").click();
    harness.run();
    let field = harness.get_by_role_and_label(Role::TextInput, FIND);
    assert_eq!(field.value().unwrap_or_default(), "");
}

#[test]
fn 探した字は_欄に残り_消して_enter_で外れる() {
    let mut harness = open(
        "?q=m-1",
        "/api/messages?q=m-1",
        &answer(vec![message("m-1")], None),
    );
    let field = |harness: &Harness<'_, App>| {
        let field = harness.get_by_role_and_label(Role::TextInput, FIND);
        field.value().unwrap_or_default()
    };
    assert_eq!(field(&harness), "m-1");
    // 探した後は、その場の絞りの注を出さない。
    assert_eq!(harness.query_all_by_label_contains("のうち").count(), 0);
    slash(&mut harness);
    harness.key_press_modifiers(Modifiers::COMMAND, Key::A);
    harness.key_press(Key::Backspace);
    harness.run();
    harness.key_press(Key::Enter);
    assert_eq!(pushed(&mut harness).as_deref(), Some("/messages"));
}

#[test]
fn 斜線と_cmd_f_で_探す欄に移り_斜線は打たれない() {
    let one = answer(vec![message("m-1")], None);
    let command_f = |harness: &mut Harness<'_, App>| {
        harness.key_press_modifiers(Modifiers::COMMAND, Key::F);
        harness.run();
    };
    for call in [slash, command_f] {
        let mut harness = open("", API, &one);
        call(&mut harness);
        let field = harness.get_by_role_and_label(Role::TextInput, FIND);
        assert!(field.is_focused());
        assert_eq!(field.value().unwrap_or_default(), "");
    }
}

#[test]
fn 本文を写せる() {
    let mut long = message("m-1");
    long.text = format!("始まり\n{}", "x".repeat(300));
    let whole = long.text.clone();
    let mut harness = open("", API, &answer(vec![long], None));
    harness.get_by_label("写す").click();
    harness.step();
    let copied = |harness: &Harness<'_, App>| {
        let commands = &harness.output().platform_output.commands;
        commands
            .iter()
            .any(|command| matches!(command, OutputCommand::CopyText(text) if *text == whole))
    };
    let mut seen = copied(&harness);
    for _ in 0..3 {
        harness.step();
        seen |= copied(&harness);
    }
    assert!(seen);
}

#[test]
fn 行を詰めて_1_行ずつ見て_開ける() {
    let rows: Vec<_> = (0..40).map(|n| message(&format!("m-{n}"))).collect();
    let mut harness = open("", API, &answer(rows, None));
    let pitch = |harness: &Harness<'_, App>| {
        let top = |id: &str| harness.get_by_label(id).rect().top();
        top("本文 m-1") - top("本文 m-0")
    };
    let wide = pitch(&harness);
    harness.get_by_label("詰める").click();
    harness.run();
    let dense = pitch(&harness);
    assert!(dense < wide / 2.0, "{wide} → {dense}");
    let saved = Effect::Save("lightboard-density", "dense".to_owned());
    assert!(harness.state_mut().take_effects().contains(&saved));

    // 詰めた行も、開くと、みな出る。
    assert_eq!(count(&harness, "herdr:rose"), 0);
    harness
        .get_all_by_label("全部を見る")
        .next()
        .unwrap()
        .click();
    harness.run();
    assert_eq!(count(&harness, "herdr:rose"), 1);
    harness.get_by_label("畳む").click();
    harness.run();
    assert_eq!(count(&harness, "herdr:rose"), 0);
}

#[test]
fn 覚えた密度で始める() {
    let mut app = App::new(Lang::Ja, "/messages", "");
    app.restore("lightboard-density", "dense");
    app.restore("lightboard-density", "知らない値");
    app.restore("unknown", "dense");
    answer_fetch(&mut app, API, json(&answer(vec![message("m-1")], None)));
    let harness = harness(app);
    assert_eq!(count(&harness, "herdr:rose"), 0);
    harness.get_by_label("本文 m-1");
}

/// 知らせを受けて読み直した頼みに、`answer` を渡す。
fn renew(harness: &mut Harness<'_, App>, answer: Messages) {
    harness
        .state_mut()
        .noticed(Notice::Event("message-record".to_owned(), String::new()));
    let asked = wait(harness);
    harness.state_mut().answered(asked.id, json(&answer));
    harness.step();
}

/// 次の読みを頼むまで進める（読み直しは、間を空けてする）。
fn wait(harness: &mut Harness<'_, App>) -> Fetch {
    for _ in 0..200 {
        harness.step();
        let mut asked = fetched(harness);
        if let Some(fetch) = asked.pop() {
            assert_eq!(asked, []);
            return fetch;
        }
    }
    panic!("読み直さない");
}

/// 頭に見えている行の、本文と高さ。
fn seen(harness: &Harness<'_, App>) -> (Option<String>, f32) {
    let rows = harness.query_all_by_label_contains("本文 m-");
    let shown = rows.filter(|row| row.rect().top() > 100.0);
    let first = shown.min_by(|a, b| a.rect().top().total_cmp(&b.rect().top()));
    first
        .map(|row| (row.accesskit_node().value(), row.rect().top()))
        .unwrap()
}

/// 下へ送って、頭の行の途中で止める。
fn down(harness: &mut Harness<'_, App>) {
    for _ in 0..3 {
        harness.key_press(Key::PageDown);
        harness.run();
    }
    harness.step();
}

fn rows(ids: std::ops::Range<usize>) -> Vec<Message> {
    ids.map(|n| message(&format!("m-{n}"))).collect()
}

#[test]
fn 新着は_先頭に居ればそのまま出し_送っていれば数だけを知らせる() {
    let mut harness = open("", API, &answer(rows(10..60), None));
    harness.state_mut().take_effects();
    renew(&mut harness, answer(rows(9..60), None));
    harness.get_by_label("本文 m-9");
    assert_eq!(harness.query_all_by_label_contains("新着").count(), 0);

    down(&mut harness);
    let before = seen(&harness);
    renew(&mut harness, answer(rows(7..60), None));
    assert_eq!(seen(&harness), before);
    // 同じ記録の知らせがまた来ても、数は増えない。
    renew(&mut harness, answer(rows(7..60), None));
    renew(&mut harness, answer(rows(6..60), None));
    harness.get_by_label("● 新着 3 件（上へ）").click();
    harness.run();
    harness.get_by_label("本文 m-6");
    assert_eq!(harness.query_all_by_label_contains("新着").count(), 0);
}

#[test]
fn 見ている行が絞りから外れても_先頭へ飛ばない() {
    let mut harness = open("", API, &answer(rows(0..60), None));
    harness.state_mut().take_effects();
    down(&mut harness);
    let (first, _) = seen(&harness);
    let gone: usize = first
        .unwrap()
        .trim_start_matches("本文 m-")
        .parse()
        .unwrap();
    // 頭に見えている行と、その前後が無くなった。残った行のうち、いちばん上に見えていた物は動かない。
    let next = format!("本文 m-{}", gone + 2);
    let before = harness.get_by_label(&next).rect().top();
    let left = rows(0..gone - 1).into_iter().chain(rows(gone + 2..60));
    renew(&mut harness, answer(left.collect(), None));
    assert_eq!(harness.get_by_label(&next).rect().top(), before);
}

#[test]
fn 間を読んでいない新着は_押すまで差し替えない() {
    let mut harness = open("", API, &answer(rows(300..360), Some("6d65")));
    harness.state_mut().take_effects();
    down(&mut harness);
    let before = seen(&harness);
    for _ in 0..2 {
        renew(&mut harness, answer(rows(0..50), Some("6e")));
        assert_eq!(seen(&harness), before);
    }
    harness.get_by_label("● 新着 50 件より多く（上へ）").click();
    harness.run();
    harness.get_by_label("本文 m-0");
    assert_eq!(harness.query_all_by_label_contains("新着").count(), 0);

    // 先頭に居れば、そのまま差し替える。
    renew(&mut harness, answer(rows(400..450), Some("6f")));
    harness.get_by_label("本文 m-400");
}

#[test]
fn 新着の印と_切れた時の字は_帯の高さを変えない() {
    for width in (600..1100).step_by(20) {
        let mut harness = open(
            "?to=tulip&key=T-7",
            "/api/messages?key=T-7&to=tulip",
            &answer(rows(10..60), None),
        );
        harness.set_size(egui::vec2(width as f32, 800.0));
        harness.run();
        harness.state_mut().take_effects();
        down(&mut harness);
        let before = seen(&harness);
        renew(&mut harness, answer(rows(9..60), None));
        harness.state_mut().noticed(Notice::Closed);
        harness.step();
        harness.get_by_label("● 新着 1 件（上へ）");
        assert_eq!(seen(&harness), before, "幅 {width}");
    }
}

#[test]
fn 続けて来た知らせは_1_度の読み直しにまとめる() {
    let one = answer(rows(0..1), None);
    let mut harness = open("", API, &one);
    harness.state_mut().take_effects();
    let notice = || Notice::Event("message-record".to_owned(), String::new());
    for _ in 0..5 {
        harness.state_mut().noticed(notice());
    }
    let asked = wait(&mut harness);
    // 読んでいる間に来た物は、読み終えて、間を空けてから、もう 1 度だけ。
    harness.state_mut().noticed(notice());
    harness.state_mut().noticed(notice());
    harness.step();
    assert_eq!(fetched(&mut harness), []);
    harness.state_mut().answered(asked.id, json(&one));
    harness.step();
    assert_eq!(fetched(&mut harness), [], "間を空ける");
    let asked = wait(&mut harness);
    harness.state_mut().answered(asked.id, json(&one));
    for _ in 0..200 {
        harness.step();
    }
    assert_eq!(fetched(&mut harness), []);
    // 知らない知らせでは、読み直さない。
    let mut harness = open("", API, &one);
    harness.state_mut().take_effects();
    harness
        .state_mut()
        .noticed(Notice::Event("page".to_owned(), String::new()));
    harness.step();
    assert_eq!(fetched(&mut harness), []);
}

#[test]
fn 知らせを聞くのは_新着を出す画面だけ_つながるたびに読み直す() {
    let one = answer(rows(0..1), None);
    let mut harness = open("", API, &one);
    assert!(harness.state().listening());
    harness.state_mut().take_effects();
    harness.state_mut().noticed(Notice::Opened);
    harness.step();
    assert_eq!(fetched(&mut harness).len(), 1);

    harness.state_mut().noticed(Notice::Closed);
    harness.run();
    harness.get_by_label("新着の知らせが切れています。つなぎ直しています");
    harness.state_mut().noticed(Notice::Opened);
    harness.run();
    assert_eq!(harness.query_all_by_label_contains("切れて").count(), 0);

    harness.state_mut().moved("/four-keys/", "");
    assert!(!harness.state().listening());
}

#[test]
fn 読み直す頭より古い行も_知らせの中身で状態が替わる() {
    let mut harness = open("", API, &answer(rows(0..1), None));
    let id = rows(0..1)[0].id.clone();
    let text = |state: &str| {
        let project = &rows(0..1)[0].project;
        format!(
            r#"{{"project":"{project}","id":"{id}","state":"{state}","updatedAt":"2099-01-01T00:00:00Z"}}"#
        )
    };
    let gone = |harness: &Harness<'_, App>| harness.query_all_by_label("期限切れ").count();
    let before = gone(&harness);
    // 読めない中身は、読み直しに任せる。
    for data in ["{}", &text("expired")] {
        assert_eq!(gone(&harness), before);
        let notice = Notice::Event("message-record".to_owned(), data.to_owned());
        harness.state_mut().noticed(notice);
        harness.step();
    }
    assert_eq!(gone(&harness), before + 1);
}

#[test]
fn 続きを読んでいる間に来た知らせも_届いた続きの行に写す() {
    // 足が見えているので、続きを読みに行っている。
    let mut harness = open("", API, &answer(rows(0..1), Some("n1")));
    let gone = |harness: &Harness<'_, App>| harness.query_all_by_label("期限切れ").count();
    let before = gone(&harness);
    let Message { project, id, .. } = &rows(1..2)[0];
    let data = format!(
        r#"{{"project":"{project}","id":"{id}","state":"expired","updatedAt":"2099-01-01T00:00:00Z"}}"#
    );
    let notice = Notice::Event("message-record".to_owned(), data);
    harness.state_mut().noticed(notice);
    harness.step();
    let more = json(&answer(rows(1..2), None));
    answer_fetch(harness.state_mut(), "/api/messages?at=n1", more);
    harness.step();
    assert_eq!(gone(&harness), before + 1);
}

#[test]
fn 行の頭には_url_でなく_短い名の_link_を出す() {
    let mut review = message("m-1");
    review.heading = "review".to_owned();
    let page = "http://shelf.example/p/T-7/review-3.html";
    review.text = format!("【review】{page} 判定: よい");
    let whole = review.text.clone();
    let mut harness = open("", API, &answer(vec![review], None));
    // 見出しも、課題の画面と同じ名で。
    harness.get_by_label("判定");
    harness.get_by_label("判定: よい");
    assert_eq!(count(&harness, &whole), 0);
    harness.get_by_label("review-3").click();
    harness.run();
    let opened = Effect::Open(page.to_owned());
    assert!(harness.state_mut().take_effects().contains(&opened));
    // 省いた字が在るので、短い本文でも開ける。
    harness.get_by_label("全部を見る").click();
    harness.run();
    harness.get_by_label(&whole);
    assert_eq!(count(&harness, "判定: よい"), 0);
}

#[test]
fn 写す釦と開く釦は_行の頭と同じ高さに置く() {
    let mut long = message("m-1");
    long.text = "x".repeat(300);
    let harness = open("", API, &answer(vec![long, message("m-2")], None));
    // みな見えている短い本文には、開く釦を出さない。
    let unfold = harness.get_by_label("全部を見る").rect().center();
    let head = harness.get_all_by_label("T-7.review").next().unwrap();
    let copy = harness.get_all_by_label("写す").next().unwrap();
    for (name, rect) in [("Key", head.rect()), ("写す", copy.rect())] {
        assert!((rect.center().y - unfold.y).abs() < 4.0, "{name}: {rect:?}");
    }
    assert!(copy.rect().right() > harness.ctx.content_rect().right() - 40.0);
}

#[test]
fn project_の候補は_共通の頭を省いて出す() {
    let mut one = answer(vec![message("m-1")], None);
    let count = |value: &str| Count {
        value: value.to_owned(),
        count: 3,
    };
    if let Some(Section::Ready(counts)) = &mut one.counts {
        counts.projects = vec![count("-srv-work-garden"), count("-srv-work-orchard")];
    }
    let mut harness = open("", API, &one);
    harness.get_by_label("garden 3");
    harness.get_by_label("orchard 3").click();
    assert_eq!(
        pushed(&mut harness).as_deref(),
        Some("/messages?project=-srv-work-orchard")
    );
}
