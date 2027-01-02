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
| `LIGHTBOARD_ARTIFACT_SHELF_LINK_URL` | ブラウザがページの本文と file を開く URL の頭（メンバーの板の「起動時に読んだ物」の写しと依頼書は、roster が書いた URL のまま開く） | `http://127.0.0.1:8801` |
| `LIGHTBOARD_HEPTASCOPE_LINK_URL` | 上の帯から heptascope を開く URL の頭 | `http://127.0.0.1:8804` |
| `LIGHTBOARD_AUTHZDESK_LINK_URL` | 上の帯から authzdesk を開く URL の頭 | `http://127.0.0.1:8805` |
| `LIGHTBOARD_STOPWATCH_VIEW_LINK_URL` | 上の帯から stopwatch-view（CI の待ちと長さの画面）を開く URL の頭。無ければ link を出さない | 無い（任意） |
| `LIGHTBOARD_FOUR_KEYS_VIEW_LINK_URL` | 上の帯から four-keys-view（開発の 4 つの数の画面）を開く URL の頭。前の Four Keys の画面の URL（`/four-keys/`）も、ここへ送る。無ければ link を出さず、送らない | 無い（任意） |
| `LIGHTBOARD_TOKEN_USAGE_VIEW_LINK_URL` | 上の帯と、時系列のセッションのパネルから token-usage-view（使用量の画面）を開く URL の頭。上の帯の字は「使用量 ↗」、パネルはそのセッションの画面（`/?session=<セッションの id>`）を開く。前の使用量の画面の URL（`/usage/`）も、ここへ送る。無ければ link を出さず、送らない | 無い（任意） |
| `LIGHTBOARD_LOCAL_ISSUES_VIEW_LINK_URL` | 上の帯から local-issues-view（課題の結びを見る画面）を開く URL の頭。上の帯の字は「Issue links ↗」。無ければ link を出さない | 無い（任意） |
| `LIGHTBOARD_MACHINE_METRICS_VIEW_LINK_URL` | 上の帯から machine-metrics-view（計算機の負荷の数の画面）を開く URL の頭。無ければ link を出さない | 無い（任意） |
| `LIGHTBOARD_RESOURCE_SCHEDULER_VIEW_LINK_URL` | 上の帯から resource-scheduler-view（CPU の割り当ての画面）を開く URL の頭（例 `http://127.0.0.1:8825`）。上の帯の字は「CPU の割り当て ↗」。無ければ link を出さない | 無い（任意） |
| `LIGHTBOARD_GLOSSARY_VIEW_LINK_URL` | 上の帯から glossary-view（用語集の画面）を開く URL の頭（例 `http://127.0.0.1:8826`）。上の帯の字は「用語集 ↗」。無ければ link を出さない | 無い（任意） |
| `LIGHTBOARD_EXCHANGES_SINCE` | メッセージを送る側が、返事の先を付け始めた時刻（RFC 3339）。これより前の頼みは、返事が無くても返事待ちにしない | 無い（どの頼みも数える） |
| `LIGHTBOARD_SIGN_MODEL_FILE` | 現況の図の看板のモデル（GitHub の台座の真上に浮かべる印。glTF の `.glb`）の file の path（下の「看板のモデル」）。起きる時に 1 度だけ読む | 無い（看板のモデルを描かない） |
| `LIGHTBOARD_SKINS_DIR` | スキンの folder の path（下の「スキン」）。直下の folder 1 つがスキン 1 つで、役割の色と形・図の割り当て・看板のモデルをまとめて替える。起きる時に 1 度だけ読む | 無い（設定の画面のスキンは「標準」だけ） |
| `LIGHTBOARD_DIRECTOR_PROJECT` | 前の版の行（役 `tpm` のまま上に立つ行）のための、上に立つ project（その TPM の席が Director）。roster の役 `director` の者は、この設定が無くても Director と読む（「画面」の現況の組織）。folder の最後の段（例 `hq`。`/` で切った段で、`-` では切らない）か、folder の path の全部。英数字と `.`・`_`・`-`・`/` だけ。2 つ以上の project に合う時は Director を置かない | 無い（組織の段を描かない） |

- URL は、どれも `http://<host>:<port>` の形だけを受ける。
- **上流の URL と link の頭は別**。上流の URL は lightboard が（container なら中から）つなぐ所で、container の中の `127.0.0.1` は container 自身を指す。同じ network の container の名か、host の名で書く。link の頭は、人がブラウザで開く所。
- 名と値の形は callboard の `CALLBOARD_…` と同じなので、頭を替えればそのまま写せる。

### 看板のモデル

