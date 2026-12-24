//! 使用量の画面（表まで）。
#![cfg(not(target_arch = "wasm32"))]

mod common;

use std::collections::HashMap;

use common::{NOW, answer_fetch, harness};
use egui::{Event, Key, Modifiers, OutputCommand, accesskit::Role};
use egui_kittest::{
    Harness,
    kittest::{NodeT as _, Queryable as _},
};
use lightboard_app::{App, Effect, Failure, Lang};
use lightboard_core::clock;
use lightboard_core::period::Window;
use lightboard_core::problem::Problem;
use lightboard_core::text::Text;
use lightboard_core::usage::labels::{Choice, Choices};
use lightboard_core::usage::summary::{
    Bucket, Clis, Row, Session, by_effort, by_hour, by_model, summarize,
};
use lightboard_core::usage::{Cut, Efforts, Tables, Usage};

/// 2026-11-23 09:00（日本の時刻）。
const NOON: i64 = 1_795_392_000_000;
const HOUR: i64 = 3_600_000;

fn session(id: &str, labels: &[(&str, &str)]) -> Session {
    Session {
        id: id.to_owned(),
        labels: labels
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect(),
        cli: None,
    }
}

/// `buckets` は（段・リクエストの数・額）。
fn row(
    session: &str,
    model: &str,
    agent: Option<&str>,
    peak: i64,
    buckets: &[(i32, i64, i64)],
) -> Row {
    Row {
        session_id: session.to_owned(),
        from_at: NOON,
        to_at: NOON + HOUR + 600_000,
        model: model.to_owned(),
        agent: agent.map(str::to_owned),
        effort: None,
        api_request_count: buckets.iter().map(|b| b.1).sum(),
        cost: buckets.iter().map(|b| b.2).sum(),
        total_input_tokens: 0,
        output_tokens: 0,
        peak_total_input_tokens: peak,
        buckets: buckets
            .iter()
            .map(|&(bucket, api_request_count, cost)| Bucket {
                bucket,
                api_request_count,
                cost,
            })
            .collect(),
        long: None,
        long_threshold: None,
    }
}

fn tables() -> Tables {
    let sessions = [
        session(
            "a",
            &[("tpm.role", "software-engineer"), ("tpm.subject", "t-1")],
        ),
        session("b", &[("tpm.role", "gardener"), ("tpm.subject", "t-1")]),
        session("c", &[]),
    ];
    let mut rows = [
        row(
            "a",
            "big",
            None,
            230_000,
            &[(4, 8, 8_000_000), (9, 2, 12_000_000)],
        ),
        row("a", "small", Some("Explore"), 9_000, &[(0, 5, 500_000)]),
        row("b", "big", None, 60_000, &[(2, 4, 1_500_000)]),
        row("c", "small", None, 10_000, &[(0, 1, 100_000)]),
    ];
    // 絞り込みの欄と凡例に無い数にする。
    rows[1].effort = Some("xhigh".to_owned());
    rows[1].total_input_tokens = 345_000;
    rows[1].output_tokens = 67_000;
    let efforts = HashMap::from([("a".to_owned(), "high".to_owned())]);
    Tables {
        summary: summarize(&rows, &sessions),
        matrix: by_model(&rows, &sessions, &efforts),
        efforts: by_effort(&rows),
        hours: by_hour(&rows),
    }
}

fn usage() -> Usage {
    Usage {
        window: Window {
            from: NOON,
            to: NOON + 3 * HOUR,
        },
        defaulted: false,
        as_of: NOON + 2 * HOUR + 5_000,
        read: 4,
        cut: None,
        tables: Some(tables()),
        efforts: Efforts::All,
        choices: Choices::default(),
        clis: Clis::default(),
    }
}

/// 使用量の画面を開き、`usage` を渡す。どの表も入る高さにする。
fn shown(lang: Lang, usage: &Usage) -> Harness<'static, App> {
    let mut app = App::new(lang, "/usage/", "");
    answer_fetch(
        &mut app,
        "/api/usage",
        Ok(serde_json::to_vec(usage).unwrap()),
    );
    let mut harness = harness(app);
    harness.set_size(egui::vec2(1600.0, 2400.0));
    harness.run();
    harness
}

