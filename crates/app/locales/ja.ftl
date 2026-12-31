# 画面の字（日本語）。en.ftl と同じ鍵を持つ（tests/locales.rs が、鍵と変数の名を突き合わせる）。
# 鍵のうち、errors-・upstream- で始まる物は、server が答えに書く訳の鍵。

list-separator = ・
title = { $screen } · lightboard
loading = 読み込み中…
reload = 読み直す
events-cut = 新着の知らせが切れています。つなぎ直しています
no-screen = この URL の画面はありません
no-screen-home = 入口へ

no-record = 記録なし
as-of = 表示した時刻: { $at }（時刻は日本時間）
sent-moment = { $at }（画面の時刻は日本時間。送り手が書いた時刻）
page-moment = { $at }（画面の時刻は日本時間）

# 表
copy-cell = この升を写す

# 上の帯
nav-home = 入口
nav-board = 現況
nav-network = 時系列
# 使用量の画面を移した先（token-usage-view）。新しいタブで開く。
nav-token-usage-view = 使用量 ↗
# 課題の結びを見る画面（local-issues-view）。新しいタブで開く。
nav-local-issues-view = 課題の結び ↗
nav-messages = メッセージ
nav-tasks = 課題
nav-pages = ページ
nav-settings = 設定
nav-members = メンバー { $count }
nav-members-about = 今居るメンバーの数（現況の画面の時だけ）
# 入り切りの部品の、状態の字。
switch-on = オン
switch-off = オフ
switch-label = { $name }、{ $state }
# 現況だけに出す、音の印（状態はつまみと字、押すと何が起きるかは重ねた時の字）。

# 設定
settings-back = ← 元の画面へ（Esc）
settings-browser = 設定は、この browser だけに覚える（ほかの browser では、初めの値で開く）。
settings-sound = 音
settings-language = 言語
settings-look = 見た目
settings-sound-about = 現況の画面で、CEO の返事待ちが新しく増えた時に鳴らす。
settings-sound-on = 音を鳴らす
settings-sound-now = 今の状態
settings-sound-ready = この tab で鳴らせる
settings-sound-locked = まだ鳴らせない（開き直した後は、ブラウザの決まりで、画面を 1 度押すまで鳴らせない）
settings-sound-unlock = 鳴らせるようにする
settings-sound-off = 鳴らさない（音を鳴らすがオフ）
settings-volume = 大きさ
settings-volume-low = 小
settings-volume-middle = 中
settings-volume-high = 大
settings-repeat = 回数
settings-repeat-times = { $count } 回
settings-ring = 鳴らす時
settings-ring-pages = 返事待ちの確認のページが増えた時
settings-ring-hands = 手の操作の頼みが増えた時
settings-chime = 試しに鳴らす
settings-brightness = 明暗
settings-brightness-system = OS に従う
settings-brightness-dark = 暗い
settings-brightness-light = 明るい
settings-motion = 動き
settings-motion-system = OS に従う
settings-motion-calm = 控えめ
settings-motion-moving = 動かす
settings-board = 現況
settings-board-folded = たたんだ板
settings-board-unfold = みな開く
settings-board-crown = Director の段の形
settings-board-crown-rings = 天球儀の環
settings-board-crown-disc = 円盤と柱
settings-board-crown-note = 天球儀の環の上の金の粒は手を動かしている者（5 人を超えたら 5 人で大きい粒 1 つ）、円盤の縁の灯は Director への依頼（古いほど橙）。
settings-board-motion = 線の粒と光の動きは「見た目」の「動き」で替える。
settings-saved = 覚えている物
settings-saved-about = この browser に覚えている lightboard の値。「戻す」は、その値を消して初めの値にする（開いているほかの tab にも、すぐ届く）。
settings-saved-reset = 戻す
settings-saved-all = みな消す…
settings-saved-ask = 次の物を、この browser からみな消します。戻せません。
settings-saved-ask-line = { $name }: { $after }
settings-saved-kept = 消さない物: { $names }（言語の cookie は server も読む。鳴らした待ちの記録を消すと、同じ待ちでもう 1 度鳴りうる）。ほかの site の値と、上流の記録には触れない。
settings-saved-forget = 消す（戻せない）
settings-saved-cancel = やめる
saved-hidden = 課題の一覧で外した project
saved-hidden-after = 外した project が、課題の一覧にまた出る
saved-unread = ページの未読
saved-unread-after = 未読の始まりは次にページの一覧を開いた時になり、今の未読の印は消える
saved-unread-content = { $since } から・開いたページ { $seen }
saved-density = メッセージの行の密度
saved-density-after = 「広げる」に戻る
saved-density-dense = 詰める
saved-density-wide = 広げる
saved-folded = 現況のたたんだ板
saved-folded-after = 現況の板が、みな開く
saved-settings = 設定（音・言語・見た目・Director の段の形）
saved-settings-after = 音はオンに、大きさ・回数・鳴らす時・明暗・動き・Director の段の形は初めの値に戻る（言語は替わらない）
saved-settings-changed = 初めの値から替えてある
saved-settings-default = 初めの値のまま
saved-none = 無し
# 並べる時の区切り（前後の空白も字のうち）。
saved-join = 、
settings-about = この画面について
about-version = この画面の版: { $version }
# 窓の右下の角の透かし（ja・en とも同じ字）。time は描いた時の日本時間（2026-12-30 23:41:07。秒まで）。
version-mark = lightboard { $version } · { $time } JST
about-server-newer = server は { $version }。読み直すと新しい版の画面になる
about-links = 外の link の先
about-link-unset = 設定されていない
about-docs = 説明書
about-docs-url = https://uraitakahito.github.io/lightboard/

