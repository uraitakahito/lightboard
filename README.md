# lightboard

[English](README.en.md)

[castlist](https://github.com/uraitakahito/castlist)・[artifact-shelf](https://github.com/uraitakahito/artifact-shelf)・[pagetray](https://github.com/uraitakahito/pagetray)・[four-keys](https://github.com/uraitakahito/four-keys)・[actions-stopwatch](https://github.com/uraitakahito/actions-stopwatch) の記録を、ブラウザで見る画面のサーバー。[callboard](https://github.com/uraitakahito/callboard) の画面を、Rust・WebAssembly・[egui](https://github.com/emilk/egui) で作り直した物。

画面は、入口・現況・相関図・使用量・Four Keys・ページ・メッセージ・課題の一覧・課題 1 つのやりとり（[画面の説明](docs/src/screens.md)）。画面の path は callboard と同じで（現況は、callboard には無い）、callboard の前の URL は今の URL へ送る。変えたことは [CHANGELOG.md](CHANGELOG.md)。

## 動かす

要る物は Rust（版は `rust-toolchain.toml`）と、`curl`・`bash`。

```sh
ci/build-web.sh   # 画面を wasm にして、crates/server/web/ に置く（server の build が埋め込む）
LIGHTBOARD_LISTEN=127.0.0.1:18810 \
LIGHTBOARD_CASTLIST_URL=http://<host>:<port> \
LIGHTBOARD_PAGETRAY_URL=http://<host>:<port> \
LIGHTBOARD_ARTIFACT_SHELF_URL=http://<host>:<port> \
  cargo run --release -p lightboard
```

環境変数の名と中身・動いているかの確かめ方・困った時に見る所は [docs/src/run.md](docs/src/run.md)。data は持たない。Host が `127.0.0.1` か `localhost` の問いだけに答える。

出した版の image は `ghcr.io/uraitakahito/lightboard:v<版>`（arm64）。container の中では 8080 番で聞く。環境変数は上と同じ。

```sh
docker run --rm -p 127.0.0.1:18810:8080 \
  -e LIGHTBOARD_CASTLIST_URL=http://<host>:<port> \
  -e LIGHTBOARD_PAGETRAY_URL=http://<host>:<port> \
  -e LIGHTBOARD_ARTIFACT_SHELF_URL=http://<host>:<port> \
  ghcr.io/uraitakahito/lightboard:v<版>
```

### 版を上げる

data を持たないので、前の container を止めて消し、同じ環境変数で新しい版を起こすだけ。戻す時も、前の版で同じことをする。

1. [CHANGELOG.md](CHANGELOG.md) の間の版の節で、上流の要る版と、環境変数が変わっていないかを見る。
2. 前の container の名・port・環境変数を控えてから（`docker inspect <名>`）、止めて消し、同じ物を付けて、image の `v<版>` だけを替えて起こす。[release](https://github.com/uraitakahito/lightboard/releases) に書いた digest を `v<版>@sha256:<digest>` と付ければ、出した物と同じ物だけが起きる。
3. `/healthz` の `version` が新しい版になったのを見る。開いたままの画面は、読み直すと新しくなる。

### 手元で image を作る

空の image に、binary 1 つと許しの文だけを置く。

```sh
docker build -f Containerfile -t lightboard:local .   # container build でも同じ
ci/smoke-image.sh lightboard:local                    # 本物の上流につないで、動くかを見る（docker build で作った物に）
```

版の出し方は [docs/src/release.md](docs/src/release.md)。

## 作り

| 所 | 中身 |
|---|---|
| `crates/core` | 画面と server の間の答えの型と、記録から数を組む計算 |
| `crates/server` | 上流に聞いて JSON で返し、画面を配る server（axum）。画面に見せる字は組まず、鍵と値を返す |
| `crates/app` | 画面（egui）。ブラウザには wasm で配り、試験はブラウザ無しで流す。字は `crates/app/locales/` の日本語と英語 |
| `crates/*-client` | 上流の定義（Smithy の model）から作った client。`ci/gen.sh` が作り、手では直さない |
| `e2e` | ブラウザの試験（Playwright）。出した版の上流を一時の DB で起こして、本物のブラウザで見る。流し方は `e2e/playwright.config.ts` の頭 |

確かめは CI（`.github/workflows/ci.yml`）と同じ命令を手元でも流せる: `cargo fmt --all --check`・`cargo clippy --locked --all-targets -- -D warnings`・`cargo test --locked --workspace`。GPU の無い Linux では、図の試験に、CPU で描く Vulkan（`libvulkan1` と `mesa-vulkan-drivers`）が要る。

## 依存の弱点の知らせが出た日

CI の job `advisories`（`cargo deny check advisories`）は、PR ごとと週に 1 度、依存の弱点の知らせ（[RustSec](https://rustsec.org/)）を見る。知らせは commit と関わりなく出るので、変えていない所で赤くなることがある。同じ job の `pnpm audit` は、ブラウザの試験（`e2e/`）の依存を見る。こちらが落ちたら、`e2e/` で直した版に上げる（版は固定して書いてあるので `pnpm update --latest <名>`）。

1. `cargo deny check advisories` を手元で流し、どの crate の・どの使い方の話かを読む。
2. 直した版が出ていれば、`cargo update -p <crate>` で上げ、その PR だけを先に merge する。公開から 2 日たっていない版は選ばれない（`.cargo/config.toml`）。急ぐ弱点なら、中身を見てから、その版を名指す（`CARGO_RESOLVER_INCOMPATIBLE_PUBLISH_AGE=allow cargo update -p <crate> --precise <版>`）。
3. 直した版が無く、lightboard がその使い方をしていなければ、`deny.toml` の `[advisories]` の `ignore` に、番号と訳（なぜ当たらないか・いつ見直すか）を書いて外す。訳の無い除外はしない。
4. 直した版が無く、当たる使い方をしているなら、その crate を外すか替える。