fn count(harness: &Harness<'_, App>, label: &str) -> usize {
    harness.query_all_by_label(label).count()
}

/// 押した後の画面が写した字。
fn copied(harness: &mut Harness<'_, App>) -> Option<String> {
    (0..4).find_map(|_| {
        harness.step();
        harness
            .output()
            .platform_output
            .commands
            .iter()
            .find_map(|command| match command {
                OutputCommand::CopyText(text) => Some(text.clone()),
                _ => None,
            })
    })
}

#[test]
fn 全体の数と_集めた期間を出す() {
    assert_eq!(clock::local(NOON), "2026-11-23 09:00:00");
    let harness = shown(Lang::Ja, &usage());
    harness.get_by_label_contains("集めた期間: 2026-11-23 09:00:00 から 2026-11-23 12:00:00 まで");
    harness.get_by_label("表示した時刻: 2026-11-23 11:00:05（時刻は日本時間）");
    // 額 22.10 ドル ÷ 20 リクエスト。subagent は 5 リクエスト・0.50 ドル。
    // 全体の札と、行列の計の行。
    assert_eq!(count(&harness, "$1.105"), 2);
    harness.get_by_label("5（額 $0.50。全体の額の 2.3%）");
    assert_eq!(harness.state().status()["usage"], "ready");
}

#[test]
fn 期間を付けずに開いた時は_直近_7_日だと書く() {
    let harness = shown(
        Lang::Ja,
        &Usage {
            defaulted: true,
            ..usage()
        },
    );
    harness.get_by_label_contains("期間が無いので、直近 7 日を表示しています");
}

#[test]
fn model_と役割の行列は_額とリクエストの数と_effort_を出す() {
    let harness = shown(Lang::Ja, &usage());
    // 役割の行。みなが同じ effort なら名だけ。effort の分からないセッションは、effort を出さない。
    harness.get_by_label("high");
    // subagent の行。
    harness.get_by_label("subagent: Explore");
    // 升は額とリクエストの数。
    harness.get_by_label("10 リクエスト");
    harness.get_by_label("4 リクエスト");
    // 列の計と、全体に対する比（big は 21.50 ÷ 22.10）。
    assert_eq!(count(&harness, "$21.50"), 1);
    assert_eq!(count(&harness, "97.3%"), 1);
    // 1 リクエストあたり（big は 21.50 ÷ 14）。
    assert_eq!(count(&harness, "$1.536"), 1);
}

#[test]
fn 役割と_total_input_tokens_と課題の表を出す() {
    let harness = shown(Lang::Ja, &usage());
    for heading in [
        "全体",
        "model と役割ごと",
        "effort ごと",
        "役割ごと",
        "役割ごとの total input tokens（main）",
        "課題ごと",
    ] {
        harness.get_by_label(heading);
    }
    // 中央は段 4、上から 1 割は段 9 の、下の端。最大は、そのままの数を千で丸める。
    assert_eq!(count(&harness, "100k〜"), 1);
    assert_eq!(count(&harness, "225k〜"), 1);
    // 200k 以上は 2 リクエスト・12 ドル（main の 20% と 60%）。最大は、役割の表と課題の表に出る。
    assert_eq!(count(&harness, "20.0%"), 1);
    assert_eq!(count(&harness, "60.0%"), 1);
    assert_eq!(count(&harness, "230k"), 2);
    // 名の無い役割は、行列・役割の表 2 つに、課題は 1 つに出る。
    assert_eq!(count(&harness, "（無し）"), 4);
    assert_eq!(count(&harness, "t-1"), 1);
}

#[test]
fn 役割の名に重ねると_何をする物かを出す() {
    // 重ねる前から、説明は升の読み上げの名に在る。重ねると、吹き出しの分が 1 つ増える。
    let shown_about =
        |harness: &Harness<'_, App>, text: &str| harness.query_all_by_label_contains(text).count();
    let known = "課題 1 つを受け持ち";
    let unknown = "説明はまだありません";
    let mut harness = shown(Lang::Ja, &usage());
    let before = [known, unknown].map(|text| shown_about(&harness, text));
    for (name, more) in [("software-engineer", [1, 0]), ("gardener", [0, 1])] {
        harness.query_all_by_label(name).next().unwrap().hover();
        harness.run();
        let now = [known, unknown].map(|text| shown_about(&harness, text));
        assert_eq!(now, [before[0] + more[0], before[1] + more[1]], "{name}");
    }
}

