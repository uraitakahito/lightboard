# lightboard

[English](README.en.md) ・ **文書: https://uraitakahito.github.io/lightboard/**

[castlist](https://github.com/uraitakahito/castlist)・[artifact-shelf](https://github.com/uraitakahito/artifact-shelf)・[pagetray](https://github.com/uraitakahito/pagetray)・[four-keys](https://github.com/uraitakahito/four-keys)・[actions-stopwatch](https://github.com/uraitakahito/actions-stopwatch) の記録を、ブラウザで見る画面のサーバー。[callboard](https://github.com/uraitakahito/callboard) の画面を、Rust・WebAssembly・[egui](https://github.com/emilk/egui) で作り直した物。

画面は、入口・現況・相関図・使用量・Four Keys・ページ・メッセージ・課題の一覧・課題 1 つのやりとり。画面の path は callboard と同じで（現況は、callboard には無い）、callboard の前の URL は今の URL へ送る。変えたことは [CHANGELOG.md](CHANGELOG.md)。

## 動かす

出した版の image は `ghcr.io/uraitakahito/lightboard:v<版>`（arm64）。container の中では 8080 番で聞く。

```sh
docker run --rm -p 127.0.0.1:18810:8080 \
  -e LIGHTBOARD_CASTLIST_URL=http://<host>:<port> \
  -e LIGHTBOARD_PAGETRAY_URL=http://<host>:<port> \
  -e LIGHTBOARD_ARTIFACT_SHELF_URL=http://<host>:<port> \
  ghcr.io/uraitakahito/lightboard:v<版>
```

data は持たない。Host が `127.0.0.1` か `localhost` の問いだけに答える。

## 文書

| 章 | 中身 |
|---|---|
| [動かす](https://uraitakahito.github.io/lightboard/run.html) | 起こし方（source からも）・設定・動いているかの確かめ方・版の上げ方・困った時 |
| [画面](https://uraitakahito.github.io/lightboard/screens.html) | 画面ごとの path と引数・動かし方・数の見方 |
| [開発](https://uraitakahito.github.io/lightboard/development.html) | crate の作り・確かめ・手元で image を作る・依存の弱点の知らせが出た日・文書を直す |
| [版を出す](https://uraitakahito.github.io/lightboard/release.html) | release の手順と、落ちた時 |

文書の元は `docs/`（日本語は `docs/src/`、英語は `docs/en/`。mdBook で作る）。site は release の tag で出るので、出した版の文書になる。

## license

[MIT](LICENSE)。画面に出す GitHub の印は GitHub, Inc. の商標で、この license は及ばない（[NOTICE](NOTICE)）。
