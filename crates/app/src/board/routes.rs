//! 通った道（光の跡）の、画面の側の様子: 選んだ道・見た段・辿る光・古い道の取り寄せ。
//!
//! - 開いた時に動く物は無い。初めの答え・現況を開き直した後の答え・読み切れていなかった一覧が読み切れた答えでは、段を見た事に
//!   するだけで辿らない。辿るのは、それより後の答えで増えた段のうち、送って [`RECENT`] の内の物（つなぎ直して一度に現れた古い
//!   段は辿らない）。
//! - 辿るのは同時に 1 つ。1 つの答えで増えた段は、いちばん新しい 1 つだけ。最後に辿り始めて [`GATHER`] の内に増えた段は辿らない
//!   （辿り終えた後も、その間は辿らない）。
//! - 道の始まりが一覧の期間より前（[`Route::old`]）の道を選ぶと、道 1 つを server から取り寄せ、一覧に無い前の段を足す（一覧に
//!   在る段と持ち手は、一覧の物が勝つ。道の欄の無い相手の返事は、道の id では読めないので、一覧の物だけになる）。一覧の道が
//!   動いた時・現況を開き直した時・取り寄せが落ちた道を選び直した時は、取り寄せ直す。
use std::collections::HashSet;

use lightboard_core::board::{Flow, Member, tie_routes};
use lightboard_core::query;
use lightboard_core::routes::{Read, Route};
use lightboard_core::section::Section;
use lightboard_core::text::Text;

use crate::remote::{Failure, Remote};

/// 灰の跡を描く道の数（選んだ道を含めて、新しい順に）。
pub const DRAWN: usize = 10;
/// 1 度辿る長さ（秒）。
pub const RUN: f64 = 0.8;
/// 最後に辿り始めてから、増えた段を辿らない間（秒）。
const GATHER: f64 = 2.0;
/// 辿る段の、送ってからの古さの限り（ミリ秒）。
const RECENT: i64 = 60_000;

/// 辿っている段。
#[derive(Clone, Debug, PartialEq)]
pub struct Run {
    pub route: String,
    pub step: String,
    /// 辿り始めた時刻（秒）。
    pub start: f64,
}

#[derive(Default)]
pub struct Trails {
    /// 選んだ道の id。
    pub picked: Option<String>,
    /// 見た段の id（まだ答えを見ていなければ無い）。
    seen: Option<HashSet<String>>,
    /// 前の答えの一覧が、読み切れていなかったか。
    partial: bool,
    /// 次に描く時に辿り始める段（道の id と段の id）。
    pending: Option<(String, String)>,
    run: Option<Run>,
    /// 最後に辿り始めた時刻（秒）。
    started: Option<f64>,
    /// 取り寄せた古い道（server の答え）。
    pub old: Remote<Section<Read>>,
    /// 取り寄せた道の id と、その時の一覧の道の最後に動いた時刻。
    asked: Option<(String, i64)>,
    /// 取り寄せた道を今のメンバーに結び、一覧の道に前の段を足した物。
    merged: Option<Route>,
    /// 取り寄せる URL（app が読みに行く）。
    want: Option<String>,
}

/// 描く道: 選んだ道と、ほかの灰の跡と、描かない道の数。
pub struct Shown<'a> {
    pub picked: Option<&'a Route>,
    pub others: Vec<&'a Route>,
    pub more: usize,
    /// 選んだ古い道の、取り寄せの訳（取り寄せられなかった・一部だけ）。
    pub note: Option<Note>,
}

/// 古い道の取り寄せの訳。
#[derive(Clone, Debug, PartialEq)]
pub enum Note {
    /// message-records が道で絞れない（版が古いか読めない）。一覧で読めた所だけを描く。
    Unreadable,
    /// 読めなかった（網の誤りなど）。選び直すと取り寄せ直す。
    Failed(Text),
    /// 古い段を読み切れなかった。
    Partial,
}

