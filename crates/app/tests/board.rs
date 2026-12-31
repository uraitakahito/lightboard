//! 現況の画面: 置き方・新しいメッセージだけを飛ばす事・まわりの一覧と、押した先。data は作り物。
mod common;

use common::{NOW, answer_fetch};
use egui::accesskit::Role as Kind;
use egui::{Order, Rect, Vec2, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use lightboard_app::board::cards::FOLDED;
use lightboard_app::board::plan::{RISE, called, lift, plan};
use lightboard_app::mark;
use lightboard_app::network::stage::Role;
use lightboard_app::settings::{Repeat, SETTINGS};
use lightboard_app::sound::{Bell, REMEMBER, fresh};
use lightboard_app::{App, Effect, Lang, Notice};
use lightboard_core::board::{
    Board, Done, Flow, Hop, Member, Pace, Shelf, Task, Turn, Wait, WaitKind, Work, pace, still,
};
use lightboard_core::exchanges::Holder;
use lightboard_core::graph::ci::{Repo, Run, Source, State, build};
use lightboard_core::org::Tier;
use lightboard_core::pages::Page;
use lightboard_core::period::Window;
use lightboard_core::routes::{End, Read, Route, Step};
use lightboard_core::section::Section;
use lightboard_core::tasks::{Answerer, Status, Waiting};
use lightboard_core::text::Text;

const MINUTE: i64 = 60_000;
const BOARD: &str = "/api/board";

fn member(id: &str, role: &str, task: Option<&str>, lead: Option<&str>) -> Member {
    let address = match (role, task) {
        ("tpm", _) => "tpm".to_owned(),
        ("staff-engineer", Some(task)) => format!("{task}.staff"),
        (_, Some(task)) => task.to_owned(),
        _ => id.to_owned(),
    };
    Member {
        id: id.to_owned(),
        name: format!("{id}.1"),
        role: Some(role.to_owned()),
        project: Some("w-garden".to_owned()),
        task: task.map(str::to_owned),
        address: Some(address),
        org: None,
        lead: lead.map(str::to_owned),
        tier: None,
        model: Some("claude-opus-5-6".to_owned()),
        effort: Some("high".to_owned()),
        since: NOW - 90 * MINUTE,
        active: None,
        wait: None,
        still: None,
        pace: Pace::Quiet,
    }
}

fn hop(id: &str, heading: &str, [from, to]: [&str; 2], sent_at: i64) -> Hop {
    Hop {
        project: "w-garden".to_owned(),
        id: id.to_owned(),
        task: Some("APP-12".to_owned()),
        heading: heading.to_owned(),
        from: from.to_owned(),
        to: to.to_owned(),
        from_id: Some("swe".to_owned()),
        to_id: Some("tpm".to_owned()),
        head: format!("{id} の本文"),
        sent_at,
        waiting: false,
    }
}

fn page(name: &str, key: &str, title: &str) -> Page {
    let (kind, n) = name.split_once('-').unwrap();
    Page {
        path: format!("/w-garden/{key}/{name}.html"),
        project: "w-garden".to_owned(),
        key: key.to_owned(),
        kind: kind.to_owned(),
        n: n.to_owned(),
        title: title.to_owned(),
        role: "software-engineer".to_owned(),
        workspace: String::new(),
        created_at: NOW - 12 * MINUTE,
        sender: None,
        reply: None,
        verdict: None,
        targets: Vec::new(),
    }
}

fn board() -> Board {
    let waiting = Waiting {
        holder: Holder::Tpm,
        since: NOW - 5 * MINUTE,
        count: 1,
    };
    Board {
        now: NOW,
        members: Section::Ready(vec![
            member("tpm", "tpm", None, None),
            member("swe", "software-engineer", Some("APP-12"), Some("tpm")),
            member("staff", "staff-engineer", Some("APP-12"), Some("swe")),
            member("ops", "devops-engineer", None, Some("tpm")),
        ]),
        messages: Section::Ready(Flow {
            from: NOW - 7 * 24 * 60 * MINUTE,
            partial: false,
            recent: vec![hop("m-1", "ask-tpm", ["APP-12", "tpm"], NOW - 5 * MINUTE)],
            undelivered: vec![hop("m-0", "notify", ["tpm", "APP-9"], NOW - 700 * MINUTE)],
            cut: false,
            tasks: vec![Task {
                project: "w-garden".to_owned(),
                key: "APP-12".to_owned(),
                status: Status::Waiting(waiting),
                turns: vec![Turn {
                    id: "m-1".to_owned(),
                    heading: "ask-tpm".to_owned(),
                    answerer: Answerer::Tpm,
                    since: NOW - 5 * MINUTE,
                    from: "APP-12".to_owned(),
                    to: "tpm".to_owned(),
                    from_id: Some("swe".to_owned()),
                    to_id: Some("tpm".to_owned()),
                    to_project: None,
                }],
            }],
            routes: Vec::new(),
        }),
        pages: Section::Ready(Shelf {
            waiting: vec![page("confirm-2", "APP-12", "花壇の案を選ぶ")],
            reviews: Vec::new(),
            escalated: Vec::new(),
            recent: vec![page("plan-1", "APP-12", "花壇の計画")],
        }),
        ci: None,
        work: Section::Ready(Done {
            merged: 3,
            done: 2,
            reviews: 4,
            incidents: 1,
            cut: false,
            recent: vec![Work {
                id: "w-1".to_owned(),
                kind: "merged".to_owned(),
                key: "APP-12".to_owned(),
                by: None,
                at: NOW - 3 * MINUTE,
                verdict: None,
                target: Some("https://github.com/example/garden/pull/7".to_owned()),
                project: None,
            }],
            tally: Vec::new(),
        }),
    }
}

fn json(board: &Board) -> Result<Vec<u8>, lightboard_app::Failure> {
    Ok(serde_json::to_vec(board).unwrap())
}

/// 現況を開く。下の板は決めた高さなので、どの行も見える高さの窓で（見えない行は組まない）。
fn opened(board: &Board) -> Harness<'static, App> {
    opened_in(board, Lang::Ja, vec2(1280.0, 1400.0))
}

fn opened_in(board: &Board, lang: Lang, size: Vec2) -> Harness<'static, App> {
    let mut app = App::new(lang, "/board", "");
    app.calm(true);
    answer_fetch(&mut app, BOARD, json(board));
    common::sized(app, size)
}

fn has(harness: &Harness<'_, App>, label: &str) -> bool {
    harness.query_all_by_label_contains(label).count() > 0
}

/// 移る URL と、新しいタブで開く URL。
fn left(harness: &mut Harness<'_, App>) -> Vec<String> {
    let effects = harness.state_mut().take_effects().into_iter();
    let urls = effects.filter_map(|effect| match effect {
        Effect::Push(url) | Effect::Open(url) => Some(url),
        _ => None,
    });
    urls.collect()
}

/// 知らせを受け、読み直しに `board` を返す。
fn noticed(harness: &mut Harness<'_, App>, board: &Board) {
    let record = Notice::Event("message-record".to_owned(), "{}".to_owned());
    harness.state_mut().noticed(record);
    let time = harness.ctx.input(|input| input.time) + 3.0;
    harness.input_mut().time = Some(time);
    harness.run();
    answer_fetch(harness.state_mut(), BOARD, json(board));
    harness.run();
}

fn flown(harness: &Harness<'_, App>) -> String {
    harness.state().status()["flown"].clone()
}

#[test]
fn 置き方は_project_の輪の真ん中が_tpm_で_課題のメンバーは近くに集まる() {
    let mut members = board().members.ready().unwrap().clone();
    let mut other = member("tpm-2", "tpm", None, None);
    other.project = Some("w-pond".to_owned());
    members.push(other);
    let plan = plan(&members, &[]);
    assert_eq!(plan.hubs.len(), 2);
    let garden = &plan.hubs[0];
    assert_eq!(plan.spots[0], garden.at);
    let islands: Vec<(&str, &[usize])> = garden
        .islands
        .iter()
        .map(|island| (&*island.name, &*island.members))
        .collect();
    assert_eq!(islands, [("APP-12", &[1, 2][..]), ("ops", &[3][..])]);
    let far = |a: usize, b: usize| {
        let of = |i: usize| (plan.spots[a][i] - plan.spots[b][i]).powi(2);
        (of(0) + of(1) + of(2)).sqrt()
    };
    assert!(far(1, 2) < far(1, 0) && far(1, 2) < far(1, 3));
    // だれの置き場も重ならない。
    for a in 0..members.len() {
        for b in 0..a {
            assert!(far(a, b) > 30.0, "{a} {b}");
        }
    }
    // CEO は、2 つの輪の間の上。
    let [x, y, _] = plan.person;
    assert!(garden.at[0] < x && x < plan.hubs[1].at[0] && y > 100.0);
}

/// 組織の段の在る現況: w-garden（作り物の現況）と w-pond の TPM の上に、w-hq の Director。Auditor は CEO の横。
fn company() -> Board {
    let mut board = board();
    let Section::Ready(members) = &mut board.members else {
        unreachable!()
    };
    members[0].lead = Some("boss".to_owned());
    let mut pond = member("tpm-2", "tpm", None, Some("boss"));
    pond.project = Some("w-pond".to_owned());
    let mut boss = member("boss", "tpm", None, None);
    boss.project = Some("w-hq".to_owned());
    boss.tier = Some(Tier::Director);
    let mut shared = member("shared", "devops-engineer", None, Some("boss"));
    shared.project = Some("w-hq".to_owned());
    let mut audit = member("audit", "auditor", None, None);
    audit.tier = Some(Tier::BesideCeo);
    members.extend([pond, boss, shared, audit]);
    board
}

#[test]
fn 組織の段が在れば_director_の輪は_ほかの輪と_ceo_の間に上がり_auditor_は_ceo_の横() {
    let members = company().members.ready().unwrap().clone();
    let at = |id: &str| members.iter().position(|m| m.id == id).unwrap();
    let plan = plan(&members, &[]);
    let projects: Vec<(&str, bool)> = plan
        .hubs
        .iter()
        .map(|hub| (&*hub.project, hub.director))
        .collect();
    assert_eq!(
        projects,
        [("w-garden", false), ("w-hq", true), ("w-pond", false)]
    );
    let (garden, hq, pond) = (&plan.hubs[0], &plan.hubs[1], &plan.hubs[2]);
    // Director の輪は、ほかの輪より上で、CEO より下。横は CEO と同じ（ほかの輪の真ん中）。
    assert!(garden.at[1] < hq.at[1] && hq.at[1] < plan.person[1]);
    assert_eq!(garden.at[1], pond.at[1]);
    assert_eq!(hq.at[0], plan.person[0]);
    assert!(garden.at[0] < hq.at[0] && hq.at[0] < pond.at[0]);
    // Director の project のメンバーは、Director の輪の高さ。
    assert_eq!(plan.spots[at("shared")][1], hq.at[1]);
    // Auditor は輪に入らず、CEO と同じ高さの横。
    assert_eq!(plan.beside, [at("audit")]);
    let islands = plan.hubs.iter().flat_map(|hub| &hub.islands);
    assert!(
        islands
            .flat_map(|island| &island.members)
            .all(|n| *n != at("audit"))
    );
    let [x, y, _] = plan.spots[at("audit")];
    assert!(x > plan.person[0] && y == plan.person[1]);
}

