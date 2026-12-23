//! 時間の軸: 見えている範囲と、目盛り。広げる・ずらすを、いつも全体の中に収める。
use crate::clock;

/// 見えている範囲（UNIX のミリ秒。`from` < `to`）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Axis {
    pub from: i64,
    pub to: i64,
}

/// 目盛り 1 つ。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tick {
    pub at: i64,
    /// 日の境なら月と日、ほかは時と分（日本の時刻）。日の境が 1 つも無ければ、初めの物には両方。
    pub label: String,
}

const MINUTE: i64 = 60_000;
const HOUR: i64 = 60 * MINUTE;
const DAY: i64 = 24 * HOUR;

/// いちばん狭い範囲。
const LEAST: i64 = 5 * MINUTE;

/// 目盛りの刻み。
const STEPS: [i64; 13] = [
    MINUTE,
    2 * MINUTE,
    5 * MINUTE,
    10 * MINUTE,
    30 * MINUTE,
    HOUR,
    2 * HOUR,
    3 * HOUR,
    6 * HOUR,
    12 * HOUR,
    DAY,
    2 * DAY,
    7 * DAY,
];

impl Axis {
    /// 範囲（狭すぎれば、`to` を後ろへ延ばす）。
    pub fn new(from: i64, to: i64) -> Self {
        Self {
            from,
            to: to.max(from + LEAST),
        }
    }

    pub fn span(self) -> i64 {
        self.to - self.from
    }

    /// 時刻の所（頭が 0、終わりが 1。範囲の外なら、その外の数）。
    pub fn place(self, at: i64) -> f64 {
        (at - self.from) as f64 / self.span() as f64
    }

    /// 所の時刻。
    pub fn at(self, place: f64) -> i64 {
        self.from + (place * self.span() as f64).round() as i64
    }

    /// `place` の時刻を動かさずに、`by` 倍に広げた範囲（1 より大きければ、細かく見える）。
    pub fn zoomed(self, place: f64, by: f64, whole: Self) -> Self {
        let span = (self.span() as f64 / by).round() as i64;
        let span = span.clamp(LEAST, whole.span());
        let from = self.at(place) - (place * span as f64).round() as i64;
        Self {
            from,
            to: from + span,
        }
        .within(whole)
    }

    /// `by`（幅を 1 とした長さ）だけ、後の時刻へずらした範囲。
    pub fn moved(self, by: f64, whole: Self) -> Self {
        let by = self.at(by) - self.from;
        Self {
            from: self.from + by,
            to: self.to + by,
        }
        .within(whole)
    }

    /// 前と後ろに余白を足した範囲。
    pub fn around(self, whole: Self) -> Self {
        let margin = self.span() / 10;
        Self {
            from: self.from - margin,
            to: self.to + margin,
        }
        .within(whole)
    }

    /// `whole` の中へ、幅を変えずにずらした物（`whole` より広ければ `whole`）。
    pub fn within(self, whole: Self) -> Self {
        if self.span() >= whole.span() {
            return whole;
        }
        let from = self.from.clamp(whole.from, whole.to - self.span());
        Self {
            from,
            to: from + self.span(),
        }
    }

    /// 目盛り。`most` 個より多くならない、いちばん細かい刻み（日本の時刻の切りのよい所）。
    pub fn ticks(self, most: usize) -> Vec<Tick> {
        let fits = |step: &&i64| usize::try_from(self.span() / **step).is_ok_and(|n| n < most);
        let last = STEPS[STEPS.len() - 1];
        let step = STEPS.iter().find(fits).copied().unwrap_or_else(|| {
            // 週でも多すぎる時は、週の何倍か。
            last * (self.span() / last / (most.max(1) as i64) + 1)
        });
        let offset = i64::from(clock::OFFSET.whole_seconds()) * 1000;
        let first = (self.from + offset).div_euclid(step) * step - offset;
        let midnight = |at: i64| (at + offset).rem_euclid(DAY) == 0;
        let places = (0..).map(|n| first + n * step);
        let places = places.skip_while(|at| *at < self.from);
        let places: Vec<i64> = places.take_while(|at| *at <= self.to).collect();
        // 日の境が見えない時は、何日か分かるように、初めの目盛りに日も書く。
        let no_day = !places.iter().any(|at| midnight(*at));
        let labels = places.iter().enumerate().map(|(n, at)| {
            let short = clock::short(*at);
            match short.split_once(' ') {
                Some((day, _)) if midnight(*at) => day.to_owned(),
                Some((_, time)) if n > 0 || !no_day => time.to_owned(),
                _ => short,
            }
        });
        let ticks = labels.zip(&places);
        ticks.map(|(label, at)| Tick { at: *at, label }).collect()
    }
}
