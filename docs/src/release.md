# 版を出す

image は `ghcr.io/uraitakahito/lightboard:v<版>`。作るのも置くのも release の workflow（[`.github/workflows/release.yml`](https://github.com/uraitakahito/lightboard/blob/main/.github/workflows/release.yml)）だけで、手元からは置かない（手元の build には、commit していない file と、home の path が入りうる）。

repo が public なので、置いた image は、初めからだれでも取れる。人が中身を見られるのは tag を打つ前だけなので、確かめ（`ci/check-image.sh`・`ci/smoke-image.sh`）を緩める PR は、よく見てから merge する。

1. 版を上げる PR を出す。替えるのは 3 つ: `Cargo.toml` の `[workspace.package]` の `version`・`Cargo.lock`（`cargo update --workspace --offline`）・`CHANGELOG.md` の `## Unreleased` を `## <版>` に。節には、上流の要る版と、動かし方が変わったかを書く。
2. merge した後の main の commit に tag を打つ。打つ前に、`ci/check-release-version.sh v<版>` が通るのを見る。
   ```sh
   git fetch origin && git tag v<版> origin/main && git push origin v<版>
   ```
3. workflow が、image を作り、中身・設定・秘密の走査・動くかを見て、みな通った時だけ、確かめたその image を置き、release に digest と中身の一覧を書く。rc（`v<版>-rc.<n>`）でない、いちばん新しい版なら `latest` も付ける。
4. release に digest が出たのを見る。
5. 同じ tag の push で、文書の workflow（`.github/workflows/docs.yml`）が、この本を GitHub Pages（https://uraitakahito.github.io/lightboard/）に出す。出たのを見る。rc の tag でも出るので、site は rc の版の文書になる（次の版を出すまで）。release を待たずに main の文書を出す時は、この workflow を main で手で起こす（`gh workflow run docs.yml --ref main`）。

## 落ちた時

- 出した tag は打ち直さない（digest が変わる）。直して、次の版を出す。
- 確かめ（job `check`）で落ちた: 何も置かれていない。
- 同じ tag の image が在るか無いかを聞けずに、job `push` が落ちた: まだ何も置いていない。registry が戻ってから、落ちた job だけを流し直す（`gh run rerun <run の id> --failed`）。
- 初めの release で、registry が「無い」と答えず、「決められない」で落ちた: package がまだ無いためなら、流し直しても直らない。job の log に出る registry の答えを読み、`ci/check-image-absent.sh` を直して次の版を出す。
- image を置いた後で、job `push` が落ちた: 流し直さない（「もうある」で必ず落ちる）。release が出ていなければ、log に在る digest で `gh release create` を手で打つ。
- job `latest` だけが落ちた: 同じく流し直す。それまで `latest` は前の版を指す。
- 文書（job `docs`・`deploy`）だけが落ちた: image と release はそのまま。`gh workflow run docs.yml --ref v<版>` で、その版の文書を出し直す（`--ref main` だと、tag より後の main の文書が出る）。
- 出してはいけない物を出した: GitHub の package の画面で、その版を消す。秘密なら、すぐ替える（取った人の手元には残る）。

## 初めに 1 度だけの設定

repo の設定で、次がしてある（無いと、文書が出ない）。

| 設定 | 所 | 無い時 |
|---|---|---|
| GitHub Pages を GitHub Actions から出す | Settings → Pages → Build and deployment → Source を「GitHub Actions」に | 文書の workflow の job `deploy` が落ちる |
| `github-pages` の環境に、main と tag `v*` からの deploy を許す | Settings → Environments → `github-pages` → Deployment branches and tags | tag の push で動いた job `deploy` が、環境の決まりで断られる |
