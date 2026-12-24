# 動かす・確かめる

[English](../en/run.md)

lightboard は記録を持たない。上流の server に聞いて、画面にして返すだけなので、止めても失う物は無い。`127.0.0.1` にだけ出す使い方を前提にし、サインインは無い（Host が `127.0.0.1` か `localhost` でない問いは断る）。

## 設定

環境変数で渡す。起きる時に 1 度読み、形が違えば、訳を log に出して起きない。

| 名 | 中身 | 既定 |
|---|---|---|
| `LIGHTBOARD_LISTEN` | 待ち受ける所 | `0.0.0.0:8080` |
| `LIGHTBOARD_CASTLIST_URL` | castlist に聞く先（セッションと使用量） | 無い（要る） |
| `LIGHTBOARD_PAGETRAY_URL` | pagetray に聞く先（メッセージの記録） | 無い（要る） |
| `LIGHTBOARD_ARTIFACT_SHELF_URL` | artifact-shelf に聞く先（ページと file） | 無い（要る） |
| `LIGHTBOARD_FOUR_KEYS_URL` | four-keys に聞く先（開発の 4 つの数） | 無い（Four Keys の画面に、設定の名を出す） |
| `LIGHTBOARD_ACTIONS_STOPWATCH_URL` | actions-stopwatch に聞く先（CI の待ちと実行の時間） | 無い（相関図と現況に CI が出ない） |
| `LIGHTBOARD_ARTIFACT_SHELF_LINK_URL` | ブラウザがページの本文と file を開く URL の頭 | `http://127.0.0.1:8801` |
| `LIGHTBOARD_HEPTASCOPE_LINK_URL` | 上の帯から heptascope を開く URL の頭 | `http://127.0.0.1:8804` |
| `LIGHTBOARD_AUTHZDESK_LINK_URL` | 上の帯から authzdesk を開く URL の頭 | `http://127.0.0.1:8805` |
| `LIGHTBOARD_EXCHANGES_SINCE` | メッセージを送る側が、返事の先を付け始めた時刻（RFC 3339）。これより前の頼みは、返事が無くても返事待ちにしない | 無い（どの頼みも数える） |

- URL は、どれも `http://<host>:<port>` の形だけを受ける。
- **聞く先と link の頭は別**。聞く先は lightboard が（container なら中から）つなぐ所で、container の中の `127.0.0.1` は container 自身を指す。同じ network の container の名か、host の名で書く。link の頭は、人がブラウザで開く所。
- 名と値の形は callboard の `CALLBOARD_…` と同じなので、頭を替えればそのまま写せる。

上流の要る版は、版ごとに [CHANGELOG](../../CHANGELOG.md) の「上流」の行に書く。

## 確かめる

起こす命令は [README](../../README.md#動かす)。下の `<port>` は、起こした時に開けた port。

1. `curl -s http://127.0.0.1:<port>/healthz` が `{"status":"ok","version":"<版>",…}` を返す。lightboard 自身が生きているかだけを答え、上流には聞かない。
2. ブラウザで `http://127.0.0.1:<port>/` を開く。入口の「上流」に、つながっている物は版が、つながらない物は訳が出る。画面を開かずに見るなら `curl -s http://127.0.0.1:<port>/api/home`。
3. LAN に開いていないかを見る: `lsof -nP -iTCP:<port> -sTCP:LISTEN` が `127.0.0.1:<port>` だけを出す。`*:<port>` なら、`-p` に `127.0.0.1:` を書き忘れている。

**画面の URL は、上流が止まっていても、引数が誤っていても 200 を返す**（画面が起きてから読み、訳を中に出す）。状態の数で見張るなら、lightboard は `/healthz`、castlist は `/api/usage`、pagetray は `/api/messages`、artifact-shelf は `/api/pages` を見る（上流に聞けなければ 503）。`/api/home`・`/api/board`・`/api/four-keys` は、上流が止まっていても 200 を返し、訳を本文に書く。

## 困った時

log は stdout だけに出る（`docker logs <名>`）。出るのは、起きた時と止まる時の行・上流に聞けなかった訳・断った問い。問い合わせごとの行は出さず、上流の答えの本文も書かない。

| 見えている物 | 見る所 |
|---|---|
| 起きない | log の終わりの `lightboard: …` の行。どの環境変数が、なぜ読めないかが書いてある。名の無い行は、`LIGHTBOARD_LISTEN` の形が違うか、その port がもう使われている |
| 画面に「聞けません」「届きません」 | log の `上流に聞けない` の行。`upstream=` がどの上流か、`api=` が聞いた先、`error=` が詳しい訳（名が引けない・port が違う・返った状態）。起きた時の行の `castlist=…` などで、聞く先の設定も見られる |
| 403 が返る | log の `refused` の行。`reason="host"` は Host が `127.0.0.1`・`localhost` でない、`reason="origin"` はブラウザの中のページからの書き込み、`reason="screen"` は、この画面でない所から file を上げようとした |
| 画面が白いまま | ブラウザが WebAssembly と、WebGPU か WebGL2 を使えるか。ブラウザの console に訳が出る |
| 新しい版にしたのに、画面が前のまま | 開いたままの画面は、読み直すまで前の版で動く |
| 現況に、待ちと「手を動かしている」が出ない | castlist が 6.2.0 より前。ほかの画面はそのまま使える |
