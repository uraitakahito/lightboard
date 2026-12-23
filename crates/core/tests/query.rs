//! URL の引数を、画面の知る名だけにする・1 つ替える。
use lightboard_core::query::{pick, with};

const NAMES: [&str; 3] = ["project", "q", "at"];

fn pairs(of: &[(&str, &str)]) -> Vec<(String, String)> {
    let own = |(name, value): &(&str, &str)| ((*name).to_owned(), (*value).to_owned());
    of.iter().map(own).collect()
}

#[test]
fn 知る名の初めの値だけを_決めた順に拾う() {
    let query = pairs(&[
        ("at", "n"),
        ("x", "1"),
        ("q", "  水 "),
        ("project", "p"),
        ("project", "r"),
    ]);
    assert_eq!(
        pick(&query, &NAMES, |_, _| true),
        pairs(&[("project", "p"), ("q", "水"), ("at", "n")])
    );
    // 空白だけの値と、断られた値は落とす。
    let query = pairs(&[("q", "  "), ("project", "p"), ("at", "n")]);
    assert_eq!(
        pick(&query, &NAMES, |name, _| name != "at"),
        pairs(&[("project", "p")])
    );
}

#[test]
fn 引数を替える_外す() {
    let query = pairs(&[("project", "p"), ("at", "n")]);
    let changed = with(&query, &NAMES, &[("at", None), ("q", Some("水"))]);
    assert_eq!(changed, pairs(&[("project", "p"), ("q", "水")]));
    assert_eq!(with(&query, &NAMES, &[]), query);
}