# link の右クリックの menu
link-open = 新しいタブで開く
link-copy = URL を写す

# 入口
home-services = 上流
about-board = 今居るメンバーと、飛んでいるメッセージ・待ちと止まっている時間
about-network = 課題ごとのセッションと、起こした・継いだ線・CI
about-pages = 依頼書・提案・結果などのページと、返事待ち
about-messages = メンバーの間のメッセージと、課題ごとのやりとり
home-up = つながっています（版 { $version }）
home-down = 届きません（{ $why }）
home-unset = 設定がありません
home-castlist = セッションの記録と使用量
home-artifact-shelf = ページと file の置き場
home-message-records = メッセージの記録
home-actions-stopwatch = CI の待ちと実行の時間
home-licenses = この画面に入っているソフトウェアのライセンス

# lightboard の server を読めない
server-unreachable = lightboard に届きません
server-returned = lightboard が { $status } を返しました
server-unreadable = 答えを読めません。画面を読み直してください

# server が断った
errors-host = Host は 127.0.0.1 か localhost だけを受けます
errors-origin = ブラウザの中のページからは書けません
errors-screen-only = file を上げられるのは、この画面からだけです
errors-not-found = { $path } はありません
errors-too-slow = 時間がかかりすぎました（{ $seconds } 秒）。少し待ってから読み直してください
errors-too-slow-milliseconds = 時間がかかりすぎました（{ $milliseconds } ミリ秒）。少し待ってから読み直してください
errors-too-large = 本文は { $mebibytes } MiB までです
errors-unreadable-body = 本文を読めません
errors-internal = lightboard の中で失敗しました

# URL の引数の誤り
params-unknown = 知らない引数: { $name }（使えるのは { $known }）
params-once = { $name } は 1 つだけ付けます
params-days = { $name } は { $known } のどれかです
params-label = ラベルは「鍵:値」の形で書きます（{ $value }）
params-time = { $name ->
    [from] 「期間（から）」
    [to] 「期間（まで）」
   *[other] { $name }
}の日時を読めません。2026-11-22 13:00 の形で書いてください
period-not-after = 「期間（まで）」は、「期間（から）」より後にしてください
period-too-long = 期間は { $days } 日までです
period-starts-later = 「期間（から）」が、先の時刻です

files-folder = この project と Key には、file を置けません
files-name = file の名がありません
files-missing = この file はありません
files-not-image = 図ではない file です