#[test]
fn 全部を読めなかった時と_effort_を引けなかった時は_そう書く() {
    let cut = |cut| {
        shown(
            Lang::Ja,
            &Usage {
                cut: Some(cut),
                read: 50_000,
                ..usage()
            },
        )
    };
    cut(Cut::Rows).get_by_label_contains("記録が多すぎて、全部を読めませんでした（50,000 行まで");
    cut(Cut::Time).get_by_label_contains("時間内に、全部を読めませんでした（50,000 行まで");
    let efforts = |efforts| shown(Lang::Ja, &Usage { efforts, ..usage() });
    efforts(Efforts::Unread).get_by_label_contains("effort を引けませんでした");
    efforts(Efforts::Partial).get_by_label_contains("新しく登場した 1,000 セッションの分だけ");
}

#[test]
fn 記録が無い期間では_表を出さない() {
    let harness = shown(
        Lang::Ja,
        &Usage {
            tables: None,
            read: 0,
            ..usage()
        },
    );
    harness.get_by_label("この期間に、数の記録はありません。");
    assert_eq!(count(&harness, "課題ごと"), 0);
}

#[test]
fn 英語でも出す() {
    let harness = shown(Lang::En, &usage());
    harness.get_by_label("By model and role");
    harness.get_by_label("10 requests");
    harness.get_by_label("1 request");
    harness.get_by_label("high");
}

#[test]
fn 表を_tsv_で写せる() {
    let mut harness = shown(Lang::Ja, &usage());
    // 課題の表（いちばん下）。
    harness
        .query_all_by_label("TSV で写す")
        .last()
        .unwrap()
        .click();
    let text = copied(&mut harness).expect("写した");
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 3, "{text}");
    assert!(lines[0].starts_with("課題\tセッション\t"), "{text}");
    assert_eq!(lines[1], "t-1\t2\t19\t$22.00\t$1.158\t230k");
    assert_eq!(lines[2], "（無し）\t1\t1\t$0.10\t$0.100\t10k");
}

#[test]
fn 升を右クリックすると_その升を写せる() {
    let mut harness = shown(Lang::Ja, &usage());
    harness.get_by_label("$21.50").click_secondary();
    harness.run();
    harness.get_by_label("この升を写す").click();
    assert_eq!(copied(&mut harness).as_deref(), Some("$21.50"));
}

#[test]
fn url_の絞りを_そのまま_server_に渡す() {
    let search = "?label=tpm.role:gardener&from=2026-11-23T09:00";
    let mut app = App::new(Lang::Ja, "/usage/", search);
    let url = format!("/api/usage{search}");
    // server が断った訳は、その場に出す。
    let problem = Problem::new(Text::new("params-time").with("name", "from"));
    let body = serde_json::to_vec(&problem).unwrap();
    answer_fetch(&mut app, &url, Err(Failure::Answered { status: 400, body }));
    harness(app).get_by_label_contains("「期間（から）」の日時を読めません");
}

#[test]
fn 絞りを替えて読む間は_前の絞りの表を出さない() {
    let mut harness = shown(Lang::Ja, &usage());
    harness
        .state_mut()
        .moved("/usage/", "?from=2026-11-23T10:00");
    harness.run();
    assert_eq!(harness.state().status()["usage"], "loading");
    assert_eq!(count(&harness, "課題ごと"), 0);
    harness.get_by_label("読み込み中…");
    let asked = harness.state_mut().take_effects();
    assert!(
        asked
            .iter()
            .any(|e| matches!(e, Effect::Fetch(f) if f.url == "/api/usage?from=2026-11-23T10:00")),
        "{asked:?}"
    );
}

