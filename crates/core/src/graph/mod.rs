//! 時系列（`GET /api/network/lanes`）の答えと、その計算。時刻は UNIX のミリ秒、額は 100 万分の 1 ドル。
pub mod ci;
pub mod lanes;
pub mod panel;
pub mod presence;

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::org::Org;
use crate::period::Window;
use crate::section::Section;
use ci::Ci;
use lanes::{Costs, Edge, Lane, Placed, Row, Session};

/// `GET /api/network/lanes` の答え。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Graph {
    /// castlist が読み始めた時刻。
    pub as_of: i64,
    /// 答えを組んだ時刻。
    pub now: i64,
    pub window: Window,
    /// 目盛りの間と、窓の中の目盛り（日本の時刻の切りのよい所）。
    pub step: i64,
    pub ticks: Vec<i64>,
    /// 課題の筋（始めの順）。
    pub lanes: Vec<Lane>,
    /// 筋のセッションと、軸のセッション（最初の登場の順。人は終わり）。
    pub sessions: Vec<Session>,
    /// 両端が `sessions` に在る線。
    pub edges: Vec<Edge>,
    /// 課題も役割も分からず、筋にも軸にも置けなかったセッションの数。
    pub unplaced: usize,
    /// セッションが多すぎて、読み切れなかった。
    pub truncated: bool,
    /// 額。出せない時は訳で、`lanes` と `sessions` の額はみな 0。
    pub cost: Section<Cost>,
    /// CI の記録。actions-stopwatch に聞く先の設定が無ければ無い。
    pub ci: Option<Section<Ci>>,
}

/// 額の計。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Cost {
    /// 額を足した期間（図の期間を、時の境に広げた物）。
    pub window: Window,
    /// `sessions` の額の和。
    pub total: i64,
}

const DAY: i64 = 86_400_000;

/// 期間が無い時の長さ。
const DEFAULT_SPAN: i64 = DAY;

/// 引数から決める期間。始めだけなら今まで（短ければ [`DEFAULT_SPAN`] の長さ）、終わりだけならその前の [`DEFAULT_SPAN`]、どちらも
/// 無ければ直近の [`DEFAULT_SPAN`]。終わりが始めより後でなければ無い。
pub fn window(from: Option<i64>, to: Option<i64>, now: i64) -> Option<Window> {
    let to = to.unwrap_or_else(|| from.map_or(now, |from| now.max(from + DEFAULT_SPAN)));
    let from = from.unwrap_or(to - DEFAULT_SPAN);
    (from < to).then_some(Window { from, to })
}

/// セッションの稼働した間から決める期間（`end` は、稼働中なら無い）。1 日より短ければ前へ広げ、7 日より長ければ終わりの 7 日。
pub fn window_of(start: i64, end: Option<i64>, now: i64) -> Window {
    let to = end.map_or(now, |end| end.min(now));
    Window {
        from: start.clamp(to - 7 * DAY, to - DAY),
        to,
    }
}

/// 上流から読んだ物。
#[derive(Clone, Debug)]
pub struct Source {
    pub window: Window,
    pub now: i64,
    pub as_of: i64,
    pub rows: Vec<Row>,
    pub edges: Vec<Edge>,
    pub truncated: bool,
    pub costs: Section<Costs>,
    pub ci: Option<Section<ci::Source>>,
    /// 組織の段の設定（Director の印を付ける）。
    pub org: Org,
}

/// 読んだ物から、答えを組む。
pub fn build(source: Source) -> Graph {
    let Source { window, now, .. } = source;
    let Placed {
        lanes,
        mut sessions,
        edges,
        unplaced,
        cost,
    } = lanes::build(&source.rows, &source.edges, window, now, source.costs);
    let ci = source.ci.map(|ci| {
        // 筋の Key と、筋のセッションの外へ書く名（筋の始めの順。同じ名の筋がいくつも在れば、先に始まった筋に結ぶ）。
        let external: HashMap<&str, &str> = source
            .rows
            .iter()
            .filter_map(|row| Some((row.id.as_str(), row.external_key.as_deref()?)))
            .collect();
        let external = &external;
        let own = lanes
            .iter()
            .map(|lane| (lane.key.as_str(), lane.key.as_str()));
        let named = lanes.iter().flat_map(move |lane| {
            let key = lane.key.as_str();
            let ids = lane.sessions.iter();
            ids.filter_map(move |id| Some((*external.get(id.as_str())?, key)))
        });
        ci.map(|ci| ci::build(&ci, window, now, own.chain(named)))
    });
    mark_director(&mut sessions, &source.rows, &source.org);
    Graph {
        as_of: source.as_of,
        now,
        window,
        step: lanes::tick_step(window),
        ticks: lanes::ticks(window),
        lanes,
        sessions,
        edges,
        unplaced,
        truncated: source.truncated,
        cost,
        ci,
    }
}

/// 組織の段: 上に立つ project の folder（[`Org::director_folder`]）の、役割が TPM のセッションに Director の印を付ける。
fn mark_director(sessions: &mut [Session], rows: &[Row], org: &Org) {
    fn folder(row: &Row) -> Option<&str> {
        row.labels.get("tpm.project").map(String::as_str)
    }
    // 今居るセッションから決め（現況と同じ）、今居なければ期間の中のみなから決める（前の期間を見る時）。
    let present = rows.iter().filter(|row| row.present).filter_map(folder);
    let all = rows.iter().filter_map(folder);
    let Some(director) = org
        .director_folder(present)
        .or_else(|| org.director_folder(all))
    else {
        return;
    };
    let director = director.trim_end_matches('/');
    let ids: Vec<&str> = rows
        .iter()
        .filter(|row| {
            let here = folder(row).map(|f| f.trim_end_matches('/'));
            row.role() == Some("tpm") && here == Some(director)
        })
        .map(|row| row.id.as_str())
        .collect();
    let named = rows.iter().filter(|row| row.role() == Some("director"));
    let ids: Vec<&str> = ids
        .into_iter()
        .chain(named.map(|row| row.id.as_str()))
        .collect();
    for session in sessions {
        session.director = ids.contains(&session.id.as_str());
    }
}