#[test]
fn 組織の段が無ければ_輪はみな同じ高さで_ceo_の横に誰も居ない() {
    let mut members = board().members.ready().unwrap().clone();
    let mut audit = member("audit", "auditor", None, Some("tpm"));
    audit.address = Some("audit".to_owned());
    members.push(audit);
    let plan = plan(&members, &[]);
    assert!(
        plan.hubs
            .iter()
            .all(|hub| !hub.director && hub.at[1] == 0.0)
    );
    assert!(plan.beside.is_empty());
}

fn waiting(kind: WaitKind, text: Option<&str>, hand: bool) -> Option<Wait> {
    Some(Wait {
        kind,
        text: text.map(str::to_owned),
        hand,
        changed: NOW - MINUTE,
        skewed: false,
    })
}

#[test]
fn 答えを待つ者は待つ相手で浮く段と糸の色が決まり_手を動かす者と許し待ちは浮かない() {
    let lifted = |wait: Option<Wait>, pace: Pace| {
        let mut one = member("one", "software-engineer", Some("APP-12"), Some("tpm"));
        one.wait = wait;
        one.pace = pace;
        lift(&one, None)
    };
    let quiet = Pace::Quiet;
    assert_eq!(
        lifted(waiting(WaitKind::Review, None, false), quiet),
        Some((1, Role::StaffEngineer))
    );
    assert_eq!(
        lifted(waiting(WaitKind::Tpm, Some("次の依頼"), false), quiet),
        Some((2, Role::Tpm))
    );
    assert_eq!(
        lifted(waiting(WaitKind::Lead, None, false), quiet),
        Some((2, Role::TechLead))
    );
    assert_eq!(
        lifted(waiting(WaitKind::Pm, None, false), quiet),
        Some((3, Role::Human))
    );
    // CEO の手待ちは、種類に依らず CEO の段。
    assert_eq!(
        lifted(waiting(WaitKind::Tpm, None, true), quiet),
        Some((3, Role::Human))
    );
    // 止まっていても、種類のとおり浮く。
    assert_eq!(
        lifted(waiting(WaitKind::Review, None, false), Pace::Stuck),
        Some((1, Role::StaffEngineer))
    );
    // 浮かない: 手を動かしている・作業中・ほか・待ち無し・許し待ち。
    assert_eq!(
        lifted(waiting(WaitKind::Review, None, false), Pace::Busy),
        None
    );
    assert_eq!(
        lifted(waiting(WaitKind::Work, Some("実装"), false), quiet),
        None
    );
    assert_eq!(lifted(waiting(WaitKind::Other, None, false), quiet), None);
    assert_eq!(lifted(None, quiet), None);
    let permit = "割り当て待ち（順番待ち）: release build";
    assert_eq!(
        lifted(waiting(WaitKind::Tpm, Some(permit), false), quiet),
        None
    );
}

fn asked(answerer: Answerer, from_id: &str) -> Turn {
    Turn {
        id: format!("ask-{from_id}-{answerer:?}"),
        heading: "ask-ceo".to_owned(),
        answerer,
        since: NOW - MINUTE,
        from: from_id.to_owned(),
        to: "ceo".to_owned(),
        from_id: Some(from_id.to_owned()),
        to_id: None,
        to_project: None,
    }
}

#[test]
fn 返事の無い頼みを持つ者は_状態でなく頼みの答える者で浮き_手を動かしていても浮く() {
    let one = |wait: Option<Wait>, pace: Pace| {
        let mut one = member("one", "software-engineer", Some("APP-12"), Some("tpm"));
        one.wait = wait;
        one.pace = pace;
        one
    };
    let quiet = Pace::Quiet;
    // 状態は TPM 待ちでも、CEO への確認を持てば CEO の段（名札の「答えを待つ: CEO に確認」とそろう。confirm-8 の A）。
    let tpm_wait = one(waiting(WaitKind::Tpm, Some("次の依頼"), false), quiet);
    let ceo = asked(Answerer::Pm, "one");
    assert_eq!(lift(&tpm_wait, Some(&ceo)), Some((3, Role::Human)));
    assert_eq!(
        lift(&tpm_wait, Some(&asked(Answerer::Review, "one"))),
        Some((1, Role::StaffEngineer))
    );
    assert_eq!(
        lift(&tpm_wait, Some(&asked(Answerer::Director, "one"))),
        Some((2, Role::Director))
    );
    assert_eq!(
        lift(&tpm_wait, Some(&asked(Answerer::OtherTpm, "one"))),
        Some((2, Role::Tpm))
    );
    // 待ちの字が作業中でも、手を動かしていても、頼みが在れば浮く（名札の「答えを待つ」とそろう。t-nast confirm-12 の 2 の A）。
    let working = one(waiting(WaitKind::Work, Some("実装"), false), quiet);
    assert_eq!(lift(&working, Some(&ceo)), Some((3, Role::Human)));
    let busy = one(waiting(WaitKind::Tpm, None, false), Pace::Busy);
    assert_eq!(lift(&busy, Some(&ceo)), Some((3, Role::Human)));
    // 頼みの無い、手を動かしている者は、今のとおり浮かない。
    assert_eq!(lift(&busy, None), None);
    // 頼みの無い者は、今のとおり状態で。
    assert_eq!(lift(&tpm_wait, None), Some((2, Role::Tpm)));
}

#[test]
fn 頼みが_2_つの者は_名札と同じく最初の頼みの段で浮く() {
    let mut members = company().members.ready().unwrap().clone();
    let n = members.iter().position(|m| m.id == "swe").unwrap();
    members[n].wait = waiting(WaitKind::Tpm, None, false);
    members[n].pace = Pace::Quiet;
    let (review, ceo) = (asked(Answerer::Review, "swe"), asked(Answerer::Pm, "swe"));
    let garden = |plan: &lightboard_app::board::plan::Plan| plan.hubs[0].at[1];
    let first_review = plan(&members, &[&review, &ceo]);
    assert_eq!(first_review.spots[n][1], garden(&first_review) + RISE);
    let first_ceo = plan(&members, &[&ceo, &review]);
    assert_eq!(first_ceo.spots[n][1], garden(&first_ceo) + 3.0 * RISE);
    // 頼みの無い時は、状態（TPM 待ち）で 2 段。
    let none = plan(&members, &[]);
    assert_eq!(none.spots[n][1], garden(&none) + 2.0 * RISE);
}

#[test]
fn 浮くのは輪の島の者だけで_真ん中と_director_の輪の島は浮かず_3_段でも_director_の段より下() {
    let mut members = company().members.ready().unwrap().clone();
    let at = |members: &[Member], id: &str| members.iter().position(|m| m.id == id).unwrap();
    for id in ["tpm", "boss", "shared", "swe"] {
        let n = at(&members, id);
        members[n].wait = waiting(WaitKind::Pm, None, false);
        members[n].pace = Pace::Quiet;
    }
    let plan = plan(&members, &[]);
    let (garden, hq) = (&plan.hubs[0], &plan.hubs[1]);
    assert!(hq.director);
    let y = |id: &str| plan.spots[at(&members, id)][1];
    // 島の者は 3 段浮き、それでも Director の段より下。
    assert_eq!(y("swe"), garden.at[1] + 3.0 * RISE);
    assert!(garden.at[1] + 3.0 * RISE < hq.at[1]);
    // 輪の真ん中（TPM・Director）と、Director の輪の島は浮かない。
    assert_eq!(y("tpm"), garden.at[1]);
    assert_eq!(y("boss"), hq.at[1]);
    assert_eq!(y("shared"), hq.at[1]);
}

#[test]
fn 共通の_devops_の島の名は_devops_の_key_でなく_devops_と書く() {
    assert_eq!(called("devops"), "DevOps");
    assert_eq!(called("tpm"), "tpm");
    assert_eq!(called("t-nast"), "t-nast");
    let mut members = company().members.ready().unwrap().clone();
    let n = members.iter().position(|m| m.id == "shared").unwrap();
    members[n].address = Some("devops".to_owned());
    let plan = plan(&members, &[]);
    let names: Vec<&str> = plan.hubs[1]
        .islands
        .iter()
        .map(|island| &*island.name)
        .collect();
    assert_eq!(names, ["DevOps"]);
}

#[test]
fn 組織の段の札は_上が_ceo_director_の輪が_director_で_auditor_も名札を持つ() {
    let harness = opened_in(&company(), Lang::Ja, vec2(1440.0, 900.0));
    let tags = |label: &str| {
        harness
            .query_all_by_role_and_label(Kind::Link, label)
            .count()
    };
    assert_eq!(tags("CEO"), 1);
    assert_eq!(tags("Director"), 1);
    assert_eq!(tags("TPM"), 2);
    assert_eq!(tags("audit"), 1);
    assert_eq!(tags("Product Manager"), 0);
}

#[test]
fn director_への問いは_tpm_が待つ物の行で_director_と書く() {
    let mut board = company();
    let Section::Ready(flow) = &mut board.messages else {
        unreachable!()
    };
    let ask = |id: &str, to_id: &str, to_project: &str| Turn {
        id: id.to_owned(),
        heading: "ask-director".to_owned(),
        answerer: Answerer::OtherTpm,
        since: NOW - 4 * MINUTE,
        from: "tpm".to_owned(),
        to: "tpm".to_owned(),
        from_id: Some("tpm".to_owned()),
        to_id: Some(to_id.to_owned()),
        to_project: Some(to_project.to_owned()),
    };
    flow.tasks[0]
        .turns
        .extend([ask("q-1", "boss", "w-hq"), ask("q-2", "tpm-2", "w-pond")]);
    let harness = opened_in(&board, Lang::Ja, vec2(1440.0, 900.0));
    assert!(has(&harness, "→ Director"));
    // Director でない宛先は、今までどおり TPM と project の名。
    assert!(has(&harness, "→ TPM w-pond"));
}

#[test]
fn 待っている物と_流れと_片付いた物を出す() {
    let harness = opened(&board());
    for text in [
        "花壇の案を選ぶ",
        "m-0 の本文",
        "m-1 の本文",
        "plan-1 を置いた",
        "merge した PR 3・成果 2・判定 4・インシデント 1",
        "garden#7",
    ] {
        assert!(has(&harness, text), "{text}");
    }
}

#[test]
fn 流れは_ほかの_project_の_tpm_へ送った物を_記録の_project_の_tpm_から書く() {
    let mut board = board();
    let Section::Ready(flow) = &mut board.messages else {
        unreachable!()
    };
    let other = Hop {
        task: None,
        from_id: Some("tpm".to_owned()),
        to_id: None,
        ..hop("m-2", "notify-other-tpm", ["tpm", "tpm"], NOW - 2 * MINUTE)
    };
    flow.recent.insert(0, other);
    let harness = opened(&board);
    for text in [
        "w-garden の TPM → ほかの project の TPM",
        // 送り手 → 受け手の行の種類は、宛先の名を書かない（CEO の決め、t-nast confirm-9）。
        "知らせ",
        // ほかの見出しは、記録の名のまま。
        "APP-12 → tpm",
    ] {
        assert!(has(&harness, text), "{text}");
    }
    assert!(!has(&harness, "ほかの TPM への知らせ"));
}

