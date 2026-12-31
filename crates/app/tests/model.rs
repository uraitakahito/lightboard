//! モデル（`.glb`）を読む所（`lightboard_app::model`）。code で作った小さい `.glb` だけで調べる（本物のモデルは使わない）。
use lightboard_app::model::{
    Kind, Limits, Material, Model, Paint, Pixels, Skipped, Unread, Wrap, read, read_with,
};
use serde_json::{Value, json};

/// JSON と BIN の塊から `.glb` を作る（塊は 4 byte の境に詰める）。
fn glb(json: &Value, bin: &[u8]) -> Vec<u8> {
    let mut text = json.to_string().into_bytes();
    text.resize(text.len().next_multiple_of(4), b' ');
    let mut blob = bin.to_vec();
    blob.resize(blob.len().next_multiple_of(4), 0);
    let mut bytes = b"glTF".to_vec();
    let total = 12 + 8 + text.len() + if blob.is_empty() { 0 } else { 8 + blob.len() };
    bytes.extend(2u32.to_le_bytes());
    bytes.extend((total as u32).to_le_bytes());
    bytes.extend((text.len() as u32).to_le_bytes());
    bytes.extend(b"JSON");
    bytes.extend(text);
    if !blob.is_empty() {
        bytes.extend((blob.len() as u32).to_le_bytes());
        bytes.extend(b"BIN\0");
        bytes.extend(blob);
    }
    bytes
}

/// BIN の塊と、その上の bufferView・accessor を足していく道具。
#[derive(Default)]
struct Bin {
    bytes: Vec<u8>,
    views: Vec<Value>,
    accessors: Vec<Value>,
}

impl Bin {
    fn push(&mut self, data: &[u8], kind: u32, shape: &str, count: usize) -> usize {
        self.bytes.resize(self.bytes.len().next_multiple_of(4), 0);
        self.views
            .push(json!({"buffer": 0, "byteOffset": self.bytes.len(), "byteLength": data.len()}));
        self.bytes.extend(data);
        let mut accessor = json!({"bufferView": self.views.len() - 1, "componentType": kind, "type": shape, "count": count});
        if shape == "VEC3" {
            // 位置の accessor は、囲む箱を書く決まり（面の向きに付いていても害は無い）。
            accessor["min"] = json!([-1000.0, -1000.0, -1000.0]);
            accessor["max"] = json!([1000.0, 1000.0, 1000.0]);
        }
        self.accessors.push(accessor);
        self.accessors.len() - 1
    }

    fn vec3(&mut self, values: &[[f32; 3]]) -> usize {
        let data: Vec<u8> = values
            .iter()
            .flatten()
            .flat_map(|v| v.to_le_bytes())
            .collect();
        self.push(&data, 5126, "VEC3", values.len())
    }

    /// f32 を `shape` の形で足す。
    fn floats(&mut self, shape: &str, values: &[f32]) -> usize {
        let each = match shape {
            "SCALAR" => 1,
            "VEC3" => 3,
            "VEC4" => 4,
            _ => 16,
        };
        let data: Vec<u8> = values.iter().flat_map(|v| v.to_le_bytes()).collect();
        self.push(&data, 5126, shape, values.len() / each)
    }

    fn u16s(&mut self, values: &[u16]) -> usize {
        let data: Vec<u8> = values.iter().flat_map(|v| v.to_le_bytes()).collect();
        self.push(&data, 5123, "SCALAR", values.len())
    }

    /// mesh と node の並びを受けて、`.glb` にする。
    fn glb(&self, meshes: Value, nodes: Value) -> Vec<u8> {
        let roots: Vec<usize> = (0..nodes.as_array().unwrap().len()).collect();
        self.glb_with(meshes, nodes, json!(roots), json!({}))
    }

    fn glb_with(&self, meshes: Value, nodes: Value, roots: Value, extra: Value) -> Vec<u8> {
        let mut root = json!({
            "asset": {"version": "2.0"},
            "scene": 0,
            "scenes": [{"nodes": roots}],
            "nodes": nodes,
            "meshes": meshes,
            "buffers": [{"byteLength": self.bytes.len()}],
            "bufferViews": self.views,
            "accessors": self.accessors,
        });
        for (key, value) in extra.as_object().unwrap() {
            root[key] = value.clone();
        }
        glb(&root, &self.bytes)
    }
}

const TRIANGLE: [[f32; 3]; 3] = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];
const UP: [[f32; 3]; 3] = [[0.0, 0.0, 1.0]; 3];

/// PNG の頭だけの byte（解くのはブラウザなので、ここでは頭しか見ない）。
const PNG: &[u8] = b"\x89PNG\r\n\x1a\nabcd";

/// 絵の座標つきの三角 1 つに、材質 `material` と、絵 `image` を 1 枚付けた物。
fn dressed(material: Value, image: Option<&[u8]>, extra: Value) -> Vec<u8> {
    let mut bin = Bin::default();
    let (p, n) = (bin.vec3(&TRIANGLE), bin.vec3(&UP));
    let uvs: Vec<u8> = [[0.0f32, 1.0], [1.0, 1.0], [0.0, 0.0]]
        .iter()
        .flatten()
        .flat_map(|v| v.to_le_bytes())
        .collect();
    let t = bin.push(&uvs, 5126, "VEC2", 3);
    let mut root = json!({"materials": [material]});
    if let Some(image) = image {
        bin.push(image, 5121, "SCALAR", image.len());
        let view = bin.views.len() - 1;
        root["images"] = json!([{"bufferView": view, "mimeType": "image/png"}]);
        root["samplers"] = json!([{"wrapS": 33071, "wrapT": 33648}]);
        root["textures"] = json!([{"source": 0, "sampler": 0}]);
    }
    for (key, value) in extra.as_object().unwrap() {
        root[key] = value.clone();
    }
    let attributes = json!({"POSITION": p, "NORMAL": n, "TEXCOORD_0": t});
    bin.glb_with(
        json!([{"primitives": [{"attributes": attributes, "material": 0}]}]),
        json!([{"mesh": 0}]),
        json!([0]),
        root,
    )
}

fn material(model: &Model) -> &Material {
    model.parts[0].material.as_ref().unwrap()
}

/// 三角 1 つ（面の向き・番号つき）の mesh を 1 つ持つ `.glb`。
fn triangle() -> Vec<u8> {
    let mut bin = Bin::default();
    let (p, n, i) = (bin.vec3(&TRIANGLE), bin.vec3(&UP), bin.u16s(&[0, 1, 2]));
    bin.glb(
        json!([{"primitives": [{"attributes": {"POSITION": p, "NORMAL": n}, "indices": i}]}]),
        json!([{"mesh": 0}]),
    )
}