現況の図の GitHub の台座の真上の空に、3D のモデル（Blender などから書き出した glTF の binary の形 `.glb`）を看板として 1 体浮かべるための設定。描くのは、形・色と質感・動き（見え方は「[画面](screens.md)」の「現況の看板のモデル」）。**lightboard はモデルの file を配らない**（repo にも image にも入れない）。使う人が `.glb` を手元に置き、`LIGHTBOARD_SIGN_MODEL_FILE` でその path を名指す（container なら、file の在る folder を読むだけで mount し、中の path を書く）。

- 1.36.0 より前の設定 `LIGHTBOARD_MODEL_FILE`（床の置物）と `LIGHTBOARD_GITHUB_MARK_FILE`（GitHub の mark を描く「紋の看板」）は、外した。書いてあっても読まない（server は止めない。口 `GET /api/model`・`GET /api/github-mark` も無い）。
- 読むのは起きる時の 1 度だけ。file を替えたら起こし直す。
- 8 MiB までの、普通の file だけを読む。server が見るのは頭（`glTF` の印と、版が 2 であること）だけで、中身は確かめない。字の形（`.gltf`）は読まない。
- 読めない時は、起きた時の記録に `sign-model=<path>: 読まない: <訳>` の 1 行を出す（server は止めない）。読めた時は `sign-model=<path> bytes=<大きさ>`。
- 中身は画面が読む。読むのは `.glb` の中の byte だけで、三角の形だけを描く。限りは、三角が合わせて 5 万・読む値（位置・面の向き・絵の座標・骨・番号・動き）が合わせて 800 万・材質の替わる所が 256・絵が 16 枚・node の重なりが 32 段。
- 材質は glTF の「金属と粗さ」の形で読む: 地の色・金属と粗さ・凹凸・光る色（強さの拡張 `KHR_materials_emissive_strength` も）・切り抜き。絵は PNG と JPEG で、1 辺が 1024 を越えれば縮める。半透明は、半分より薄い所を切り抜いて描く。切り抜かない材質では絵の濃さを見ないが、濃さが 0 の所の色と値はブラウザが絵を解く時に失われ、0 になる（地の色なら黒く出る。金属と粗さ・凹凸の絵も同じ。残したい絵は、濃さを持たせずに書き出す）。UV を読めない形には、絵を貼らない。2 つ目からの UV を使う絵は貼らない。ほかの拡張は使わずに描く。半透明・貼らない絵・拡張は、札に訳を出す。頂点の色と、隅の暗がりの絵（occlusion）は、読まず、札にも出さない。
- 動きは、骨組み（skin）の骨と、部品ごと（node）の位置・向き・伸び縮みの動きを読む。初めの動き 1 つだけを、始めから終わりまで繰り返す（1 秒 30 コマに刻んで、間を混ぜる）。限りは、骨と動く部品が合わせて 64・長さが 10 秒。限りを越える時・形を読めない時は、動かさずに描き、札に訳を出す。頂点ごとの重みは 4 つまで。shape key は使わない。
- `.glb` の外（別の file・`data:` の URI）を指す buffer と絵、三角でない形（点・線）、読めない形、限りを越える形、親が 2 つ以上在る node の 2 度目からは読まず、看板のモデルの所に 1 行の札で訳を出す。1 つも描けない時も、札で訳を出す。
- 画面へは、読んだ byte をそのまま `GET /api/sign-model` で渡す（`Content-Type: model/gltf-binary`。ほかの `/api/` の答えと同じく控えさせないので、画面は開くたびに読み直す）。設定が無い・読めない時は、本文の無い 204（モデルを使わない環境で、画面の console に 404 を出さない）。
- 待ち受ける所を host の外へ開けていれば、画面を開ける人はだれでもモデルの file をそのまま取れる。人に渡してよいモデルだけを置く。
- モデルが写った画面の写しは、モデルの持ち主がよいと言うまで、公開の所（説明書・PR・Issue）に載せない。説明書の写しは、モデルを置かない環境で撮る。

### スキン

スキンは、図の見た目をまとめて替える 1 組（役割の色と形・現況の図の割り当て・看板のモデル）。**lightboard はスキンを配らない**（repo にも image にも入れない。標準の見た目は code の既定）。使う人が folder を置き、`LIGHTBOARD_SKINS_DIR` でその path を名指す（container なら、folder を読むだけで mount する: `-v <スキンの folder>:/etc/lightboard-skins:ro -e LIGHTBOARD_SKINS_DIR=/etc/lightboard-skins`）。選ぶのは、設定の画面の「見た目」の「スキン」で、選んだ名はその browser が覚える（`lightboard-skin`）。