#[test]
fn 狭い幅では_表だけが横に送れて_画面ははみ出さない() {
    let mut harness = shown(Lang::Ja, &usage());
    harness.set_size(egui::vec2(375.0, 2400.0));
    harness.run();
    for heading in ["全体", "model と役割ごと", "課題ごと"] {
        let rect = harness.get_by_label(heading).rect();
        assert!(
            rect.min.x >= 0.0 && rect.max.x <= 375.0,
            "{heading}: {rect:?}"
        );
    }
    let note = harness.get_by_label_contains("集めた期間").rect();
    assert!(note.max.x <= 375.0, "{note:?}");
}

fn choice(value: &str, sessions: usize) -> Choice {
    Choice {
        value: value.to_owned(),
        name: value
            .split_once(':')
            .map_or(value, |(_, name)| name)
            .to_owned(),
        sessions: Some(sessions),
    }
}

/// 絞り込みの候補が在る答えで、`search` を開いた画面。
fn filtered(search: &str) -> Harness<'static, App> {
    let mut app = App::new(Lang::Ja, "/usage/", search);
    let url = format!("/api/usage{search}");
    let answer = serde_json::to_vec(&choosable()).unwrap();
    answer_fetch(&mut app, &url, Ok(answer));
    harness(app)
}

/// 絞り込みの候補が在る答え。
fn choosable() -> Usage {
    Usage {
        choices: Choices {
            roles: vec![
                choice("tpm.role:software-engineer", 12),
                choice("tpm.role:gardener", 3),
            ],
            subjects: vec![choice("tpm.subject:t-1", 5)],
            others: vec![choice("tpm.key:t-1", 5), choice("tpm.key:t-2", 1)],
        },
        ..usage()
    }
}

/// 履歴に積んだ URL（無ければ `None`）。
fn pushed(harness: &mut Harness<'_, App>) -> Option<String> {
    harness.run();
    harness
        .state_mut()
        .take_effects()
        .into_iter()
        .find_map(|effect| match effect {
            Effect::Push(url) => Some(url),
            _ => None,
        })
}

fn field(harness: &Harness<'_, App>, label: &str) -> Option<String> {
    harness
        .get_by_role_and_label(Role::TextInput, label)
        .accesskit_node()
        .value()
}

#[test]
fn 役割を選ぶと_すぐに絞る() {
    let mut harness = filtered("");
    harness
        .get_by_role_and_label(Role::ComboBox, "役割")
        .click();
    harness.run();
    harness.get_by_label("gardener（3 セッション）").click();
    assert_eq!(
        pushed(&mut harness).as_deref(),
        Some("/usage/?label=tpm.role:gardener")
    );
    // 読み直している間も、候補は残る。
    harness
        .get_by_role_and_label(Role::ComboBox, "役割")
        .click();
    harness.run();
    harness.get_by_label("software-engineer（12 セッション）");
    harness.get_by_label("すべて").click();
    assert_eq!(pushed(&mut harness).as_deref(), Some("/usage/"));
}

#[test]
fn effort_ごとの表は_トークンの和も出す() {
    let harness = shown(Lang::Ja, &usage());
    for text in ["xhigh", "345k", "67k"] {
        assert_eq!(count(&harness, text), 1, "{text}");
    }
    // effort の記録の無い行。
    assert!(count(&harness, "記録なし") >= 1);
}

#[test]
fn cli_を選ぶと_すぐに絞り_分からない行の数を書く() {
    let mut usage = usage();
    usage.clis = Clis {
        known: vec![choice("claude", 3), choice("codex", 2)],
        unknown: 4,
    };
    let mut harness = shown(Lang::Ja, &usage);
    harness.get_by_label("CLI の分からない行 4（「すべて」にだけ入っています）");
    harness.get_by_role_and_label(Role::ComboBox, "CLI").click();
    harness.run();
    harness.get_by_label_contains("codex（2").click();
    assert_eq!(pushed(&mut harness).as_deref(), Some("/usage/?cli=codex"));
    // 行に出てこない名でも、URL の絞りは欄に残る。
    let harness = filtered("?cli=other");
    let chosen = harness.get_by_role_and_label(Role::ComboBox, "CLI");
    assert_eq!(chosen.accesskit_node().value().as_deref(), Some("other"));
}