# 上流を読めない
upstream-slow = 時間内に答えがありません
upstream-slow-maybe-placed = 時間内に答えがありません。置き終えているかもしれないので、file の一覧を見てください
upstream-unreachable = つながりません
upstream-unreadable = 答えを読めません
upstream-returned = { $status } が返りました
upstream-next-page = 続きを断られました（{ $detail }）
upstream-rejected = { $service } が断りました: { $detail }
upstream-failed = { $service } に聞けません（{ $why }）。少し待ってから読み直してください

# 絞り込み
filters = 絞り込み
filters-all = すべて
filters-apply = 絞り込む
filters-clear = 条件を消す

# 期間
period-from = 期間（から）
period-to = 期間（まで）
period-from-day = 期間（から）の日付を選ぶ
period-to-day = 期間（まで）の日付を選ぶ
period-hour = 直近 1 時間
period-today = 今日
period-yesterday = 昨日
period-week = 直近 7 日
period-month = { $year } 年 { $month } 月
period-month-before = 前の月
period-month-after = 次の月
period-weekdays = 日 月 火 水 木 金 土

# 時系列
network-cost-rows = 使用量の行が多すぎて、全部を読めません
network-session-none = セッション { $id } はありません

# メッセージ
messages-waiting = まだ届いていない { $count } 件
messages-by-task = 課題ごと
messages-reset = 絞り込みを外す
feed-news = ● 新着 { $count } 件（上へ）
feed-news-many = ● 新着 { $count } 件より多く（上へ）
messages-empty = 合うメッセージはありません
messages-end = これより古い記録はありません
messages-key = Key: { $value }
messages-to = 受け手: { $value }
messages-from = 送り手: { $value }
messages-q = 探す字: { $value }
messages-tag-remove = この絞りを外す
messages-state = 状態
messages-project = project
messages-by-sender = この送り手で絞る
messages-by-recipient = この受け手で絞る
messages-to-thread = この課題のやりとりを見る
messages-delivered-at = 届いた { $at }
messages-via = 渡した時: { $via }
messages-again = 渡し直し { $count } 度
messages-unfold = 全部を見る
messages-fold = 畳む
messages-find = 名と本文を探す
messages-sifted = 読んだ { $all } 件のうち { $shown } 件。Enter で、すべての記録から探します。
messages-wide = 広げる
messages-dense = 詰める
messages-copy = 写す
messages-copy-text = 本文を写す
state-waiting = まだ届いていない
state-delivered = 届いた
state-undeliverable = 渡せない
state-expired = 期限切れ
state-carried = ほかの道具で運んだ
via-gate = 検査が止めた後
via-wake = 起こした
via-prompt = 人の入力の時
via-max-deliveries = 渡し直しの上限を超えた
via-ttl = 期限で消えた
via-closed = セッションを閉じた

# 球の持ち手
holder-pm = CEO
holder-staff = Staff（レビュー）
holder-tpm = TPM
holder-member = メンバー
status-waiting = { $who }の返事待ち
status-idle = 次の依頼待ち
status-done = 済み
lasted-days = { $days } 日 { $hours } 時間
lasted-hours = { $hours } 時間 { $minutes } 分
lasted-minutes = { $minutes ->
    [0] 1 分未満
   *[other] { $minutes } 分
}

# 時間の軸
tracks-in = 時間の軸を広げる（Ctrl か Cmd を押しながら送っても、指を広げても）
tracks-out = 時間の軸を縮める
tracks-recent = 24 時間
tracks-whole = 全体
tracks-shapes = 棒は往復（縁の在る物は返事待ち）、◆ は片道
tracks-now = 今も

# 課題
tasks-status = 様子
tasks-project = project
tasks-listed = { $project } を一覧に出す
tasks-left-out = 外した project の課題 { $count } 件
tasks-waiting = 返事待ちの全部
tasks-find = Key・見出し・本文の頭から探す（/）
tasks-days = { $days } 日
tasks-days-note = これより前の頼みは、返事待ちでも出ません
tasks-messages = 1 通ずつ
tasks-others = ほかに返事待ち { $count }
tasks-count = { $count } 通
tasks-empty = 合う課題はありません
tasks-partial = 記録が多く、{ $from } より後だけを読みました
tasks-none = 課題 { $key } の記録はありません

