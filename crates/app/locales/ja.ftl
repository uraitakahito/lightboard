# 画面の字（日本語）。en.ftl と同じ鍵を持つ（tests/locales.rs が、鍵と変数の名を突き合わせる）。
# 鍵のうち、errors-・upstream- で始まる物は、server が答えに書く訳の鍵。

list-separator = ・
title = { $screen } · lightboard
loading = 読み込み中…
reload = 読み直す
not-built = この画面は、まだ作っていません

# 上の帯
nav-home = 入口
nav-board = 盤面
nav-network = 相関図
nav-usage = 使用量
nav-four-keys = Four Keys
nav-messages = メッセージ
nav-tasks = 課題
nav-pages = ページ

# link の右クリックの menu
link-open = 新しいタブで開く
link-copy = URL を写す

# 入口
home-up = つながっています（版 { $version }）
home-down = 届きません（{ $why }）
home-unset = 設定がありません
home-castlist = セッションの台帳と使用量
home-artifact-shelf = ページと file の置き場
home-pagetray = メッセージの記録
home-four-keys = 開発の 4 つの数
home-actions-stopwatch = CI の待ちと実行の時間

# lightboard の server を読めない
server-unreachable = lightboard に届きません
server-returned = lightboard が { $status } を返しました
server-unreadable = 答えを読めません。画面を読み直してください

# server が断った
errors-host = Host は 127.0.0.1 か localhost だけを受けます
errors-origin = ブラウザの中のページからは書けません
errors-not-found = { $path } はありません
errors-too-slow = 時間がかかりすぎました（{ $seconds } 秒）。少し待ってから読み直してください
errors-too-slow-milliseconds = 時間がかかりすぎました（{ $milliseconds } ミリ秒）。少し待ってから読み直してください
errors-too-large = 本文は { $mebibytes } MiB までです
errors-unreadable-body = 本文を読めません
errors-internal = lightboard の中で失敗しました

# URL の引数の誤り
params-unknown = 知らない引数: { $name }（使えるのは { $known }）
params-once = { $name } は 1 つだけ付けます
params-true = { $name } に付けられるのは true だけです
params-label = ラベルは「鍵:値」の形で書きます（{ $value }）
params-time = { $name ->
    [from] 「期間（から）」
    [to] 「期間（まで）」
   *[other] { $name }
} の日時を読めません。2026-11-22 13:00 の形で書いてください
period-not-after = 「期間（まで）」は、「期間（から）」より後にしてください
period-too-long = 期間は { $days } 日までです
period-starts-later = 「期間（から）」が、先の時刻です

# 上流を読めない
upstream-slow = 時間内に答えがありません
upstream-unreachable = つながりません
upstream-unreadable = 答えを読めません
upstream-returned = { $status } が返りました
upstream-next-page = 続きを断られました（{ $detail }）
upstream-rejected = { $service } が断りました: { $detail }
upstream-failed = { $service } に聞けません（{ $why }）。少し待ってから読み直してください