#[test]
fn url_の絞りを_欄に出す() {
    let harness = filtered(
        "?label=tpm.role:retired&label=tpm.key:t-9&from=2026-11-20T09:00&to=2026-11-23T00:00:00Z",
    );
    // 期間は日本の時刻の字にする。
    assert_eq!(
        field(&harness, "期間（から）").as_deref(),
        Some("2026-11-20 09:00")
    );
    assert_eq!(
        field(&harness, "期間（まで）").as_deref(),
        Some("2026-11-23 09:00")
    );
    // 候補に無い役割も、消えない。
    let role = harness.get_by_role_and_label(Role::ComboBox, "役割");
    assert_eq!(role.accesskit_node().value().as_deref(), Some("retired"));
    // ほかのラベルは、今の値と、空の欄。
    let others: Vec<_> = harness
        .query_all_by_role_and_label(Role::TextInput, "ほかのラベル")
        .map(|node| node.accesskit_node().value().unwrap_or_default())
        .collect();
    assert_eq!(others, ["tpm.key:t-9", ""]);
}

#[test]
fn 期間を打って_enter_で絞る() {
    let mut harness = filtered("?label=tpm.role:gardener");
    let from = harness.get_by_role_and_label(Role::TextInput, "期間（から）");
    from.focus();
    from.type_text("2026-11-22 13:00");
    harness.run();
    harness.key_press(Key::Enter);
    assert_eq!(
        pushed(&mut harness).as_deref(),
        Some("/usage/?label=tpm.role:gardener&from=2026-11-22T13:00")
    );
}

#[test]
fn 読めない日時も_打った字のまま_server_に聞く() {
    let mut harness = filtered("");
    let to = harness.get_by_role_and_label(Role::TextInput, "期間（まで）");
    to.focus();
    to.type_text("きのう");
    harness.run();
    harness.get_by_label("絞り込む").click();
    let url = pushed(&mut harness).unwrap();
    assert_eq!(url, "/usage/?to=%E3%81%8D%E3%81%AE%E3%81%86");
    // 打った字は、欄に残る。
    assert_eq!(field(&harness, "期間（まで）").as_deref(), Some("きのう"));
}

#[test]
fn すぐ選べる期間は_ほかの絞りを残す() {
    assert_eq!(clock::local(NOW), "2026-11-23 12:34:56");
    let mut harness = filtered("?label=tpm.key:t-1&from=2026-11-20T09:00");
    for (name, period) in [
        ("今日", "from=2026-11-23T00:00&to=2026-11-24T00:00"),
        ("昨日", "from=2026-11-22T00:00&to=2026-11-23T00:00"),
        (
            "直近 1 時間",
            "from=2026-11-23T11:34:57&to=2026-11-23T12:34:57",
        ),
    ] {
        harness.get_by_role_and_label(Role::Link, name).click();
        assert_eq!(
            pushed(&mut harness),
            Some(format!("/usage/?label=tpm.key:t-1&{period}")),
            "{name}"
        );
    }
    harness
        .get_by_role_and_label(Role::Link, "条件を消す")
        .click();
    assert_eq!(pushed(&mut harness).as_deref(), Some("/usage/"));
}

#[test]
fn ほかのラベルは_候補からも選べる() {
    let mut harness = filtered("");
    harness.get_by_label("ラベルの候補").click();
    harness.run();
    harness.get_by_label("tpm.key:t-2（1 セッション）").click();
    assert_eq!(
        pushed(&mut harness).as_deref(),
        Some("/usage/?label=tpm.key:t-2")
    );
}

#[test]
fn ほかのラベルを消し切っても_入力の先は次の欄に移らない() {
    let mut harness = filtered("?label=tpm.key:t-9&label=project:x");
    let edits = |harness: &Harness<'_, App>| -> Vec<String> {
        harness
            .query_all_by_role_and_label(Role::TextInput, "ほかのラベル")
            .map(|node| node.accesskit_node().value().unwrap_or_default())
            .collect()
    };
    harness
        .query_all_by_role_and_label(Role::TextInput, "ほかのラベル")
        .next()
        .unwrap()
        .focus();
    harness.run();
    harness.key_press_modifiers(Modifiers::COMMAND, Key::A);
    harness.key_press(Key::Backspace);
    harness.run();
    harness.event(Event::Text("tpm.key:t-8".to_owned()));
    harness.run();
    assert_eq!(edits(&harness), ["tpm.key:t-8", "project:x", ""]);
    // 空けた欄は、欄を離れると詰める。
    harness.key_press_modifiers(Modifiers::COMMAND, Key::A);
    harness.key_press(Key::Backspace);
    harness.run();
    assert_eq!(edits(&harness), ["", "project:x", ""]);
    harness.key_press(Key::Escape);
    harness.run();
    assert_eq!(edits(&harness), ["project:x", ""]);
}