# メッセージの見出しの名
kind-brief = 依頼書
kind-dismiss = 片付けの指示
kind-ask-pm = CEO に確認
kind-ask-review = レビュー依頼
kind-ask-tpm = TPM に相談
kind-ask-devops = DevOps に頼む
kind-ask-lead = Tech Lead に相談
kind-done = 成果
kind-end = 片付けた
kind-review = 判定
kind-answer = 答え
kind-notify = 知らせ
kind-merged = merge した
kind-doc-fix = 文書の直し
kind-incident = インシデント
kind-ask-other-tpm = ほかの TPM に頼む
kind-notify-other-tpm = ほかの TPM への知らせ
kind-ask-director = Director に頼む
kind-director-notify = Director からの答え・知らせ
kind-instruct = Director の指示
kind-report-director = Director への答え・知らせ
kind-note = 一言
kind-copy = 写し
way-ask-pm = 確認
way-ask-tpm = 相談
way-ask = 頼み
way-answer-or-notice = 答え・知らせ
way-instruct = 指示

# 現況の飛ぶ光の札（日本語の画面でも英語。宛先の名を書かない。CEO の決め、t-nast confirm-6）
comet-ask = Ask
comet-answer-or-notice = Answer or notice
comet-instruction = Instruction
comet-notice = Notice
comet-brief = Brief
comet-dismiss = Wrap-up
comet-ask-review = Ask for review
comet-done = Result
comet-end = Wrapped up
comet-review = Verdict
comet-answer = Answer
comet-merged = Merged
comet-doc-fix = Doc fix
comet-incident = Incident
comet-note = Note
comet-copy = Copy

# ほかの project の TPM メンバーへ送った物の、送り手と受け手（記録では、どちらも tpm）。
way-tpm-of = { $project } の TPM
way-other-tpm = ほかの project の TPM
way-director = Director

# 課題 1 つ
task-find = 本文から探す（/）
task-exchanges-only = 往復だけ
task-open-all = みな開く
task-fold-all = みな畳む
task-to-tasks = 課題の一覧
task-sum = { $messages } 通 ・ 往復 { $exchanges } ・ 片道 { $singles }
task-projects = 同じ Key の記録が、いくつもの project に在ります:
task-unlinked = 返事の先の無い古い記録が { $count } 通あります（頼みとつながらないので、片道として出しています）
task-partial = 記録を読み切れていません（これより古い記録が在ります）
task-unsure = 古い課題なので、メンバーの記録が漏れているかもしれません
task-ball = 球の持ち手
task-idle = 持ち手なし
task-idle-why = 返事待ちの頼みが無かった長さ
task-news = ● 新着 { $count } 件（見る）
task-empty = 合う記録はありません
task-waiting = 返事待ち
task-cancelled = 取り消した
task-ended = 返事なしで終わった
task-settled = （済んだと見た）
task-settled-why = この依頼書への成果は来ていませんが、後の依頼書に成果が返っています
task-moved-on = 返事は分からない（済んだと見た）
task-moved-on-why = この相談を指す返事は来ていませんが、相手から知らせが来て 1 時間より後も、頼んだ側は進んでいます。持っていた長さの計では、その知らせまでを数えます
task-left = メンバーが閉じた
task-left-why = 片付けの記録は在りませんが、この課題のメンバーのセッションは、みな終わっています
task-look = 時間の軸を、ここに寄せる
task-copy-url = ここの URL を写す
task-to-waiting = 待たせている頼みを見せる

