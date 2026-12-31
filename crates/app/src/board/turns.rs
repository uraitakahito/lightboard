//! 答える番（だれが・だれに・何を待つか）の、図と一覧に共通の決まり。
use egui::Color32;
use lightboard_core::board::{Board, Member, Pace, Task, Turn, WaitKind};
use lightboard_core::org::Tier;
use lightboard_core::pages::Page;
use lightboard_core::tasks::Answerer;

use super::plan::role;
use crate::i18n::t;
use crate::network::stage::Role;

/// 答える者の色（図の地はいつも暗いので、役割の色）。ほかの project の TPM メンバーも TPM の色、Director は Director の色（どちらも
/// 線を破線にして見分ける）。
pub fn color(answerer: Answerer) -> Color32 {
    match answerer {
        Answerer::Pm => Role::Human.color(),
        Answerer::Review => Role::StaffEngineer.color(),
        Answerer::Tpm | Answerer::OtherTpm => Role::Tpm.color(),
        Answerer::Director => Role::Director.color(),
    }
}

/// ほかの project の TPM メンバーか Director への番（図の線を破線にし、TPM メンバー自身の待ちに出す）。
pub fn across(answerer: Answerer) -> bool {
    matches!(answerer, Answerer::OtherTpm | Answerer::Director)
}

/// メンバー `member` の、返事の無い頼み（`turns` の並びで最初の 1 つ）。名札の「答えを待つ」と、浮く段（[`super::plan::lift`]）の
/// 両方がこれで選ぶので、頼みが 2 つ以上あっても同じ 1 つを読む。
pub fn asking<'a>(turns: impl IntoIterator<Item = &'a Turn>, member: &Member) -> Option<&'a Turn> {
    turns
        .into_iter()
        .find(|turn| turn.from_id.as_deref() == Some(&member.id))
}

/// 頼みの答える者で決まる、浮く段（1〜3）と糸の色の役（線の色 [`color`] と同じ役）: CEO 3・TPM とほかの TPM と Director 2・
/// レビュー 1。
pub fn level(answerer: Answerer) -> (u8, Role) {
    match answerer {
        Answerer::Pm => (3, Role::Human),
        Answerer::Tpm | Answerer::OtherTpm => (2, Role::Tpm),
        Answerer::Director => (2, Role::Director),
        Answerer::Review => (1, Role::StaffEngineer),
    }
}

/// 頼み `turn`（課題 `task` の）の、返事待ちのページ（CEO への確認は CEO の返事待ち、レビューはレビューの依頼書）。左の一覧が
/// 行にするのと同じ結び（同じ project と課題の Key）。ほかの答える者の頼みには、ページを結ばない。
pub fn page_of<'a>(board: &'a Board, task: &Task, turn: &Turn) -> Option<&'a Page> {
    let shelf = board.pages.ready()?;
    let pages = match turn.answerer {
        Answerer::Pm => &shelf.waiting,
        Answerer::Review => &shelf.reviews,
        _ => return None,
    };
    pages
        .iter()
        .find(|page| page.project == task.project && page.key == task.key)
}

/// 今の答える番の全部。
pub fn all(board: &Board) -> impl Iterator<Item = &Turn> {
    let flow = board.messages.ready();
    let tasks = flow.into_iter().flat_map(|flow| &flow.tasks);
    tasks.flat_map(|task| &task.turns)
}

/// 番を残らず読めたか（メッセージが読めて、期間を読み切れている）。読めなければ、開いた頼みが無いとは言えない。
pub fn complete(board: &Board) -> bool {
    board.messages.ready().is_some_and(|flow| !flow.partial)
}

/// 控えのメンバー: 自分の待ちが TPM の答え待ちで、自分の開いた頼みが無い（仕事を終えて、次の依頼を待つ）。TPM メンバーは入れない。
/// 番を残らず読めない時は分からないので、`None`。
pub fn standby(board: &Board) -> Option<Vec<&Member>> {
    let members = board.members.ready()?.iter();
    let members = members.filter(|member| is_standby(board, member));
    complete(board).then(|| members.collect())
}

/// [`standby`] の 1 人分（番を残らず読めない時と、手を動かしている時は、控えとしない。依頼書を受けた直後は、待ちの字がまだ
/// 「TPM の答え待ち」のことがある）。
pub fn is_standby(board: &Board, member: &Member) -> bool {
    let waits = member
        .wait
        .as_ref()
        .is_some_and(|wait| wait.kind == WaitKind::Tpm);
    let asking = asking(all(board), member).is_some();
    let busy = member.pace == Pace::Busy;
    complete(board)
        && waits
        && !asking
        && !busy
        && !matches!(role(member), Role::Tpm | Role::Director)
}

/// 答える者が `answerer`（CEO かレビュー）の番のうち、同じ課題の返事待ちのページ（`pages`）が無い物。数と一覧は、
/// ページ（答える者が読む物）と、ページの無い番を合わせて数える（ふだんは頼みにページが付くので、ページだけになる）。
pub fn without_page<'a>(
    board: &'a Board,
    answerer: Answerer,
    pages: &[Page],
) -> Vec<(&'a Task, &'a Turn)> {
    let flow = board.messages.ready();
    let tasks = flow.into_iter().flat_map(|flow| &flow.tasks);
    let pairs = tasks.flat_map(|task| task.turns.iter().map(move |turn| (task, turn)));
    let covered = |task: &Task| {
        pages
            .iter()
            .any(|p| p.project == task.project && p.key == task.key)
    };
    let found = pairs.filter(|(task, turn)| turn.answerer == answerer && !covered(task));
    found.collect()
}