fn near(a: [f32; 3], b: [f32; 3]) -> bool {
    a.iter().zip(&b).all(|(a, b)| (a - b).abs() < 1e-5)
}

#[test]
fn 三角を読む() {
    let model = read(&triangle()).unwrap();
    assert_eq!(model.vertices.len(), 3);
    assert_eq!(model.indices, [0, 1, 2]);
    assert_eq!(model.triangles(), 1);
    assert!(near(model.vertices[1].position, [1.0, 0.0, 0.0]));
    assert!(near(model.vertices[1].normal, [0.0, 0.0, 1.0]));
    assert!(near(model.low, [0.0, 0.0, 0.0]) && near(model.high, [1.0, 1.0, 0.0]));
    assert!(model.skipped.is_empty());
}

#[test]
fn 番号が無ければ_頂点の順に三角にし_面の向きが無ければ_平らな面にする() {
    let mut bin = Bin::default();
    let p = bin.vec3(&TRIANGLE);
    let bytes = bin.glb(
        json!([{"primitives": [{"attributes": {"POSITION": p}}]}]),
        json!([{"mesh": 0}]),
    );
    let model = read(&bytes).unwrap();
    assert_eq!(model.indices, [0, 1, 2]);
    // 反時計回りの三角の表は +Z。
    assert!(
        model
            .vertices
            .iter()
            .all(|v| near(v.normal, [0.0, 0.0, 1.0]))
    );
}

#[test]
fn node_の置き方を_親から子へ掛ける() {
    let mut bin = Bin::default();
    let (p, n) = (bin.vec3(&TRIANGLE), bin.vec3(&UP));
    let mesh = json!([{"primitives": [{"attributes": {"POSITION": p, "NORMAL": n}}]}]);
    // 親は +X へ 10 動かし、子は 2 倍にして、X の軸で 90 度回す（+Z の面の向きは −Y を向く）。
    let half = std::f32::consts::FRAC_1_SQRT_2;
    let nodes = json!([
        {"translation": [10.0, 0.0, 0.0], "children": [1]},
        {"mesh": 0, "scale": [2.0, 2.0, 2.0], "rotation": [half, 0.0, 0.0, half]},
    ]);
    let model = read(&bin.glb_with(mesh, nodes, json!([0]), json!({}))).unwrap();
    // (0, 1, 0) → 2 倍 → 回して (0, 0, 2) → 動かして (10, 0, 2)。
    assert!(
        near(model.vertices[2].position, [10.0, 0.0, 2.0]),
        "{:?}",
        model.vertices[2]
    );
    assert!(
        near(model.vertices[0].normal, [0.0, -1.0, 0.0]),
        "{:?}",
        model.vertices[0]
    );
}

#[test]
fn 鏡に写す置き方では_三角の回る向きを戻し_軸で違う伸びでも_面に垂直なまま() {
    let mut bin = Bin::default();
    // 斜めの面（x + y = 1 の上）: 面の向きは (1, 1, 0) / √2。
    let slope = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [1.0, 0.0, 1.0]];
    let s = std::f32::consts::FRAC_1_SQRT_2;
    let (p, n) = (bin.vec3(&slope), bin.vec3(&[[-s, -s, 0.0]; 3]));
    let mesh = json!([{"primitives": [{"attributes": {"POSITION": p, "NORMAL": n}}]}]);
    let bytes = bin.glb(mesh, json!([{"mesh": 0, "scale": [-2.0, 1.0, 1.0]}]));
    let model = read(&bytes).unwrap();
    // 回る向きを戻す（頂点は、使う順に 0・2・1 の位置が並ぶ）。
    assert_eq!(model.indices, [0, 1, 2]);
    assert!(near(model.vertices[1].position, [-2.0, 0.0, 1.0]));
    // 面は x/(−2) + y = 1 に移る。元の向き（−x・−y の側）を鏡に写すと (+x・−y) の側で、面に垂直な向きは (1, −2, 0) / √5。
    let r = 5f32.sqrt();
    for vertex in &model.vertices {
        assert!(
            near(vertex.normal, [1.0 / r, -2.0 / r, 0.0]),
            "{:?}",
            vertex.normal
        );
    }
    // 面の向きの無い形（平らな面を計算する）でも、同じ側を向く: 元の三角の表は (−1, −1, 0) の側。
    let mut bin = Bin::default();
    let p = bin.vec3(&[[1.0, 0.0, 0.0], [1.0, 0.0, 1.0], [0.0, 1.0, 0.0]]);
    let mesh = json!([{"primitives": [{"attributes": {"POSITION": p}}]}]);
    let bytes = bin.glb(mesh, json!([{"mesh": 0, "scale": [-2.0, 1.0, 1.0]}]));
    let flat = read(&bytes).unwrap();
    assert!(
        near(flat.vertices[0].normal, [1.0 / r, -2.0 / r, 0.0]),
        "{:?}",
        flat.vertices[0].normal
    );
}

#[test]
fn 三角が使う頂点だけを足す() {
    let mut bin = Bin::default();
    let square = [TRIANGLE[0], TRIANGLE[1], TRIANGLE[2], [1.0, 1.0, 0.0]];
    let (p, n, i) = (
        bin.vec3(&square),
        bin.vec3(&[UP[0]; 4]),
        bin.u16s(&[3, 1, 2]),
    );
    let mesh =
        json!([{"primitives": [{"attributes": {"POSITION": p, "NORMAL": n}, "indices": i}]}]);
    let model = read(&bin.glb(mesh, json!([{"mesh": 0}]))).unwrap();
    assert_eq!(model.vertices.len(), 3);
    assert_eq!(model.indices, [0, 1, 2]);
    assert!(near(model.vertices[0].position, [1.0, 1.0, 0.0]));
    assert!(near(model.low, [0.0, 0.0, 0.0]) && near(model.high, [1.0, 1.0, 0.0]));
}