# ページ
pages-waiting = 返事待ち { $count } 件
pages-waits-only = ほかの絞りを外し、この待ちだけを出す
pages-waits-off = この待ちの絞りを外す
pages-find = 題と本文を探す（/）
pages-sifted = 読んだ { $all } 枚のうち、題・Key・種類と番号・役割・送り手が合う { $shown } 枚。Enter で、すべてのページの題と本文から探します。
pages-unreviewed = レビューの印を読めませんでした: { $why }
pages-shrink = 古い画像の縮め: 前に縮めた { $at }・これまで { $shrunk } 個（{ $saved } 減らした）・今の候補 { $pending } 個（{ $pendingBytes }。{ $threshold } を越えたら縮める）
pages-shrink-never = まだ縮めていない
pages-shrink-not-stopped = なし（見終えた）
pages-shrink-off = 古い画像の縮めは止めてあります（置き場の設定）。前に縮めた { $at }・今の候補 { $pending } 個（{ $pendingBytes }）
pages-shrink-failed = 古い画像の縮めの前の回が落ちました（落ちた画像 { $failed } 個。止めた訳: { $stopped }）。置き場の記録を見てください。前に縮めた { $at }
pages-shrink-behind = 古い画像の縮めが 2 日より進んでいません: 今の候補 { $pending } 個（{ $pendingBytes }）が { $threshold } を越えています。前に縮めた { $at }
pages-empty = 合うページはありません
pages-end = これで終わりです
pages-reply = 返事
pages-verdict = 判定
pages-sender = 送り手
pages-role = メンバー（役割）
pages-workspace = workspace
pages-kind = 種類
pages-key = Key
pages-find-choice = 候補から探す
pages-unfold = ほか { $count } 件を表示
pages-fold = 畳む
pages-body = 選んだページの本文
pages-close = ← 一覧だけにする
pages-open-tab = 別のタブで開く
pages-by-key = この Key のページに絞る
pages-unread = ● 未読
pages-next-unread = 次の未読を開く（{ $count }）
pages-untitled = （題なし）
pages-seen = 見た物:
pages-to-see = 見る物:
pages-reviews = レビュー:
pages-unconfirmed = 送り手は未確認
files-heading = この Key の file { $count } 件
files-upload = file を上げる…
files-drop-hint = 画面に落としても上げられます
files-drop = ここに落とすと、{ $key } に上げます
files-drop-nowhere = 絞り込みで project と Key を 1 つずつ選ぶと、file を上げられます
files-cut = 新しい物だけを出しています
files-copy = 参照を写す
files-copy-hint = 同じ Key のページから参照する時の path（{ $path }）を写します
files-unread = file を読めませんでした: { $why }
upload-title = { $key } に file を上げる
upload-names = { $original }（{ $size }）を、{ $name } の名で置きます
upload-extension = この種類は上げられません。上げられるのは { $known } です
upload-empty = 中身が空です
upload-too-big = { $size } は大きすぎます。1 つ { $most } までです
upload-reading = 読んでいます…
upload-unreadable = 手元の file を読めませんでした
upload-unseen = ここでは中身を見せられません。別に開いて確かめてください
upload-head = 出しているのは、頭の { $size } だけです。残りは、別に開いて確かめてください
upload-not-yet = 置き場の決まり（種類と大きさ）をまだ読めていないので、今は上げられません
upload-shrunk = 縮めて出しています（元は { $width } × { $height }）。細かい字は、別に開いて確かめてください
upload-left = 上げるのは 1 つずつです。一緒に落とした { $count } 件は、受けていません
upload-reviewed = 秘密（token・鍵・個人の情報・ほかの人の画面）が写っていないか見た
upload-send = 送る
upload-sending = 送っています…
upload-other = 別の file を選ぶ…
upload-cancel = やめる
upload-failed = 上げられませんでした: { $why }
upload-check = 置かれたかもしれません。file の並びに無いのを見てから、送り直してください
upload-done = 上げました。ページからは { $path } で参照します
reply-waiting = 返事待ち
reply-answered = 答えた
reply-review-waiting = レビュー待ち
reply-reviewed = レビュー済み
reply-escalated = 上げた
reply-decided = 決まった
# レビューの判定は、日本語の画面でも英語の字にする（英語の画面と同じ組）。
verdict-approve = Approved
verdict-concerns = Concerns
verdict-reject = Needs changes
verdict-not-assessed = Not assessed

