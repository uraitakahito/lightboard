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