#[test]
fn 外の_file_と_data_の_uri_を指す_buffer_と絵は_読まずに訳を残す() {
    for uri in [
        "other.bin",
        "data:application/octet-stream;base64,AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA",
    ] {
        let mut bin = Bin::default();
        let (p, n) = (bin.vec3(&TRIANGLE), bin.vec3(&UP));
        // 2 つ目の mesh は、外の buffer（番号 1）の上の位置を使う。
        bin.views
            .push(json!({"buffer": 1, "byteOffset": 0, "byteLength": 36}));
        bin.accessors.push(
            json!({"bufferView": 2, "componentType": 5126, "type": "VEC3", "count": 3,
            "min": [0.0, 0.0, 0.0], "max": [1.0, 1.0, 1.0]}),
        );
        let meshes = json!([
            {"primitives": [{"attributes": {"POSITION": p, "NORMAL": n}}]},
            {"primitives": [{"attributes": {"POSITION": 2}}]},
        ]);
        let extra = json!({
            "buffers": [{"byteLength": bin.bytes.len()}, {"byteLength": 36, "uri": uri}],
            "images": [{"uri": "skin.png"}, {"uri": "data:image/png;base64,AAAA"}],
        });
        let bytes = bin.glb_with(
            meshes,
            json!([{"mesh": 0}, {"mesh": 1}]),
            json!([0, 1]),
            extra,
        );
        let model = read(&bytes).unwrap();
        assert_eq!(model.triangles(), 1, "{uri}");
        assert_eq!(
            model.skipped,
            [
                Skipped::Buffer(1),
                Skipped::Picture(0),
                Skipped::Picture(1),
                Skipped::Shape(1)
            ],
            "{uri}"
        );
    }
}

#[test]
fn 描ける三角が無ければ_訳を付けて断る() {
    let mut bin = Bin::default();
    let (p, i) = (bin.vec3(&TRIANGLE), bin.u16s(&[0, 1, 2]));
    // 線の形だけの mesh。
    let meshes =
        json!([{"primitives": [{"attributes": {"POSITION": p}, "indices": i, "mode": 1}]}]);
    let bytes = bin.glb(meshes, json!([{"mesh": 0}]));
    assert_eq!(read(&bytes), Err(Unread::Empty(vec![Skipped::Mode(0)])));
    // mesh の無い `.glb`。
    let bare = glb(
        &json!({"asset": {"version": "2.0"}, "scenes": [{"nodes": [0]}], "nodes": [{}]}),
        &[],
    );
    assert_eq!(read(&bare), Err(Unread::Empty(vec![])));
}

#[test]
fn 読めない形は_その形だけ読まない() {
    let mut bin = Bin::default();
    let (p, n) = (bin.vec3(&TRIANGLE), bin.vec3(&UP));
    let outside = bin.u16s(&[0, 1, 3]);
    let two = bin.u16s(&[0, 1]);
    let short = bin.vec3(&UP[..2]);
    let nan = bin.vec3(&[[0.0, 0.0, 0.0], [f32::NAN, 0.0, 0.0], [0.0, 1.0, 0.0]]);
    // 整数（u16）3 つずつの位置。囲む箱（min・max）は 3 つの数で書くので、crate の確かめは通る。
    let whole: Vec<u8> = [0u16, 0, 0, 1, 0, 0, 0, 1, 0]
        .iter()
        .flat_map(|v| v.to_le_bytes())
        .collect();
    let whole = bin.push(&whole, 5123, "VEC3", 3);
    // 小数の番号。
    let real: Vec<u8> = [0f32, 1.0, 2.0]
        .iter()
        .flat_map(|v| v.to_le_bytes())
        .collect();
    let real = bin.push(&real, 5126, "SCALAR", 3);
    // 値の間（byteStride）が、値 1 つ（12 byte）より狭い位置。crate の読み手に渡すと panic する。
    let narrow = bin.vec3(&TRIANGLE);
    let view = bin.accessors[narrow]["bufferView"].as_u64().unwrap() as usize;
    bin.views[view]["byteStride"] = json!(4);
    // 数が、byte の並びに収まらない位置。
    let long = bin.vec3(&TRIANGLE);
    bin.accessors[long]["count"] = json!(4);
    // 置き方の数が大きすぎて、掛けた後の位置が無限大になる node（下の node の 9 つ目）。
    let huge = json!({"mesh": 0, "scale": [1e39, 1.0, 1.0]});
    let meshes = json!([
        {"primitives": [{"attributes": {"POSITION": p, "NORMAL": n}}]},
        // 番号が頂点の外を指す。
        {"primitives": [{"attributes": {"POSITION": p}, "indices": outside}]},
        // 番号の数が 3 の倍数でない。
        {"primitives": [{"attributes": {"POSITION": p}, "indices": two}]},
        // 面の向きの数が位置と違う。
        {"primitives": [{"attributes": {"POSITION": p, "NORMAL": short}}]},
        // 位置が数でない。
        {"primitives": [{"attributes": {"POSITION": nan}}]},
        // 位置の値の形が違う（整数）。
        {"primitives": [{"attributes": {"POSITION": whole}}]},
        // 番号の値の形が違う（小数）。
        {"primitives": [{"attributes": {"POSITION": p}, "indices": real}]},
        // 値の間が狭い。
        {"primitives": [{"attributes": {"POSITION": narrow}}]},
        // 数が byte の並びに収まらない。
        {"primitives": [{"attributes": {"POSITION": long}}]},
    ]);
    let mut nodes: Vec<Value> = (0..9).map(|mesh| json!({"mesh": mesh})).collect();
    nodes.push(huge);
    let model = read(&bin.glb(meshes, json!(nodes))).unwrap();
    assert_eq!(model.triangles(), 1);
    assert!(model.low.iter().chain(&model.high).all(|v| v.is_finite()));
    let mut skipped: Vec<Skipped> = (1..9).map(Skipped::Shape).collect();
    skipped.push(Skipped::Shape(0));
    assert_eq!(model.skipped, skipped);
}

#[test]
fn 位置の値の形が違う物は_読まない() {
    // 位置に、番号の accessor（整数 1 つずつ）を当てた物。crate の確かめが断るか、その形を読まないかの、どちらか
    // （整数の byte を、位置として読まない）。
    let mut bin = Bin::default();
    let wrong = bin.u16s(&[0, 1, 2]);
    bin.accessors[wrong]["min"] = json!([0]);
    bin.accessors[wrong]["max"] = json!([2]);
    let meshes = json!([{"primitives": [{"attributes": {"POSITION": wrong}}]}]);
    match read(&bin.glb(meshes, json!([{"mesh": 0}]))) {
        Err(Unread::Empty(skipped)) => assert_eq!(skipped, [Skipped::Shape(0)]),
        Err(Unread::Broken(_)) => {}
        other => panic!("{other:?}"),
    }
}