/// `id` のメンバーに、待ちと、最後に道具を呼んだ時刻（今から何分前か）を付ける。
fn say(board: &mut Board, id: &str, wait: Option<(WaitKind, &str, i64)>, active: Option<i64>) {
    let Section::Ready(members) = &mut board.members else {
        unreachable!()
    };
    let member = members.iter_mut().find(|m| m.id == id).unwrap();
    member.active = active.map(|minutes| NOW - minutes * MINUTE);
    member.wait = wait.map(|(kind, text, minutes)| Wait {
        kind,
        text: (!text.is_empty()).then(|| text.to_owned()),
        hand: false,
        changed: NOW - minutes * MINUTE,
        skewed: false,
    });
    member.still = still(NOW, member.wait.as_ref(), member.active);
    member.pace = pace(NOW, member.wait.as_ref(), member.active);
}

#[test]
fn 許し待ちは_印と_頭を外した字を出す() {
    // CPU負荷が高い試しの割り当て待ち（roster の字の頭。t-9eh8）。判じるのは DevOps なので、CEO の手待ちの印は出さない。
    let mut board = board();
    say(
        &mut board,
        "swe",
        Some((
            WaitKind::Other,
            "割り当て待ち（順番待ち）: wasm の release build。2026-12-25T23:06:37Z の後に頼み直す。CEO の手: 要りません（判じるのは DevOps）",
            3,
        )),
        Some(3),
    );
    let harness = opened(&board);
    assert!(has(&harness, "割り当て待ち・順番待ち"));
    assert!(has(
        &harness,
        "wasm の release build。2026-12-25T23:06:37Z の後に頼み直す。"
    ));
    assert!(
        !has(&harness, "割り当て待ち（順番待ち）: "),
        "頭は印に替えて、字からは外す"
    );
    assert!(!has(&harness, "CEO の手待ち"));
}

#[test]
fn メンバーの待ちと_止まっている時間を出す() {
    let mut board = board();
    say(&mut board, "tpm", None, Some(3));
    say(
        &mut board,
        "swe",
        Some((WaitKind::Work, "作業中: 柵を塗る", 40)),
        Some(20),
    );
    say(&mut board, "staff", Some((WaitKind::Review, "", 5)), None);
    let harness = opened(&board);
    for text in [
        "作業中: 柵を塗る",
        "止まって 20 分",
        // 字の無い待ちは、種類の名。道具の呼びの記録が無ければ、この状態になってからの時間だと分かるように。
        "レビュー待ち",
        "この状態になって 5 分",
        // 待ちを言っていない。
        "止まって 3 分",
        "状態の記録が無い",
        // どちらの時刻も無い。
        "止まっている時間は分からない",
    ] {
        assert!(has(&harness, text), "{text}");
    }
    // 長く止まっている者が、上。
    let top = |text: &str| harness.get_by_label(text).rect().top();
    assert!(top("止まって 20 分") < top("止まって 3 分"));
}

#[test]
fn 名の同じメンバーは_project_の名で見分ける() {
    let mut board = board();
    let Section::Ready(members) = &mut board.members else {
        unreachable!()
    };
    let mut other = member("tpm-2", "tpm", None, None);
    other.project = Some("w-orchard".to_owned());
    members.push(other);
    // 図の輪の名は字の絵なので、読み上げの木に在るのは、一覧の物だけ。下の板は 5 人を出し切れないので、一覧を積む狭い窓で。
    let harness = opened_in(&board, Lang::Ja, vec2(900.0, 2400.0));
    let count = |text: &str| harness.query_all_by_label(text).count();
    assert_eq!((count("w-garden"), count("w-orchard")), (1, 1));
}

#[test]
fn 手を動かしている者と_product_manager_の手待ちを分ける() {
    let mut board = board();
    say(
        &mut board,
        "swe",
        Some((WaitKind::Work, "作業中: 種まき", 40)),
        Some(1),
    );
    say(
        &mut board,
        "ops",
        Some((WaitKind::Pm, "回答待ち(PM): 鍵を開ける", 8)),
        Some(9),
    );
    if let Section::Ready(members) = &mut board.members {
        let wait = members.iter_mut().find(|m| m.id == "ops").unwrap();
        wait.wait.as_mut().unwrap().hand = true;
    }
    let harness = opened(&board);
    assert!(has(&harness, "手を動かしている") && has(&harness, "CEO の手待ち"));
    let top = |text: &str| harness.get_by_label(text).rect().top();
    assert!(top("回答待ち(PM): 鍵を開ける") < top("作業中: 種まき"));
}

#[test]
fn tpm_と_director_の_ceo_の待ちは_組織の返事待ちの確認の数を添える() {
    // 組織（w-garden）: Director（boss）が確認を持ち、その部下の TPM（tpm）は 0。組織でない project（w-pond）の TPM は、
    // 板に Director が居て lead が付いても、自分の組織の確認を数える。org の無い行は数えない（t-baw9）。
    let mut board = company();
    let Section::Ready(members) = &mut board.members else {
        unreachable!()
    };
    for member in members.iter_mut() {
        member.org = match member.id.as_str() {
            "boss" | "tpm" => Some("w-garden".to_owned()),
            "tpm-2" => Some("w-pond".to_owned()),
            _ => None,
        };
    }
    let Section::Ready(shelf) = &mut board.pages else {
        unreachable!()
    };
    let mut pond = page("confirm-1", "POND-3", "池の案を選ぶ");
    pond.project = "w-pond".to_owned();
    pond.path = "/w-pond/POND-3/confirm-1.html".to_owned();
    shelf.waiting.push(pond);
    say(
        &mut board,
        "boss",
        Some((WaitKind::Pm, "回答待ち(CEO): 次の指示", 3)),
        None,
    );
    say(
        &mut board,
        "tpm",
        Some((WaitKind::Pm, "回答待ち(CEO): 指示", 3)),
        None,
    );
    say(
        &mut board,
        "tpm-2",
        Some((WaitKind::Pm, "回答待ち(CEO): 池の案", 3)),
        None,
    );
    say(
        &mut board,
        "ops",
        Some((WaitKind::Pm, "回答待ち(CEO): 鍵を開ける", 3)),
        None,
    );
    // 一覧は 8 人を積むので、どの行も見える狭く高い窓で。
    let harness = opened_in(&board, Lang::Ja, vec2(900.0, 2400.0));
    assert!(has(&harness, "確認 1 件・次の指示"));
    assert!(has(&harness, "確認 0 件・指示"));
    assert!(has(&harness, "確認 1 件・池の案"));
    // メンバーの行は今のまま。
    assert!(has(&harness, "回答待ち(CEO): 鍵を開ける"));
    // org の無い行（前の版のセッション）は数が分からないので、今の字のまま。
    let mut old = board.clone();
    if let Section::Ready(members) = &mut old.members {
        members.iter_mut().for_each(|member| member.org = None);
    }
    let harness = opened_in(&old, Lang::Ja, vec2(900.0, 2400.0));
    assert!(has(&harness, "回答待ち(CEO): 次の指示"));
    assert!(!has(&harness, "確認 0 件・次の指示"));
}

#[test]
fn 長い待ちの字でも_行と図の並びは崩れない() {
    let long = "作業中: ".to_owned() + &"とても長い段の名".repeat(30);
    let mut board = board();
    let highs = |board: &Board| {
        let harness = opened(board);
        ["swe", "ops"].map(|id| {
            let name = if id == "swe" { "APP-12" } else { "ops" };
            let rows = harness
                .query_all_by_label(name)
                .map(|node| node.rect().height());
            rows.fold(0.0, f32::max)
        })
    };
    let before = highs(&board);
    say(
        &mut board,
        "swe",
        Some((WaitKind::Work, &long, 40)),
        Some(20),
    );
    assert_eq!(highs(&board), before);
}

#[test]
fn ci_の記録が在っても_ci_の板は出さない() {
    // roster の t-kjxc: CEO が CI の板を要らないと決めた。CI の記録は GitHub の台座（図の中）だけが使う。
    let run = |run: i64, conclusion: &str, ago: i64| Run {
        repo: "example/garden".to_owned(),
        run,
        attempt: 1,
        workflow: ".github/workflows/test.yml".to_owned(),
        status: "completed".to_owned(),
        conclusion: Some(conclusion.to_owned()),
        url: format!("https://github.com/example/garden/actions/runs/{run}"),
        started: NOW - (ago + 2) * MINUTE,
        ended: Some(NOW - ago * MINUTE),
        jobs_known: true,
        seen: NOW,
        running: vec![(NOW - (ago + 2) * MINUTE, Some(NOW - ago * MINUTE))],
        ..Run::default()
    };
    let repo = |name: &str| Repo {
        name: name.to_owned(),
        until: Some(NOW),
        since: None,
        failures: 0,
    };
    let source = Source {
        state: State::Running,
        state_since: None,
        resumes: None,
        repos: vec![repo("example/garden"), repo("example/pond")],
        runs: vec![run(1, "failure", 30), run(2, "success", 3)],
        truncated: false,
    };
    let window = Window {
        from: NOW - 180 * MINUTE,
        to: NOW,
    };
    let mut board = board();
    board.ci = Some(Section::Ready(build(&source, window, NOW, [])));
    for size in [vec2(1440.0, 900.0), vec2(800.0, 1400.0)] {
        let harness = opened_in(&board, Lang::Ja, size);
        for text in [
            "CI（直近 3 時間）",
            "走っている 0・落ちた 1・みなで 2",
            "走っている 0・落ちた 1",
            "記録の在る repo: garden・pond",
        ] {
            assert!(!has(&harness, text), "{size:?}: {text}");
        }
        if size.x >= 1000.0 {
            assert_eq!(cards(&harness).len(), 4, "{size:?}");
        }
    }
}

#[test]
fn 飛ばすのは_前の答えに無かった_今のメッセージだけ() {
    let mut harness = opened(&board());
    // 開いた時に在った物は、飛ばさない。
    assert_eq!(flown(&harness), "0");
    let mut next = board();
    let Section::Ready(flow) = &mut next.messages else {
        unreachable!()
    };
    // 切れていた間に来た、古い物は、流れに出すだけ。
    let old = hop("m-2", "notify", ["tpm", "APP-12"], NOW - 2 * MINUTE);
    let new = hop("m-3", "done", ["APP-12", "tpm"], NOW - 1_000);
    flow.recent.splice(0..0, [new, old]);
    noticed(&mut harness, &next);
    assert_eq!(flown(&harness), "1");
    assert!(has(&harness, "m-2 の本文") && has(&harness, "m-3 の本文"));
    noticed(&mut harness, &next);
    assert_eq!(flown(&harness), "1");
}

#[test]
fn 行を押すと_その物へ移る() {
    let mut harness = opened(&board());
    for (label, url) in [
        (
            "m-1 の本文",
            "/messages/tasks/APP-12?project=w-garden&at=m-1",
        ),
        (
            "花壇の案を選ぶ",
            "/pages/?open=%2Fw-garden%2FAPP-12%2Fconfirm-2.html",
        ),
        ("garden#7", "https://github.com/example/garden/pull/7"),
    ] {
        harness.state_mut().moved("/board", "");
        answer_fetch(harness.state_mut(), BOARD, json(&board()));
        harness.run();
        harness.get_by_label(label).click();
        harness.run();
        assert_eq!(left(&mut harness), [url], "{label}");
    }
}