impl Trails {
    /// 現況を開き直した。次の答えは、初めの答えと同じに扱う。取り寄せた古い道も捨てる（次の答えで取り寄せ直す）。
    pub fn moved(&mut self) {
        self.seen = None;
        self.pending = None;
        self.run = None;
        self.asked = None;
        self.merged = None;
    }

    /// 新しい答えの一覧を受ける。
    pub fn renew(&mut self, flow: &Flow, now: i64) {
        let steps = flow.routes.iter().flat_map(|route| {
            let steps = route.steps.iter();
            steps.map(move |step| (route, step))
        });
        let fresh = self.seen.is_some() && !(self.partial && !flow.partial);
        if let Some(seen) = self.seen.as_ref().filter(|_| fresh) {
            let new = steps.clone().filter(|(_, step)| !seen.contains(&step.id));
            let new = new.filter(|(_, step)| now - step.at < RECENT);
            if let Some((route, step)) = new.max_by_key(|(_, step)| step.at) {
                self.pending = Some((route.id.clone(), step.id.clone()));
            }
        }
        self.seen = Some(steps.map(|(_, step)| step.id.clone()).collect());
        self.partial = flow.partial;
        let picked = self.picked.as_ref();
        match flow.routes.iter().find(|route| Some(&route.id) == picked) {
            Some(route) => {
                self.ask(route);
                self.merge(route);
            }
            None => self.picked = None,
        }
    }

    /// 描く前に、待っている段を辿り始め、終わった物を片付ける。動きを減らす時は、辿らない。
    pub fn start(&mut self, time: f64, calm: bool) {
        let pending = self.pending.take();
        if calm {
            self.run = None;
            return;
        }
        self.run.take_if(|run| time - run.start >= RUN);
        let Some((route, step)) = pending else { return };
        if self.started.is_some_and(|started| time - started < GATHER) {
            return;
        }
        self.started = Some(time);
        self.run = Some(Run {
            route,
            step,
            start: time,
        });
    }

    /// 辿っている段と、進み（0〜1。ゆっくり着く）。
    pub fn running(&self, time: f64) -> Option<(&Run, f32)> {
        let run = self.run.as_ref()?;
        let t = ((time - run.start) / RUN).clamp(0.0, 1.0) as f32;
        Some((run, 1.0 - (1.0 - t).powi(3)))
    }

    /// 道を選ぶ（選んでいた道なら外す）。古い道なら、取り寄せる（前の取り寄せが落ちていれば、取り寄せ直す）。
    pub fn pick(&mut self, route: &Route) {
        if self.picked.as_deref() == Some(route.id.as_str()) {
            self.picked = None;
            return;
        }
        self.picked = Some(route.id.clone());
        if self.failed().is_some() {
            self.asked = None;
        }
        self.ask(route);
        self.merge(route);
    }

    /// 古い道 `route` を、まだ取り寄せていないか、取り寄せた後に一覧の道が動いていれば、取り寄せる。
    fn ask(&mut self, route: &Route) {
        let now = (route.id.clone(), route.last);
        if !route.old || self.asked.as_ref() == Some(&now) {
            return;
        }
        if self.asked.as_ref().is_none_or(|(id, _)| *id != route.id) {
            self.merged = None;
        }
        self.asked = Some(now);
        self.want = Some(format!("/api/board/routes/{}", query::encode(&route.id)));
    }

    /// 取り寄せた道の、一覧の道 `route` に無い前の段を足す（一覧の段と持ち手が勝つ）。
    fn merge(&mut self, route: &Route) {
        let fetched = match self.old.data() {
            Some(Section::Ready(Read {
                route: Some(fetched),
                ..
            })) if route.old && fetched.id == route.id => fetched,
            _ => return,
        };
        let first = route.steps.first().map_or(route.last, |step| step.at);
        let known: HashSet<&str> = route.steps.iter().map(|step| step.id.as_str()).collect();
        let before = fetched
            .steps
            .iter()
            .filter(|step| step.at < first && !known.contains(step.id.as_str()));
        let mut steps: Vec<_> = before.cloned().collect();
        if let Some(last) = steps
            .last_mut()
            .filter(|last| last.held.is_none() && !last.to.pm)
        {
            last.held = Some(first - last.at);
        }
        steps.extend(route.steps.iter().cloned());
        self.merged = Some(Route {
            steps,
            ..route.clone()
        });
    }

