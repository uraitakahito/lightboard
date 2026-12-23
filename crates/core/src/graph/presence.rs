//! セッションの居る・居ないと、居た間。

/// 居る・居ないを替える出来事。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Presence {
    In,
    Out,
    /// 推しの幕引き（送り手が、落ちたと推して後から送った物）。
    Lost,
}

impl Presence {
    /// castlist の出来事の種類と、推しの印から。居る・居ないを替えない出来事なら無い。
    pub fn of(kind: &str, inferred: bool) -> Option<Self> {
        match kind {
            "entered" | "reentered" | "forked" => Some(Self::In),
            "closed" if inferred => Some(Self::Lost),
            "cleared" | "exited" | "closed" => Some(Self::Out),
            _ => None,
        }
    }
}

/// 居た間 1 つ。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stay {
    pub start: i64,
    /// 居るままなら無い。
    pub end: Option<i64>,
    /// 推しの幕引きで終わった。
    pub lost: bool,
}

/// 居た間。出来事は、受けた順に渡す。居る間の登場と、居ない間の退場は、何もしない。
pub fn stays(presence: &[(i64, Presence)]) -> Vec<Stay> {
    let mut out = Vec::new();
    let mut open = None;
    for &(at, presence) in presence {
        match (presence, open) {
            (Presence::In, None) => open = Some(at),
            (Presence::Out | Presence::Lost, Some(start)) => {
                out.push(Stay {
                    start,
                    end: Some(at.max(start)),
                    lost: presence == Presence::Lost,
                });
                open = None;
            }
            _ => {}
        }
    }
    out.extend(open.map(|start| Stay {
        start,
        end: None,
        lost: false,
    }));
    out
}