#[test]
fn 図の課題の名を押すと_その課題のやりとりへ移る() {
    let mut harness = opened(&board());
    left(&mut harness);
    harness.get_by_role_and_label(Kind::Link, "APP-12").click();
    harness.run();
    assert_eq!(
        left(&mut harness),
        ["/messages/tasks/APP-12?project=w-garden"]
    );
}

#[test]
fn 読めない上流が在っても_ほかの節は出す() {
    let mut board = board();
    let why = || Text::new("upstream-slow");
    board.members = Section::Failed(why());
    board.messages = Section::Failed(why());
    board.work = Section::Failed(why());
    let harness = opened(&board);
    assert!(has(&harness, "花壇の案を選ぶ"));
    assert!(has(&harness, "メッセージを読めません"));
    assert!(has(&harness, "メンバーを読めません"));
    // 数えられないのに「TPM の返事待ち 0」とは見せない（在る 0 は、読めたレビュー待ちの物）。
    assert_eq!(harness.query_all_by_label("0").count(), 1);
}

#[test]
fn 記録を読み切れていなければ_返事待ちが無いとは言わず_断りを出す() {
    let mut board = board();
    let zeros = |board: &Board| opened(board).query_all_by_label("0").count();
    let before = zeros(&board);
    // 待ちの在った課題が、読めた所に無い。
    if let Section::Ready(flow) = &mut board.messages {
        flow.partial = true;
        flow.from = NOW - 3 * 60 * MINUTE;
        flow.tasks.clear();
    }
    // 「TPM への依頼」「TPM からの依頼」「控え」は、0 と見せない（前の答えで 0 だった「TPM からの依頼」と「控え」の 0 も消える）。
    assert_eq!(zeros(&board), before - 2);
    assert!(has(&opened(&board), "より後だけを読みました"));
    if let Section::Ready(flow) = &mut board.messages {
        flow.partial = false;
    }
    // 読み切れていれば、どちらも 0。
    assert_eq!(zeros(&board), before + 1);
    assert!(!has(&opened(&board), "より後だけを読みました"));
}

#[test]
fn 開いた後にメンバーを読めなくなっても_前の図のまま出し_その間に来た物は_読めた時に飛ばす() {
    let mut harness = opened(&board());
    let mut next = board();
    let mut new = hop("m-3", "done", ["APP-12", "tpm"], NOW - 1_000);
    let Section::Ready(flow) = &mut next.messages else {
        unreachable!()
    };
    flow.recent.insert(0, new.clone());
    let back = next.clone();
    // server は、メンバーを読めない回は、送り手も受け手も結べず、課題の様子も出せない。
    (new.from_id, new.to_id) = (None, None);
    if let Section::Ready(flow) = &mut next.messages {
        flow.recent[0] = new;
        flow.tasks.clear();
    }
    next.members = Section::Failed(Text::new("upstream-slow"));
    noticed(&mut harness, &next);
    assert!(has(&harness, "メンバーを読めません"));
    assert!(has(&harness, "m-3 の本文"));
    // 図は、前のメンバーのまま。
    harness.get_by_role_and_label(Kind::Link, "APP-12");
    assert_eq!(flown(&harness), "0");
    noticed(&mut harness, &back);
    assert_eq!(flown(&harness), "1");
    noticed(&mut harness, &back);
    assert_eq!(flown(&harness), "1");
}

#[test]
fn 知らせが無くても_時々読み直す() {
    let mut harness = opened(&board());
    let mut later = |seconds: f64| {
        let time = harness.ctx.input(|input| input.time) + seconds;
        harness.input_mut().time = Some(time);
        harness.run();
        let effects = harness.state_mut().take_effects();
        let board = |effect: &&Effect| matches!(effect, Effect::Fetch(f) if f.url == BOARD);
        effects.iter().filter(board).count()
    };
    assert_eq!(later(10.0), 0);
    assert_eq!(later(10.0), 1);
}

/// CEO の返事待ちの確認のページを足した答え。
fn asking(board: &Board, name: &str) -> Board {
    let mut board = board.clone();
    let Section::Ready(shelf) = &mut board.pages else {
        unreachable!()
    };
    shelf.waiting.push(page(name, "APP-12", "ほかの案を選ぶ"));
    board
}

/// `id` のメンバーに、CEO の手の操作を待つ待ち（字は `text`）を付けた答え。
fn handing(board: &Board, id: &str, text: &str) -> Board {
    let mut board = board.clone();
    say(&mut board, id, Some((WaitKind::Pm, text, 1)), None);
    let Section::Ready(members) = &mut board.members else {
        unreachable!()
    };
    let member = members.iter_mut().find(|m| m.id == id).unwrap();
    member.wait.as_mut().unwrap().hand = true;
    board
}

#[test]
fn 鳴らすのは_読み直しで新しく増えた_pm_の返事待ちだけ() {
    let mut bell = Bell::default();
    // 開いて初めて読めた待ちは、覚えるだけ。
    assert_eq!(bell.heard(&board()), Vec::<String>::new());
    let asked = asking(&board(), "confirm-3");
    assert_eq!(bell.heard(&asked), ["page /w-garden/APP-12/confirm-3.html"]);
    // 同じ待ちは 2 度目から鳴らさない。消えて、また出ても。
    assert_eq!(bell.heard(&asked), Vec::<String>::new());
    assert_eq!(bell.heard(&board()), Vec::<String>::new());
    assert_eq!(bell.heard(&asked), Vec::<String>::new());
    // 手の操作の頼み。字を替えて頼み直したら、別の待ち。ただの CEO の答え待ちは数えない。
    let mut plain = asked.clone();
    say(
        &mut plain,
        "tpm",
        Some((WaitKind::Pm, "答えを待つ", 1)),
        None,
    );
    assert_eq!(bell.heard(&plain), Vec::<String>::new());
    let handed = handing(&asked, "tpm", "鍵を挿す");
    assert_eq!(bell.heard(&handed), ["hand tpm 鍵を挿す"]);
    assert_eq!(bell.heard(&handed), Vec::<String>::new());
    let again = handing(&asked, "tpm", "鍵を挿し直す");
    assert_eq!(bell.heard(&again), ["hand tpm 鍵を挿し直す"]);

    // 初めの読みで読めなかった節は、初めて読めた時に覚えるだけ（読めなかった間に在った物を、増えたと見ない）。
    let mut bell = Bell::default();
    let mut unread = board();
    unread.pages = Section::Failed(Text::new("upstream-unreachable"));
    unread.members = Section::Failed(Text::new("upstream-unreachable"));
    assert_eq!(bell.heard(&unread), Vec::<String>::new());
    assert_eq!(
        bell.heard(&handing(&asked, "tpm", "鍵を挿す")),
        Vec::<String>::new()
    );
    assert_eq!(
        bell.heard(&asking(&asked, "confirm-4")),
        ["page /w-garden/APP-12/confirm-4.html"]
    );
}

#[test]
fn ほかの_tab_が少し前に鳴らした待ちは_鳴らさない() {
    let names = |names: &[&str]| {
        names
            .iter()
            .map(|name| (*name).to_owned())
            .collect::<Vec<_>>()
    };
    let now = NOW;
    assert_eq!(
        fresh("", &names(&["a"]), now).as_deref(),
        Some(format!("{now} a").as_str())
    );
    let rung = format!("{} a", now - MINUTE);
    assert_eq!(fresh(&rung, &names(&["a"]), now), None);
    // 1 つでも鳴らしていない物が在れば、鳴らして、みな覚える。
    let next = fresh(&rung, &names(&["a", "b"]), now).unwrap();
    assert_eq!(next, format!("{} a\n{now} b", now - MINUTE));
    // 覚えるのは少しの間だけ。片付いた後に同じ字で頼み直した物は、また鳴る。古い物と読めない行は捨てる。
    let old = format!("{} a\n壊れた行\n{} c", now - REMEMBER, now - MINUTE);
    assert_eq!(
        fresh(&old, &names(&["a"]), now),
        Some(format!("{} c\n{now} a", now - MINUTE))
    );
}

/// 頼みのうち、鳴らす物の名。
fn rings(harness: &mut Harness<'_, App>) -> Vec<Vec<String>> {
    let effects = harness.state_mut().take_effects().into_iter();
    let rings = effects.filter_map(|effect| match effect {
        Effect::Ring(names, _) => Some(names),
        _ => None,
    });
    rings.collect()
}