    /// 取り寄せる URL（app が 1 度読みに行く）。
    pub fn take_want(&mut self) -> Option<String> {
        self.want.take()
    }

    /// 読みの答えを受ける。取り寄せた道なら、今のメンバーに結び、一覧の道に足す。
    pub fn answered(
        &mut self,
        id: u64,
        answer: &Result<Vec<u8>, Failure>,
        members: &[Member],
        flow: Option<&Flow>,
    ) {
        if !self.old.answered(id, answer) {
            return;
        }
        if let Some(Section::Ready(Read {
            route: Some(route), ..
        })) = self.old.data_mut()
        {
            tie_routes(std::slice::from_mut(route), members);
        }
        let picked = self.picked.as_ref();
        let listed =
            flow.and_then(|flow| flow.routes.iter().find(|route| Some(&route.id) == picked));
        if let Some(route) = listed.cloned() {
            self.merge(&route);
        }
    }

    /// 取り寄せの落ちた訳（網の誤りなど）。
    fn failed(&self) -> Option<Text> {
        self.old.failed().cloned()
    }

    /// 描く道を選ぶ。
    pub fn shown<'a>(&'a self, flow: &'a Flow) -> Shown<'a> {
        let routes = &flow.routes;
        let near = routes.iter().take(DRAWN);
        let picked = routes
            .iter()
            .find(|route| Some(&route.id) == self.picked.as_ref());
        let old = picked.filter(|route| route.old);
        let merged = self
            .merged
            .as_ref()
            .filter(|merged| old.is_some_and(|route| route.id == merged.id));
        let note = old.and_then(|_| {
            if let Some(why) = self.failed() {
                return Some(Note::Failed(why));
            }
            match self.old.data() {
                Some(Section::Failed(_)) => Some(Note::Unreadable),
                Some(Section::Ready(read)) if read.partial && merged.is_some() => {
                    Some(Note::Partial)
                }
                _ => None,
            }
        });
        Shown {
            picked: merged.or(picked),
            others: near
                .filter(|route| Some(&route.id) != self.picked.as_ref())
                .collect(),
            more: routes.len().saturating_sub(DRAWN),
            note,
        }
    }
}

#[cfg(test)]
mod tests {
    use lightboard_core::routes::{End, Step};

    use super::*;

    const NOW: i64 = 1_800_000_000_000;

    fn end(name: &str) -> End {
        End {
            name: name.to_owned(),
            project: "w-garden".to_owned(),
            pm: false,
            id: Some(name.to_owned()),
        }
    }

    /// 道 `id` の段（`ats` は、今からの秒）。
    fn route(id: &str, ats: &[i64]) -> Route {
        let steps = ats.iter().enumerate().map(|(n, at)| Step {
            id: format!("{id}-{n}"),
            heading: "ask-tpm".to_owned(),
            from: end("swe"),
            to: end("tpm"),
            at: NOW + at * 1000,
            held: None,
            estimated: false,
            dotted: false,
        });
        Route {
            id: id.to_owned(),
            project: "w-garden".to_owned(),
            key: Some("APP-1".to_owned()),
            steps: steps.collect(),
            holder: None,
            last: NOW + ats.iter().max().copied().unwrap_or_default() * 1000,
            old: false,
        }
    }

    fn flow(routes: Vec<Route>) -> Flow {
        Flow {
            routes,
            ..Flow::default()
        }
    }

