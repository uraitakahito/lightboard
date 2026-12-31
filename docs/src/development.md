# 開発

## 作り

| 所 | 中身 |
|---|---|
| `crates/core` | 画面と server の間の答えの型と、記録から数を組む計算 |
| `crates/server` | 上流から取得して JSON で返し、画面を配る server（axum）。画面に見せる字は組まず、鍵と値を返す |
| `crates/app` | 画面（egui）。ブラウザには wasm で配り、試験はブラウザ無しで流す。字は `crates/app/locales/` の日本語と英語 |
| `crates/*-client` | 上流の定義（Smithy の model）から作った client。`ci/gen.sh` が作り、手では直さない |
| `e2e` | ブラウザの試験（Playwright）。出した版の上流を一時の DB で起こして、本物のブラウザで見る。流し方は `e2e/playwright.config.ts` の頭 |
| `docs` | この本（mdBook）。日本語は `docs/src/`、英語は `docs/en/` |

## 確かめ

CI（`.github/workflows/ci.yml`）と同じ命令を手元でも流せる: `cargo fmt --all --check`・`cargo clippy --locked --all-targets -- -D warnings`・`cargo test --locked --workspace`。GPU の無い Linux では、図の試験に、CPU で描く Vulkan（`libvulkan1` と `mesa-vulkan-drivers`）が要る。

## 手元で image を作る

空の image に、binary 1 つと許しの文だけを置く。

```sh
docker build -f Containerfile -t lightboard:local .   # container build でも同じ
ci/smoke-image.sh lightboard:local                    # 本物の上流につないで、動くかを見る（docker build で作った物に）
```

出す image は手元では作らない（「[版を出す](release.md)」）。

## 画面の写しを撮り直す

この本の画面の写し（`docs/src/images/`・`docs/en/images/` の WebP）は、作り物の記録で CI が撮る。画面を替えたら撮り直す。

```sh
ci/docs-shots.sh   # workflow docs-shots を main で起こし、終わったら、日英の写しを docs/src/images/ と docs/en/images/ に置く
```

- 撮るのは試験の e2e と同じ物（出した版の上流を一時の DB で起こし、同じ commit の lightboard を Chromium で開く）。記録は `e2e/tests/shots.setup.ts`、撮る画面は `e2e/tests/docs.shots.ts`。
- 回の終わりは、`roster` が在れば `roster watch run <回の id>` で待つ（上限 60 分）。`roster` が無い所では `gh run watch` で待つ。通らなければ写しを置かずに止まる。終了コードは、`roster` の道では `roster watch` と同じ（10 回が落ちた・20 まだ・1 見張れない）、`gh` の道では回が通らない時も見られない時も `gh run watch` の物（多くは 1）。20 なら `ci/docs-shots.sh --run <回の id>` を起こし直せば、続けて待って置く（比べの回は、起こした時と同じ `--set <組>` を頭に付ける。組と回の中身が合わなければ、写しを置かずに止まる）。数十分かかるので、roster のメンバーは Bash の裏で起こし、終わりに起こされてから差分を見る。
- 撮る手の file を替えた PR でも workflow が動き、写しが artifact `docs-shots` に残る。`ci/docs-shots.sh --run <回の id>` で、その回が終わるのを待ってから写しを置ける。
- 現況の図の置き方を替える PR では、前と後を同じ作り物の記録で比べる写しを撮る: `ci/docs-shots.sh --set compare-5 <branch>`（5 班）と `--set compare-8`（8 班）。撮るのは現況の 2 枚（1600×900 の窓と幅 900 の窓）で、`target/docs-shots-<組>/` に置き、説明書の写しは替えない。
- 置いたら、commit の前に 1 枚ずつ開いて見る: 手元の path・本物の名・人の名・会話の字が写っていないか、絵が崩れていないか。

## 依存の弱点の知らせが出た日

CI の job `advisories`（`cargo deny check advisories`）は、PR ごとと週に 1 度、依存の弱点の知らせ（[RustSec](https://rustsec.org/)）を見る。知らせは commit と関わりなく出るので、変えていない所で赤くなることがある。同じ job の `pnpm audit` は、ブラウザの試験（`e2e/`）の依存を見る。こちらが落ちたら、`e2e/` で直した版に上げる（版は固定して書いてあるので `pnpm update --latest <名>`）。

1. `cargo deny check advisories` を手元で流し、どの crate の・どの使い方の話かを読む。
2. 直した版が出ていれば、`cargo update -p <crate>` で上げ、その PR だけを先に merge する。公開から 2 日たっていない版は選ばれない（`.cargo/config.toml`）。急ぐ弱点なら、中身を見てから、その版を名指す（`CARGO_RESOLVER_INCOMPATIBLE_PUBLISH_AGE=allow cargo update -p <crate> --precise <版>`）。
3. 直した版が無く、lightboard がその使い方をしていなければ、`deny.toml` の `[advisories]` の `ignore` に、番号と訳（なぜ当たらないか・いつ見直すか）を書いて外す。訳の無い除外はしない。
4. 直した版が無く、当たる使い方をしているなら、その crate を外すか替える。

## この本を直す

この本は [mdBook](https://rust-lang.github.io/mdBook/) で作る。版は `.github/workflows/docs.yml` の `MDBOOK_VERSION`（手元には `cargo install mdbook --version <版> --locked`）。

```sh
ci/docs-build.sh   # 日本語を docs/book/ に、英語を docs/book/en/ に作り、下の 5 つを見る
```

- 日本語（`docs/src/`）と英語（`docs/en/`）は、同じ file の名で、同じ PR で直す。片方にだけ在る章は、作る時に落ちる。
- 章の中から、本の外の file（CHANGELOG・code など）へは、`https://github.com/uraitakahito/lightboard/blob/main/…` の形の URL で link する（相対の link は site に写らない）。相対の link が本の外か、無い file を指すと、作る時に落ちる（anchor の `#起こす` などは見ないので、見出しを替えたら、それを指す anchor も直す）。
- 本の中の絵（撮り直す写しのほか、手で撮って置いた物も）が 1 枚 150 KiB か、合わせて 1 MiB を超えると、作る時に落ちる（site は版ごとに出し直すので）。
- mdbook が警告を出すと、作る時に落ちる。閉じていない HTML の tag は site で字が消えるので、`<名>` のような山かっこの字は `` ` `` で囲む。
- 英語の本の本文と目次（`docs/en/SUMMARY.md`）に日本語が残ると、作る時に落ちる。本文でわざと残す字（CHANGELOG の節の名など）は `<span lang="ja">…</span>` で囲む（目次では囲んでも落ちる）。
- PR と main への push では、文書の workflow が作れるかだけを見る。site に出るのは、release の tag の push か、手で起こした時（「[版を出す](release.md)」）。