#[test]
fn 現況は_返事待ちが増えた読み直しの後に_1_度だけ鳴らす() {
    let mut app = App::new(Lang::Ja, "/board", "");
    app.calm(true);
    app.audible(true);
    answer_fetch(&mut app, BOARD, json(&board()));
    let mut harness = common::harness(app);
    assert!(rings(&mut harness).is_empty(), "開いた時にもう在る待ち");
    let asked = asking(&board(), "confirm-3");
    noticed(&mut harness, &asked);
    assert_eq!(
        rings(&mut harness),
        [vec!["page /w-garden/APP-12/confirm-3.html".to_owned()]]
    );
    noticed(&mut harness, &asked);
    assert!(rings(&mut harness).is_empty(), "同じ待ち");
    // 鳴らせない間（開き直した後に、まだ押していない）と、切ってある間は、鳴らさない。
    harness.state_mut().audible(false);
    noticed(&mut harness, &asking(&asked, "confirm-4"));
    assert!(rings(&mut harness).is_empty());
    harness.state_mut().audible(true);
    harness.state_mut().restore("sound", "off");
    noticed(&mut harness, &asking(&asked, "confirm-5"));
    assert!(rings(&mut harness).is_empty());
    // 鳴らす回数は、設定に従う。
    harness.state_mut().restore("sound", "on");
    harness.state_mut().restore(SETTINGS, r#"{"repeat":2}"#);
    noticed(&mut harness, &asking(&asked, "confirm-6"));
    let effects = harness.state_mut().take_effects();
    let tones: Vec<_> = effects
        .iter()
        .filter_map(|effect| match effect {
            Effect::Ring(_, tone) => Some(tone.repeat),
            _ => None,
        })
        .collect();
    assert_eq!(tones, [Repeat::Twice]);
}

#[test]
fn 上の帯には音の印を出さず_現況は押すと鳴らせるようにする画面のまま() {
    let mut harness = opened(&board());
    // 印はどの画面の帯にも無い。
    assert_eq!(harness.query_all_by_label_contains("音、").count(), 0);
    // 押すと鳴らせるようにする（web の側が、画面のどこかを押した時に鳴らせるようにする）のは、現況と設定の音のまま。
    assert!(harness.state().wants_sound());
    assert_eq!(harness.state().status()["sound"], "locked");
    harness.state_mut().audible(true);
    harness.run();
    assert_eq!(harness.state().status()["sound"], "on");
    for path in ["/settings/sound", "/messages", "/settings/look"] {
        let other = common::harness(App::new(Lang::Ja, path, ""));
        assert_eq!(
            other.query_all_by_label_contains("音、オン・まだ").count(),
            0,
            "{path}"
        );
        assert_eq!(
            other.state().wants_sound(),
            path == "/settings/sound",
            "{path}"
        );
    }
    let english = common::harness(App::new(Lang::En, "/board", ""));
    assert_eq!(english.query_all_by_label_contains("Sound: ").count(), 0);
}
#[test]
fn 音を鳴らせる現況は_隠れたタブでも_時々読み直す() {
    let reads = |app: &mut App| {
        let effects = app.take_effects().into_iter();
        effects
            .filter(|e| matches!(e, Effect::Fetch(fetch) if fetch.url == BOARD))
            .count()
    };
    let mut app = App::new(Lang::Ja, "/board", "");
    app.take_effects();
    // 鳴らせない間（押されていない）は、読み直しても鳴らせないので、読まない。
    app.away(true, NOW);
    app.away(true, NOW + 60_000);
    assert_eq!(reads(&mut app), 0);
    app.audible(true);
    app.away(true, NOW + 120_000);
    assert_eq!(reads(&mut app), 1);
    app.restore("sound", "off");
    app.away(true, NOW + 180_000);
    assert_eq!(reads(&mut app), 0);
}

/// 図の上に浮かべた板と札の枠（egui の `Area`。上の帯と、ほかの重ねた物は真ん中の層に無い。右下の版の透かしは除く）。
fn cards(harness: &Harness<'_, App>) -> Vec<Rect> {
    harness.ctx.memory(|memory| {
        let layers = memory.layer_ids();
        // 描いた板と札だけ（板と札は別の Area なので、たたんだ板・開いた札の Area も memory に残る）。
        let shown = layers.filter(|layer| memory.areas().visible_last_frame(layer));
        let middle = shown.filter(|layer| layer.order == Order::Middle && layer.id != mark::id());
        middle
            .filter_map(|layer| memory.area_rect(layer.id))
            .collect()
    })
}

/// 覚えさせた見せ方。
fn saved(harness: &mut Harness<'_, App>) -> Vec<(&'static str, String)> {
    let effects = harness.state_mut().take_effects().into_iter();
    let saves = effects.filter_map(|effect| match effect {
        Effect::Save(name, value) => Some((name, value)),
        _ => None,
    });
    saves.collect()
}

/// メンバー `n` 人の現況（project 2 つ。待ちの字は長め）。
fn crowd(n: usize) -> Board {
    let mut board = board();
    let Section::Ready(members) = &mut board.members else {
        unreachable!()
    };
    for i in 0..n {
        let (task, project) = (format!("APP-{}", 100 + i), ["w-garden", "w-orchard"][i % 2]);
        let mut one = member(
            &format!("m-{i}"),
            "software-engineer",
            Some(&task),
            Some("tpm"),
        );
        one.project = Some(project.to_owned());
        let text = format!("Working: planting the long row number {i} of tulips along the fence");
        say_one(&mut one, Some((WaitKind::Work, &text, 3)), Some(1));
        members.push(one);
    }
    board
}

fn say_one(member: &mut Member, wait: Option<(WaitKind, &str, i64)>, active: Option<i64>) {
    member.wait = wait.map(|(kind, text, minutes)| Wait {
        kind,
        text: Some(text.to_owned()),
        hand: false,
        changed: NOW - minutes * MINUTE,
        skewed: false,
    });
    member.active = active.map(|minutes| NOW - minutes * MINUTE);
    member.still = still(NOW, member.wait.as_ref(), member.active);
    member.pace = pace(NOW, member.wait.as_ref(), member.active);
}

#[test]
fn 板は初め開いていて_たたむと札になり_たたみ方を覚えさせる() {
    let mut harness = opened(&board());
    saved(&mut harness);
    assert_eq!(cards(&harness).len(), 4);
    for name in [
        "人を待っている物",
        "今の流れ",
        "メンバー",
        "片付いた物（直近 24 時間）",
    ] {
        assert!(has(&harness, &format!("{name}をたたむ")), "{name}");
    }
    let open = cards(&harness);
    harness.get_by_label("メンバーをたたむ").click();
    harness.run();
    harness.run();
    assert_eq!(saved(&mut harness), [(FOLDED, "members".to_owned())]);
    assert!(has(&harness, "メンバーを開く") && !has(&harness, "メンバーをたたむ"));
    // 札は板より小さい（下の 2 枚のうち、左の 1 枚）。
    let folded = cards(&harness);
    let area = |rects: &[Rect]| rects.iter().map(|rect| rect.area()).sum::<f32>();
    assert!(area(&folded) < area(&open));
    harness.get_by_label("今の流れをたたむ").click();
    harness.run();
    assert_eq!(saved(&mut harness), [(FOLDED, "flow,members".to_owned())]);
    // 札を押すと開き、覚えさせる値からも外れる。
    harness.get_by_label("メンバーを開く").click();
    harness.run();
    assert_eq!(saved(&mut harness), [(FOLDED, "flow".to_owned())]);
    assert!(has(&harness, "メンバーをたたむ"));
}

#[test]
fn 下の板は_たたんで開くと_元の大きさに戻る() {
    // roster の t-w6aq（brief-7）: たたんで開いた板が、札の高さのまま低く置かれ、中身が切れていた。
    for name in ["メンバー", "片付いた物（直近 24 時間）"] {
        let mut harness = opened(&board());
        let below = |harness: &Harness<'_, App>| {
            let mut rects: Vec<Rect> = cards(harness)
                .into_iter()
                .filter(|rect| rect.top() > harness.ctx.content_rect().center().y)
                .collect();
            rects.sort_by(|a, b| a.left().total_cmp(&b.left()));
            rects
        };
        let open = below(&harness);
        assert_eq!(open.len(), 2, "{name}: {open:?}");
        harness.get_by_label(&format!("{name}をたたむ")).click();
        harness.run();
        harness.get_by_label(&format!("{name}を開く")).click();
        for _ in 0..4 {
            harness.run();
        }
        let again = below(&harness);
        assert_eq!(again.len(), 2, "{name}: {again:?}");
        for (before, after) in open.iter().zip(&again) {
            assert!(
                (before.top() - after.top()).abs() < 1.0
                    && (before.height() - after.height()).abs() < 1.0,
                "{name}: {before:?} → {after:?}"
            );
        }
    }
}

#[test]
fn 覚えたたたみ方から開いた下の板も_初めから開いた板と同じ大きさになる() {
    // review-6 の提案 1: 読み直した画面（たたんだまま開く）から、札を押して開く道。
    let below = |harness: &Harness<'_, App>| {
        let middle = harness.ctx.content_rect().center().y;
        let mut rects: Vec<Rect> = cards(harness)
            .into_iter()
            .filter(|rect| rect.top() > middle)
            .collect();
        rects.sort_by(|a, b| a.left().total_cmp(&b.left()));
        rects
    };
    let open = below(&opened(&board()));
    for (value, name) in [
        ("members", "メンバー"),
        ("done", "片付いた物（直近 24 時間）"),
    ] {
        let mut app = App::new(Lang::Ja, "/board", "");
        app.calm(true);
        app.restore(FOLDED, value);
        answer_fetch(&mut app, BOARD, json(&board()));
        let mut harness = common::sized(app, vec2(1280.0, 1400.0));
        harness.get_by_label(&format!("{name}を開く")).click();
        for _ in 0..4 {
            harness.run();
        }
        assert_eq!(below(&harness), open, "{value}");
    }
}

#[test]
fn 覚えたたたみ方で開き_壊れた値は_読めた名のほかを開いた形で出す() {
    for (value, folded, open) in [
        (
            "flow,members",
            &["今の流れ", "メンバー"][..],
            &["人を待っている物", "片付いた物（直近 24 時間）"][..],
        ),
        // 前の版が覚えた CI の板の名（checks）は、もう無い板なので捨てる（roster の t-kjxc）。
        (
            "checks,members",
            &["メンバー"][..],
            &["人を待っている物", "今の流れ", "片付いた物（直近 24 時間）"][..],
        ),
        // 空の名・知らない名・形の崩れた名は捨てる。
        (
            "flow,,???,members%",
            &["今の流れ"][..],
            &["メンバー", "人を待っている物"][..],
        ),
        (
            "{\"broken\": true}",
            &[][..],
            &["今の流れ", "メンバー", "片付いた物（直近 24 時間）"][..],
        ),
        ("", &[][..], &["今の流れ", "人を待っている物"][..]),
    ] {
        let mut app = App::new(Lang::Ja, "/board", "");
        app.calm(true);
        app.restore(FOLDED, value);
        answer_fetch(&mut app, BOARD, json(&board()));
        let harness = common::sized(app, vec2(1280.0, 1400.0));
        for name in folded {
            assert!(has(&harness, &format!("{name}を開く")), "{value}: {name}");
        }
        for name in open {
            assert!(has(&harness, &format!("{name}をたたむ")), "{value}: {name}");
        }
    }
}

#[test]
fn 板の中の字は_狭い窓でも人が多くても_板の左右の端から出ない() {
    for lang in [Lang::En, Lang::Ja] {
        for size in [
            vec2(1040.0, 700.0),
            vec2(1440.0, 900.0),
            vec2(1920.0, 1080.0),
        ] {
            let harness = opened_in(&crowd(40), lang, size);
            let cards = cards(&harness);
            assert_eq!(cards.len(), 4, "{lang:?} {size:?}");
            // 板は窓の内に在る（はみ出すと、中の字が窓の外で切れる）。
            let window = harness.ctx.content_rect();
            for card in &cards {
                assert!(
                    window.contains_rect(*card),
                    "{lang:?} {size:?}: 板 {card:?} が窓 {window:?} から出る"
                );
            }
            let mut seen = 0;
            for node in harness.query_all_by_role(Kind::Label) {
                let rect = node.rect();
                let Some(card) = cards.iter().find(|card| card.contains(rect.center())) else {
                    continue;
                };
                seen += 1;
                let inside = card.shrink(1.0);
                assert!(
                    inside.left() <= rect.left() && rect.right() <= inside.right(),
                    "{lang:?} {size:?}: 字 {rect:?} が板 {card:?} から出る"
                );
            }
            assert!(seen > 40, "{lang:?} {size:?}: 板の中の字が {seen}");
        }
    }
}

#[test]
fn 図の名札は板と重ならない() {
    for size in [vec2(1040.0, 700.0), vec2(1920.0, 1080.0)] {
        let harness = opened_in(&crowd(12), Lang::Ja, size);
        let cards = cards(&harness);
        let tags: Vec<_> = harness.query_all_by_role(Kind::Link).collect();
        let mut seen = 0;
        for tag in tags {
            let rect = tag.rect();
            // 板の中の行も link なので、板の中に在る物は除く（名札は図の上の物）。
            if cards.iter().any(|card| card.contains(rect.center())) {
                continue;
            }
            seen += 1;
            for card in &cards {
                assert!(
                    !card.intersects(rect),
                    "{size:?}: 名札 {rect:?} が板 {card:?} に重なる"
                );
            }
        }
        assert!(seen >= 3, "{size:?}: 図の名札が {seen}");
    }
}

/// 名札 `label` の真ん中。
fn tag_at(harness: &Harness<'_, App>, label: &str) -> egui::Pos2 {
    harness
        .get_by_role_and_label(Kind::Link, label)
        .rect()
        .center()
}

