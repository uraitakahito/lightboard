//! 現況の画面: 置き方・新しいメッセージだけを飛ばす事・まわりの一覧と、押した先。data は作り物。
mod common;

use common::{NOW, answer_fetch};
use egui::accesskit::Role as Kind;
use egui::{Order, Rect, Vec2, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use lightboard_app::board::cards::FOLDED;
use lightboard_app::board::plan::{RISE, called, lift, plan};
use lightboard_app::mark;
use lightboard_app::network::stage::Role;
use lightboard_app::settings::{Repeat, SETTINGS};
use lightboard_app::sound::{Bell, REMEMBER, fresh};
use lightboard_app::{App, Effect, Lang, Notice};
use lightboard_core::board::{
    Board, Done, Flow, Hop, Member, MemberPanel, Pace, Shelf, Task, Turn, Wait, WaitKind, Work,
    pace, still,
};
use lightboard_core::exchanges::Holder;
use lightboard_core::graph::ci::{Repo, Run, Source, State, build};
use lightboard_core::org::Tier;
use lightboard_core::pages::Page;
use lightboard_core::period::Window;
use lightboard_core::reads::{Lines, Mark, ReadRow, Reads, Ring};
use lightboard_core::routes::{End, Read, Route, Step};
use lightboard_core::section::Section;
use lightboard_core::tasks::{Answerer, Status, Waiting};
use lightboard_core::text::Text;

const MINUTE: i64 = 60_000;
const BOARD: &str = "/api/board?hours=3";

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
            merges: Vec::new(),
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
    let mut editor = member("editor", "managing-editor", None, None);
    editor.tier = Some(Tier::BesideCeo);
    members.extend([pond, boss, shared, audit, editor]);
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
    // Auditor と Managing Editor は輪に入らず、HUMAN と同じ高さの横（Auditor は右、Managing Editor は左に同じ間を取る）。
    assert_eq!(plan.beside, [at("audit"), at("editor")]);
    let islands = plan.hubs.iter().flat_map(|hub| &hub.islands);
    assert!(
        islands
            .flat_map(|island| &island.members)
            .all(|n| *n != at("audit") && *n != at("editor"))
    );
    let [x, y, _] = plan.spots[at("audit")];
    assert!(x > plan.person[0] && y == plan.person[1]);
    let [left, y, _] = plan.spots[at("editor")];
    assert!(left < plan.person[0] && y == plan.person[1]);
    assert_eq!(plan.person[0] - left, x - plan.person[0]);
}

