//! 高さの違う行の一覧: 送っても、上の行の高さが見込みと違っても、上に行が足されても、見ている行が動かないこと。
use egui::{
    Event, Id, Key, Label, Modifiers, MouseWheelSource, MouseWheelUnit, TouchPhase, Vec2, vec2,
};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use lightboard_app::list::List;

struct State {
    list: List,
    /// 行の番と、高さ。
    rows: Vec<(usize, f32)>,
    /// 1 枚で描いた行の数。
    drawn: usize,
}

fn harness(rows: Vec<(usize, f32)>) -> Harness<'static, State> {
    let state = State {
        list: List::default(),
        rows,
        drawn: 0,
    };
    let mut harness = Harness::builder()
        .with_size(vec2(400.0, 300.0))
        .build_ui_state(
            |ui, state: &mut State| {
                let ids: Vec<Id> = state.rows.iter().map(|(n, _)| Id::unique(n)).collect();
                state.drawn = 0;
                state.list.show(ui, "rows", &ids, |ui, i| {
                    state.drawn += 1;
                    let (n, height) = state.rows[i];
                    ui.set_height(height);
                    ui.add(Label::new(format!("row {n}")));
                });
            },
            state,
        );
    harness.run();
    harness
}

/// 高さがばらばらの行。
fn uneven(count: usize) -> Vec<(usize, f32)> {
    (0..count)
        .map(|n| (n, 30.0 + (n * 37 % 160) as f32))
        .collect()
}

fn top(harness: &Harness<'_, State>, n: usize) -> f32 {
    let label = format!("row {n}");
    harness.get_by_label(&label).rect().top()
}

fn wheel(harness: &mut Harness<'_, State>, by: f32) {
    harness.hover_at(egui::pos2(100.0, 100.0));
    harness.event(Event::MouseWheel {
        unit: MouseWheelUnit::Point,
        delta: vec2(0.0, by),
        phase: TouchPhase::Move,
        source: MouseWheelSource::Unknown,
        modifiers: Modifiers::NONE,
    });
    harness.run();
}

fn press(harness: &mut Harness<'_, State>, key: Key) {
    harness.key_press(key);
    harness.run();
}

/// 見えている行（番と、頭の高さ）。
fn visible(harness: &Harness<'_, State>) -> Vec<(usize, f32)> {
    let screen = 0.0..300.0;
    let rows = harness.state().rows.iter();
    rows.filter_map(|(n, _)| {
        let label = format!("row {n}");
        let top = harness.query_by_label(&label)?.rect().top();
        screen.contains(&top).then_some((*n, top))
    })
    .collect()
}

/// 描いた行が、すき間も重なりも無く並んでいる。
fn assert_stacked(harness: &Harness<'_, State>) {
    let rows = visible(harness);
    assert!(rows.len() > 1, "{rows:?}");
    for pair in rows.windows(2) {
        let [(n, from), (next, to)] = pair else {
            unreachable!()
        };
        assert_eq!(*next, n + 1);
        let height = harness.state().rows[*n].1;
        assert!((to - from - height).abs() < 1.0, "{n}: {from} → {to}");
    }
}

#[test]
fn 見えている所の前後だけを描く() {
    let mut harness = harness(uneven(2_000));
    assert_stacked(&harness);
    assert!(harness.state().drawn < 30, "{}", harness.state().drawn);
    for _ in 0..20 {
        wheel(&mut harness, -700.0);
        assert_stacked(&harness);
        assert!(harness.state().drawn < 40, "{}", harness.state().drawn);
    }
}

#[test]
fn 送った分だけ動き_戻しても_行が跳ねない() {
    let mut harness = harness(uneven(500));
    press(&mut harness, Key::End);
    assert_stacked(&harness);
    let last = harness.get_by_label("row 499").rect().top();
    assert!(last < 300.0, "{last}");
    // 終わりから上へ: 上の行は、まだ高さを測っていない。
    for _ in 0..40 {
        let (n, before) = visible(&harness)[0];
        wheel(&mut harness, 50.0);
        let after = top(&harness, n);
        assert!(
            (after - before - 50.0).abs() < 1.5,
            "{n}: {before} → {after}"
        );
        assert_stacked(&harness);
    }
}

#[test]
fn 上に行が足されても_見ている行は動かず_先頭に居れば_足された行を見せる() {
    let mut harness = harness(uneven(100));
    let add = |harness: &mut Harness<'_, State>, from: usize| {
        let new = (from..from + 5).map(|n| (n, 70.0));
        harness.state_mut().rows.splice(0..0, new);
        harness.run();
    };
    add(&mut harness, 1000);
    assert!(harness.state().list.at_top());
    assert!(top(&harness, 1000) < 20.0);

    wheel(&mut harness, -900.0);
    assert!(!harness.state().list.at_top());
    let (n, before) = visible(&harness)[1];
    add(&mut harness, 2000);
    assert!((top(&harness, n) - before).abs() < 1.0);

    harness.state_mut().list.to_top();
    harness.run();
    assert!(top(&harness, 2000) < 20.0);
}

#[test]
fn 幅が替わっても_見ている行は残る() {
    let mut harness = harness(uneven(200));
    wheel(&mut harness, -3000.0);
    let (n, _) = visible(&harness)[0];
    harness.set_size(Vec2::new(300.0, 300.0));
    harness.run();
    assert_stacked(&harness);
    let first = visible(&harness)[0].0;
    assert!(first.abs_diff(n) <= 1, "{n} → {first}");
}

#[test]
fn 鍵で送れる() {
    let mut harness = harness(uneven(100));
    let (n, before) = visible(&harness)[2];
    press(&mut harness, Key::ArrowDown);
    assert!((before - top(&harness, n) - 60.0).abs() < 1.0);
    press(&mut harness, Key::PageDown);
    assert!(visible(&harness)[0].0 >= n);
    press(&mut harness, Key::Space);
    press(&mut harness, Key::PageUp);
    press(&mut harness, Key::End);
    harness.get_by_label("row 99");
    press(&mut harness, Key::Home);
    assert!(harness.state().list.at_top());
    assert!(top(&harness, 0) < 20.0);
}

#[test]
fn 行が無くても_少なくても_描ける() {
    for count in [0, 1, 3] {
        let mut harness = harness(vec![(0, 20.0), (1, 20.0), (2, 20.0)][..count].to_vec());
        press(&mut harness, Key::End);
        wheel(&mut harness, -100.0);
        assert_eq!(visible(&harness).len(), count);
        assert!(harness.state().list.at_top());
    }
}