/// `from` から `by` だけ引く。
fn drag(harness: &mut Harness<'_, App>, from: egui::Pos2, by: Vec2) {
    let press = |pressed| egui::Event::PointerButton {
        pos: if pressed { from } else { from + by },
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    harness
        .input_mut()
        .events
        .push(egui::Event::PointerMoved(from));
    harness.run();
    harness.input_mut().events.push(press(true));
    harness.run();
    for n in 1..=4 {
        let at = from + by * (n as f32 / 4.0);
        harness
            .input_mut()
            .events
            .push(egui::Event::PointerMoved(at));
        harness.run();
    }
    harness.input_mut().events.push(press(false));
    harness.run();
}

#[test]
fn 板の外で引くと図が回り_板の上で引いても回らない() {
    let mut harness = opened_in(&board(), Lang::Ja, vec2(1440.0, 900.0));
    // 板の高さ（行の高さを計った後）と、それに合わせた目が落ち着くまで。
    harness.run();
    harness.run();
    let cards = cards(&harness);
    // 回る軸（CEO の近く）から離れた、課題の名札で見る。
    let before = tag_at(&harness, "APP-12");
    // 左の板の真ん中から引く: 図は動かない。
    drag(&mut harness, cards[0].center(), vec2(160.0, 0.0));
    let after = tag_at(&harness, "APP-12");
    assert!((after - before).length() < 1.0, "{before:?} → {after:?}");
    // 図の真ん中の、板の無い所から引く: 図が回る。
    let free = pos2(720.0, 600.0);
    assert!(!cards.iter().any(|card| card.contains(free)));
    drag(&mut harness, free, vec2(160.0, 0.0));
    let turned = tag_at(&harness, "APP-12");
    assert!((turned - before).length() > 10.0, "{before:?} → {turned:?}");
}

#[test]
fn 板をみなたたむと_図が大きくなる() {
    let mut harness = opened_in(&crowd(6), Lang::Ja, vec2(1440.0, 900.0));
    let spread = |harness: &Harness<'_, App>| {
        let person = tag_at(harness, "CEO");
        let links = harness.query_all_by_role_and_label(Kind::Link, "TPM");
        let far = links.map(|tpm| tpm.rect().center().distance(person));
        far.fold(0.0, f32::max)
    };
    let open = spread(&harness);
    for name in [
        "人を待っている物",
        "今の流れ",
        "メンバー",
        "片付いた物（直近 24 時間）",
    ] {
        harness.get_by_label(&format!("{name}をたたむ")).click();
        harness.run();
    }
    harness.run();
    let folded = spread(&harness);
    assert!(folded > open * 1.1, "{open} → {folded}");
}

#[test]
fn 広い窓で読み直しが失敗しても_訳と読み直すは図と板に覆われず_押せる() {
    let mut harness = opened_in(&board(), Lang::Ja, vec2(1440.0, 900.0));
    // 知らせで読み直し、それが届かない。前の答えは残る。
    let record = Notice::Event("message-record".to_owned(), "{}".to_owned());
    harness.state_mut().noticed(record);
    let time = harness.ctx.input(|input| input.time) + 3.0;
    harness.input_mut().time = Some(time);
    harness.run();
    answer_fetch(
        harness.state_mut(),
        BOARD,
        Err(lightboard_app::Failure::Unreachable),
    );
    harness.run();
    harness.run();
    let button = harness
        .get_by_role_and_label(Kind::Button, "読み直す")
        .rect();
    for card in cards(&harness) {
        assert!(
            !card.intersects(button),
            "釦 {button:?} が板 {card:?} に覆われる"
        );
    }
    // 前の答えは出したまま。
    assert!(has(&harness, "花壇の案を選ぶ"));
    harness
        .get_by_role_and_label(Kind::Button, "読み直す")
        .click();
    harness.run();
    let effects = harness.state_mut().take_effects();
    let fetched = effects
        .iter()
        .any(|effect| matches!(effect, Effect::Fetch(fetch) if fetch.url == BOARD));
    assert!(fetched, "読み直していない: {effects:?}");
}

#[test]
fn 左の板の見出しは_答える番と_tpm_が待つ物と_控えに分ける() {
    let mut board = board();
    // ops は仕事を終えて次の依頼を待つ（控え）。swe は TPM に問うている（控えではない）。
    say(
        &mut board,
        "ops",
        Some((WaitKind::Tpm, "回答待ち(TPM): 次の依頼", 4)),
        None,
    );
    say(
        &mut board,
        "swe",
        Some((WaitKind::Tpm, "回答待ち(TPM): 答え", 4)),
        None,
    );
    let harness = opened(&board);
    for name in [
        "CEO への確認",
        "レビュー依頼",
        "TPM への依頼",
        "TPM からの依頼",
        "控え（急がない）",
    ] {
        assert!(has(&harness, name), "{name}");
    }
    // 控えの行は ops だけ。TPM への依頼の行は、問うている課題。
    let below = |label: &str| harness.get_by_label(label).rect().top();
    let standby = below("控え（急がない）");
    assert!(
        harness
            .query_all_by_label("ops")
            .any(|node| node.rect().top() > standby)
    );
    assert!(
        !harness
            .query_all_by_label("APP-12")
            .any(|node| node.rect().top() > standby && node.rect().top() < standby + 40.0)
    );
    assert!(has(&harness, "TPM に相談"));
}

#[test]
fn ページの無い_pm_への問いも_pm_が答える番に数え_行を出す() {
    let mut board = board();
    let Section::Ready(flow) = &mut board.messages else {
        unreachable!()
    };
    flow.tasks.push(Task {
        project: "w-garden".to_owned(),
        key: "APP-40".to_owned(),
        status: Status::Idle,
        turns: vec![Turn {
            id: "q-40".to_owned(),
            heading: "ask-pm".to_owned(),
            answerer: Answerer::Pm,
            since: NOW - 9 * MINUTE,
            from: "APP-40".to_owned(),
            to: "tpm".to_owned(),
            from_id: None,
            to_id: None,
            to_project: None,
        }],
    });
    // APP-40 のメンバーが居ないと、現況の答えに課題が載らない作りだが、画面は載った物をそのまま描く。
    let harness = opened(&board);
    let head = harness.get_by_label("CEO への確認").rect();
    // 数はページ 1 と、ページの無い問い 1。
    let two = harness
        .query_all_by_label("2")
        .any(|n| (n.rect().center().y - head.center().y).abs() < 4.0);
    assert!(two, "CEO への確認の数が 2 でない");
    assert!(has(&harness, "APP-40"));
}

#[test]
fn github_へ飛ぶ行は_行き先を読み上げる() {
    let harness = opened(&board());
    let row = harness.get_by_role_and_label(Kind::Link, "GitHub で garden#7 を開く");
    assert!(row.rect().width() > 100.0);
}

/// 描いた形のうち、texture の在る物（GitHub の印。ほかの字の形は font の texture なので、大きさで分ける）の枠。
fn marks(harness: &Harness<'_, App>) -> Vec<Rect> {
    let shapes = harness.output().shapes.iter();
    let meshes = shapes.filter_map(|clipped| match &clipped.shape {
        egui::Shape::Mesh(mesh) if mesh.texture_id != egui::TextureId::default() => {
            Some(mesh.calc_bounds())
        }
        _ => None,
    });
    // 印は 12 点の四角。
    let square =
        |rect: &Rect| (rect.width() - 12.0).abs() < 0.5 && (rect.height() - 12.0).abs() < 0.5;
    meshes.filter(square).collect()
}

#[test]
fn github_の印は_github_へ飛ぶ行にだけ描き_keyboard_で選んだ行は指の下と同じ地() {
    let mut harness = opened(&board());
    harness.run();
    let marks = marks(&harness);
    // 見本で GitHub へ飛ぶ行は、片付いた物の merge の 1 行だけ。
    assert_eq!(marks.len(), 1, "{marks:?}");
    let row = harness
        .get_by_role_and_label(Kind::Link, "GitHub で garden#7 を開く")
        .rect();
    assert!(row.expand(2.0).contains_rect(marks[0]), "{row:?} {marks:?}");
    // ページの行（花壇の案を選ぶ）には描かない。
    let page = harness.get_by_label("花壇の案を選ぶ").rect();
    assert!(
        marks
            .iter()
            .all(|mark| (mark.center().y - page.center().y).abs() > 8.0)
    );
    // keyboard で行を選ぶと、指の下の行と同じ地（card の色）を敷く。
    let card = |harness: &Harness<'_, App>| {
        let mut shapes = harness.output().shapes.iter();
        shapes.any(|clipped| match &clipped.shape {
            egui::Shape::Rect(rect) => {
                rect.fill == egui::Color32::from_rgb(28, 33, 44)
                    && rect.rect.expand(1.0).contains_rect(row.shrink(4.0))
            }
            _ => false,
        })
    };
    assert!(!card(&harness));
    harness
        .get_by_role_and_label(Kind::Link, "GitHub で garden#7 を開く")
        .focus();
    harness.run();
    harness.run();
    assert!(card(&harness));
}

#[test]
fn 図の下に見方の行を描かない() {
    // CEO の言葉で消した（roster の t-w6aq）。印の意味は docs の「画面」に書く。
    for (lang, words) in [
        (Lang::Ja, ["飛ぶ光", "緑の輪"]),
        (Lang::En, ["Flying lights", "Green ring"]),
    ] {
        let harness = opened_in(&crowd(20), lang, vec2(1400.0, 900.0));
        let shown = harness
            .output()
            .shapes
            .iter()
            .any(|clipped| match &clipped.shape {
                egui::Shape::Text(shape) => {
                    words.iter().any(|word| shape.galley.text().contains(word))
                }
                _ => false,
            });
        assert!(!shown, "{lang:?}: 見方の行が描かれている");
        // 名札は描いている（図そのものは描けている）。
        assert!(harness.query_all_by_role(Kind::Link).count() > 5);
    }
}

#[test]
fn ほかの_tab_でたたみ方を消した後に_この_tab_でたたんでも_消した値は戻らない() {
    let mut harness = opened(&board());
    harness.state_mut().restore(FOLDED, "flow");
    harness.run();
    saved(&mut harness);
    // ほかの tab が消した（設定の「戻す」「みな開く」「みな消す」）。
    harness.state_mut().forget(FOLDED);
    harness.run();
    assert!(has(&harness, "今の流れをたたむ"));
    harness.get_by_label("メンバーをたたむ").click();
    harness.run();
    assert_eq!(saved(&mut harness), [(FOLDED, "members".to_owned())]);
}