#[test]
fn 組織の段が無ければ_輪はみな_tpm_の層の高さで_ceo_の横に誰も居ない() {
    let mut members = board().members.ready().unwrap().clone();
    let mut audit = member("audit", "auditor", None, Some("tpm"));
    audit.address = Some("audit".to_owned());
    members.push(audit);
    let plan = plan(&members, &[]);
    assert!(
        plan.hubs
            .iter()
            .all(|hub| !hub.director && hub.at[1] == 175.0 && hub.base[1] == 0.0)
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
    // 島の者は、輪の真下の床（島を並べる真ん中）から浮く。
    let garden = |plan: &lightboard_app::board::plan::Plan| plan.hubs[0].base[1];
    let first_review = plan(&members, &[&review, &ceo]);
    assert_eq!(first_review.spots[n][1], garden(&first_review) + RISE);
    let first_ceo = plan(&members, &[&ceo, &review]);
    assert_eq!(first_ceo.spots[n][1], garden(&first_ceo) + 3.0 * RISE);
    // 頼みの無い時は、状態（TPM 待ち）で 2 段。
    let none = plan(&members, &[]);
    assert_eq!(none.spots[n][1], garden(&none) + 2.0 * RISE);
}

#[test]
fn 浮くのは輪の島の者だけで_真ん中と_director_の輪の島は浮かず_3_段でも_tpm_の層より下() {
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
    // 島の者は床から 3 段浮き、それでも TPM の層（とその上の Director の段）より下。
    assert_eq!(y("swe"), garden.base[1] + 3.0 * RISE);
    assert!(garden.base[1] + 3.0 * RISE < garden.at[1]);
    assert!(garden.at[1] < hq.at[1]);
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
    assert_eq!(tags("HUMAN"), 1);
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
fn 待っている物と_片付いた物を出し_今の流れは出さない() {
    let harness = opened(&board());
    for text in [
        "花壇の案を選ぶ",
        "merge した PR 3・成果 2・判定 4・インシデント 1",
        "garden#7",
    ] {
        assert!(has(&harness, text), "{text}");
    }
    // 今の流れの板（メッセージと置かれたページの行・通った道）は外した（HUMAN の頼み）。
    for text in ["今の流れ", "plan-1 を置いた", "通った道"] {
        assert!(!has(&harness, text), "{text}");
    }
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
            assert_eq!(cards(&harness).len(), 2, "{size:?}");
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
    // 切れていた間に来た、古い物は、飛ばさない。
    let old = hop("m-2", "notify", ["tpm", "APP-12"], NOW - 2 * MINUTE);
    let new = hop("m-3", "done", ["APP-12", "tpm"], NOW - 1_000);
    flow.recent.splice(0..0, [new, old]);
    noticed(&mut harness, &next);
    assert_eq!(flown(&harness), "1");
    noticed(&mut harness, &next);
    assert_eq!(flown(&harness), "1");
}

#[test]
fn 行を押すと_その物へ移る() {
    let mut harness = opened(&board());
    for (label, url) in [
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

#[test]
fn 粒を出さない設定では_片付いた物の板に粒の割りの注を出さない() {
    let mut board = board();
    // 1 つの輪に 240 件（120 粒を越えるので、粒 1 つが 2 件になる）。
    board.work = Section::Ready(Done {
        tally: vec![lightboard_core::board::Tally {
            project: "p".to_owned(),
            kind: "merged".to_owned(),
            hours: vec![10; 24],
        }],
        ..board.work.ready().unwrap().clone()
    });
    let mut harness = opened(&board);
    harness.run();
    assert!(has(&harness, "1 つで 2 件まで"));
    harness.state_mut().restore(SETTINGS, r#"{"motes":"off"}"#);
    harness.run();
    assert!(!has(&harness, "1 つで 2 件まで"));
}

#[test]
fn 台座の並べる長さが替われば_その長さで読み直し_灰だけなら読み直さない() {
    let mut harness = opened(&board());
    harness.state_mut().take_effects();
    let mut fetched = |value: &str| {
        harness.state_mut().restore(SETTINGS, value);
        harness.run();
        let effects = harness.state_mut().take_effects().into_iter();
        let urls = effects.filter_map(|effect| match effect {
            Effect::Fetch(fetch) if fetch.url.starts_with("/api/board?") => Some(fetch.url),
            _ => None,
        });
        urls.collect::<Vec<_>>()
    };
    assert_eq!(fetched(r#"{"plinthHours":24}"#), ["/api/board?hours=24"]);
    assert_eq!(
        fetched(r#"{"plinthHours":24,"plinthGrayHours":1}"#),
        Vec::<String>::new()
    );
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

/// 図の上に浮かべた板と札の枠（egui の `Area`。上の帯と、ほかの重ねた物は真ん中の層に無い。右下の版と日時の透かしは除く）。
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
    // 板は 2 枚（メンバーの板は AI-134 で、今の流れの板は HUMAN の頼みで外した）。
    assert_eq!(cards(&harness).len(), 2);
    for name in ["人を待っている物", "片付いた物（直近 24 時間）"] {
        assert!(has(&harness, &format!("{name}をたたむ")), "{name}");
    }
    assert!(!has(&harness, "メンバーをたたむ") && !has(&harness, "今の流れをたたむ"));
    let open = cards(&harness);
    harness
        .get_by_label("片付いた物（直近 24 時間）をたたむ")
        .click();
    harness.run();
    harness.run();
    assert_eq!(saved(&mut harness), [(FOLDED, "done".to_owned())]);
    assert!(
        has(&harness, "片付いた物（直近 24 時間）を開く")
            && !has(&harness, "片付いた物（直近 24 時間）をたたむ")
    );
    // 札は板より小さい（右上の 1 枚）。
    let folded = cards(&harness);
    let area = |rects: &[Rect]| rects.iter().map(|rect| rect.area()).sum::<f32>();
    assert!(area(&folded) < area(&open));
    harness.get_by_label("人を待っている物をたたむ").click();
    harness.run();
    assert_eq!(saved(&mut harness), [(FOLDED, "waiting,done".to_owned())]);
    // 札を押すと開き、覚えさせる値からも外れる。
    harness
        .get_by_label("片付いた物（直近 24 時間）を開く")
        .click();
    harness.run();
    assert_eq!(saved(&mut harness), [(FOLDED, "waiting".to_owned())]);
    assert!(has(&harness, "片付いた物（直近 24 時間）をたたむ"));
}

#[test]
fn 右上の板は_たたんで開くと_元の大きさに戻る() {
    // roster の t-w6aq（brief-7）: たたんで開いた板が、札の高さのまま低く置かれ、中身が切れていた。
    {
        let name = "片付いた物（直近 24 時間）";
        let mut harness = opened(&board());
        let below = |harness: &Harness<'_, App>| {
            let mut rects: Vec<Rect> = cards(harness)
                .into_iter()
                .filter(|rect| rect.left() > harness.ctx.content_rect().center().x)
                .collect();
            rects.sort_by(|a, b| a.left().total_cmp(&b.left()));
            rects
        };
        let open = below(&harness);
        assert_eq!(open.len(), 1, "{name}: {open:?}");
        harness.get_by_label(&format!("{name}をたたむ")).click();
        harness.run();
        harness.get_by_label(&format!("{name}を開く")).click();
        for _ in 0..4 {
            harness.run();
        }
        let again = below(&harness);
        assert_eq!(again.len(), 1, "{name}: {again:?}");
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
fn 覚えたたたみ方から開いた右上の板も_初めから開いた板と同じ大きさになる() {
    // review-6 の提案 1: 読み直した画面（たたんだまま開く）から、札を押して開く道。
    let below = |harness: &Harness<'_, App>| {
        let middle = harness.ctx.content_rect().center().x;
        let mut rects: Vec<Rect> = cards(harness)
            .into_iter()
            .filter(|rect| rect.left() > middle)
            .collect();
        rects.sort_by(|a, b| a.left().total_cmp(&b.left()));
        rects
    };
    // 比べる初めから開いた板も、同じ大きさの窓で開く（右上の板は中身の高さまで縮むので、窓の高さで替わりうる）。
    let fresh = || {
        let mut app = App::new(Lang::Ja, "/board", "");
        app.calm(true);
        answer_fetch(&mut app, BOARD, json(&board()));
        let mut harness = common::sized(app, vec2(1280.0, 1400.0));
        for _ in 0..4 {
            harness.run();
        }
        below(&harness)
    };
    let open = fresh();
    {
        let (value, name) = ("done", "片付いた物（直近 24 時間）");
        let mut app = App::new(Lang::Ja, "/board", "");
        app.calm(true);
        app.restore(FOLDED, value);
        answer_fetch(&mut app, BOARD, json(&board()));
        let mut harness = common::sized(app, vec2(1280.0, 1400.0));
        harness.get_by_label(&format!("{name}を開く")).click();
        for _ in 0..4 {
            harness.run();
        }
        // 置き場所と幅は同じ。高さは、開いた板が低く置かれて中身が切れない事を見る（roster の t-w6aq の形）。右上の板は中身の
        // 高さまで縮むので、初めから開いた板は、試験の窓（calm）では中のスクロールの枠が 1 フレーム遅れて 5 点ほど低く
        // 止まる事がある（中身は同じ。画面ではスクロールの枠が追いつく）。だから、初めから開いた板より低くない事を見る。
        let again = below(&harness);
        assert_eq!((open.len(), again.len()), (1, 1), "{value}");
        let (before, after) = (open[0], again[0]);
        assert!(
            (before.left() - after.left()).abs() < 1.0
                && (before.top() - after.top()).abs() < 1.0
                && (before.right() - after.right()).abs() < 1.0
                && after.height() >= before.height() - 0.5,
            "{value}: {before:?} → {after:?}"
        );
    }
}

#[test]
fn 覚えたたたみ方で開き_壊れた値は_読めた名のほかを開いた形で出す() {
    for (value, folded, open) in [
        // 前の版が覚えたメンバーの板の名（members。AI-134）と今の流れの板の名（flow。HUMAN の頼み）は、もう無い板なので
        // 捨てる。
        (
            "flow,members,waiting",
            &["人を待っている物"][..],
            &["片付いた物（直近 24 時間）"][..],
        ),
        // 前の版が覚えた CI の板の名（checks）も、もう無い板なので捨てる（roster の t-kjxc）。
        (
            "checks,done",
            &["片付いた物（直近 24 時間）"][..],
            &["人を待っている物"][..],
        ),
        // 空の名・知らない名・形の崩れた名は捨てる。
        (
            "waiting,,???,done%",
            &["人を待っている物"][..],
            &["片付いた物（直近 24 時間）"][..],
        ),
        (
            "{\"broken\": true}",
            &[][..],
            &["人を待っている物", "片付いた物（直近 24 時間）"][..],
        ),
        (
            "",
            &[][..],
            &["片付いた物（直近 24 時間）", "人を待っている物"][..],
        ),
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
        for gone in ["メンバー", "今の流れ"] {
            assert!(
                !has(&harness, &format!("{gone}を開く"))
                    && !has(&harness, &format!("{gone}をたたむ")),
                "{value}: {gone}"
            );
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
            assert_eq!(cards.len(), 2, "{lang:?} {size:?}");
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
            // 人の数は板の字を増やさない（メンバーの板は外した。AI-134）が、どの板にも字が在ることを見る。
            assert!(seen > 10, "{lang:?} {size:?}: 板の中の字が {seen}");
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
        let person = tag_at(harness, "HUMAN");
        let links = harness.query_all_by_role_and_label(Kind::Link, "TPM");
        let far = links.map(|tpm| tpm.rect().center().distance(person));
        far.fold(0.0, f32::max)
    };
    let open = spread(&harness);
    for name in ["人を待っている物", "片付いた物（直近 24 時間）"] {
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
        "HUMAN への確認",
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
    let head = harness.get_by_label("HUMAN への確認").rect();
    // 数はページ 1 と、ページの無い問い 1。
    let two = harness
        .query_all_by_label("2")
        .any(|n| (n.rect().center().y - head.center().y).abs() < 4.0);
    assert!(two, "HUMAN への確認の数が 2 でない");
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
    // ページの行（花壇の案を選ぶ。左の板）には描かない（印は右上の板の行に在り、高さが偶々揃う事があるので、左右も見る）。
    let page = harness.get_by_label("花壇の案を選ぶ").rect();
    let on_page = |mark: &Rect| {
        (mark.center().y - page.center().y).abs() <= 8.0
            && mark.center().x > page.left() - 40.0
            && mark.center().x < page.right()
    };
    assert!(!marks.iter().any(on_page), "{page:?} {marks:?}");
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
    harness.state_mut().restore(FOLDED, "waiting");
    harness.run();
    saved(&mut harness);
    // ほかの tab が消した（設定の「戻す」「みな開く」「みな消す」）。
    harness.state_mut().forget(FOLDED);
    harness.run();
    assert!(has(&harness, "人を待っている物をたたむ"));
    harness
        .get_by_label("片付いた物（直近 24 時間）をたたむ")
        .click();
    harness.run();
    assert_eq!(saved(&mut harness), [(FOLDED, "done".to_owned())]);
}

#[test]
fn 上の帯の歯車の左に_今居るメンバーの数を出し_狭い帯でも歯車を押し出さない() {
    // AI-134: メンバーの板の代わりに、数だけを上の帯に出す（CEO が選んだ confirm-1 の案 A）。
    for (lang, gear, count) in [
        (Lang::Ja, "設定", "メンバー 4"),
        (Lang::En, "Settings", "Members 4"),
    ] {
        for width in [1280.0, 375.0] {
            let harness = opened_in(&board(), lang, vec2(width, 900.0));
            let [count, gear] = [count, gear].map(|label| harness.get_by_label(label).rect());
            for rect in [count, gear] {
                assert!(
                    rect.max.x <= width && rect.height() < 30.0,
                    "{lang:?} {width} {rect:?}"
                );
            }
            // 歯車のすぐ左の、同じ行。
            assert!(count.right() <= gear.left(), "{count:?} {gear:?}");
            assert!(
                (count.center().y - gear.center().y).abs() < 4.0,
                "{count:?} {gear:?}"
            );
        }
    }
}

#[test]
fn 上の帯のメンバーの数は_どの幅でも帯の_tab_と_link_に重ならない() {
    // レビューの指摘: 数と歯車が行の残りの幅に入らない時は、次の行へ折る（数が左の link に重ならない）。外の link の
    // 多い帯で、行の折れ目が動く幅をいくつも見る。
    for lang in [Lang::Ja, Lang::En] {
        let count = if lang == Lang::Ja {
            "メンバー 4"
        } else {
            "Members 4"
        };
        for width in (700..=1400).step_by(25).map(|width| width as f32) {
            let mut app = App::new(lang, "/board", "");
            app.calm(true);
            common::answer_fetch_with(&mut app, BOARD, json(&board()), common::LINKS_WITH_VIEWS);
            let harness = common::sized(app, vec2(width, 900.0));
            let rect = harness.get_by_label(count).rect();
            assert!(rect.max.x <= width, "{lang:?} {width}: {rect:?}");
            let bar: Vec<_> = harness
                .query_all_by_role(Kind::Link)
                .map(|node| node.rect())
                // 帯の項目だけ（帯は 2 行に折れても高さ 60 の内。図の名札も link なので、下の物は除く）。
                .filter(|other| other.max.y < 60.0)
                .collect();
            assert!(!bar.is_empty(), "{lang:?} {width}");
            for other in bar {
                assert!(
                    !other.intersects(rect.shrink(0.5)),
                    "{lang:?} {width}: 数 {rect:?} が帯の {other:?} に重なる"
                );
            }
        }
    }
}

#[test]
fn メンバーの数は現況の画面の時だけ出し_読めない時は出さない() {
    // 数の出どころ（/api/board）は現況の画面の時だけ読む。前に開いた現況の答えが残っていても、ほかの画面では出さない。
    let mut harness = opened(&board());
    assert!(has(&harness, "メンバー 4"));
    harness.state_mut().moved("/messages", "");
    harness.run();
    assert!(!has(&harness, "メンバー 4"));
    // メンバーを読めない時は、「0」と見せない（読めない訳は図と左上の板に出る）。
    let mut failed = board();
    failed.members = Section::Failed(Text::new("upstream-slow"));
    let harness = opened(&failed);
    assert!(harness.query_by_label("メンバー 0").is_none());
    assert!(!has(&harness, "メンバー 4"));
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
fn local_issues_view_の_link_は設定に在る時だけ_token_usage_view_の後に_issue_links_の名で出し_狭い帯でも歯車を押し出さない()
 {
    use egui::accesskit::Role;
    // 設定に無ければ出さない。
    let harness = opened(&board());
    assert!(!has(&harness, "Issue links ↗"));
    for (lang, usage, label, gear) in [
        (Lang::Ja, "使用量 ↗", "Issue links ↗", "設定"),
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
        (Lang::Ja, "Issue links ↗", "設定"),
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

#[test]
fn resource_scheduler_view_の_link_は設定に在る時だけ_machine_metrics_view_の後に_cpu_の割り当ての名で出し_狭い帯でも歯車を押し出さない()
 {
    use egui::accesskit::Role;
    // 設定に無ければ出さない。
    let harness = opened(&board());
    assert!(!has(&harness, "CPU の割り当て ↗"));
    for (lang, label, gear) in [
        (Lang::Ja, "CPU の割り当て ↗", "設定"),
        (Lang::En, "CPU permits ↗", "Settings"),
    ] {
        for width in [1280.0, 375.0] {
            let mut app = App::new(lang, "/board", "");
            app.calm(true);
            common::answer_fetch_with(&mut app, BOARD, json(&board()), common::LINKS_WITH_VIEWS);
            let mut harness = common::sized(app, vec2(width, 900.0));
            harness.run();
            let metrics = harness
                .get_by_role_and_label(Role::Link, "machine-metrics-view ↗")
                .rect();
            let link = harness.get_by_role_and_label(Role::Link, label);
            let rects = [metrics, link.rect(), harness.get_by_label(gear).rect()];
            for rect in rects {
                assert!(
                    rect.max.x <= width && rect.height() < 30.0,
                    "{width} {rect:?}"
                );
            }
            // 並びは machine-metrics-view の後（同じ行の右か、入らなければ項目ごと次の行）。
            assert!(
                metrics.max.x <= link.rect().min.x || metrics.max.y <= link.rect().min.y,
                "{width} {metrics:?} {:?}",
                link.rect()
            );
            link.click();
            harness.run();
            assert_eq!(left(&mut harness), ["http://127.0.0.1:9025/"]);
        }
    }
}

#[test]
fn glossary_view_の_link_は設定に在る時だけ_resource_scheduler_view_の後に用語集の名で出し_狭い帯でも歯車を押し出さない()
 {
    use egui::accesskit::Role;
    // 設定に無ければ出さない。
    let harness = opened(&board());
    assert!(!has(&harness, "用語集 ↗"));
    for (lang, permits, label, gear) in [
        (Lang::Ja, "CPU の割り当て ↗", "用語集 ↗", "設定"),
        (Lang::En, "CPU permits ↗", "Glossary ↗", "Settings"),
    ] {
        for width in [1280.0, 375.0] {
            let mut app = App::new(lang, "/board", "");
            app.calm(true);
            common::answer_fetch_with(&mut app, BOARD, json(&board()), common::LINKS_WITH_VIEWS);
            let mut harness = common::sized(app, vec2(width, 900.0));
            harness.run();
            let permits = harness.get_by_role_and_label(Role::Link, permits).rect();
            let link = harness.get_by_role_and_label(Role::Link, label);
            let rects = [permits, link.rect(), harness.get_by_label(gear).rect()];
            for rect in rects {
                assert!(
                    rect.max.x <= width && rect.height() < 30.0,
                    "{width} {rect:?}"
                );
            }
            // 並びは resource-scheduler-view の後（同じ行の右か、入らなければ項目ごと次の行）。
            assert!(
                permits.max.x <= link.rect().min.x || permits.max.y <= link.rect().min.y,
                "{width} {permits:?} {:?}",
                link.rect()
            );
            link.click();
            harness.run();
            assert_eq!(left(&mut harness), ["http://127.0.0.1:9026/"]);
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

#[test]
fn 図の道の跡を押すと_その道を選び_esc_で外し_古い道は道_1_つを取り寄せる() {
    // 今の流れの板（道の行の一覧）を外した後も、道は図の跡から選ぶ（HUMAN の頼み）。
    // 見本の道はどれも同じ 2 人の間の段なので、跡が重なる。道ごとに別の画面で押す。
    let mut harness = opened(&with_routes(vec![walked("2", 3, false)]));
    let press = |harness: &mut Harness<'_, App>, id: &str| {
        let at = harness.state().trail_point(id).expect("跡を描いた");
        harness.event(egui::Event::PointerMoved(at));
        for pressed in [true, false] {
            harness.event(egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::default(),
            });
        }
        harness.run();
        harness.run();
    };
    let route = |harness: &Harness<'_, App>| harness.state().status()["route"].clone();
    assert_eq!(route(&harness), "");
    // 一覧の期間の内の道は、選んでも取り寄せない。
    press(&mut harness, "2");
    assert_eq!(route(&harness), "2");
    harness.key_press(egui::Key::Escape);
    harness.run();
    assert_eq!(route(&harness), "");
    // 始まりが一覧より前の道は、選ぶと道 1 つを取り寄せる（取り寄せられない答えでも、選んだまま）。
    let mut harness = opened(&with_routes(vec![walked("1", 5, true)]));
    press(&mut harness, "1");
    assert_eq!(route(&harness), "1");
    let refused: Section<Read> = Section::Failed(Text::new("board-routes-unreadable"));
    answer_fetch(
        harness.state_mut(),
        "/api/board/routes/1",
        Ok(serde_json::to_vec(&refused).unwrap()),
    );
    harness.run();
    assert_eq!(route(&harness), "1");
    // 選んでも、どこへも移らない。
    assert!(left(&mut harness).is_empty());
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

/// 右下の版と日時の透かしの枠。
fn mark_rect(harness: &Harness<'_, App>) -> Rect {
    harness
        .ctx
        .memory(|memory| memory.area_rect(mark::id()))
        .expect("透かしが在る")
}

#[test]
fn 広い窓の板は_右下の透かしの分を空け_片付いた物の板は右上に置く() {
    // roster の t-6hm3: 板の列の下の端を、窓の下の端から透かしの高さだけ上げる。HUMAN の頼みで今の流れの板を外し、
    // 片付いた物の板を、その所（右上）へ移した。
    let size = vec2(1280.0, 800.0);
    let mut harness = opened_in(&board(), Lang::Ja, size);
    let check = |harness: &Harness<'_, App>, what: &str| {
        let mark = mark_rect(harness);
        let rects = cards(harness);
        assert_eq!(rects.len(), 2, "{what}");
        for card in &rects {
            assert!(
                !card.intersects(mark),
                "{what}: 板 {card:?} が透かし {mark:?} に重なる"
            );
            // 板の下の端は、透かしの上の端より上（窓の下の端から、透かしのために空けた高さより上）。
            assert!(
                card.bottom() <= mark.top() && card.bottom() <= size.y - mark::ROOM,
                "{what}: 板 {card:?}・透かし {mark:?}"
            );
        }
        // 2 枚とも同じ高さから始まる（上の列）。
        assert!(
            (rects[0].top() - rects[1].top()).abs() <= 1.5,
            "{what}: {rects:?}"
        );
        rects
    };
    let open = check(&harness, "開いた板");
    // 片付いた物の板は右上: 右の端から窓の右の端までは、左の板の左の端と窓の左の端の間と同じ（板は枠の線の分だけ広いので、
    // 3px まで許す）。
    let waiting = open
        .iter()
        .min_by(|a, b| a.left().total_cmp(&b.left()))
        .unwrap();
    let done = open
        .iter()
        .max_by(|a, b| a.right().total_cmp(&b.right()))
        .unwrap();
    assert!(
        ((size.x - done.right()) - waiting.left()).abs() <= 3.0,
        "{waiting:?} {done:?}"
    );
    assert!(done.left() > size.x / 2.0, "{done:?}");
    {
        let name = "片付いた物（直近 24 時間）";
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

/// 現況を開き、看板のモデルの読みに `answer` を渡した画面。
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
    app.answered(id("/api/sign-model"), answer);
    common::sized(app, vec2(1280.0, 1400.0))
}

#[test]
fn 看板のモデルは_1_度だけ読み_読めない時と一部を読まなかった時は_図に札を出す() {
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
        |effect: &Effect| matches!(effect, Effect::Fetch(fetch) if fetch.url == "/api/sign-model");
    assert!(!again.iter().any(asked), "{again:?}");
    // 設定が無い（中身の無い答え）: 何も出さない。
    let harness = with_model(Ok(Vec::new()));
    assert_eq!(harness.state().status()["model"], "none");
    assert_eq!(notes(&harness), [0, 0]);
}

// メンバーの板（図のメンバーを押すと、右の片付いた物の板の所に引き出す）。

/// 板の材料: 課題の付いた物・課題の無い今居る相手との物・課題の無い去った相手との物と、ページ 1 つ。
fn panel() -> MemberPanel {
    let untasked = |id: &str, to_id: Option<&str>, sent_at: i64| Hop {
        task: None,
        to_id: to_id.map(str::to_owned),
        ..hop(id, "notify", ["APP-12", "tpm"], sent_at)
    };
    MemberPanel {
        messages: Section::Ready(vec![
            hop("m-5", "done", ["APP-12", "tpm"], NOW - MINUTE),
            untasked("m-4", Some("tpm"), NOW - 2 * MINUTE),
            untasked("m-3", Some("gone"), NOW - 3 * MINUTE),
        ]),
        pages: Section::Ready(vec![page("plan-3", "APP-12", "板に出すページ")]),
        reads: Section::Ready(Some(reads())),
    }
}

/// 照らしの結果（作り物）: 読んでいない（圧縮の後）・一部・秘密の形で写しの無い物・読んだ物（写し在り）。
fn reads() -> Reads {
    let row = |mark: Mark, kind: &str, path: &str| ReadRow {
        mark,
        kind: kind.to_owned(),
        path: path.to_owned(),
        url: None,
        lines: None,
        why: None,
        reason: None,
        read_at: None,
        copy: None,
        copy_note: None,
    };
    Reads {
        version: 1,
        checked_at: "2026-11-24T00:00:00Z".to_owned(),
        compactions: 1,
        ring: Ring {
            read: 1,
            expected: 3,
        },
        rows: vec![
            ReadRow {
                copy: Some(
                    "http://127.0.0.1:8801/p/reads/files/read-0123456789ab-1.txt".to_owned(),
                ),
                ..row(Mark::Ok, "user", "~/.config/claude/CLAUDE.md")
            },
            ReadRow {
                copy_note: Some("secret".to_owned()),
                ..row(Mark::Other, "project", "~/w/garden/CLAUDE.md")
            },
            ReadRow {
                reason: Some("after-compact".to_owned()),
                ..row(Mark::Missing, "protocol", "~/r/skills/_shared/protocol.md")
            },
            ReadRow {
                lines: Some(Lines {
                    seen: 12,
                    total: 400,
                }),
                ..row(
                    Mark::Partial,
                    "skill",
                    "~/r/skills/software-engineer/SKILL.md",
                )
            },
        ],
    }
}

/// メンバー `id` の立体を押す（`modifiers` を添えて）。
fn press_member(harness: &mut Harness<'_, App>, id: &str, modifiers: egui::Modifiers) {
    let at = harness.state().member_point(id).expect("立体を描いた");
    // egui は、押しの時の Ctrl・Cmd を入力の様子で読む（押しの event の物でなく、modifiers が替わった event から）。
    harness.event(egui::Event::ModifiersChanged(modifiers));
    harness.event(egui::Event::PointerMoved(at));
    for pressed in [true, false] {
        harness.event(egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers,
        });
    }
    harness.run();
    harness.event(egui::Event::ModifiersChanged(egui::Modifiers::NONE));
    harness.run();
}

/// 板に出しているメンバーの id（閉じていれば空）。
fn opened_member(harness: &Harness<'_, App>) -> String {
    harness.state().status()["member"].clone()
}

/// 板の材料の読みに `panel` を返し、ほかの出した物（移る URL・覚える物）を返す。読んでいなければ落ちる。
fn answer_member(harness: &mut Harness<'_, App>, id: &str, panel: &MemberPanel) -> Vec<Effect> {
    let url = format!("/api/board/members/{id}");
    let effects = harness.state_mut().take_effects();
    let fetch = effects.iter().find_map(|effect| match effect {
        Effect::Fetch(fetch) if fetch.url == url => Some(fetch.id),
        _ => None,
    });
    let fetch = fetch.unwrap_or_else(|| panic!("{url} を読んでいない: {effects:?}"));
    harness
        .state_mut()
        .answered(fetch, Ok(serde_json::to_vec(panel).unwrap()));
    harness.run();
    effects
}

/// 移る・新しいタブで開く物。
fn moves(effects: &[Effect]) -> Vec<&Effect> {
    let moving = |effect: &&Effect| matches!(effect, Effect::Push(_) | Effect::Open(_));
    effects.iter().filter(moving).collect()
}

#[test]
fn 立体を押すと_url_は替えずに_片付いた物の板の所に_その者の板を開く() {
    let mut harness = opened(&board());
    left(&mut harness);
    assert!(has(&harness, "garden#7"));
    press_member(&mut harness, "swe", egui::Modifiers::NONE);
    assert_eq!(opened_member(&harness), "swe");
    let effects = answer_member(&mut harness, "swe", &panel());
    assert!(moves(&effects).is_empty(), "{effects:?}");
    // 開き閉じも、片付いた物の板のたたみ方も覚えない。
    assert!(
        !effects
            .iter()
            .any(|effect| matches!(effect, Effect::Save(..)))
    );
    for label in [
        "時系列で見る",
        "受け持ちの課題",
        "直近のメッセージ",
        "m-5 の本文",
        "板に出すページ",
    ] {
        assert!(has(&harness, label), "{label}");
    }
    // 片付いた物の板の代わりに出す。
    assert!(!has(&harness, "garden#7"));
    assert!(!has(&harness, "片付いた物"));
}

#[test]
fn 板の行は_時系列のその者か課題へ移り_ページはページの画面で開く() {
    for (label, url) in [
        ("時系列で見る", "/timeline?session=swe"),
        // 課題の付いたメッセージは、時系列のその課題。
        ("m-5 の本文", "/timeline?task=APP-12"),
        // 課題の無い物は、相手が今居れば相手の、居なければ自分のセッション。
        ("m-4 の本文", "/timeline?session=tpm"),
        ("m-3 の本文", "/timeline?session=swe"),
        (
            "板に出すページ",
            "/pages/?open=%2Fw-garden%2FAPP-12%2Fplan-3.html",
        ),
    ] {
        let mut harness = opened(&board());
        press_member(&mut harness, "swe", egui::Modifiers::NONE);
        answer_member(&mut harness, "swe", &panel());
        left(&mut harness);
        harness.get_by_label(label).click();
        harness.run();
        assert_eq!(left(&mut harness), [url], "{label}");
    }
}

#[test]
fn ctrl_cmd_で押すと_板を開かず_今どおり新しいタブで時系列を開く() {
    let mut harness = opened(&board());
    left(&mut harness);
    press_member(&mut harness, "swe", egui::Modifiers::COMMAND);
    assert_eq!(opened_member(&harness), "");
    let effects = harness.state_mut().take_effects();
    assert_eq!(
        moves(&effects),
        [&Effect::Open("/timeline?session=swe".to_owned())]
    );
}

#[test]
fn tpm_の名札は板を開き_human_の名札は今どおりページの一覧へ移る() {
    let mut harness = opened(&board());
    left(&mut harness);
    harness.get_by_role_and_label(Kind::Link, "TPM").click();
    harness.run();
    harness.run();
    assert_eq!(opened_member(&harness), "tpm");
    let effects = answer_member(&mut harness, "tpm", &panel());
    assert!(moves(&effects).is_empty(), "{effects:?}");
    // TPM は、自分を上に持つメンバーの課題も並べる。
    assert!(has(&harness, "受け持ちの課題"));
    harness.get_by_role_and_label(Kind::Link, "HUMAN").click();
    harness.run();
    assert_eq!(left(&mut harness), ["/pages/?reply=waiting"]);
    assert_eq!(opened_member(&harness), "tpm");
}

#[test]
fn 別の立体を押すと_板の中身がその者に替わり_読み直す() {
    let mut harness = opened(&board());
    press_member(&mut harness, "swe", egui::Modifiers::NONE);
    answer_member(&mut harness, "swe", &panel());
    press_member(&mut harness, "ops", egui::Modifiers::NONE);
    assert_eq!(opened_member(&harness), "ops");
    let empty = MemberPanel {
        messages: Section::Ready(Vec::new()),
        pages: Section::Ready(Vec::new()),
        reads: Section::Ready(None),
    };
    answer_member(&mut harness, "ops", &empty);
    // 前の者の中身を残さない。
    assert!(!has(&harness, "m-5 の本文"));
    assert!(has(&harness, "ありません"));
}

#[test]
fn 閉じるか_esc_で閉じ_esc_は選んだ道を先に外し_何も無い所の_2_度押しでは閉じない() {
    let mut harness = opened(&board());
    press_member(&mut harness, "swe", egui::Modifiers::NONE);
    answer_member(&mut harness, "swe", &panel());
    harness.get_by_label("閉じる").click();
    harness.run();
    assert_eq!(opened_member(&harness), "");
    assert!(has(&harness, "garden#7"));

    // 道を選んだまま板を開くと、Esc は道、板の順に 1 つずつ外す。
    let mut harness = opened(&with_routes(vec![walked("2", 3, false)]));
    let at = harness.state().trail_point("2").expect("跡を描いた");
    harness.event(egui::Event::PointerMoved(at));
    for pressed in [true, false] {
        harness.event(egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
    }
    harness.run();
    harness.run();
    press_member(&mut harness, "swe", egui::Modifiers::NONE);
    let route = |harness: &Harness<'_, App>| harness.state().status()["route"].clone();
    assert_eq!(
        (route(&harness), opened_member(&harness)),
        ("2".to_owned(), "swe".to_owned())
    );
    harness.key_press(egui::Key::Escape);
    harness.run();
    assert_eq!(
        (route(&harness), opened_member(&harness)),
        (String::new(), "swe".to_owned())
    );
    // 図の何も無い所を 2 度押しても、閉じない（全体が入る所へ戻るだけ）。
    let empty = harness.ctx.content_rect().center_bottom() - vec2(0.0, 30.0);
    for _ in 0..2 {
        for pressed in [true, false] {
            harness.event(egui::Event::PointerButton {
                pos: empty,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            });
        }
    }
    harness.run();
    assert_eq!(opened_member(&harness), "swe");
    harness.key_press(egui::Key::Escape);
    harness.run();
    assert_eq!(opened_member(&harness), "");
}

#[test]
fn 板に出しているメンバーが去れば_その事と時系列へのボタンだけを出す() {
    let mut harness = opened(&board());
    press_member(&mut harness, "swe", egui::Modifiers::NONE);
    answer_member(&mut harness, "swe", &panel());
    let mut next = board();
    if let Section::Ready(members) = &mut next.members {
        members.retain(|member| member.id != "swe");
    }
    noticed(&mut harness, &next);
    assert_eq!(opened_member(&harness), "swe");
    assert!(has(&harness, "このメンバーはもう居ません"));
    assert!(has(&harness, "時系列で見る"));
    assert!(!has(&harness, "直近のメッセージ"));
}

#[test]
fn 狭い窓では_一覧のいちばん上に積む() {
    let mut harness = opened_in(&board(), Lang::Ja, vec2(800.0, 1400.0));
    press_member(&mut harness, "swe", egui::Modifiers::NONE);
    answer_member(&mut harness, "swe", &panel());
    assert_eq!(opened_member(&harness), "swe");
    let top = |label: &str| harness.get_by_label(label).rect().top();
    assert!(top("時系列で見る") < top("花壇の案を選ぶ"));
    // 英語の画面でも、同じ所に英語で出す。
    let mut harness = opened_in(&board(), Lang::En, vec2(800.0, 1400.0));
    press_member(&mut harness, "swe", egui::Modifiers::NONE);
    answer_member(&mut harness, "swe", &panel());
    assert!(has(&harness, "Open in the timeline"));
    assert!(has(&harness, "Recent messages"));
}

#[test]
fn director_との道のメッセージは_課題でなくセッションへ移す() {
    let mut harness = opened(&board());
    left(&mut harness);
    harness.get_by_role_and_label(Kind::Link, "TPM").click();
    harness.run();
    harness.run();
    let route = Hop {
        task: Some("director".to_owned()),
        from_id: Some("tpm".to_owned()),
        to_id: Some("gone".to_owned()),
        ..hop("d-1", "ask-director", ["tpm", "director"], NOW - MINUTE)
    };
    let panel = MemberPanel {
        messages: Section::Ready(vec![route]),
        pages: Section::Ready(Vec::new()),
        reads: Section::Ready(None),
    };
    answer_member(&mut harness, "tpm", &panel);
    left(&mut harness);
    harness.get_by_label("d-1 の本文").click();
    harness.run();
    // 時系列に Director の課題の筋は無いので、相手が居なければ自分のセッション。
    assert_eq!(left(&mut harness), ["/timeline?session=tpm"]);
}

#[test]
fn 広い窓で板を開いている間も_新着の知らせが切れた事を出す() {
    let cut = "新着の知らせが切れています。つなぎ直しています";
    let mut harness = opened(&board());
    press_member(&mut harness, "swe", egui::Modifiers::NONE);
    answer_member(&mut harness, "swe", &panel());
    assert!(!has(&harness, cut));
    harness.state_mut().noticed(Notice::Closed);
    harness.run();
    assert_eq!(harness.query_all_by_label(cut).count(), 1);
}

#[test]
fn 右クリックの_menu_は立体でも名札でも今どおりで_板を開かない() {
    let mut harness = opened(&board());
    left(&mut harness);
    let cube = harness.state().member_point("swe").expect("立体を描いた");
    let tag = harness
        .get_by_role_and_label(Kind::Link, "TPM")
        .rect()
        .center();
    for (at, url) in [
        (cube, "/timeline?session=swe"),
        (tag, "/timeline?session=tpm"),
    ] {
        harness.event(egui::Event::PointerMoved(at));
        harness.run();
        for pressed in [true, false] {
            harness.event(egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Secondary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            });
        }
        harness.run();
        harness.get_by_label("新しいタブで開く").click();
        harness.run();
        harness.run();
        let effects = harness.state_mut().take_effects();
        assert_eq!(moves(&effects), [&Effect::Open(url.to_owned())], "{url}");
        assert_eq!(opened_member(&harness), "", "{url}");
    }
}

#[test]
fn 片付いた物の板をたたんだまま開いて閉じると_札に戻り_たたみ方を替えない() {
    let mut app = App::new(Lang::Ja, "/board", "");
    app.calm(true);
    app.restore(FOLDED, "done");
    answer_fetch(&mut app, BOARD, json(&board()));
    let mut harness = common::sized(app, vec2(1280.0, 1400.0));
    let card = "片付いた物（直近 24 時間）を開く";
    assert!(has(&harness, card));
    press_member(&mut harness, "swe", egui::Modifiers::NONE);
    let mut effects = answer_member(&mut harness, "swe", &panel());
    assert!(has(&harness, "時系列で見る") && !has(&harness, card));
    harness.get_by_label("閉じる").click();
    harness.run();
    harness.run();
    effects.extend(harness.state_mut().take_effects());
    assert!(has(&harness, card));
    assert!(
        !effects
            .iter()
            .any(|effect| matches!(effect, Effect::Save(..))),
        "{effects:?}"
    );
}

#[test]
fn 板に起動時に読んだ物の輪と行を出し_写しの在る行は新しいタブで写しを開く() {
    let mut harness = opened(&board());
    press_member(&mut harness, "swe", egui::Modifiers::NONE);
    answer_member(&mut harness, "swe", &panel());
    left(&mut harness);
    for label in [
        "起動時に読んだ物",
        "読むはずの物 3 のうち 1 を全部読んだ",
        "_shared/protocol.md",
        "圧縮の後に読み直していない",
        "一部だけ読んだ（12 / 400 行）",
        "写しなし（秘密の形に当たった）",
    ] {
        assert!(has(&harness, label), "{label}");
    }
    // 並べは印の順（読んでいない → 一部 → 読んだ → そのほか）。
    let top = |label: &str| harness.get_by_label_contains(label).rect().top();
    assert!(top("_shared/protocol.md") < top("software-engineer/SKILL.md"));
    assert!(top("software-engineer/SKILL.md") < top("claude/CLAUDE.md"));
    assert!(top("claude/CLAUDE.md") < top("garden/CLAUDE.md"));
    harness.get_by_label_contains("claude/CLAUDE.md").click();
    harness.run();
    assert_eq!(
        left(&mut harness),
        ["http://127.0.0.1:8801/p/reads/files/read-0123456789ab-1.txt"]
    );
    // 写しの無い行は押しても移らない。
    harness.get_by_label_contains("_shared/protocol.md").click();
    harness.run();
    assert!(left(&mut harness).is_empty());
}

#[test]
fn 照らしていないメンバーには_その訳を出す() {
    let mut harness = opened(&board());
    press_member(&mut harness, "swe", egui::Modifiers::NONE);
    let panel = MemberPanel {
        reads: Section::Ready(None),
        ..panel()
    };
    answer_member(&mut harness, "swe", &panel);
    assert!(has(&harness, "確かめていません"));
}

#[test]
fn 読んでいない依頼書の行は_押すとそのページを開く() {
    let mut harness = opened(&board());
    press_member(&mut harness, "swe", egui::Modifiers::NONE);
    let mut found = reads();
    found.rows.push(ReadRow {
        mark: Mark::Missing,
        kind: "brief".to_owned(),
        path: "~/p/brief-5.html".to_owned(),
        url: Some("http://127.0.0.1:8801/p/k/brief-5.html".to_owned()),
        lines: None,
        why: None,
        reason: None,
        read_at: None,
        copy: None,
        copy_note: None,
    });
    let panel = MemberPanel {
        reads: Section::Ready(Some(found)),
        ..panel()
    };
    answer_member(&mut harness, "swe", &panel);
    left(&mut harness);
    harness.get_by_label_contains("brief-5.html").click();
    harness.run();
    assert_eq!(
        left(&mut harness),
        ["http://127.0.0.1:8801/p/k/brief-5.html"]
    );
}

#[test]
fn 英語の画面では_照らしの節も英語で出す() {
    let mut harness = opened_in(&board(), Lang::En, vec2(1280.0, 1400.0));
    press_member(&mut harness, "swe", egui::Modifiers::NONE);
    answer_member(&mut harness, "swe", &panel());
    for label in [
        "Read at startup",
        "Read 1 of 3 expected files in full",
        "Not read again after a compaction",
    ] {
        assert!(has(&harness, label), "{label}");
    }
}
