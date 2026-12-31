# 動かす

lightboard は記録を持たない。上流の server から取得して表示するだけなので、止めても失う物は無い。`127.0.0.1` にだけ出す使い方を前提にし、サインインは無い（Host が `127.0.0.1` か `localhost` でない問いは断る）。

## 起こす

出した版の image は `ghcr.io/uraitakahito/lightboard:v<版>`（arm64。[release](https://github.com/uraitakahito/lightboard/releases) に版ごとの digest がある）。container の中では 8080 番で聞く。上流の `<host>:<port>` は、下の「設定」を見て、動いている物を書く。

```sh
docker run --rm -p 127.0.0.1:18810:8080 \
  -e LIGHTBOARD_CASTLIST_URL=http://<host>:<port> \
  -e LIGHTBOARD_MESSAGE_RECORDS_URL=http://<host>:<port> \
  -e LIGHTBOARD_ARTIFACT_SHELF_URL=http://<host>:<port> \
  ghcr.io/uraitakahito/lightboard:v<版>
```

`-p` には `127.0.0.1:` を必ず書く（書かないと LAN に開く）。

source から起こすなら、Rust（版は `rust-toolchain.toml`）と、`curl`・`bash` が要る。

```sh
ci/build-web.sh   # 画面を wasm にして、crates/server/web/ に置く（server の build が埋め込む）
LIGHTBOARD_LISTEN=127.0.0.1:18810 \
LIGHTBOARD_CASTLIST_URL=http://<host>:<port> \
LIGHTBOARD_MESSAGE_RECORDS_URL=http://<host>:<port> \
LIGHTBOARD_ARTIFACT_SHELF_URL=http://<host>:<port> \
  cargo run --release -p lightboard
```

## 設定

環境変数で渡す。起きる時に 1 度読み、形が違えば、訳を log に出して起きない。

| 名 | 中身 | 既定 |
|---|---|---|
| `LIGHTBOARD_LISTEN` | 待ち受ける所 | `0.0.0.0:8080` |
| `LIGHTBOARD_CASTLIST_URL` | castlist の URL（セッションと使用量の取得元） | 無い（要る） |
| `LIGHTBOARD_MESSAGE_RECORDS_URL` | message-records の URL（メッセージの記録の取得元） | 無い（要る） |
| `LIGHTBOARD_ARTIFACT_SHELF_URL` | artifact-shelf の URL（ページと file の取得元） | 無い（要る） |
| `LIGHTBOARD_ACTIONS_STOPWATCH_URL` | actions-stopwatch の URL（CI の待ちと実行の時間の取得元） | 無い（時系列と現況に CI が出ない） |
| `LIGHTBOARD_ARTIFACT_SHELF_LINK_URL` | ブラウザがページの本文と file を開く URL の頭 | `http://127.0.0.1:8801` |
| `LIGHTBOARD_HEPTASCOPE_LINK_URL` | 上の帯から heptascope を開く URL の頭 | `http://127.0.0.1:8804` |
| `LIGHTBOARD_AUTHZDESK_LINK_URL` | 上の帯から authzdesk を開く URL の頭 | `http://127.0.0.1:8805` |
| `LIGHTBOARD_STOPWATCH_VIEW_LINK_URL` | 上の帯から stopwatch-view（CI の待ちと長さの画面）を開く URL の頭。無ければ link を出さない | 無い（任意） |
| `LIGHTBOARD_FOUR_KEYS_VIEW_LINK_URL` | 上の帯から four-keys-view（開発の 4 つの数の画面）を開く URL の頭。前の Four Keys の画面の URL（`/four-keys/`）も、ここへ送る。無ければ link を出さず、送らない | 無い（任意） |
| `LIGHTBOARD_TOKEN_USAGE_VIEW_LINK_URL` | 上の帯と、時系列のセッションのパネルから token-usage-view（使用量の画面）を開く URL の頭。上の帯の字は「使用量 ↗」、パネルはそのセッションの画面（`/?session=<セッションの id>`）を開く。前の使用量の画面の URL（`/usage/`）も、ここへ送る。無ければ link を出さず、送らない | 無い（任意） |
| `LIGHTBOARD_LOCAL_ISSUES_VIEW_LINK_URL` | 上の帯から local-issues-view（課題の結びを見る画面）を開く URL の頭。上の帯の字は「課題の結び ↗」。無ければ link を出さない | 無い（任意） |
| `LIGHTBOARD_MACHINE_METRICS_VIEW_LINK_URL` | 上の帯から machine-metrics-view（計算機の負荷の数の画面）を開く URL の頭。無ければ link を出さない | 無い（任意） |
| `LIGHTBOARD_EXCHANGES_SINCE` | メッセージを送る側が、返事の先を付け始めた時刻（RFC 3339）。これより前の頼みは、返事が無くても返事待ちにしない | 無い（どの頼みも数える） |
| `LIGHTBOARD_GITHUB_MARK_FILE` | 現況の「紋の看板」に描く GitHub の mark（SVG）の file の path（下の「GitHub の mark」）。起きる時に 1 度だけ読む | 無い（看板を描かない） |
| `LIGHTBOARD_MODEL_FILE` | 現況の図に置くモデル（glTF の `.glb`）の file の path（下の「モデル」）。起きる時に 1 度だけ読む | 無い（置物を描かない） |
| `LIGHTBOARD_DIRECTOR_PROJECT` | 前の版の行（役 `tpm` のまま上に立つ行）のための、上に立つ project（その TPM の席が Director）。roster の役 `director` の者は、この設定が無くても Director と読む（「画面」の現況の組織）。folder の最後の段（例 `hq`。`/` で切った段で、`-` では切らない）か、folder の path の全部。英数字と `.`・`_`・`-`・`/` だけ。2 つ以上の project に合う時は Director を置かない | 無い（組織の段を描かない） |

- URL は、どれも `http://<host>:<port>` の形だけを受ける。
- **上流の URL と link の頭は別**。上流の URL は lightboard が（container なら中から）つなぐ所で、container の中の `127.0.0.1` は container 自身を指す。同じ network の container の名か、host の名で書く。link の頭は、人がブラウザで開く所。
- 名と値の形は callboard の `CALLBOARD_…` と同じなので、頭を替えればそのまま写せる。

### GitHub の mark

現況の GitHub の台座の上の「紋の看板」は、GitHub の mark（Invertocat）を、暗い地に白 1 色で描く。mark は GitHub, Inc. の商標で、使い方は [GitHub の logo の決まり](https://brand.github.com/foundations/logo)に従う。**lightboard は、看板の mark の file を配らない**（repo にも image にも入れない。現況の一覧で GitHub へ飛ぶ行の横に出す小さい印は別で、[NOTICE](https://github.com/uraitakahito/lightboard/blob/main/NOTICE) のとおり画面に入れて配る）。看板を出すには、使う人が GitHub の配る mark の SVG（GitHub の [Octicons](https://github.com/primer/octicons) の [`icons/mark-github-24.svg`](https://github.com/primer/octicons/blob/main/icons/mark-github-24.svg)。16 の物も読める）を手元に置き、`LIGHTBOARD_GITHUB_MARK_FILE` でその path を名指す（container なら、file の在る folder を読むだけで mount し、中の path を書く）。

- 読むのは起きる時の 1 度だけ。file を替えたら起こし直す。
- 64 KiB までの、普通の file だけを読む。path の命令は M・L・H・V・C・S・A・Z（大文字・小文字。弧の旗を `01` と詰めて書いた物も）、変形は `scale(n)` だけ、塗りの規則は属性の `fill-rule` の `evenodd`・`nonzero`（書かなければ nonzero）だけを読み、画面も同じ規則で塗る（ほかは形が変わるので読まない。`style` で書いた規則・path ごとに違う規則も読まない）。path でない tag（`g` など）の変形と、見えない形を持ちうる tag（`defs`・`clipPath`・`mask`・`symbol`・`pattern`・`use`）の在る file も読まない。
- 読めない時は、起きた時の記録に `github-mark=<path>: 読まない: <訳>` の 1 行を出し、看板を描かない（server は止めない）。読めた時は `github-mark=<path> outlines=<数> points=<数>`。
- 画面へは、輪郭の点と塗りの規則だけを `GET /api/github-mark` で渡す（設定が無い・読めない時は `null`。mark を使わない環境で、画面の console に 404 を出さない）。

### モデル

現況の図に、3D のモデル（Blender などから書き出した glTF の binary の形 `.glb`）を置物として 1 体置くための設定。描くのは、形・色と質感・動き（見え方は「[画面](screens.md)」の「現況の置物」）。**lightboard はモデルの file を配らない**（repo にも image にも入れない）。使う人が `.glb` を手元に置き、`LIGHTBOARD_MODEL_FILE` でその path を名指す（container なら、file の在る folder を読むだけで mount し、中の path を書く）。

- 読むのは起きる時の 1 度だけ。file を替えたら起こし直す。
- 8 MiB までの、普通の file だけを読む。server が見るのは頭（`glTF` の印と、版が 2 であること）だけで、中身は確かめない。字の形（`.gltf`）は読まない。
- 読めない時は、起きた時の記録に `model=<path>: 読まない: <訳>` の 1 行を出す（server は止めない）。読めた時は `model=<path> bytes=<大きさ>`。
- 中身は画面が読む。読むのは `.glb` の中の byte だけで、三角の形だけを描く。限りは、三角が合わせて 5 万・読む値（位置・面の向き・絵の座標・骨・番号・動き）が合わせて 800 万・材質の替わる所が 256・絵が 16 枚・node の重なりが 32 段。
- 材質は glTF の「金属と粗さ」の形で読む: 地の色・金属と粗さ・凹凸・光る色（強さの拡張 `KHR_materials_emissive_strength` も）・切り抜き。絵は PNG と JPEG で、1 辺が 1024 を越えれば縮める。半透明は、半分より薄い所を切り抜いて描く。切り抜かない材質では絵の濃さを見ないが、濃さが 0 の所の色と値はブラウザが絵を解く時に失われ、0 になる（地の色なら黒く出る。金属と粗さ・凹凸の絵も同じ。残したい絵は、濃さを持たせずに書き出す）。UV を読めない形には、絵を貼らない。2 つ目からの UV を使う絵は貼らない。ほかの拡張は使わずに描く。半透明・貼らない絵・拡張は、札に訳を出す。頂点の色と、隅の暗がりの絵（occlusion）は、読まず、札にも出さない。
- 動きは、骨組み（skin）の骨と、部品ごと（node）の位置・向き・伸び縮みの動きを読む。初めの動き 1 つだけを、始めから終わりまで繰り返す（1 秒 30 コマに刻んで、間を混ぜる）。限りは、骨と動く部品が合わせて 64・長さが 10 秒。限りを越える時・形を読めない時は、動かさずに描き、札に訳を出す。頂点ごとの重みは 4 つまで。shape key は使わない。
- `.glb` の外（別の file・`data:` の URI）を指す buffer と絵、三角でない形（点・線）、読めない形、限りを越える形、親が 2 つ以上在る node の 2 度目からは読まず、置物の所に 1 行の札で訳を出す。1 つも描けない時も、札で訳を出す。
- 画面へは、読んだ byte をそのまま `GET /api/model` で渡す（`Content-Type: model/gltf-binary`。ほかの `/api/` の答えと同じく控えさせないので、画面は開くたびに読み直す）。設定が無い・読めない時は、本文の無い 204（モデルを使わない環境で、画面の console に 404 を出さない）。
- 待ち受ける所を host の外へ開けていれば、画面を開ける人はだれでもモデルの file をそのまま取れる。人に渡してよいモデルだけを置く。
- モデルが写った画面の写しは、モデルの持ち主がよいと言うまで、公開の所（説明書・PR・Issue）に載せない。説明書の写しは、モデルを置かない環境で撮る。

上流の要る版は、版ごとに [CHANGELOG](https://github.com/uraitakahito/lightboard/blob/main/CHANGELOG.md) の「上流」の行に書く。

## 確かめる

起こす命令は上の「[起こす](#起こす)」。下の `<port>` は、起こした時に開けた port。

1. `curl -s http://127.0.0.1:<port>/healthz` が `{"status":"ok","version":"<版>",…}` を返す。lightboard 自身が生きているかだけを答え、上流からは何も取得しない。
2. ブラウザで `http://127.0.0.1:<port>/` を開く。入口の「上流」に、つながっている物は版が、つながらない物は訳が出る。画面を開かずに見るなら `curl -s http://127.0.0.1:<port>/api/home`。上流（castlist・artifact-shelf・message-records など）を起こし直した直後は、上流の名が DNS に新しい IP で載るまで（1 分を超えることがある）、入口にその上流が届かない訳（`upstream-unreachable`・`Name does not resolve`）が出て、その上流の API（`/api/pages` など）が 503 を返す。上流の docs の「確かめる」の名の引きが通ってから、もう 1 度見る。
3. LAN に開いていないかを見る: `lsof -nP -iTCP:<port> -sTCP:LISTEN` が `127.0.0.1:<port>` だけを出す。`*:<port>` なら、`-p` に `127.0.0.1:` を書き忘れている。

**画面の URL は、上流が止まっていても、引数が誤っていても 200 を返す**（画面が起きてから読み、訳を中に出す）。状態の数で見張るなら、どれも lightboard の道で、lightboard は `/healthz`、上流の castlist は `/api/network/lanes`、message-records は `/api/messages`、artifact-shelf は `/api/pages` を見る（lightboard がその上流から取得できなければ 503。上流そのものの口ではない。castlist の口を直に見るなら castlist の `GET /healthz`）。`/api/home`・`/api/board` は、上流が止まっていても 200 を返し、訳を本文に書く。

## 版を上げる

data を持たないので、前の container を止めて消し、同じ環境変数で新しい版を起こすだけ。戻す時も、前の版で同じことをする。

1. [CHANGELOG](https://github.com/uraitakahito/lightboard/blob/main/CHANGELOG.md) の間の版の節で、上流の要る版と、環境変数が変わっていないかを見る。
2. 前の container の名・port・環境変数を控えてから（`docker inspect <名>`）、止めて消し、同じ物を付けて、image の `v<版>` だけを替えて起こす。release に書いた digest を `v<版>@sha256:<digest>` と付ければ、出した物と同じ物だけが起きる。
3. `/healthz` の `version` が新しい版になったのを見る。開いたままの画面は、読み直すと新しくなる。

## 困った時

log は stdout だけに出る（`docker logs <名>`）。出るのは、起きた時と止まる時の行・上流から取得できなかった訳・断った問い。問い合わせごとの行は出さず、上流の答えの本文も書かない。

| 見えている物 | 見る所 |
|---|---|
| 起きない | log の終わりの `lightboard: …` の行。どの環境変数が、なぜ読めないかが書いてある。名の無い行は、`LIGHTBOARD_LISTEN` の形が違うか、その port がもう使われている |
| 画面に「聞けません」「届きません」 | log の `上流に聞けない` の行。`upstream=` がどの上流か、`api=` がその URL、`error=` が詳しい訳（名が引けない・port が違う・返った状態）。起きた時の行の `castlist=…` などで、上流の URL の設定も見られる |
| 403 が返る | log の `refused` の行。`reason="host"` は Host が `127.0.0.1`・`localhost` でない、`reason="origin"` はブラウザの中のページからの書き込み、`reason="screen"` は、この画面でない所から file を上げようとした |
| 画面が白いまま | ブラウザが WebAssembly と、WebGPU か WebGL2 を使えるか。ブラウザの console に訳が出る |
| 新しい版にしたのに、画面が前のまま | 開いたままの画面は、読み直すまで前の版で動く |
| 現況に、待ちと「手を動かしている」が出ない | castlist が 6.2.0 より前。ほかの画面はそのまま使える |
| 共有の課題（名簿の Key が `local-12` で、branch の頭が Jira の Key）の CI が、受け持つメンバーに結ばれない | castlist が 7.3.0 より前か、セッションが外へ書く名（`externalKey`）を持たない（castlist を上げる前か、外へ書く名を決める前に作ったセッション。次のセッションから結ぶ）。castlist の `GET /api/sessions` の行に `externalKey` が在るかを見る |