    /// 答えを受けて、時刻 `time` に描く。返すのは、辿っている段の id。
    fn after(trails: &mut Trails, flow: &Flow, time: f64) -> Option<String> {
        trails.renew(flow, NOW);
        trails.start(time, false);
        trails.running(time).map(|(run, _)| run.step.clone())
    }

    #[test]
    fn 初めの答えと_開き直した後の答えでは辿らず_後で増えた段だけを_1_度辿る() {
        let mut trails = Trails::default();
        let one = flow(vec![route("r", &[-30])]);
        assert_eq!(after(&mut trails, &one, 0.0), None, "初めの答え");
        assert_eq!(after(&mut trails, &one, 1.0), None, "同じ答えの読み直し");
        let two = flow(vec![route("r", &[-30, -5])]);
        assert_eq!(after(&mut trails, &two, 2.0).as_deref(), Some("r-1"));
        let done = 2.0 + RUN + 0.01;
        trails.start(done, false);
        assert!(trails.running(done).is_none(), "{RUN} 秒で終わる");
        trails.moved();
        let three = flow(vec![route("r", &[-30, -5, -1])]);
        assert_eq!(after(&mut trails, &three, 10.0), None, "開き直した後の答え");
    }

    #[test]
    fn 読み切れていなかった一覧が読み切れた答えと_古い段は辿らない() {
        let mut trails = Trails::default();
        let partial = Flow {
            partial: true,
            ..flow(vec![route("r", &[-30])])
        };
        after(&mut trails, &partial, 0.0);
        assert_eq!(
            after(&mut trails, &flow(vec![route("r", &[-30, -5])]), 1.0),
            None
        );
        // つなぎ直して、送って 1 分より前の段が一度に現れた。
        let late = flow(vec![route("r", &[-30, -5, -90])]);
        assert_eq!(after(&mut trails, &late, 2.0), None);
    }

    #[test]
    fn 辿るのは同時に_1_つで_最後に辿り始めて_2_秒の内に増えた段は辿らず_動きを減らす時は辿らない()
    {
        let mut trails = Trails::default();
        after(&mut trails, &flow(vec![route("r", &[-30])]), 0.0);
        let two = flow(vec![route("r", &[-30, -5, -4])]);
        assert_eq!(
            after(&mut trails, &two, 1.0).as_deref(),
            Some("r-2"),
            "新しい 1 つ"
        );
        let three = flow(vec![route("r", &[-30, -5, -4, -3])]);
        assert_eq!(
            after(&mut trails, &three, 1.5).as_deref(),
            Some("r-2"),
            "辿っている間"
        );
        // 辿り終えた後（0.8 秒より後）も、辿り始めて 2 秒の内は辿らない。
        let four = flow(vec![route("r", &[-30, -5, -4, -3, -2])]);
        assert_eq!(
            after(&mut trails, &four, 2.2),
            None,
            "辿り終えた後の 1.2 秒"
        );
        let five = flow(vec![route("r", &[-30, -5, -4, -3, -2, -1])]);
        assert_eq!(
            after(&mut trails, &five, 3.1).as_deref(),
            Some("r-5"),
            "2 秒の後"
        );
        let six = flow(vec![route("r", &[-30, -5, -4, -3, -2, -1, 0])]);
        trails.renew(&six, NOW);
        trails.start(9.0, true);
        assert!(trails.running(9.0).is_none());
    }
    /// 古い道 `id` の取り寄せに、`answer` を返す。
    fn fetched(trails: &mut Trails, flow: &Flow, answer: Result<Vec<u8>, Failure>) {
        let url = trails.take_want().expect("取り寄せていない");
        trails.old.fetch(1, &url);
        trails.answered(1, &answer, &[], Some(flow));
    }

    fn ok(read: Section<Read>) -> Result<Vec<u8>, Failure> {
        Ok(serde_json::to_vec(&read).unwrap())
    }

