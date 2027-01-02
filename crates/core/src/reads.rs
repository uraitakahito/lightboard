//! 起動時に読んだ物の照らし（メンバーの板の「起動時に読んだ物」の節。local-114）。
//!
//! roster の `roster reads sync` が、メンバーの会話の記録から読んだ物を抜いて役割ごとの読むはずの物と照らし、結果を artifact-shelf
//! に `reads.json`（課題の Key の下）で置く。ここはその形と、板に出す並び順。path は roster がホーム folder を `~` に
//! 縮めてある。読んだ中身は入っていない（写しは `copy` の URL の先）。
use serde::{Deserialize, Serialize};

/// 読める `reads.json` の形式のバージョン。
pub const VERSION: u32 = 1;

/// 照らしの結果 1 つ（`reads.json`）。知らない欄は読み捨てる。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Reads {
    pub version: u32,
    /// 照らした時刻（UTC の ISO の字のまま）。
    pub checked_at: String,
    /// 会話の記録の中の、文脈の圧縮の数。
    #[serde(default)]
    pub compactions: u32,
    pub ring: Ring,
    /// roster が並べた順（読んでいない → 一部 → 古い → 別の役 → 作業の repo → 読んだ → そのほか）。
    pub rows: Vec<ReadRow>,
}

/// 読んだ数: 読むはずの物のうち、全部読んだ物の数（一部・古いは数えない）と、読むはずの物の数。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ring {
    pub read: u32,
    pub expected: u32,
}

/// 行の印。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Mark {
    /// ✓ 全部読んだ。
    Ok,
    /// ◔ 一部だけ読んだ。
    Partial,
    /// ✗ 読んでいない。
    Missing,
    /// ◐ 読んだ後に file が変わった。
    Stale,
    /// ＋ 別の役割の物（TPM・Director の folder の auto memory を読んだ）。
    Extra,
    /// 作業の途中で読み込んだ、作業の repo の CLAUDE.md。
    Repo,
    /// 読むはずの物の外で読み込んだ物。
    Other,
    /// この画面の知らない印（roster の後のバージョンが足した物）。
    #[serde(other)]
    Unknown,
}

impl Mark {
    /// 板の並べの順（小さい方が上）。
    pub fn rank(self) -> u8 {
        match self {
            Self::Missing => 0,
            Self::Partial => 1,
            Self::Stale => 2,
            Self::Extra => 3,
            Self::Repo => 4,
            Self::Ok => 5,
            Self::Other => 6,
            Self::Unknown => 7,
        }
    }

    /// 行の頭の印の字。
    pub fn glyph(self) -> &'static str {
        match self {
            Self::Ok => "✓",
            Self::Partial => "◔",
            Self::Missing => "✗",
            Self::Stale => "◐",
            Self::Extra => "＋",
            Self::Repo | Self::Other | Self::Unknown => "・",
        }
    }
}

/// 一部だけ読んだ時の行の数（`seen` が 0 なら、どの行かは分からない）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lines {
    pub seen: u32,
    pub total: u32,
}

/// 取り込みの書き方（`@path`）で指された時の、指した file と行。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Why {
    pub file: String,
    pub line: u32,
}

/// 照らしの行 1 つ。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReadRow {
    pub mark: Mark,
    /// `user`・`project`・`import`・`skill`・`protocol`・`brief`（読むはずの物）と、`memory`・`nested`・`instructions`。
    pub kind: String,
    /// 読んだ・読むはずの file（ホーム folder は `~`）。
    pub path: String,
    /// 依頼書のページの URL。
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub lines: Option<Lines>,
    #[serde(default)]
    pub why: Option<Why>,
    /// 読んでいない訳: `no-file`（file が無い）・`after-compact`（圧縮の前に読んだが、後に読み直していない）。
    #[serde(default)]
    pub reason: Option<String>,
    #[serde(default)]
    pub read_at: Option<String>,
    /// 読んだ時の写しの URL（置き場の file。依頼書はページの URL）。
    #[serde(default)]
    pub copy: Option<String>,
    /// 写しを置かなかった訳（`secret`: 秘密の形に当たった）。
    #[serde(default)]
    pub copy_note: Option<String>,
}

impl Reads {
    /// 板に出す順の行（印の順。同じ印の中は roster の順のまま）。
    pub fn sorted(&self) -> Vec<&ReadRow> {
        let mut rows: Vec<&ReadRow> = self.rows.iter().collect();
        rows.sort_by_key(|row| row.mark.rank());
        rows
    }