#[test]
fn stopwatch_view_の_link_は設定に在る時だけ出し_狭い帯でも歯車を押し出さない() {
    use egui::accesskit::Role;
    // 設定に無ければ出さない。
    let harness = opened(&board());
    assert!(!has(&harness, "stopwatch-view"));
    for (lang, gear) in [(Lang::Ja, "設定"), (Lang::En, "Settings")] {
        for width in [1280.0, 375.0] {
            let mut app = App::new(lang, "/board", "");
            app.calm(true);
            common::answer_fetch_with(
                &mut app,
                BOARD,
                json(&board()),
                common::LINKS_WITH_STOPWATCH,
            );
            let mut harness = common::sized(app, vec2(width, 900.0));
            harness.run();
            let link = harness.get_by_role_and_label(Role::Link, "stopwatch-view ↗");
            let rects = [link.rect(), harness.get_by_label(gear).rect()];
            for rect in rects {
                assert!(
                    rect.max.x <= width && rect.height() < 30.0,
                    "{width} {rect:?}"
                );
            }
            link.click();
            harness.run();
            assert_eq!(left(&mut harness), ["http://127.0.0.1:9020/"]);
        }
    }
}

#[test]
fn four_keys_view_の_link_は設定に在る時だけ_stopwatch_view_の後に出し_狭い帯でも歯車を押し出さない()
 {
    use egui::accesskit::Role;
    // 設定に無ければ出さない。
    let harness = opened(&board());
    assert!(!has(&harness, "four-keys-view"));
    for (lang, gear) in [(Lang::Ja, "設定"), (Lang::En, "Settings")] {
        for width in [1280.0, 375.0] {
            let mut app = App::new(lang, "/board", "");
            app.calm(true);
            common::answer_fetch_with(&mut app, BOARD, json(&board()), common::LINKS_WITH_VIEWS);
            let mut harness = common::sized(app, vec2(width, 900.0));
            harness.run();
            let stopwatch = harness
                .get_by_role_and_label(Role::Link, "stopwatch-view ↗")
                .rect();
            let link = harness.get_by_role_and_label(Role::Link, "four-keys-view ↗");
            let rects = [stopwatch, link.rect(), harness.get_by_label(gear).rect()];
            for rect in rects {
                assert!(
                    rect.max.x <= width && rect.height() < 30.0,
                    "{width} {rect:?}"
                );
            }
            // 並びは stopwatch-view の後（同じ行の右か、入らなければ項目ごと次の行）。
            assert!(
                stopwatch.max.x <= link.rect().min.x || stopwatch.max.y <= link.rect().min.y,
                "{width} {stopwatch:?} {:?}",
                link.rect()
            );
            link.click();
            harness.run();
            assert_eq!(left(&mut harness), ["http://127.0.0.1:9021/"]);
        }
    }
}

#[test]
fn token_usage_view_の_link_は設定に在る時だけ_four_keys_view_の後に使用量の名で出し_狭い帯でも歯車を押し出さない()
 {
    use egui::accesskit::Role;
    // 設定に無ければ出さない。
    let harness = opened(&board());
    assert!(!has(&harness, "使用量 ↗"));
    for (lang, label, gear) in [
        (Lang::Ja, "使用量 ↗", "設定"),
        (Lang::En, "Usage ↗", "Settings"),
    ] {
        for width in [1280.0, 375.0] {
            let mut app = App::new(lang, "/board", "");
            app.calm(true);
            common::answer_fetch_with(&mut app, BOARD, json(&board()), common::LINKS_WITH_VIEWS);
            let mut harness = common::sized(app, vec2(width, 900.0));
            harness.run();
            let four_keys = harness
                .get_by_role_and_label(Role::Link, "four-keys-view ↗")
                .rect();
            let link = harness.get_by_role_and_label(Role::Link, label);
            let rects = [four_keys, link.rect(), harness.get_by_label(gear).rect()];
            for rect in rects {
                assert!(
                    rect.max.x <= width && rect.height() < 30.0,
                    "{width} {rect:?}"
                );
            }
            // 並びは four-keys-view の後（同じ行の右か、入らなければ項目ごと次の行）。
            assert!(
                four_keys.max.x <= link.rect().min.x || four_keys.max.y <= link.rect().min.y,
                "{width} {four_keys:?} {:?}",
                link.rect()
            );
            link.click();
            harness.run();
            assert_eq!(left(&mut harness), ["http://127.0.0.1:9022/"]);
        }
    }
}

#[test]
fn local_issues_view_の_link_は設定に在る時だけ_token_usage_view_の後に課題の結びの名で出し_狭い帯でも歯車を押し出さない()
 {
    use egui::accesskit::Role;
    // 設定に無ければ出さない。
    let harness = opened(&board());
    assert!(!has(&harness, "課題の結び ↗"));
    for (lang, usage, label, gear) in [
        (Lang::Ja, "使用量 ↗", "課題の結び ↗", "設定"),
        (Lang::En, "Usage ↗", "Issue links ↗", "Settings"),
    ] {
        for width in [1280.0, 375.0] {
            let mut app = App::new(lang, "/board", "");
            app.calm(true);
            common::answer_fetch_with(&mut app, BOARD, json(&board()), common::LINKS_WITH_VIEWS);
            let mut harness = common::sized(app, vec2(width, 900.0));
            harness.run();
            let usage = harness.get_by_role_and_label(Role::Link, usage).rect();
            let link = harness.get_by_role_and_label(Role::Link, label);
            let rects = [usage, link.rect(), harness.get_by_label(gear).rect()];
            for rect in rects {
                assert!(
                    rect.max.x <= width && rect.height() < 30.0,
                    "{width} {rect:?}"
                );
            }
            // 並びは token-usage-view の後（同じ行の右か、入らなければ項目ごと次の行）。
            assert!(
                usage.max.x <= link.rect().min.x || usage.max.y <= link.rect().min.y,
                "{width} {usage:?} {:?}",
                link.rect()
            );
            link.click();
            harness.run();
            assert_eq!(left(&mut harness), ["http://127.0.0.1:9023/"]);
        }
    }
}

#[test]
fn machine_metrics_view_の_link_は設定に在る時だけ_local_issues_view_の後に名のまま出し_狭い帯でも歯車を押し出さない()
 {
    use egui::accesskit::Role;
    // 設定に無ければ出さない。
    let harness = opened(&board());
    assert!(!has(&harness, "machine-metrics-view"));
    for (lang, issues, gear) in [
        (Lang::Ja, "課題の結び ↗", "設定"),
        (Lang::En, "Issue links ↗", "Settings"),
    ] {
        for width in [1280.0, 375.0] {
            let mut app = App::new(lang, "/board", "");
            app.calm(true);
            common::answer_fetch_with(&mut app, BOARD, json(&board()), common::LINKS_WITH_VIEWS);
            let mut harness = common::sized(app, vec2(width, 900.0));
            harness.run();
            let issues = harness.get_by_role_and_label(Role::Link, issues).rect();
            let link = harness.get_by_role_and_label(Role::Link, "machine-metrics-view ↗");
            let rects = [issues, link.rect(), harness.get_by_label(gear).rect()];
            for rect in rects {
                assert!(
                    rect.max.x <= width && rect.height() < 30.0,
                    "{width} {rect:?}"
                );
            }
            // 並びは local-issues-view の後（同じ行の右か、入らなければ項目ごと次の行）。
            assert!(
                issues.max.x <= link.rect().min.x || issues.max.y <= link.rect().min.y,
                "{width} {issues:?} {:?}",
                link.rect()
            );
            link.click();
            harness.run();
            assert_eq!(left(&mut harness), ["http://127.0.0.1:9024/"]);
        }
    }
}

/// 道 `id`: swe → tpm の 1 段（`age` は分）。
fn walked(id: &str, age: i64, old: bool) -> Route {
    let end = |id: &str, name: &str| End {
        name: name.to_owned(),
        project: "w-garden".to_owned(),
        pm: false,
        id: Some(id.to_owned()),
    };
    Route {
        id: id.to_owned(),
        project: "w-garden".to_owned(),
        key: Some(format!("APP-{id}")),
        steps: vec![Step {
            id: format!("{id}-0"),
            heading: "ask-tpm".to_owned(),
            from: end("swe", "APP-12"),
            to: end("tpm", "tpm"),
            at: NOW - age * MINUTE,
            held: None,
            estimated: false,
            dotted: false,
        }],
        holder: Some(end("tpm", "tpm")),
        last: NOW - age * MINUTE,
        old,
    }
}

fn with_routes(routes: Vec<Route>) -> Board {
    let mut board = board();
    if let Section::Ready(flow) = &mut board.messages {
        flow.routes = routes;
    }
    board
}

fn picked(harness: &Harness<'_, App>, label: &str) -> bool {
    let row = harness.get_by_label_contains(label);
    // egui は、選んだ印を toggled で渡す。
    row.accesskit_node().toggled() == Some(egui::accesskit::Toggled::True)
}

#[test]
fn 通った道は_今の流れに新しい_10_本まで並び_ほかは数だけ_押すと選び_esc_で外す() {
    let routes: Vec<Route> = (1..=12).map(|n| walked(&n.to_string(), n, false)).collect();
    let mut harness = opened(&with_routes(routes));
    assert!(has(&harness, "通った道"));
    assert!(has(&harness, "APP-10 1 段"));
    assert!(!has(&harness, "APP-11 1 段"));
    assert!(has(&harness, "ほか 2 本"));
    harness.get_by_label_contains("APP-3 1 段").click();
    harness.run();
    assert!(picked(&harness, "APP-3 1 段"));
    assert!(!picked(&harness, "APP-4 1 段"));
    harness.key_press(egui::Key::Escape);
    harness.run();
    assert!(!picked(&harness, "APP-3 1 段"));
    // 選んでも、どこへも移らない。
    assert!(left(&mut harness).is_empty());
}

#[test]
fn 古い道を選ぶと_道_1_つを取り寄せ_取り寄せられなければ訳を出す() {
    let mut harness = opened(&with_routes(vec![walked("1", 5, true)]));
    harness.get_by_label_contains("APP-1 1 段").click();
    harness.run();
    let refused: Section<Read> = Section::Failed(Text::new("board-routes-unreadable"));
    answer_fetch(
        harness.state_mut(),
        "/api/board/routes/1",
        Ok(serde_json::to_vec(&refused).unwrap()),
    );
    harness.run();
    assert!(has(&harness, "一覧で読めた所だけを描いています"));
}

#[test]
fn director_が居れば_左の板に_director_が答える番を出し_居なければ出さない() {
    let harness = opened(&company());
    assert!(has(&harness, "Director への依頼"));
    let harness = opened(&board());
    assert!(!has(&harness, "Director への依頼"));
    assert!(has(&harness, "TPM への依頼"));
}

#[test]
fn roster_の役_director_の者は_輪の真ん中に置き_その輪を上げる() {
    let mut members = company().members.ready().unwrap().clone();
    // 前の版の印（役 tpm・段 Director）でなく、roster の役 director で来る。
    let boss = members.iter_mut().find(|m| m.id == "boss").unwrap();
    boss.role = Some("director".to_owned());
    boss.address = Some("director".to_owned());
    let at = members.iter().position(|m| m.id == "boss").unwrap();
    let plan = plan(&members, &[]);
    let hq = plan.hubs.iter().find(|hub| hub.project == "w-hq").unwrap();
    assert!(hq.director);
    assert_eq!(hq.leads, [at]);
    assert_eq!(plan.spots[at], hq.at);
}