    #[test]
    fn 押すと選び_もう_1_度で外し_古い道は動いた時と開き直した時と落ちた後に取り寄せ直す() {
        let mut trails = Trails::default();
        let old = Route {
            old: true,
            ..route("r/1", &[-30])
        };
        let listed = flow(vec![old.clone()]);
        trails.renew(&listed, NOW);
        trails.pick(&old);
        assert_eq!(trails.picked.as_deref(), Some("r/1"));
        assert_eq!(
            trails.take_want().as_deref(),
            Some("/api/board/routes/r%2F1")
        );
        trails.pick(&old);
        assert_eq!(trails.picked, None);
        trails.pick(&old);
        assert_eq!(trails.take_want(), None, "動いていなければ取り寄せ直さない");
        // 一覧の道に段が増えた。
        let moved = Route {
            old: true,
            ..route("r/1", &[-30, -5])
        };
        trails.renew(&flow(vec![moved.clone()]), NOW);
        assert!(trails.take_want().is_some(), "動いた道");
        trails.moved();
        trails.renew(&flow(vec![moved.clone()]), NOW);
        assert!(trails.take_want().is_some(), "開き直した");
        // 落ちたら、選び直しで取り寄せ直す。
        trails.old.fetch(2, "/api/board/routes/r%2F1");
        trails.answered(2, &Err(Failure::Unreachable), &[], None);
        let shown_note = trails.shown(&flow(vec![moved.clone()])).note;
        assert!(
            matches!(shown_note, Some(Note::Failed(_))),
            "{shown_note:?}"
        );
        trails.pick(&moved);
        trails.pick(&moved);
        assert!(trails.take_want().is_some(), "落ちた後の選び直し");
        let new = route("n", &[-10]);
        trails.pick(&new);
        assert_eq!(trails.take_want(), None, "新しい道は一覧で足りる");
    }

    #[test]
    fn 取り寄せた古い道は_一覧に無い前の段だけを足し_一覧の段と持ち手が勝つ() {
        let mut trails = Trails::default();
        let mut listed = Route {
            old: true,
            holder: None,
            ..route("r", &[-30, -20])
        };
        listed.steps[1].dotted = true;
        let flow = flow(vec![listed.clone()]);
        trails.renew(&flow, NOW);
        trails.pick(&listed);
        // 取り寄せた道: 前の段 2 つと、一覧の段（欄の無い点線の段は無い）・まだ持っている形。
        let mut far = route("r", &[-90, -60, -30]);
        far.steps[0].id = "r-a".to_owned();
        far.steps[1].id = "r-b".to_owned();
        far.steps[1].held = None;
        far.holder = Some(end("swe"));
        fetched(
            &mut trails,
            &flow,
            ok(Section::Ready(Read {
                route: Some(far),
                partial: true,
            })),
        );
        let shown = trails.shown(&flow);
        let route = shown.picked.unwrap();
        let ids: Vec<&str> = route.steps.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(ids, ["r-a", "r-b", "r-0", "r-1"]);
        assert_eq!(
            route.steps[1].held,
            Some(30_000),
            "足した段は、一覧の初めの段まで持つ"
        );
        assert!(route.steps[3].dotted, "一覧の点線の段が残る");
        assert!(route.holder.is_none(), "一覧の持ち手が勝つ");
        assert_eq!(shown.note, Some(Note::Partial));
    }
    #[test]
    fn 描くのは新しい_10_本までで_ほかは数だけ_一覧から消えた道は外す() {
        let mut trails = Trails::default();
        let routes: Vec<Route> = (0..13).map(|n| route(&format!("r{n}"), &[-n])).collect();
        let many = flow(routes.clone());
        trails.renew(&many, NOW);
        trails.pick(&routes[2]);
        let shown = trails.shown(&many);
        assert_eq!(shown.picked.map(|r| r.id.as_str()), Some("r2"));
        assert_eq!(shown.others.len(), DRAWN - 1);
        assert_eq!(shown.more, 3);
        trails.renew(&flow(routes[3..].to_vec()), NOW);
        assert_eq!(trails.picked, None);
    }
}