#[test]
fn 三角の数の限りを越える形は_読まない() {
    let mut bin = Bin::default();
    let (p, n) = (bin.vec3(&TRIANGLE), bin.vec3(&UP));
    let twice = bin.u16s(&[0, 1, 2, 0, 2, 1]);
    let meshes = json!([
        {"primitives": [{"attributes": {"POSITION": p, "NORMAL": n}, "indices": twice}]},
        {"primitives": [{"attributes": {"POSITION": p, "NORMAL": n}}]},
    ]);
    // 2 つの三角・1 つの三角・また 2 つの三角の順に並べ、限りを 3 にする。
    let bytes = bin.glb(meshes, json!([{"mesh": 0}, {"mesh": 1}, {"mesh": 0}]));
    let limits = Limits {
        triangles: 3,
        ..Limits::default()
    };
    let model = read_with(&bytes, limits).unwrap();
    assert_eq!(model.triangles(), 3);
    assert_eq!(model.skipped, [Skipped::Triangles(0)]);
    // 既定の限りは 5 万の三角・8 MiB。
    assert_eq!(
        Limits::default(),
        Limits {
            bytes: 8 * 1024 * 1024,
            triangles: 50_000,
            values: 8_000_000,
            parts: 256,
            pictures: 16,
            bones: 64,
            seconds: 10,
        }
    );
    assert_eq!(read(&bytes).unwrap().triangles(), 5);
}

#[test]
fn 読む値の数の限りを越える形は_読まず_訳を_1_度だけ残す() {
    let mut bin = Bin::default();
    // 三角 1 つの mesh（位置 3・面の向き 3・番号 3 = 値 9 つ）を、5 つの node が置く。限りは、2 つ分まで。
    let (p, n, i) = (bin.vec3(&TRIANGLE), bin.vec3(&UP), bin.u16s(&[0, 1, 2]));
    let meshes =
        json!([{"primitives": [{"attributes": {"POSITION": p, "NORMAL": n}, "indices": i}]}]);
    let nodes: Vec<Value> = (0..5).map(|_| json!({"mesh": 0})).collect();
    let limits = Limits {
        values: 20,
        ..Limits::default()
    };
    let model = read_with(&bin.glb(meshes, json!(nodes)), limits).unwrap();
    assert_eq!(model.triangles(), 2);
    assert_eq!(model.skipped, [Skipped::Values(0)]);
}

#[test]
fn 輪になった_node_の木でも_親がいくつも在る_node_でも_止まる() {
    let mut bin = Bin::default();
    let (p, n) = (bin.vec3(&TRIANGLE), bin.vec3(&UP));
    let mesh = json!([{"primitives": [{"attributes": {"POSITION": p, "NORMAL": n}}]}]);
    // 輪: crate の確かめが断るか、2 度目に来た node で止まるかの、どちらか（止まらずに回り続けない）。
    let nodes = json!([{"mesh": 0, "children": [1]}, {"children": [0]}]);
    match read(&bin.glb_with(mesh.clone(), nodes, json!([0]), json!({}))) {
        Ok(model) => {
            assert_eq!(model.triangles(), 1);
            assert_eq!(model.skipped, [Skipped::Again(0)]);
        }
        Err(why) => assert!(matches!(why, Unread::Broken(_)), "{why:?}"),
    }
    // どの node も、次の node を 2 度指す木（たどり方は 2 の 40 乗とおり）。2 度目に来た node はたどらないので、すぐ終わる。
    let last = 40;
    let mut nodes: Vec<Value> = (0..last)
        .map(|i| json!({"children": [i + 1, i + 1]}))
        .collect();
    nodes.push(json!({"mesh": 0}));
    match read(&bin.glb_with(mesh.clone(), json!(nodes), json!([0]), json!({}))) {
        // 深さの限り（32）より先の mesh には届かない。
        Err(Unread::Empty(skipped)) => {
            assert!(skipped.contains(&Skipped::Again(1)), "{skipped:?}");
            assert!(skipped.contains(&Skipped::Depth), "{skipped:?}");
            assert!(skipped.len() <= last + 1, "{}", skipped.len());
        }
        Err(Unread::Broken(_)) => {}
        other => panic!("{other:?}"),
    }
    // 浅い木なら、初めにたどった道の mesh は読む。
    let nodes = json!([{"children": [1, 1]}, {"mesh": 0}]);
    match read(&bin.glb_with(mesh, nodes, json!([0]), json!({}))) {
        Ok(model) => {
            assert_eq!(model.triangles(), 1);
            assert_eq!(model.skipped, [Skipped::Again(1)]);
        }
        Err(why) => assert!(matches!(why, Unread::Broken(_)), "{why:?}"),
    }
}

