//! 画面の試験に共通の道具。
// 試験の file ごとに、使う物が違う。
#![allow(dead_code)]

use egui_kittest::Harness;
use lightboard_app::{App, Effect, Failure, Lang};

/// 外の画面の URL の頭（`/api/links` の答え）。任意の stopwatch-view・four-keys-view・token-usage-view・local-issues-view・machine-metrics-view・resource-scheduler-view・glossary-view は無い時。
pub const LINKS: &str = r#"{
    "artifactShelf": "http://127.0.0.1:8801",
    "heptascope": "http://127.0.0.1:8804",
    "authzdesk": "http://127.0.0.1:8805"
}"#;

/// 試験の「今」: 2026-11-23 12:34:56.789（日本の時刻）。
pub const NOW: i64 = 1_795_404_896_789;

/// 画面を、試験の枠に載せる。日本語の字は試験の font に無いので、幅は見ない。
pub fn harness(app: App) -> Harness<'static, App> {
    sized(app, egui::vec2(1280.0, 800.0))
}

/// 画面を、大きさ `size` の枠に載せる。
pub fn sized(app: App, size: egui::Vec2) -> Harness<'static, App> {
    let mut harness = Harness::builder()
        .with_size(size)
        .allow_missing_glyphs()
        .build_ui_state(|ui, app: &mut App| app.ui(ui, NOW), app);
    harness.run();
    harness
}

/// path を開き、初めの読み（`url`）に `answer` を渡した画面。
pub fn opened(path: &str, url: &str, answer: Result<Vec<u8>, Failure>) -> Harness<'static, App> {
    let mut app = App::new(Lang::Ja, path, "");
    answer_fetch(&mut app, url, answer);
    harness(app)
}

/// 頼まれた読みのうち、`url` の物に答える（外の画面の URL の読みにも、在れば答える）。
pub fn answer_fetch(app: &mut App, url: &str, answer: Result<Vec<u8>, Failure>) {
    answer_fetch_with(app, url, answer, LINKS);
}

/// 外の画面の URL の頭に stopwatch-view も在る時。
pub const LINKS_WITH_STOPWATCH: &str = r#"{
    "artifactShelf": "http://127.0.0.1:8801",
    "heptascope": "http://127.0.0.1:8804",
    "authzdesk": "http://127.0.0.1:8805",
    "stopwatchView": "http://127.0.0.1:9020"
}"#;

/// 外の画面の URL の頭に stopwatch-view・four-keys-view・token-usage-view・local-issues-view・machine-metrics-view・resource-scheduler-view・glossary-view も在る時（上の帯の link がいちばん多い時）。
pub const LINKS_WITH_VIEWS: &str = r#"{
    "artifactShelf": "http://127.0.0.1:8801",
    "heptascope": "http://127.0.0.1:8804",
    "authzdesk": "http://127.0.0.1:8805",
    "stopwatchView": "http://127.0.0.1:9020",
    "fourKeysView": "http://127.0.0.1:9021",
    "tokenUsageView": "http://127.0.0.1:9022",
    "localIssuesView": "http://127.0.0.1:9023",
    "machineMetricsView": "http://127.0.0.1:9024",
    "resourceSchedulerView": "http://127.0.0.1:9025",
    "glossaryView": "http://127.0.0.1:9026"
}"#;

/// [`answer_fetch`] の、外の画面の URL の頭（`/api/links` の答え）を選べる物。
pub fn answer_fetch_with(app: &mut App, url: &str, answer: Result<Vec<u8>, Failure>, links: &str) {
    let effects = app.take_effects();
    for effect in &effects {
        if let Effect::Fetch(fetch) = effect
            && fetch.url == "/api/links"
        {
            app.answered(fetch.id, Ok(links.as_bytes().to_vec()));
        }
    }
    let id = effects
        .iter()
        .find_map(|effect| match effect {
            Effect::Fetch(fetch) if fetch.url == url => Some(fetch.id),
            _ => None,
        })
        .unwrap_or_else(|| panic!("{url} を読んでいない: {effects:?}"));
    app.answered(id, answer);
}

/// 三角 1 つのモデル（`.glb`。code で作る）。`extra` は、JSON の根に足す物。
pub fn tiny_glb(extra: &serde_json::Value) -> Vec<u8> {
    glb_of(extra, &[])
}

/// 三角 1 つに、絵 `image` を地の色と粗さに貼ったモデル。
pub fn painted_glb(image: &[u8]) -> Vec<u8> {
    let extra = serde_json::json!({
        "meshes": [{"primitives": [{"attributes": {"POSITION": 0, "TEXCOORD_0": 1}, "material": 0}]}],
        "materials": [{"pbrMetallicRoughness": {
            "baseColorTexture": {"index": 0},
            "metallicRoughnessTexture": {"index": 0},
        }}],
        "textures": [{"source": 0}],
        "images": [{"bufferView": 1, "mimeType": "image/png"}],
    });
    glb_of(&extra, image)
}

/// 位置 3 つと、その後ろに `image` を並べたモデル。
fn glb_of(extra: &serde_json::Value, image: &[u8]) -> Vec<u8> {
    let mut bin: Vec<u8> = [[0.0f32, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]]
        .iter()
        .flatten()
        .flat_map(|v| v.to_le_bytes())
        .collect();
    let shape = bin.len();
    bin.extend(image);
    let mut views = vec![serde_json::json!({"buffer": 0, "byteOffset": 0, "byteLength": shape})];
    if !image.is_empty() {
        views
            .push(serde_json::json!({"buffer": 0, "byteOffset": shape, "byteLength": image.len()}));
    }
    let mut root = serde_json::json!({
        "asset": {"version": "2.0"},
        "scene": 0,
        "scenes": [{"nodes": [0]}],
        "nodes": [{"mesh": 0}],
        "meshes": [{"primitives": [{"attributes": {"POSITION": 0}}]}],
        "buffers": [{"byteLength": bin.len()}],
        "bufferViews": views,
        "accessors": [{"bufferView": 0, "componentType": 5126, "type": "VEC3", "count": 3,
            "min": [0.0, 0.0, 0.0], "max": [1.0, 1.0, 0.0]},
            // 絵の座標（位置と同じ byte を、2 つずつ読む）。
            {"bufferView": 0, "componentType": 5126, "type": "VEC2", "count": 3}],
    });
    for (key, value) in extra.as_object().unwrap() {
        root[key] = value.clone();
    }
    bin.resize(bin.len().next_multiple_of(4), 0);
    let mut text = root.to_string().into_bytes();
    text.resize(text.len().next_multiple_of(4), b' ');
    let total = 12 + 8 + text.len() + 8 + bin.len();
    let mut bytes = b"glTF".to_vec();
    bytes.extend(2u32.to_le_bytes());
    bytes.extend((total as u32).to_le_bytes());
    bytes.extend((text.len() as u32).to_le_bytes());
    bytes.extend(b"JSON");
    bytes.extend(text);
    bytes.extend((bin.len() as u32).to_le_bytes());
    bytes.extend(b"BIN\0");
    bytes.extend(bin);
    bytes
}