/// CEO が答える番の数（返事待ちのページと、ページの無い CEO への問い）。
pub fn pm_owed(board: &Board) -> usize {
    let pages = board
        .pages
        .ready()
        .map_or(&[][..], |shelf| shelf.waiting.as_slice());
    pages.len() + without_page(board, Answerer::Pm, pages).len()
}

/// TPM・Director の札に添える、CEO が答える番の数（t-baw9）。[`pm_owed`] と同じ定めを、札のメンバーの組織の名
/// （`Member.org`。roster は組織でない project でも状態の folder の名を書き、それは置き場のページの project と同じ名）で絞る。
/// 同じ組織の上のメンバー（Director）を持つ者（組織の部下の TPM）は、CEO への確認が上を通るので 0。org の無い行（tpm.org を
/// 書かない前の版のセッション）は数が分からないので無い（札は今の字のまま）。
pub fn pm_owed_by(board: &Board, member: &Member) -> Option<usize> {
    let org = member.org.as_deref()?;
    let members = board.members.ready().map_or(&[][..], Vec::as_slice);
    let under = member.lead.as_deref().is_some_and(|lead| {
        members
            .iter()
            .any(|boss| boss.id == lead && boss.org.as_deref() == Some(org))
    });
    if under {
        return Some(0);
    }
    let pages = board
        .pages
        .ready()
        .map_or(&[][..], |shelf| shelf.waiting.as_slice());
    let own = pages.iter().filter(|page| page.project == org).count();
    let bare = without_page(board, Answerer::Pm, pages);
    Some(own + bare.iter().filter(|(task, _)| task.project == org).count())
}

/// ほかの project の TPM メンバーの呼び名（宛先の project が記録に無ければ「ほかの project の TPM」。答える者が組織の段の
/// Director なら「Director」）。`shared` は、project の名の省く頭。
pub fn other_name(turn: &Turn, shared: &str, board: &Board) -> String {
    let members = board.members.ready().map_or(&[][..], Vec::as_slice);
    let to = turn.to_id.as_deref();
    let director = members
        .iter()
        .any(|member| Some(member.id.as_str()) == to && member.tier == Some(Tier::Director));
    if director {
        return t("way-director");
    }
    match turn.to_project.as_deref() {
        Some(project) => {
            let project = project.strip_prefix(shared).unwrap_or(project);
            format!("TPM {project}")
        }
        None => t("way-other-tpm"),
    }
}

#[cfg(test)]
mod tests {
    use lightboard_core::board::Shelf;
    use lightboard_core::section::Section;
    use lightboard_core::text::Text;

    use super::*;

    fn member(id: &str, org: Option<&str>, lead: Option<&str>) -> Member {
        Member {
            id: id.to_owned(),
            name: format!("{id}.1"),
            role: Some("tpm".to_owned()),
            project: org.map(str::to_owned),
            org: org.map(str::to_owned),
            task: None,
            address: None,
            lead: lead.map(str::to_owned),
            tier: None,
            model: None,
            effort: None,
            since: 0,
            active: None,
            wait: None,
            still: None,
            pace: Pace::Quiet,
        }
    }

    fn page(project: &str) -> Page {
        Page {
            path: format!("/{project}/K-1/confirm-1.html"),
            project: project.to_owned(),
            key: "K-1".to_owned(),
            kind: "confirm".to_owned(),
            n: "1".to_owned(),
            title: String::new(),
            role: "software-engineer".to_owned(),
            workspace: String::new(),
            created_at: 0,
            sender: None,
            reply: None,
            verdict: None,
            targets: Vec::new(),
        }
    }

    fn failed<T>() -> Section<T> {
        Section::Failed(Text::Plain("読めない".to_owned()))
    }

    #[test]
    fn 名札の確認の数は_組織ごとに数え_同じ組織の部下は_0_で_org_の無い者は分からない() {
        // 図の TPM・Director の名札が「確認 N 件」に使う数（t-baw9。前は一覧の板の行の試験が見ていた。AI-134）。
        let board = Board {
            now: 0,
            members: Section::Ready(vec![
                member("boss", Some("w-garden"), None),
                member("tpm", Some("w-garden"), Some("boss")),
                member("tpm-2", Some("w-pond"), Some("boss")),
                member("old", None, None),
            ]),
            messages: failed(),
            pages: Section::Ready(Shelf {
                waiting: vec![page("w-garden"), page("w-pond")],
                ..Shelf::default()
            }),
            ci: None,
            work: failed(),
        };
        let members = board.members.ready().unwrap();
        let owed: Vec<_> = members.iter().map(|m| pm_owed_by(&board, m)).collect();
        // Director は自分の組織の確認、その部下の TPM は 0、ほかの組織の TPM は自分の組織の確認、前の版の行は分からない。
        assert_eq!(owed, [Some(1), Some(0), Some(1), None]);
    }
}
