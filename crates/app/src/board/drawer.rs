//! 現況のメンバーの板: 図のメンバーを押すと、右の片付いた物の板の所に引き出す、その者の詳しい板。
//!
//! 名・待ち・課題は手元の現況の答え（`/api/board`）から出し、直近のメッセージとページだけを `/api/board/members/{id}` で読む。
//! 開いた時・別の者に替えた時に読み、開いている間は、現況を読み直した時に [`AGAIN`] 秒に 1 度まで読み直す。開き閉じは覚えない
//! （URL にも載せない。読み直すと閉じている）。
use lightboard_core::board::MemberPanel;
use lightboard_core::query;

use crate::remote::Remote;

/// 右から滑り込む長さ（秒）。
const SLIDE: f64 = 0.2;
/// 開いている間に、読み直しを空ける長さ（秒）。
const AGAIN: f64 = 10.0;

/// 板の様子。
#[derive(Default)]
pub struct Drawer {
    /// 板に出しているメンバーのセッションの id（閉じていれば無い）。
    id: Option<String>,
    /// 直近のメッセージとページ。
    pub read: Remote<MemberPanel>,
    /// 閉じた所から開いた時刻（滑り込みの始まり。開いた後の初めての描きで入れる）。
    opened: Option<f64>,
    /// 最後に読みに行った時刻。
    asked: Option<f64>,
    /// 開いた・替えたので、すぐ読む。
    fresh: bool,
    /// 現況を読み直したので、間を空けて読み直す。
    stale: bool,
    /// 読みに行く URL（app が読む）。
    want: Option<String>,
    /// 狭い窓で、板が見える所まで送る（開いた・替えた時に 1 度）。
    pub reveal: bool,
}

impl Drawer {
    /// 板に出しているメンバーの id。
    pub fn id(&self) -> Option<&str> {
        self.id.as_deref()
    }

    /// `id` の者の板を開く（開いていれば、その者に替える）。同じ者なら何もしない。
    pub fn open(&mut self, id: &str) {
        if self.id.as_deref() == Some(id) {
            return;
        }
        if self.id.is_none() {
            self.opened = None;
        }
        self.id = Some(id.to_owned());
        (self.fresh, self.stale, self.reveal) = (true, false, true);
    }

    /// 閉じる。
    pub fn close(&mut self) {
        *self = Self::default();
    }

    /// 現況を読み直した。
    pub fn reloaded(&mut self) {
        self.stale = self.id.is_some();
    }

    /// 描く前に、時刻 `time` を受ける。読みに行くなら URL を積む。
    pub fn tick(&mut self, time: f64) {
        let Some(id) = &self.id else {
            return;
        };
        self.opened.get_or_insert(time);
        let due = self.asked.is_none_or(|at| time - at >= AGAIN);
        if self.fresh || (self.stale && due) {
            self.want = Some(url(id));
            self.asked = Some(time);
            (self.fresh, self.stale) = (false, false);
        }
    }

    /// 読みに行く URL（1 度だけ返す）。
    pub fn take_want(&mut self) -> Option<String> {
        self.want.take()
    }

    /// 滑り込みの進み（0 から 1。動きを減らす時は、いつも 1）。
    pub fn slide(&self, time: f64, calm: bool) -> f32 {
        if calm {
            return 1.0;
        }
        let share = self.opened.map_or(0.0, |at| (time - at) / SLIDE);
        let share = share.clamp(0.0, 1.0) as f32;
        1.0 - (1.0 - share).powi(3)
    }
}

/// 板の材料を読む URL。
fn url(id: &str) -> String {
    format!("/api/board/members/{}", query::encode(id))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 右から_0_2_秒で滑り込み_動きを減らす時は滑らない() {
        let mut drawer = Drawer::default();
        drawer.open("swe");
        drawer.tick(5.0);
        assert_eq!(drawer.slide(5.0, false), 0.0);
        let half = drawer.slide(5.1, false);
        assert!(0.0 < half && half < 1.0, "{half}");
        assert_eq!(drawer.slide(5.2, false), 1.0);
        assert_eq!(drawer.slide(5.0, true), 1.0);
        // 開いたまま別の者に替えても、滑り直さない。
        drawer.open("ops");
        drawer.tick(9.0);
        assert_eq!(drawer.slide(9.0, false), 1.0);
    }

    #[test]
    fn 開いた時と替えた時はすぐ読み_現況の読み直しでは_10_秒に_1_度まで読み直す() {
        let mut drawer = Drawer::default();
        drawer.tick(0.0);
        assert_eq!(drawer.take_want(), None);
        drawer.open("swe");
        drawer.tick(1.0);
        assert_eq!(
            drawer.take_want().as_deref(),
            Some("/api/board/members/swe")
        );
        drawer.reloaded();
        drawer.tick(5.0);
        assert_eq!(drawer.take_want(), None);
        drawer.tick(11.0);
        assert_eq!(
            drawer.take_want().as_deref(),
            Some("/api/board/members/swe")
        );
        // 読み直しの無い間は読まない。
        drawer.tick(30.0);
        assert_eq!(drawer.take_want(), None);
        drawer.open("ops");
        drawer.tick(30.5);
        assert_eq!(
            drawer.take_want().as_deref(),
            Some("/api/board/members/ops")
        );
    }
}