#[test]
fn 候補を引けなかった答えでは_前の候補を残す() {
    let mut harness = filtered("");
    harness.state_mut().reload();
    let unread = Usage {
        efforts: Efforts::Unread,
        ..usage()
    };
    let unread = serde_json::to_vec(&unread).unwrap();
    answer_fetch(harness.state_mut(), "/api/usage", Ok(unread));
    harness.run();
    harness
        .get_by_role_and_label(Role::ComboBox, "役割")
        .click();
    harness.run();
    harness.get_by_label("gardener（3 セッション）");
}

#[test]
fn 候補が多ければ_名で絞ってから選べる() {
    let mut many = choosable();
    many.choices.subjects = (1..=30)
        .map(|n| choice(&format!("tpm.subject:T-{n}"), 1))
        .collect();
    let mut app = App::new(Lang::Ja, "/usage/", "");
    let many = serde_json::to_vec(&many).unwrap();
    answer_fetch(&mut app, "/api/usage", Ok(many));
    let mut harness = harness(app);
    // 少ない候補には、絞る欄を出さない。
    let combo = |harness: &mut Harness<'_, App>, name: &str| {
        harness.get_by_role_and_label(Role::ComboBox, name).click();
        harness.run();
    };
    combo(&mut harness, "役割");
    assert_eq!(count(&harness, "名で絞る"), 0);
    combo(&mut harness, "役割");
    combo(&mut harness, "課題");
    // 開くと、すぐ打てる。大文字と小文字は分けない。
    harness.event(Event::Text("t-27".to_owned()));
    harness.run();
    assert_eq!(count(&harness, "T-1（1 セッション）"), 0);
    harness.get_by_label("T-27（1 セッション）").click();
    assert_eq!(
        pushed(&mut harness).as_deref(),
        Some("/usage/?label=tpm.subject:T-27")
    );
    // 次に開く時は、みな出る。
    combo(&mut harness, "課題");
    harness.get_by_label("T-1（1 セッション）");
}

#[test]
fn 今の値をもう_1_度選ぶと_一覧を閉じるだけ() {
    let mut harness = filtered("");
    harness
        .get_by_role_and_label(Role::ComboBox, "役割")
        .click();
    harness.run();
    // 開く前から在る「すべて」は、欄の中の字。一覧の中の物は、押せる釦。
    let all = |harness: &Harness<'_, App>| {
        let all = harness.query_all_by_role_and_label(Role::Button, "すべて");
        all.count()
    };
    assert_eq!(all(&harness), 1);
    harness
        .get_by_role_and_label(Role::Button, "すべて")
        .click();
    assert_eq!(pushed(&mut harness), None);
    assert_eq!(all(&harness), 0);
}

#[test]
fn 日付は_暦からも選べる() {
    let mut harness = filtered("?from=2026-11-20T09:30");
    harness.get_by_label("期間（から）の日付を選ぶ").click();
    harness.run();
    harness.get_by_label("2026 年 11 月");
    harness.get_by_label("前の月").click();
    harness.run();
    harness.get_by_label("2026 年 10 月");
    harness.get_by_label("31").click();
    harness.run();
    // 時刻は残す。絞るのは、釦か Enter。
    assert_eq!(
        field(&harness, "期間（から）").as_deref(),
        Some("2026-10-31 09:30")
    );
    assert_eq!(pushed(&mut harness), None);
}

#[test]
fn 狭い幅では_絞り込みを畳んで_表の上に置く() {
    let mut harness = filtered("");
    harness.set_size(egui::vec2(375.0, 900.0));
    harness.run();
    assert_eq!(count(&harness, "絞り込む"), 0);
    harness.get_by_label("絞り込み").click();
    harness.run();
    harness.get_by_label("絞り込む");
}