#[test]
fn director_が居ない間も_director_の番が在れば_左の板に出す() {
    let mut board = board();
    let Section::Ready(flow) = &mut board.messages else {
        unreachable!()
    };
    flow.tasks[0].turns.push(Turn {
        id: "q-1".to_owned(),
        heading: "ask-director".to_owned(),
        answerer: Answerer::Director,
        since: NOW - 4 * MINUTE,
        from: "tpm/ai".to_owned(),
        to: "director".to_owned(),
        from_id: Some("tpm".to_owned()),
        to_id: None,
        to_project: None,
    });
    let harness = opened(&board);
    assert!(has(&harness, "Director への依頼"));
    // 行は、頼んだ者の名と、宛先を外した字（見出しが宛先を言うので。t-nast confirm-12 の 1 の A）。
    assert!(has(&harness, "tpm/ai"));
    assert!(has(&harness, "頼み"));
    assert!(!has(&harness, "Director に頼む"));
}

/// 右下の版の透かしの枠。
fn mark_rect(harness: &Harness<'_, App>) -> Rect {
    harness
        .ctx
        .memory(|memory| memory.area_rect(mark::id()))
        .expect("透かしが在る")
}

#[test]
fn 広い窓の下の板は_右下の透かしの分を空け_上の板との隙間も残す() {
    // roster の t-6hm3: 下の板を、窓の下の端から透かしの高さだけ上げる（板を置く所と floor の両方）。
    let size = vec2(1280.0, 800.0);
    let mut harness = opened_in(&board(), Lang::Ja, size);
    let check = |harness: &Harness<'_, App>, what: &str| {
        let mark = mark_rect(harness);
        let rects = cards(harness);
        assert_eq!(rects.len(), 4, "{what}");
        let (top, low): (Vec<Rect>, Vec<Rect>) = rects
            .into_iter()
            .partition(|rect| rect.top() < size.y / 2.0);
        assert_eq!((top.len(), low.len()), (2, 2), "{what}");
        for card in top.iter().chain(&low) {
            assert!(
                !card.intersects(mark),
                "{what}: 板 {card:?} が透かし {mark:?} に重なる"
            );
        }
        for card in &low {
            // 下の板の下の端は、透かしの上の端より上（窓の下の端から、透かしのために空けた高さより上）。
            assert!(
                card.bottom() <= mark.top() && card.bottom() <= size.y - mark::ROOM,
                "{what}: 下の板 {card:?}・透かし {mark:?}"
            );
            // 上の板と下の板の間に、板どうしの隙間（12px）が残る。
            for upper in &top {
                if upper.max.x > card.min.x && upper.min.x < card.max.x {
                    assert!(
                        card.top() - upper.bottom() >= 11.5,
                        "{what}: {upper:?} と {card:?}"
                    );
                }
            }
        }
    };
    check(&harness, "開いた板");
    // roster の t-kjxc: CI の板を消した後、下の 2 枚は窓の幅を等しく分け、空きを残さない。
    let mut low: Vec<Rect> = cards(&harness)
        .into_iter()
        .filter(|rect| rect.top() > size.y / 2.0)
        .collect();
    low.sort_by(|a, b| a.left().total_cmp(&b.left()));
    let [left, right] = low[..] else {
        panic!("下の板 {low:?}")
    };
    // 左右の端からの空きがほぼ同じで、板どうしの間は 12px（板は枠の線の分だけ、置いた幅より 2px 広く、左を起点に
    // 右へ伸びるので、3px まで許す）。
    assert!(
        (size.x - right.right() - left.left()).abs() <= 3.0,
        "{left:?} {right:?}"
    );
    assert!(
        (right.left() - left.right() - 12.0).abs() <= 3.0,
        "{left:?} {right:?}"
    );
    assert!(
        (left.width() - right.width()).abs() < 1.0,
        "{left:?} {right:?}"
    );
    for name in ["メンバー", "片付いた物（直近 24 時間）"] {
        harness.get_by_label(&format!("{name}をたたむ")).click();
        harness.run();
        harness.run();
    }
    check(&harness, "たたんだ札");
}

/// CI の記録を `state` で読めた現況（repo 2 つ・run 1 つ）。`until` が無ければ、1 度も取れていない repo が在る。
fn ci_board(state: State, until: Option<i64>) -> Board {
    let run = Run {
        repo: "example/garden".to_owned(),
        run: 1,
        attempt: 1,
        workflow: ".github/workflows/test.yml".to_owned(),
        status: "completed".to_owned(),
        conclusion: Some("success".to_owned()),
        url: "https://github.com/example/garden/actions/runs/1".to_owned(),
        started: NOW - 12 * MINUTE,
        ended: Some(NOW - 10 * MINUTE),
        jobs_known: true,
        seen: NOW,
        running: vec![(NOW - 12 * MINUTE, Some(NOW - 10 * MINUTE))],
        ..Run::default()
    };
    let repo = |name: &str| Repo {
        name: name.to_owned(),
        until,
        since: None,
        failures: 0,
    };
    let source = Source {
        state,
        state_since: None,
        resumes: None,
        repos: vec![repo("example/garden"), repo("example/pond")],
        runs: vec![run],
        truncated: false,
    };
    let window = Window {
        from: NOW - 180 * MINUTE,
        to: NOW,
    };
    let mut board = board();
    board.ci = Some(Section::Ready(build(&source, window, NOW, [])));
    board
}

/// CI の 1 行の札（読み上げの名が `text` を含む物。空なら「CI の記録」を含む物）の四角。現況には、ほかに CI の字は無い。
fn ci_note(harness: &Harness<'_, App>, text: &str) -> Option<Rect> {
    let text = if text.is_empty() {
        "CI の記録"
    } else {
        text
    };
    let mut found = harness.query_all_by_label_contains(text);
    found.next().map(|node| node.rect())
}

#[test]
fn ci_を読めない時と止まった時だけ_台座の所に_1_行を出す() {
    // roster の t-kjxc（CEO が選んだ (a)）: CI の板を消した後も、CI の記録の悪い様子は現況で分かるように。
    let size = vec2(1440.0, 900.0);
    let mut unread = board();
    unread.ci = Some(Section::Failed(Text::new("upstream-slow")));
    let at = NOW - 30 * MINUTE;
    for (what, board, text) in [
        ("読めない", unread, "CI の記録を読めません"),
        (
            "止まった",
            ci_board(State::Stopped, Some(at)),
            "で止まっています",
        ),
        (
            "止まって取れていない",
            ci_board(State::Stopped, None),
            "収集が止まっています",
        ),
        (
            "取れていない repo",
            ci_board(State::Running, None),
            "まだ 1 度も取れていない repo",
        ),
    ] {
        let harness = opened_in(&board, Lang::Ja, size);
        let note = ci_note(&harness, text);
        let note = note.unwrap_or_else(|| panic!("{what}: 1 行が無い"));
        // 板の間に在り、板にも名札にも重ならない。
        for card in cards(&harness) {
            assert!(
                !card.intersects(note),
                "{what}: 札 {note:?} が板 {card:?} に重なる"
            );
        }
        for tag in harness.query_all_by_role(Kind::Link) {
            let rect = tag.rect();
            if cards(&harness)
                .iter()
                .any(|card| card.contains(rect.center()))
            {
                continue;
            }
            assert!(
                !rect.intersects(note),
                "{what}: 札 {note:?} が名札 {rect:?} に重なる"
            );
        }
    }
    // 走っている・待っている（再開の時刻の在る・無い）・測る repo が無い・設定が無い時は出さない（review-6 の提案 3）。
    let with = |state: State, resumes: Option<i64>, repos: bool| {
        let mut board = ci_board(state, Some(NOW));
        if let Some(Section::Ready(ci)) = &mut board.ci {
            ci.resumes = resumes;
            if !repos {
                ci.repos.clear();
            }
        }
        board
    };
    for (what, board) in [
        ("走っている", with(State::Running, None, true)),
        ("待っている", with(State::Waiting, None, true)),
        (
            "再開を待つ",
            with(State::Waiting, Some(NOW + 5 * MINUTE), true),
        ),
        ("測る repo が無い", with(State::Running, None, false)),
        ("設定が無い", board()),
    ] {
        let harness = opened_in(&board, Lang::Ja, size);
        assert_eq!(ci_note(&harness, ""), None, "{what}");
    }
}

#[test]
fn ci_の_1_行は長い訳でも狭い窓でも_板の間に収まる() {
    let mut long = board();
    let why = "upstream answered 503 Service Unavailable: ".repeat(8);
    long.ci = Some(Section::Failed(Text::plain(why)));
    for size in [vec2(1040.0, 700.0), vec2(1680.0, 1050.0)] {
        let harness = opened_in(&long, Lang::Ja, size);
        let note = ci_note(&harness, "CI の記録を読めません").expect("1 行が在る");
        let window = harness.ctx.content_rect();
        assert!(window.contains_rect(note), "{size:?}: {note:?}");
        for card in cards(&harness) {
            assert!(
                !card.intersects(note),
                "{size:?}: 札 {note:?} が板 {card:?} に重なる"
            );
        }
    }
}

/// 現況を開き、置物のモデルの読みに `answer` を渡した画面。
fn with_model(answer: Result<Vec<u8>, lightboard_app::Failure>) -> Harness<'static, App> {
    let mut app = App::new(Lang::Ja, "/board", "");
    app.calm(true);
    let effects = app.take_effects();
    let id = |url: &str| {
        let found = effects.iter().find_map(|effect| match effect {
            Effect::Fetch(fetch) if fetch.url == url => Some(fetch.id),
            _ => None,
        });
        found.unwrap_or_else(|| panic!("{url} を読んでいない: {effects:?}"))
    };
    app.answered(id(BOARD), json(&board()));
    app.answered(id("/api/model"), answer);
    common::sized(app, vec2(1280.0, 1400.0))
}

#[test]
fn 置物のモデルは_1_度だけ読み_読めない時と一部を読まなかった時は_図に札を出す() {
    let notes = |harness: &Harness<'_, App>| {
        ["モデルを読めません", "モデルの一部を読んでいません"]
            .map(|label| harness.query_all_by_label_contains(label).count())
    };
    // glb でない物。
    let harness = with_model(Ok(b"glTF".to_vec()));
    assert_eq!(harness.state().status()["model"], "unread");
    assert_eq!(notes(&harness), [1, 0]);
    // 絵が外の file を指す物: 形は描き、読まなかった事を出す。
    let partial = common::tiny_glb(&serde_json::json!({"images": [{"uri": "skin.png"}]}));
    let harness = with_model(Ok(partial));
    assert_eq!(harness.state().status()["model"], "partial");
    assert_eq!(notes(&harness), [0, 1]);
    // みな読めた物: 札は無い。読み直しても、モデルは頼み直さない。
    let mut harness = with_model(Ok(common::tiny_glb(&serde_json::json!({}))));
    assert_eq!(harness.state().status()["model"], "ready");
    assert_eq!(notes(&harness), [0, 0]);
    harness.state_mut().reload();
    let again = harness.state_mut().take_effects();
    let asked =
        |effect: &Effect| matches!(effect, Effect::Fetch(fetch) if fetch.url == "/api/model");
    assert!(!again.iter().any(asked), "{again:?}");
    // 設定が無い（中身の無い答え）: 何も出さない。
    let harness = with_model(Ok(Vec::new()));
    assert_eq!(harness.state().status()["model"], "none");
    assert_eq!(notes(&harness), [0, 0]);
}