#[test]
fn 大きすぎる物_glb_でない物_壊れた物は_断る() {
    let bytes = triangle();
    let limits = Limits {
        bytes: bytes.len() - 1,
        ..Limits::default()
    };
    assert_eq!(
        read_with(&bytes, limits),
        Err(Unread::TooLarge(bytes.len()))
    );
    let exact = Limits {
        bytes: bytes.len(),
        ..Limits::default()
    };
    assert!(read_with(&bytes, exact).is_ok());
    // 字の形（.gltf）は読まない。
    assert_eq!(read(br#"{"asset":{"version":"2.0"}}"#), Err(Unread::NotGlb));
    assert_eq!(read(b""), Err(Unread::NotGlb));
    // 途中で切れた物・頭だけの物。
    assert!(matches!(
        read(&bytes[..bytes.len() / 2]),
        Err(Unread::Broken(_))
    ));
    assert!(matches!(read(b"glTF"), Err(Unread::Broken(_))));
    // 頭の長さの欄が、頭（12 byte）より短い物（crate に渡すと、長さから 12 を引く所で溢れる）。
    let mut zero = bytes.clone();
    zero[8..12].copy_from_slice(&0u32.to_le_bytes());
    assert!(matches!(read(&zero), Err(Unread::Broken(_))));
    // BIN の塊が、書いてある長さより短い物（頭の長さは合わせる）: 形が読めないので、描ける三角が無い。
    let mut bin = Bin::default();
    let p = bin.vec3(&TRIANGLE);
    bin.views[0]["byteLength"] = json!(4096);
    let lying = bin.glb(
        json!([{"primitives": [{"attributes": {"POSITION": p}}]}]),
        json!([{"mesh": 0}]),
    );
    assert!(
        matches!(read(&lying), Err(Unread::Empty(_) | Unread::Broken(_))),
        "{:?}",
        read(&lying)
    );
}

#[test]
fn 読んだ物は_既定の_model_と比べられる() {
    assert_ne!(read(&triangle()).unwrap(), Model::default());
}

#[test]
fn 材質と_絵の座標と_絵の_byte_を読む() {
    let bytes = dressed(
        json!({
            "pbrMetallicRoughness": {
                "baseColorFactor": [0.5, 0.25, 1.0, 1.0],
                "baseColorTexture": {"index": 0},
                "metallicRoughnessTexture": {"index": 0},
                "metallicFactor": 0.6,
                "roughnessFactor": 0.35,
            },
            "emissiveFactor": [1.0, 0.5, 0.0],
            "extensions": {"KHR_materials_emissive_strength": {"emissiveStrength": 4.0}},
            "alphaMode": "MASK",
        }),
        Some(PNG),
        json!({"extensionsUsed": ["KHR_materials_emissive_strength"]}),
    );
    let model = read(&bytes).unwrap();
    assert_eq!(model.skipped, []);
    assert_eq!(model.vertices[0].uv, [0.0, 1.0]);
    assert_eq!((model.parts[0].first, model.parts[0].count), (0, 3));
    let read = material(&model);
    assert_eq!(read.base, [0.5, 0.25, 1.0, 1.0]);
    assert_eq!((read.metallic, read.roughness), (0.6, 0.35));
    assert_eq!(read.glow, [4.0, 2.0, 0.0]);
    assert_eq!(read.cutoff, Some(0.5));
    // 同じ絵でも、色として使う物と値として使う物は、分けて持つ。
    let wrap = [Wrap::Edge, Wrap::Mirror];
    let paint = |picture| Some(Paint { picture, wrap });
    assert_eq!(read.paints, [paint(0), paint(1), None, None]);
    let pictures: Vec<_> = model.pictures.iter().map(|p| (p.image, p.kind)).collect();
    assert_eq!(pictures, [(0, Kind::Cutout), (0, Kind::Value)]);
    for picture in &model.pictures {
        assert_eq!(picture.media, "image/png");
        assert_eq!(picture.bytes.as_slice(), PNG);
        assert_eq!(picture.pixels, None);
    }
}

#[test]
fn 値の大きすぎる光は_限りに収まり_数でない値にならない() {
    let bytes = dressed(
        json!({
            "emissiveFactor": [1.0, 0.0, 0.0],
            "extensions": {"KHR_materials_emissive_strength": {"emissiveStrength": 1e39}},
        }),
        None,
        json!({"extensionsUsed": ["KHR_materials_emissive_strength"]}),
    );
    assert_eq!(material(&read(&bytes).unwrap()).glow, [64.0, 0.0, 0.0]);
}

#[test]
fn 使えない絵と材質は_落ちずに訳を残す() {
    let paint = json!({"pbrMetallicRoughness": {"baseColorTexture": {"index": 0}}});
    let check = |material: &Value, image: &[u8], extra: Value, why: Skipped| {
        let model = read(&dressed(material.clone(), Some(image), extra)).unwrap();
        assert_eq!(model.skipped, [why]);
        assert_eq!(model.triangles(), 1);
        assert_eq!(model.parts[0].material.as_ref().unwrap().paints, [None; 4]);
        assert_eq!(model.pictures, []);
    };
    // PNG でも JPEG でもない。
    check(&paint, b"GIF89a..", json!({}), Skipped::Undecoded(0));
    // 外の file を指す。形の名も byte の並びも無い（crate の読み口は、ここで panic する）。
    let images = |image: Value| json!({"images": [image]});
    let outside = images(json!({"uri": "skin.png"}));
    check(&paint, PNG, outside, Skipped::Picture(0));
    check(&paint, PNG, images(json!({})), Skipped::Picture(0));
    // 2 つ目の絵の座標を使う。
    let second = json!({"pbrMetallicRoughness": {"baseColorTexture": {"index": 0, "texCoord": 1}}});
    check(&second, PNG, json!({}), Skipped::Coordinates(0));
    // 形の名（mimeType）の無い絵は、byte の頭で見分けて使う。
    let nameless = dressed(paint, Some(PNG), images(json!({"bufferView": 3})));
    let model = read(&nameless).unwrap();
    assert_eq!((model.skipped.len(), model.pictures.len()), (0, 1));
    // 半透明は、切り抜きにする。知らない拡張は、名を残す。
    let bytes = dressed(
        json!({"alphaMode": "BLEND"}),
        None,
        json!({"extensionsUsed": ["KHR_texture_transform"]}),
    );
    let model = read(&bytes).unwrap();
    assert_eq!(material(&model).cutoff, Some(0.5));
    let extension = Skipped::Extension("KHR_texture_transform".to_owned());
    assert_eq!(model.skipped, [extension, Skipped::Blend(0)]);
}

#[test]
fn 絵の座標を読めない形は_絵を貼らずに描き_描かない形の絵は残さない() {
    let mut bin = Bin::default();
    let p = bin.vec3(&TRIANGLE);
    bin.push(PNG, 5121, "SCALAR", PNG.len());
    let image = bin.views.len() - 1;
    // 絵の座標に、値が 3 つずつの並びを指す。
    let attributes = json!({"POSITION": p, "TEXCOORD_0": p});
    let shape = json!({"primitives": [{"attributes": attributes, "material": 0}]});
    let extra = json!({
        "materials": [{
            "alphaMode": "BLEND",
            "pbrMetallicRoughness": {"baseColorTexture": {"index": 0}},
        }],
        "textures": [{"source": 0}],
        "images": [{"bufferView": image}],
    });
    let bytes = bin.glb_with(json!([shape]), json!([{"mesh": 0}]), json!([0]), extra);
    let model = read(&bytes).unwrap();
    assert_eq!(model.triangles(), 1);
    assert_eq!(model.parts[0].material.as_ref().unwrap().paints, [None; 4]);
    assert_eq!(model.pictures, []);
    assert_eq!(model.skipped, [Skipped::Spread(0), Skipped::Blend(0)]);
    // 限りで断った形の材質の訳は、残さない。
    let limits = Limits {
        parts: 0,
        ..Limits::default()
    };
    let refused = read_with(&bytes, limits);
    assert_eq!(refused, Err(Unread::Empty(vec![Skipped::Parts(0)])));
    // 絵がみな 2 つ目の座標を使うなら、使わない 1 つ目の座標が読めなくても、その訳は残さない。
    let extra = json!({
        "materials": [{"pbrMetallicRoughness": {"baseColorTexture": {"index": 0, "texCoord": 1}}}],
        "textures": [{"source": 0}],
        "images": [{"bufferView": image}],
    });
    let bytes = bin.glb_with(json!([shape]), json!([{"mesh": 0}]), json!([0]), extra);
    assert_eq!(read(&bytes).unwrap().skipped, [Skipped::Coordinates(0)]);
}

#[test]
fn 同じ材質の形はまとめ_部分と絵の数の限りを越えたら読まない() {
    let mut bin = Bin::default();
    let p = bin.vec3(&TRIANGLE);
    let shape = |material: Value| {
        let mut shape = json!({"attributes": {"POSITION": p}});
        if !material.is_null() {
            shape["material"] = material;
        }
        json!({"primitives": [shape]})
    };
    let meshes = json!([
        shape(json!(0)),
        shape(json!(0)),
        shape(json!(1)),
        shape(json!(null))
    ]);
    let nodes: Vec<Value> = (0..4).map(|mesh| json!({"mesh": mesh})).collect();
    let materials = json!({"materials": [
        {"pbrMetallicRoughness": {"metallicFactor": 0.0}},
        {"pbrMetallicRoughness": {"metallicFactor": 1.0}},
    ]});
    let bytes = bin.glb_with(meshes, json!(nodes), json!([0, 1, 2, 3]), materials);
    let ranges = |model: &Model| -> Vec<(u32, u32)> {
        model.parts.iter().map(|p| (p.first, p.count)).collect()
    };
    let model = read(&bytes).unwrap();
    assert_eq!(ranges(&model), [(0, 6), (6, 3), (9, 3)]);
    assert_eq!(model.parts[2].material, None);
    let limits = Limits {
        parts: 2,
        ..Limits::default()
    };
    let model = read_with(&bytes, limits).unwrap();
    assert_eq!(ranges(&model), [(0, 6), (6, 3)]);
    assert_eq!(model.skipped, [Skipped::Parts(3)]);

    let paint = json!({"pbrMetallicRoughness": {"baseColorTexture": {"index": 0}}});
    let limits = Limits {
        pictures: 0,
        ..Limits::default()
    };
    let model = read_with(&dressed(paint, Some(PNG), json!({})), limits).unwrap();
    assert_eq!(model.skipped, [Skipped::Pictures(0)]);
}

#[test]
fn 解いた絵を受け_解けない絵は貼らずに訳を残す() {
    let paint = json!({"pbrMetallicRoughness": {"baseColorTexture": {"index": 0}}});
    let model = read(&dressed(paint, Some(PNG), json!({}))).unwrap();
    let pixels = |size: [u32; 2], bytes| Pixels {
        size,
        rgba: vec![0; bytes],
    };
    let mut good = model.clone();
    good.decoded(0, Some(pixels([2, 3], 24)));
    assert_eq!(good.pictures[0].pixels, Some(pixels([2, 3], 24)));
    assert!(good.pictures[0].bytes.is_empty() && good.skipped.is_empty());
    assert!(material(&good).paints[0].is_some());
    // 解けない・数が合わない・大きすぎる・空。
    for wrong in [
        None,
        Some(pixels([2, 3], 23)),
        Some(pixels([1025, 1], 4100)),
        Some(pixels([0, 0], 0)),
    ] {
        let mut model = model.clone();
        model.decoded(0, wrong);
        assert_eq!(model.pictures[0].pixels, None);
        assert_eq!(material(&model).paints, [None; 4]);
        assert_eq!(model.skipped, [Skipped::Undecoded(0)]);
    }
}

#[test]
fn 囲む箱の幅が溢れるモデルは_読まない() {
    let mut bin = Bin::default();
    let p = bin.vec3(&[[-3e38, 0.0, 0.0], [3e38, 0.0, 0.0], [0.0, 1.0, 0.0]]);
    let mesh = json!([{"primitives": [{"attributes": {"POSITION": p}}]}]);
    let read = read(&bin.glb(mesh, json!([{"mesh": 0}])));
    assert!(matches!(read, Err(Unread::Broken(_))), "{read:?}");
}

/// 時刻 `frame` の姿の、骨を掛けた後の頂点 `at` の位置。
fn posed(model: &Model, frame: u32, at: usize) -> [f32; 3] {
    let vertex = &model.vertices[at];
    let [x, y, z] = vertex.position;
    let motion = &model.motion;
    std::array::from_fn(|axis| {
        let bones = vertex.joints.into_iter().zip(vertex.weights);
        bones
            .map(|(bone, weight)| {
                let first = (frame * motion.bones + u32::from(bone)) * 3;
                let [a, b, c, d] = motion.rows[first as usize + axis];
                (a * x + b * y + c * z + d) * f32::from(weight) / 65535.0
            })
            .sum()
    })
}

/// 近い（重みは 65535 に丸めてあるので、少しゆるめる）。
fn close(a: [f32; 3], b: [f32; 3]) -> bool {
    a.iter().zip(&b).all(|(a, b)| (a - b).abs() < 1e-3)
}

/// z の軸の回りの半分の角の向き（四元数）。
fn about_z(degrees: f32) -> [f32; 4] {
    let half = degrees.to_radians() / 2.0;
    [0.0, 0.0, half.sin(), half.cos()]
}

/// 動く欄 1 つ: node・欄・刻み方・時刻・値。
type Move<'a> = (usize, &'a str, &'a str, &'a [f32], &'a [f32]);

/// 三角 1 つの mesh と、`tracks` の動き 1 つ。
fn moving(nodes: Value, tracks: &[Move<'_>]) -> Vec<u8> {
    let mut bin = Bin::default();
    let (p, n) = (bin.vec3(&TRIANGLE), bin.vec3(&UP));
    let (mut channels, mut samplers) = (Vec::new(), Vec::new());
    for (node, path, way, times, values) in tracks {
        let shape = if *path == "rotation" { "VEC4" } else { "VEC3" };
        let (input, output) = (bin.floats("SCALAR", times), bin.floats(shape, values));
        bin.accessors[input]["min"] = json!([times[0]]);
        bin.accessors[input]["max"] = json!([times[times.len() - 1]]);
        channels.push(json!({"sampler": samplers.len(), "target": {"node": node, "path": path}}));
        samplers.push(json!({"input": input, "output": output, "interpolation": way}));
    }
    bin.glb_with(
        json!([{"primitives": [{"attributes": {"POSITION": p, "NORMAL": n}}]}]),
        nodes,
        json!([0]),
        json!({"animations": [{"channels": channels, "samplers": samplers}]}),
    )
}

#[test]
fn 動かない物は_1_コマの表になり_骨を掛けない() {
    let model = read(&triangle()).unwrap();
    assert_eq!((model.motion.bones, model.motion.frames), (1, 1));
    assert_eq!(model.motion.length, 0.0);
    assert!(model.vertices.iter().all(|v| v.joints == [0; 4]));
    assert!(close(posed(&model, 0, 1), [1.0, 0.0, 0.0]));
}

#[test]
fn 部品の回る動きを_1_秒_30_コマに刻む() {
    // 親が z の回りに 90 度回り、三角は親から x に 2 離れている。動きは 0.5 秒から始まる。
    let turn = [about_z(0.0), about_z(90.0)].concat();
    let bytes = moving(
        json!([{"children": [1]}, {"mesh": 0, "translation": [2.0, 0.0, 0.0]}]),
        &[(0, "rotation", "LINEAR", &[0.5, 1.5], &turn)],
    );
    let model = read(&bytes).unwrap();
    assert_eq!(model.skipped, []);
    let motion = &model.motion;
    assert_eq!((motion.bones, motion.frames), (2, 30));
    assert!((motion.length - 1.0).abs() < 1e-6);
    assert_eq!(motion.rows.len(), 30 * 2 * 3);
    // 始めのコマは、動きの始めの姿。半ばは 45 度。
    assert!(close(posed(&model, 0, 1), [3.0, 0.0, 0.0]));
    let far = 3.0 * std::f32::consts::FRAC_1_SQRT_2;
    assert!(close(posed(&model, 15, 1), [far, far, 0.0]));
    // 囲む箱は、始めのコマの姿。
    assert!(near(model.low, [2.0, 0.0, 0.0]) && near(model.high, [3.0, 1.0, 0.0]));
}

#[test]
fn 刻み方ごとに_間の値を決める() {
    let slide = |way: &str, values: &[f32]| {
        let track = (0, "translation", way, &[0.0, 1.0][..], values);
        let model = read(&moving(json!([{"mesh": 0}]), &[track])).unwrap();
        assert_eq!(model.skipped, [], "{way}");
        [7, 15].map(|frame| posed(&model, frame, 0)[0])
    };
    let ends = [0.0, 0.0, 0.0, 6.0, 0.0, 0.0];
    let [early, middle] = slide("LINEAR", &ends);
    assert!((early - 1.4).abs() < 1e-3 && (middle - 3.0).abs() < 1e-3);
    let [early, middle] = slide("STEP", &ends);
    assert_eq!((early, middle), (0.0, 0.0));
    // 傾きがみな 0 の曲線: 半ばは真ん中、始めはゆっくり。
    let mut curve = [0.0; 18];
    curve[12] = 6.0;
    let [early, middle] = slide("CUBICSPLINE", &curve);
    let t = 7.0f32 / 30.0;
    assert!((early - 6.0 * t * t * (3.0 - 2.0 * t)).abs() < 1e-3);
    assert!((middle - 3.0).abs() < 1e-3);
}

/// 骨 2 本の骨組みに付いた三角。頂点 0 は骨 0・頂点 1 は骨 1・頂点 2 は半分ずつ。骨 1 は x = 1 に立ち、z の回りに 90 度まで回る。
fn rigged(joints: [[u8; 4]; 3], bones: Value) -> Vec<u8> {
    let mut bin = Bin::default();
    let (p, n) = (bin.vec3(&TRIANGLE), bin.vec3(&UP));
    let j = bin.push(joints.as_flattened(), 5121, "VEC4", 3);
    let w = bin.floats(
        "VEC4",
        &[1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.5, 0.5, 0.0, 0.0],
    );
    let still = |x: f32| {
        let mut m = [0.0f32; 16];
        (m[0], m[5], m[10], m[15], m[12]) = (1.0, 1.0, 1.0, 1.0, x);
        m
    };
    let before = bin.floats("MAT4", &[still(0.0), still(-1.0)].concat());
    let times = bin.floats("SCALAR", &[0.0, 1.0]);
    (bin.accessors[times]["min"], bin.accessors[times]["max"]) = (json!([0.0]), json!([1.0]));
    let turn = bin.floats("VEC4", &[about_z(0.0), about_z(90.0)].concat());
    let attributes = json!({"POSITION": p, "NORMAL": n, "JOINTS_0": j, "WEIGHTS_0": w});
    bin.glb_with(
        json!([{"primitives": [{"attributes": attributes}]}]),
        // 骨組みの付いた形では、形の node の置き方は使わない（glTF の決まり）。
        json!([
            {"mesh": 0, "skin": 0, "translation": [50.0, 0.0, 0.0]},
            {"children": [2]},
            {"translation": [1.0, 0.0, 0.0]},
        ]),
        json!([0, 1]),
        json!({
            "skins": [{"joints": bones, "inverseBindMatrices": before}],
            "animations": [{
                "channels": [{"sampler": 0, "target": {"node": 2, "path": "rotation"}}],
                "samplers": [{"input": times, "output": turn}],
            }],
        }),
    )
}

#[test]
fn 骨組みの骨を_重みで混ぜて曲げる() {
    let model = read(&rigged([[0; 4], [1, 0, 0, 0], [0, 1, 0, 0]], json!([1, 2]))).unwrap();
    assert_eq!(model.skipped, []);
    assert_eq!((model.motion.bones, model.motion.frames), (3, 30));
    // 始めは、もとの形のまま。
    for (at, position) in TRIANGLE.into_iter().enumerate() {
        assert!(close(posed(&model, 0, at), position), "{at}");
    }
    // 半ば: 骨 1 が 45 度回る。骨 0 の頂点と、骨 1 の軸の上の頂点は動かない。半分ずつの頂点 (0,1,0) は、
    // 動かない所と、(1,0,0) の回りに 45 度回した (1−√2,0,0) の真ん中。
    assert!(close(posed(&model, 15, 0), [0.0, 0.0, 0.0]));
    assert!(close(posed(&model, 15, 1), [1.0, 0.0, 0.0]));
    let half = (1.0 - std::f32::consts::SQRT_2) / 2.0;
    assert!(close(posed(&model, 15, 2), [half, 0.5, 0.0]));
    assert!(near(model.low, [0.0, 0.0, 0.0]) && close(model.high, [1.0, 1.0, 0.0]));
}

#[test]
fn 使えない骨組みは_動かさずに描いて訳を残す() {
    let fine = [[0; 4], [1, 0, 0, 0], [0, 1, 0, 0]];
    let check = |bytes: &[u8], limits: Limits| {
        let model = read_with(bytes, limits).unwrap();
        assert_eq!(model.skipped, [Skipped::Rig(0)]);
        assert_eq!((model.triangles(), model.motion.frames), (1, 1));
        // 形の node の置き方で据える。
        assert!(near(model.low, [50.0, 0.0, 0.0]), "{:?}", model.low);
    };
    // 骨が多すぎる・無い骨を指す（こちらの骨組みは、使う形が無くても表に残る）。
    let outside = [[0; 4], [2, 0, 0, 0], [0, 1, 0, 0]];
    let bones = |bones| Limits {
        bones,
        ..Limits::default()
    };
    check(&rigged(fine, json!([1, 2])), bones(1));
    let model = read(&rigged(outside, json!([1, 2]))).unwrap();
    assert_eq!(model.skipped, [Skipped::Rig(0)]);
    assert!(near(model.low, [50.0, 0.0, 0.0]));
}

#[test]
fn 読めない動き_長すぎる動き_2_つめの動きは_訳を残す() {
    let nodes = || json!([{"mesh": 0}]);
    let ends = [0.0, 0.0, 0.0, 1.0, 0.0, 0.0];
    let slide = |times: &'static [f32], values: &'static [f32]| {
        let track = (0, "translation", "LINEAR", times, values);
        read(&moving(nodes(), &[track])).unwrap()
    };
    let long = slide(&[0.0, 10.5], &[0.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
    assert_eq!(long.skipped, [Skipped::Long]);
    assert_eq!((long.motion.bones, long.motion.frames), (1, 1));
    // ちょうど限りの長さは動かす。
    let most = slide(&[0.0, 10.0], &[0.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
    assert_eq!((most.skipped.len(), most.motion.frames), (0, 300));
    // 時刻が戻る・値の数が合わない・数でない値。
    for model in [
        slide(&[1.0, 0.0], &[0.0, 0.0, 0.0, 1.0, 0.0, 0.0]),
        slide(&[0.0, 1.0], &[0.0, 0.0, 0.0]),
        slide(&[0.0, 1.0], &[0.0, 0.0, 0.0, f32::NAN, 0.0, 0.0]),
    ] {
        assert_eq!(model.skipped, [Skipped::Motion]);
        assert_eq!(model.motion.frames, 1);
    }
    // 2 つめの動きは使わない。
    let track = (0, "translation", "LINEAR", &[0.0, 1.0][..], &ends[..]);
    let bytes = moving(nodes(), &[track]);
    let size = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
    let mut root: Value = serde_json::from_slice(&bytes[20..20 + size]).unwrap();
    let first = root["animations"][0].clone();
    root["animations"].as_array_mut().unwrap().push(first);
    let model = read(&glb(&root, &bytes[28 + size..])).unwrap();
    assert_eq!(model.skipped, [Skipped::Motions(2)]);
    assert_eq!(model.motion.frames, 30);
}

#[test]
fn 動いて鏡に写る形も_三角の回る向きを戻す() {
    let bytes = moving(
        json!([{"mesh": 0, "scale": [-1.0, 1.0, 1.0]}]),
        &[(0, "translation", "LINEAR", &[0.0, 1.0], &[0.0; 6])],
    );
    let model = read(&bytes).unwrap();
    assert_eq!(model.motion.bones, 2);
    let at = [0, 1, 2].map(|i| posed(&model, 0, model.indices[i] as usize));
    assert!(area(at) > 0.0, "表が裏を向いた: {at:?}");
    // 休む姿は写らず、動きの始めから鏡に写る形も同じ。
    let flip = [-1.0, 1.0, 1.0, -1.0, 1.0, 1.0];
    let bytes = moving(
        json!([{"mesh": 0}]),
        &[(0, "scale", "LINEAR", &[0.0, 1.0], &flip)],
    );
    let model = read(&bytes).unwrap();
    let at = [0, 1, 2].map(|i| posed(&model, 0, model.indices[i] as usize));
    assert!(area(at) > 0.0, "表が裏を向いた: {at:?}");
}

/// 三角の広さの 2 倍（手前から見て反時計回りなら正）。
fn area(at: [[f32; 3]; 3]) -> f32 {
    (at[1][0] - at[0][0]) * (at[2][1] - at[0][1]) - (at[2][0] - at[0][0]) * (at[1][1] - at[0][1])
}

#[test]
fn 溢れる動きは_動かさずに描いて訳を残す() {
    let huge = [f32::MAX, 0.0, 0.0, f32::MAX, 0.0, 0.0];
    let bytes = moving(
        json!([{"children": [1]}, {"mesh": 0}]),
        &[
            (0, "scale", "LINEAR", &[0.0, 1.0], &huge),
            (1, "scale", "LINEAR", &[0.0, 1.0], &huge),
        ],
    );
    let model = read(&bytes).unwrap();
    assert_eq!(model.skipped, [Skipped::Motion]);
    assert_eq!(model.motion.frames, 1);
    assert!(close(posed(&model, 0, 1), [1.0, 0.0, 0.0]));
}

#[test]
fn 描かない形は_骨を使わない() {
    // 1 つめの動く部品は、位置が数でないので描かない。骨の限りが 1 でも、2 つめの部品は動く。
    let mut bin = Bin::default();
    let (p, n) = (bin.vec3(&TRIANGLE), bin.vec3(&UP));
    let wrong = bin.vec3(&[[f32::NAN; 3]; 3]);
    let times = bin.floats("SCALAR", &[0.0, 1.0]);
    (bin.accessors[times]["min"], bin.accessors[times]["max"]) = (json!([0.0]), json!([1.0]));
    let slide = bin.floats("VEC3", &[0.0, 0.0, 0.0, 1.0, 0.0, 0.0]);
    let shape = |p: usize| json!({"primitives": [{"attributes": {"POSITION": p, "NORMAL": n}}]});
    let target =
        |node: usize| json!({"sampler": 0, "target": {"node": node, "path": "translation"}});
    let bytes = bin.glb_with(
        json!([shape(wrong), shape(p)]),
        json!([{"mesh": 0}, {"mesh": 1}]),
        json!([0, 1]),
        json!({"animations": [{
            "channels": [target(0), target(1)],
            "samplers": [{"input": times, "output": slide}],
        }]}),
    );
    let limits = Limits {
        bones: 1,
        ..Limits::default()
    };
    let model = read_with(&bytes, limits).unwrap();
    assert_eq!(model.skipped, [Skipped::Shape(0)]);
    assert_eq!((model.motion.bones, model.motion.frames), (2, 30));
}