    /// 読んだ数の割合（0 から 1。読むはずの物が無ければ 1）。
    pub fn share(&self) -> f32 {
        if self.ring.expected == 0 {
            1.0
        } else {
            (self.ring.read.min(self.ring.expected) as f32) / (self.ring.expected as f32)
        }
    }
}

impl ReadRow {
    /// 行の名: path の終わりの 2 つ（`_shared/protocol.md`・`software-engineer/SKILL.md`）。
    pub fn name(&self) -> &str {
        let mut cut = self.path.len();
        for _ in 0..2 {
            match self.path[..cut].rfind('/') {
                Some(at) => cut = at,
                None => return &self.path,
            }
        }
        &self.path[cut + 1..]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(mark: Mark, path: &str) -> ReadRow {
        ReadRow {
            mark,
            kind: "user".to_owned(),
            path: path.to_owned(),
            url: None,
            lines: None,
            why: None,
            reason: None,
            read_at: None,
            copy: None,
            copy_note: None,
        }
    }

    #[test]
    fn roster_の出す形を読み_知らない欄と印は捨てない() {
        let json = r#"{"version":1,"checkedAt":"2027-01-01T23:16:31.502Z","compactions":1,"ring":{"read":2,"expected":4},"session":"s","key":"k","role":"software-engineer",
          "rows":[{"mark":"missing","kind":"brief","path":"~/p/brief-5.html","url":"http://127.0.0.1:8801/p/k/brief-5.html","reason":"after-compact","readAt":"2027-01-01T21:15:34.966Z"},
                  {"mark":"partial","kind":"protocol","path":"~/r/_shared/protocol.md","lines":{"seen":12,"total":493}},
                  {"mark":"ok","kind":"user","path":"~/.config/claude/CLAUDE.md","copy":"http://127.0.0.1:8801/p/reads/files/read-0123456789ab-1.txt"},
                  {"mark":"ok","kind":"project","path":"~/w/CLAUDE.md","copyNote":"secret"},
                  {"mark":"later","kind":"x","path":"~/x"}]}"#;
        let reads: Reads = serde_json::from_str(json).unwrap();
        assert_eq!(
            reads.ring,
            Ring {
                read: 2,
                expected: 4
            }
        );
        assert_eq!(reads.rows[0].reason.as_deref(), Some("after-compact"));
        assert_eq!(
            reads.rows[1].lines,
            Some(Lines {
                seen: 12,
                total: 493
            })
        );
        assert_eq!(reads.rows[3].copy_note.as_deref(), Some("secret"));
        assert_eq!(reads.rows[4].mark, Mark::Unknown);
    }

    #[test]
    fn 並べは印の順で_同じ印の中は元の順() {
        let reads = Reads {
            version: VERSION,
            checked_at: String::new(),
            compactions: 0,
            ring: Ring {
                read: 1,
                expected: 3,
            },
            rows: vec![
                row(Mark::Ok, "~/a"),
                row(Mark::Extra, "~/b"),
                row(Mark::Missing, "~/c"),
                row(Mark::Ok, "~/d"),
                row(Mark::Stale, "~/e"),
            ],
        };
        let paths: Vec<&str> = reads.sorted().iter().map(|r| r.path.as_str()).collect();
        assert_eq!(paths, ["~/c", "~/e", "~/b", "~/a", "~/d"]);
    }

    #[test]
    fn 読んだ数の割合() {
        let mut reads = Reads {
            version: VERSION,
            checked_at: String::new(),
            compactions: 0,
            ring: Ring {
                read: 3,
                expected: 4,
            },
            rows: Vec::new(),
        };
        assert!((reads.share() - 0.75).abs() < 1e-6);
        reads.ring = Ring {
            read: 0,
            expected: 0,
        };
        assert!((reads.share() - 1.0).abs() < 1e-6);
    }

    #[test]
    fn 行の名は_path_の終わりの_2_つ() {
        assert_eq!(
            row(Mark::Ok, "~/r/skills/_shared/protocol.md").name(),
            "_shared/protocol.md"
        );
        assert_eq!(row(Mark::Ok, "~/CLAUDE.md").name(), "~/CLAUDE.md");
        assert_eq!(row(Mark::Ok, "CLAUDE.md").name(), "CLAUDE.md");
    }
}