# 時系列の画面
network-total = { $lanes } 課題・{ $sessions } セッション・{ $edges } 線
network-seen = 見えているのは { $counts }
network-window = { $from } から { $to } まで
network-cost = 額 { $cost }
network-cost-window = 額の期間: { $from } から { $to } まで（1 時間ごとの境に揃えています）
network-cost-failed = 額を読めません（{ $why }）。管はみな同じ太さです
network-ci-unread = CI の記録を読めません（{ $why }）
network-ci-unset = CI の記録: 設定がありません
network-ci-stopped = CI の記録: { $until } で止まっています
network-ci-never = CI の記録: 収集が止まっています
network-ci-no-repos = CI の記録: 測る repo がありません
network-ci-partial = CI の記録: まだ 1 度も取れていない repo があります
network-ci-resumes = CI の記録: { $until } まで。{ $resumes } に再開します
network-ci-waiting = CI の記録: { $until } まで。収集は待っています
network-ci-until = CI の記録: { $until } まで
network-ci-repo = { $name }: { $until } まで
network-ci-repo-none = { $name }: まだ取れていません
network-ci-from = 記録は { $since } からです
network-ci-failing = 読めていない repo: { $repos }
network-ci-truncated = CI が多いので、新しい方だけを描いています
network-unplaced = 課題に結べないセッションが { $count } 件あり、図に出していません
network-truncated = セッションを読み切れていません。欠けている物があります
network-empty = この期間に動いたセッションはありません。期間を広げるか、条件を消してください
network-whole = 全体を見る
network-fly = 過去から今へ進む
network-stop = 止める
network-strip = 時間の帯
network-busy = 動いているセッション { $count } 件
network-day = 直近 24 時間
network-label = ラベル（鍵:値）
network-find = 課題・名で絞る（/）
network-no-record = 記録なし
network-ci = CI を出す
network-all = みな出す
network-human = 人
network-no-role = 役割なし
network-no-model = model の記録なし
network-present = 稼働中
network-lost = 停止（推し量り）
network-gone = 停止
network-since = { $start } から（稼働中）
network-beyond = { $start } から（{ $end } の後も稼働）
network-between = { $start } から { $end } まで
network-hour = この 1 時間の額 { $cost }
network-sessions = { $count } セッション
network-ci-again = { $name }（{ $n } 回目）
network-ci-live = { $start } から（走っています）
network-ci-seen = { $start } から（{ $end } までは続いていました）
network-ci-limit = 時間の上限で切れた
network-ci-success = 通った
network-ci-failure = 落ちた
network-ci-cancelled = 取り消し
network-ci-waited = runner を待った { $minutes } 分（この期間の分）
network-ci-other = 課題 { $key }（この図には出ていません）
network-ci-loose = 課題に結べない CI
network-keys = 図の見方
network-key-live = 稼働中のセッションと課題
network-key-span = 居た間（色は役割。太いほど、その 1 時間の額が大きい。1 時間 $20 で上限）
network-key-launched = 起こした（色は、起こした側の役割。粒は、稼働中のセッションへ流れる）
network-key-continued = 後を継いだ
network-key-ci = CI の実行
network-key-ci-live = 走っている CI
network-key-wait = runner を待った間
network-key-failed = × は、落ちた CI
network-key-ci-loose = どの課題の物か分からない CI は、筋を離れて、いちばん下に出ます
network-key-coin = 金貨は、課題の期間の額（大きいほど大きい）
network-key-effort = 形の上の点は、effort（1 つが low、5 つが max）
network-key-hands = 引くと回り、右のボタンか Shift で動き、ホイールで寄ります。左右の鍵で、時間に沿って進みます

