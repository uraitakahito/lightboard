# lightboard

lightboard は、AI のコーディングのエージェント（Claude Code・Codex CLI）が手分けして進める仕事の記録を、ブラウザで見る画面のサーバー。記録は自分では持たず、記録を持つサーバー（上流）から取得して表示する。

| 上流 | 見せる物 |
|---|---|
| [castlist](https://github.com/uraitakahito/castlist) | セッションと、トークンの使用量 |
| [message-records](https://github.com/uraitakahito/message-records)（前の名 pagetray） | エージェントの間のメッセージ |
| [artifact-shelf](https://github.com/uraitakahito/artifact-shelf) | 依頼書・提案・結果などのページと file |
| [four-keys](https://github.com/uraitakahito/four-keys) | デプロイの頻度などの、開発の 4 つの数（無くても動く） |
| [actions-stopwatch](https://github.com/uraitakahito/actions-stopwatch) | CI の待ちと実行の時間（無くても動く） |

画面は Rust と [egui](https://github.com/emilk/egui) で書き、WebAssembly にしてブラウザに配る。前の [callboard](https://github.com/uraitakahito/callboard) を作り直した物で、画面の path も callboard と同じ。

![現況の画面。中に TPM、上に Product Manager、まわりに課題ごとのメンバーの球を 3D で描き、飛んでいるメッセージと返事待ちの線を出す。左に返事待ちの一覧、右に今の流れ、下にメンバー・CI・片付いた物の板](images/board.webp)

<small>現況の画面（作り物の記録で撮った物）</small>

## できること

- **現況**: 今居るメンバー・飛んでいるメッセージ・返事待ち・止まっている時間・CI を、3D の図と一覧で 1 枚に見る。
- **相関図**: 課題ごとのセッションを 3D の図に並べ、選んだ物の詳しい所をパネルで読む。
- **使用量・Four Keys**: model・役割・課題ごとの額とトークン、開発の 4 つの数。
- **ページ・メッセージ・課題**: 記録を絞り込み、本文まで読む。

画面ごとの説明は「[画面](screens.md)」。画面の字は日本語と English で替えられる。

## 動かしてみる

出した版の image を、上流の URL を渡して起こす（`<版>` は [release](https://github.com/uraitakahito/lightboard/releases) の版）。

```sh
docker run --rm -p 127.0.0.1:18810:8080 \
  -e LIGHTBOARD_CASTLIST_URL=http://<host>:<port> \
  -e LIGHTBOARD_MESSAGE_RECORDS_URL=http://<host>:<port> \
  -e LIGHTBOARD_ARTIFACT_SHELF_URL=http://<host>:<port> \
  ghcr.io/uraitakahito/lightboard:v<版>
```

ブラウザで `http://127.0.0.1:18810/` を開く。入口の画面に、上流につながっているかが出る。設定の全部・source からの起こし方・困った時に見る所は「[動かす](run.md)」。

- data は持たない。止めても失う物は無い。
- `127.0.0.1` にだけ出す使い方を前提にし、サインインは無い（Host が `127.0.0.1` か `localhost` でない問いは断る）。

## この本の章

| 章 | 中身 |
|---|---|
| [動かす](run.md) | 起こし方・設定・動いているかの確かめ方・版の上げ方・困った時 |
| [画面](screens.md) | 画面ごとの path と引数・動かし方・数の見方・言葉 |
| [開発](development.md) | crate の作り・確かめ・手元で image を作る・依存の弱点の知らせ・この本を直す |
| [版を出す](release.md) | release の手順と、落ちた時 |

変えたことは [CHANGELOG](https://github.com/uraitakahito/lightboard/blob/main/CHANGELOG.md)。license は [MIT](https://github.com/uraitakahito/lightboard/blob/main/LICENSE)。画面に出す GitHub の印は GitHub, Inc. の商標で、この license は及ばない（[NOTICE](https://github.com/uraitakahito/lightboard/blob/main/NOTICE)）。