#[test]
fn 額の図は_区切りごとの額を_重ねた所で読める() {
    let mut harness = shown(Lang::Ja, &usage());
    // 読み上げの名に、区切りの長さと、いちばん大きい額と時刻を入れる。
    let chart = "額の移り変わり（1 時間ごと）。いちばん大きいのは 11-23 10:00 からの $22.10";
    let rect = harness.get_by_label(chart).rect();
    // 期間 3 時間の、真ん中の 1 時間。
    harness.hover_at(rect.center());
    harness.run();
    harness.get_by_label("11-23 10:00 〜 11-23 11:00");
    harness.get_by_label("$22.10（20 リクエスト）");
    // 右の端は、行の無い 1 時間。
    harness.hover_at(rect.right_center() - egui::vec2(12.0, 0.0));
    harness.run();
    harness.get_by_label("$0.00（0 リクエスト）");
}

#[test]
fn 狭い幅では_全体の札は折り返し_図は幅に収まる() {
    let mut harness = shown(Lang::Ja, &usage());
    harness.set_size(egui::vec2(480.0, 3000.0));
    harness.run();
    for name in ["セッション", "subagent のリクエスト"] {
        for node in harness.query_all_by_label(name) {
            assert!(node.rect().right() <= 480.0, "{name}: {:?}", node.rect());
        }
    }
    // 同じ段の札は、頭が揃う。
    let top = |name| harness.get_all_by_label(name).next().unwrap().rect().top();
    assert_eq!(top("セッション"), top("API リクエスト"));
    let chart = harness.get_by_label_contains("いちばん大きいのは").rect();
    assert!(chart.right() <= 480.0, "{chart:?}");
}

/// 割増の板だけを持つ使用量（数はみな作り物）。
fn with_long(long: lightboard_core::usage::long::Long) -> Usage {
    let mut usage = usage();
    usage.tables.as_mut().unwrap().summary.long = long;
    usage
}

#[test]
fn 割増の板は_出せない余分を_ーで_分からない_model_を名で出し_段の注は段から数えた時だけ() {
    use lightboard_core::usage::long::{Long, Model};
    let model = |name: &str, terms: &str, extra: Option<i64>| Model {
        model: name.to_owned(),
        threshold: 272_000,
        terms: terms.to_owned(),
        requests: 40,
        over: 4,
        extra,
        ..Model::default()
    };
    let bands = "送り手が数えた欄の無い前の行は";
    let banded = Long {
        models: vec![
            model(
                "claude-haiku-5-5",
                "usage-long-terms-haiku",
                Some(3_000_000),
            ),
            model("gpt-6.3-astra", "usage-long-terms-astra", None),
        ],
        unknown: vec!["x-model".to_owned()],
        banded: true,
        ..Long::default()
    };
    let harness = shown(Lang::Ja, &with_long(banded));
    assert!(count(&harness, "$3.00") >= 1);
    // 「—」はほかの表にも在るので、板の無い見本との差で見る（Astra の余分の 1 つ）。
    let plain = shown(Lang::Ja, &with_long(Long::default()));
    assert_eq!(count(&harness, "—"), count(&plain, "—") + 1);
    assert_eq!(count(&harness, "記録なし"), 1, "effort の表の 1 つだけ");
    assert!(has_contains(
        &harness,
        "割増が分からない model（境の表に無い）: x-model"
    ));
    assert!(has_contains(&harness, bands));
    // 欄の在る行だけ: 余分が一部だけの印と、表に無い model の境の字。段の注は出さない。
    let mut partial = model("gpt-6.3-astra", "usage-long-terms-astra", Some(500_000));
    partial.extra_partial = true;
    let counted = Long {
        models: vec![partial, model("claude-new-6-0", "", Some(10_000))],
        ..Long::default()
    };
    let harness = shown(Lang::Ja, &with_long(counted));
    assert_eq!(count(&harness, "$0.50（出せた行の分だけ）"), 1);
    assert_eq!(count(&harness, "272k から（倍は分からない）"), 1);
    assert!(!has_contains(&harness, bands));
}

fn has_contains(harness: &Harness<'_, App>, text: &str) -> bool {
    harness.query_all_by_label_contains(text).count() > 0
}