# 時系列で選んだ物のパネル
panel-close = 閉じる
panel-unread = 読めません（{ $why }）
panel-latest = 最新: { $event }
panel-skewed = 時計のずれ
panel-skewed-about = 送った側の時計が、受けた側とずれていた記録があります
panel-to-task = 課題 { $key }
panel-messages = メッセージ
panel-sent = 送ったメッセージ
panel-received = 受けたメッセージ
panel-thread = 課題のやりとり
panel-pages = ページ
panel-setting = model・effort
panel-setting-now = { $setting }（{ $source }。{ $at } に受けた）
panel-received-at = 受けた時刻: { $at }
panel-entered = 初めの登場
panel-exited = 終わりの退場
panel-registered = 登録
panel-usage = 使用量
panel-to-usage = 使用量を開く ↗
panel-family = 起こした・継いだセッション
panel-ancestors = 起こした人から
panel-handed = →（引き継ぎ）→
panel-children = 起こした物
panel-before = 継いだ元
panel-after = 継いだ先
panel-alone = ありません
panel-settings = model と effort の履歴（{ $count }）
panel-events = 出来事（{ $count }）
panel-labels = ラベル（{ $count }）
panel-ids = id
panel-id-key = （登録の id）
panel-id-old = （前の値）
panel-at = 時刻
panel-source = 出どころ
panel-requested = 指定
panel-observed = 実際
panel-mismatch = 実際（指定と違う）
panel-mismatch-about = その前に、最後に指定した値と違います
panel-event = 出来事
panel-detail = 詳しく
panel-sent-at = 送った側の時刻: { $at }（受けた側とずれています）
panel-start = 始め
panel-end = 終わり
panel-cost = 期間の額
panel-no-lane = この期間に、この課題のセッションはありません
panel-task-messages = メッセージ
panel-no-messages = 記録はありません
panel-count = 数
panel-exchanges = 往復
panel-waiting = 返事待ち
panel-last = 最新
panel-partial = 記録を読み切れていないので、数は少なめかもしれません
panel-members = セッション（{ $count }）
event-entered = 登場
event-reentered = 再登場
event-forked = 分身
event-compacted = 要約
event-cleared = 交代
event-exited = 退場
event-closed = 幕引き
event-reported-in = 名乗り
event-model-unreadable = model 不明
event-retracted = 取り消し