```
<スキンの folder>/
  calm/            … folder の名がスキンの名（英小文字・数字・- で 32 字まで）
    skin.json
  cat/
    skin.json
    cat.glb        … このスキンの看板のモデル（skin.json の sign に名を書く）
```

`skin.json` の欄は、どれも書かなくてよい。書かなかった物は標準のまま。

```json
{
  "name": { "ja": "止まりを見る", "en": "Stuck" },
  "colors": { "tpm": "#f2d64b", "software-engineer": "#86c5ff" },
  "forms": { "staff-engineer": "pyramid", "auditor": "inverted-pyramid" },
  "rules": { "height": "still", "color": "model" },
  "sign": "cat.glb"
}
```

| 欄 | 中身 |
|---|---|
| `name` | 設定の画面に出す名（言語 `ja`・`en` ごとの字。40 字まで出す）。無ければ folder の名 |
| `colors` | 役割の名 → 色（`#rrggbb`）。図の地（暗い紺）に対して、見分けの比 4.5:1 を満たす色だけを読む |
| `forms` | 役割の名 → 形の名 |
| `rules` | 現況の図の割り当て: 置き場の名 → 項目の名（名と、置き場ごとに選べる項目は「[画面](screens.md)」の「現況の図の割り当て」の表）。この欄を持つスキンを選ぶと、設定の「現況」の図の割り当てもその値になる（書いていない置き場は既定。後から設定で替えられ、開き直しても上書きしない）。欄が無いスキンは、割り当てを替えない |
| `sign` | 看板のモデル。書かなければ `LIGHTBOARD_SIGN_MODEL_FILE` のモデル、その folder の直下の `.glb` の名ならそのモデル、`null` なら出さない |

- 役割の名: `human`・`director`・`tpm`・`software-engineer`・`staff-engineer`・`tech-lead`・`devops-engineer`・`sustaining-engineer`・`auditor`・`managing-editor`・`unknown`（役の分からない者）。
- 形の名: `sphere`・`cube`・`pyramid`・`inverted-pyramid`・`disc`・`pillar`・`capsule`・`diamond`・`gem`・`torus`（寝かせた輪。同梱の見た目では Managing Editor）。
- 置き場の名: `height`・`across`・`center`・`size`・`color`・`form`・`glow`。項目の名: `waiting`・`still`・`age`・`undelivered`・`pace`・`effort`・`model`・`project`・`task`・`role`・`team-size`・`island-size`。
- 約束は、上の欄の名と、役割・形・置き場・項目の名だけ。知らない欄は読み飛ばす（後の版が欄を足せるように）。知らない役割・形・置き場・項目の名、`#rrggbb` でない色、見分けの比を満たさない色は、その 1 つだけ読まずに標準のままにし、設定の画面にその欄の名（`colors.tpm` の形）を出す。
- 読むのは起きる時の 1 度だけ。folder を替えたら起こし直す。
- 守り: folder の名が形に合わない物と、folder でない物は、一覧に出さない（名の形が合わない folder と symlink は、起きた時の記録に 1 行。README などの普通の file は、記録に出さずに飛ばす）。`standard` は標準のスキンの名なので読まない。スキンは名の順に 16 個まで、`skin.json` は 64 KiB まで、モデルは 1 つ 8 MiB・合わせて 32 MiB まで。symlink は folder も file も読まない。`sign` に書けるのは、その folder の直下の `.glb` の名だけ（英数字と `.`・`_`・`-`。`/` と `..` は断る）。
- 読めないスキン（`skin.json` が無い・大きすぎる・JSON でない・欄の型が違う・`sign` のモデルを読めない）は、設定の画面に訳を添えて出し、選べない。ほかのスキンは使える。起きた時の記録にも `skin=<名>: 読まない: <訳>` の 1 行を出す（server は止めない）。`LIGHTBOARD_SKINS_DIR` の folder を開けない時は `skins=<path>: 読まない: …` を出し、スキンは「標準」だけになる。
- 画面へは、一覧を `GET /api/skins`、スキンの看板のモデルを `GET /api/skins/<名>/sign` で渡す（モデルを持たないスキンと、無い名は、本文の無い 204）。モデルの読み方と限りは、上の「看板のモデル」と同じ。
- 覚えた名のスキンが folder から無くなっていれば、標準で描く。
- 待ち受ける所を host の外へ開けていれば、画面を開ける人はだれでもスキンの中身とモデルを取れる。人に渡してよい物だけを置く。モデルが写った画面の写しの扱いは、上の「看板のモデル」と同じ。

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