# 現況
board-working = { $lasted } 作業中
board-since = { $since } から
# 現況の図で、組織の段が在る時に、段の板の右の縁に書く名。
board-tier-director = Director の段
board-tier-tpm = TPM の段
board-busy = 手を動かしている
board-still = 止まって { $lasted }
board-still-told = この状態になって { $lasted }
board-still-unknown = 止まっている時間は分からない
board-wait-work = 作業中
board-wait-pm = CEO の答え待ち
board-wait-tpm = TPM の答え待ち
board-wait-review = レビュー待ち
board-wait-lead = Tech Lead の答え待ち
board-wait-other = ほかの物を待っている
# CPU負荷が高い試しの CPU の割り当て待ちの印（roster の字の頭から読む。前の名は「許し待ち」。判じるのは DevOps なので、CEO の手は要らない）。
board-permit-asked = 割り当て待ち・返事待ち
board-permit-queue = 割り当て待ち・順番待ち
board-permit-load = 割り当て待ち・環境が混んでいる
board-late = まだ届いていないメッセージ { $count } 件
board-pm = CEO への確認
board-reviews = レビュー依頼
board-director = Director への依頼
board-tpm = TPM への依頼
board-tpm-waits = TPM からの依頼
board-standby = 控え（急がない）
board-standby-short = 控え・次の依頼まで
board-turns = 依頼 { $count }
board-turns-pm = 確認 { $count }
board-ceo-owed = 確認 { $count } 件
board-ceo-hand = CEO の手待ち
board-ceo-line = { $head }・{ $what }
board-routes = 通った道
board-routes-short = 道 { $count }
board-routes-more = ほか { $count } 本（図に描かない）
board-routes-unreadable = 始まりが一覧より前の道です。message-records が道で絞れない（4.2.0 より前か、版を読めない）ので、一覧で読めた所だけを描いています
board-routes-estimated = ≈ の長さは見立てです（伝えた時刻か答えた時刻が無く、送った時刻で代えた）。点線の段も同じ
board-route-steps = { $count } 段
board-routes-failed = 始まりが一覧より前の道を読めませんでした（{ $why }）。もう 1 度選ぶと読み直します
board-routes-partial = 始まりが一覧より前の道の、古い段を読み切れませんでした（読めた所まで描いています）
board-route-closed = 閉じた
board-route-pm = CEO が持つ
board-route-none = 道の id が読めません
board-open-github = GitHub で { $name } を開く
board-asking = 答えを待つ: { $heading }・{ $lasted }
board-bead-way = { $from } → { $to }
board-bead-via = { $from } → CEO（Director が受ける）
board-bead-to-pm = CEO
board-bead-to-review = レビュー
board-bead-to-tpm = TPM
board-bead-to-other-tpm = ほかの TPM
board-bead-to-director = Director
board-bead-waited = { $lasted }待ち（{ $since } から）
board-bead-same = 同じ線に、ほか { $count } 件
board-bead-open = 開く
board-bead-reveal = 左の一覧で見る
board-tpm-asking = 待つ → { $to }: { $heading }・{ $lasted }
board-undelivered = まだ届いていないメッセージ
board-cut = 多いので、一部だけを出しています
board-flow = 今の流れ
board-placed = { $page } を置いた
board-done = 片付いた物（直近 24 時間）
board-done-numbers = merge した PR { $merged }・成果 { $done }・判定 { $reviews }・インシデント { $incidents }
board-unread = { $name }を読めません: { $why }
board-nobody = 今居るメンバーはいません
board-members-unread = メンバーを読めません（{ $why }）
board-model-unread = モデルを読めません（{ $why }）
board-model-partial = モデルの一部を読んでいません（{ $count } か所）
board-model-why-large = 大きすぎます。{ $most } MiB まで
board-model-why-not-glb = glb（glTF 2 の binary の形）ではありません
board-model-why-broken = glTF として読めません
board-model-why-empty = 描ける三角がありません
board-model-skip-buffer = buffer { $n }: glb の外（別の file か data: の URI）を指すので、読みません
board-model-skip-picture = 絵 { $n }: glb の外（別の file か data: の URI）を指すので、読みません
board-model-skip-undecoded = 絵 { $n }: 解けないので、貼りません（PNG か JPEG だけ）
board-model-skip-coordinates = 絵 { $n }: 2 つ目からの UV を使うので、貼りません
board-model-skip-spread = mesh { $n }: 絵の座標（UV）を読めないので、絵を貼りません
board-model-skip-pictures = 絵 { $n }: 絵が多すぎるので、貼りません。合わせて { $most } 枚まで
board-model-skip-blend = 材質 { $n }: 半透明は、薄い所を切り抜いて描きます
board-model-skip-extension = 拡張 { $name }: 使わずに描きます
board-model-skip-mode = mesh { $n }: 三角でない形（点・線）は描きません
board-model-skip-shape = mesh { $n }: 形を読めません（位置が無い・値の形が違う・番号が頂点の外を指す）
board-model-skip-triangles = mesh { $n }: 三角が多すぎます。合わせて { $most } まで
board-model-skip-values = mesh { $n }: 読む値が多すぎます（同じ mesh を置く node が多すぎる、など）
board-model-skip-parts = mesh { $n }: 材質の替わる所が多すぎます。合わせて { $most } まで
board-model-skip-rig = mesh { $n }: 骨か動きを使えないので、動かさずに描きます（値の形が違う・骨が { $most } を越える）
board-model-skip-motion = 動きの一部を読めません（値の形が違う・値が多すぎる・shape key）
board-model-skip-motions = 動きが { $n } 個あるので、初めの 1 つだけを使います
board-model-skip-long = 動きが { $most } 秒を越えるので、動かしません
board-model-skip-depth = node の重なりが深すぎます（その先は読みません）
board-model-skip-again = node { $n }: 親が 2 つ以上在るか、輪になっています（2 度目からは読みません）
board-waiting = 人を待っている物
board-fold = { $name }をたたむ
board-unfold = { $name }を開く
board-done-short = merge { $merged }・成果 { $done }
board-done-grain = 図の粒は、多い輪では 1 つで { $per } 件まで

## 現況の GitHub の台座の札（飛ぶ光の札と同じく、日英とも英字）
github-ci-running = CI running
github-ci-failed = CI failed
github-merged = { $count } merged
github-open = Open GitHub
github-released = Released { $tag }
github-releasing = Releasing { $tag }
