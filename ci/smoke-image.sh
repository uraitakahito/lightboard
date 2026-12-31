#!/usr/bin/env bash
# image が、空の image の中で起き、/healthz に答え、外の Host とブラウザの書き込みを断り、画面の HTML と、それが読む物（build した
# wasm・許しの文）を CSP の決まりどおりに配り、4 つの上流に名で届いて、画面ごとの API と新着の知らせの中継が動き、止める合図で
# （流れを開いたままでも）自分から終わり、起こし直しても答えるかを見る。
# 上流は、出した版の image（ghcr.io の物を digest で取る。ci/upstream.env）を、同じ network に起こす。
# 使い方: ci/smoke-image.sh <image>
# container の名は smoke-lightboard で始める。手元で流す時は、名と port を SMOKE_NAME・SMOKE_PORT で替えられる
# （動いている物の port とは別にする）。
set -euo pipefail

usage='使い方: ci/smoke-image.sh <image>'
image=${1:?$usage}
if [ $# -ne 1 ]; then
  echo "$usage" >&2
  exit 2
fi
name=${SMOKE_NAME:-smoke-lightboard}
port=${SMOKE_PORT:-18814}
url=http://127.0.0.1:$port
tmp=${RUNNER_TEMP:-/tmp}
here=$(cd "$(dirname "$0")" && pwd)
# 上流（出した版の image と版）。版は、定義を取った tag（ci/gen.sh）と同じにする（下で突き合わせる）。
# shellcheck source=ci/upstream.env
. "$here/upstream.env"
castlist=$CASTLIST_IMAGE
castlist_version=$CASTLIST_VERSION
shelf=$ARTIFACT_SHELF_IMAGE
shelf_version=$ARTIFACT_SHELF_VERSION
records=$MESSAGE_RECORDS_IMAGE
records_version=$MESSAGE_RECORDS_VERSION
stopwatch=$ACTIONS_STOPWATCH_IMAGE
stopwatch_version=$ACTIONS_STOPWATCH_VERSION
# 定義を取った版と、ここで起こす image の版がずれていないか（片方だけ上げると、古い image を相手に通ってしまう）。
for pair in "CASTLIST_TAG:$castlist_version" "ARTIFACT_SHELF_TAG:$shelf_version" "MESSAGE_RECORDS_TAG:$records_version" \
  "ACTIONS_STOPWATCH_TAG:$stopwatch_version"; do
  tag=$(sed -n "s/^${pair%%:*}=v\(.*\)\$/\1/p" "$here/gen.sh")
  if [ "$tag" != "${pair#*:}" ]; then
    echo "NG: ci/gen.sh の ${pair%%:*}（v${tag}）と、ci/upstream.env の版（${pair#*:}）が違う" >&2
    exit 1
  fi
done

up() {
  for _ in $(seq 1 40); do
    if curl -fsS "$url/healthz"; then return; fi
    sleep 0.5
  done
  return 1
}
# 後片付け: container と network を消す（落ちた時は、消す前に log を出す）。
cleanup() {
  for c in "$name" "$name-castlist" "$name-shelf" "$name-records" "$name-stopwatch"; do
    if docker inspect "$c" >/dev/null 2>&1; then docker logs "$c" || true; fi
    docker rm -f -v "$c" >/dev/null 2>&1 || true
  done
  docker network rm "$name-net" >/dev/null 2>&1 || true
}
trap cleanup EXIT

# 同じ network の container は、名で引ける。上流は host に出さない（lightboard だけが聞く）。
docker network create "$name-net" >/dev/null
docker run -d --name "$name-castlist" --network "$name-net" "$castlist"
docker run -d --name "$name-shelf" --network "$name-net" "$shelf"
docker run -d --name "$name-records" --network "$name-net" "$records"
# token は使われない字（測る repo を登録しないので、収集は GitHub に聞かない）。
docker run -d --name "$name-stopwatch" --network "$name-net" -e ACTIONS_STOPWATCH_TOKEN=smoke "$stopwatch"
docker run -d --name "$name" --network "$name-net" -p "127.0.0.1:$port:8080" \
  -e "LIGHTBOARD_CASTLIST_URL=http://$name-castlist:8080" \
  -e "LIGHTBOARD_ARTIFACT_SHELF_URL=http://$name-shelf:8080" \
  -e "LIGHTBOARD_MESSAGE_RECORDS_URL=http://$name-records:8080" \
  -e "LIGHTBOARD_FOUR_KEYS_VIEW_LINK_URL=http://127.0.0.1:9021" \
  -e "LIGHTBOARD_ACTIONS_STOPWATCH_URL=http://$name-stopwatch:8809" \
  "$image"
up | tee "$tmp/healthz.json"
# 代わりの物でなく、build した画面を埋め込んでいる（.web）。
jq -e '.status == "ok" and .web == "built" and (.version | length > 0) and (.now | length > 0)' "$tmp/healthz.json" >/dev/null
# header の行（大文字と小文字は分けない）が、ちょうど在るか。
has() {
  tr -d '\r' <"$1" | grep -ixF "$2" >/dev/null || {
    echo "NG: 答えの頭に「$2」が無い:" >&2
    cat "$1" >&2
    exit 1
  }
}
code() { curl -s -o /dev/null -w '%{http_code}' "$@"; }
test "$(code -H 'Host: evil.example' "$url/healthz")" = 403
test "$(code -X POST -H 'Origin: https://evil.example' --data '{}' "$url/")" = 403
# 断る答えは、上流の誤りと同じ restJson1 の形（header に型の名・本文は JSON の message）。
for header in 'Host: evil.example' 'Origin: https://evil.example'; do
  curl -s -D "$tmp/forbidden-head.txt" -o "$tmp/forbidden.json" -X POST -H "$header" --data '{}' "$url/"
  has "$tmp/forbidden-head.txt" 'x-amzn-errortype: forbidden'
  jq -e '.message | length > 0' "$tmp/forbidden.json" >/dev/null
done

# 画面: どの path でも同じ HTML で、CSP が付く（crates/server/src/lib.rs の csp と同じ字）。
csp="default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self'; style-src-attr 'unsafe-inline'; img-src 'self'; connect-src 'self'; frame-src http://127.0.0.1:8801; frame-ancestors 'none'; base-uri 'none'; form-action 'self'"
curl -fsS -o "$tmp/index.html" "$url/"
for path in / /board /timeline /pages/ /messages /messages/tasks /messages/tasks/K-1; do
  curl -fsS -D "$tmp/head.txt" -o "$tmp/page.html" "$url$path"
  has "$tmp/head.txt" "content-security-policy: $csp"
  has "$tmp/head.txt" 'content-type: text/html; charset=utf-8'
  cmp "$tmp/index.html" "$tmp/page.html"
done
test "$(code "$url/no/such")" = 404
# ブラウザが無い path を開いたら、同じ HTML を 404 で返す。
test "$(curl -s -o "$tmp/page.html" -w '%{http_code}' -H 'Accept: text/html' "$url/no/such")" = 404
cmp "$tmp/index.html" "$tmp/page.html"
# 前の引数の名と終わりの「/」は、今の URL へ送る。
curl -s -D "$tmp/head.txt" -o /dev/null "$url/pages?actor=s-1"
has "$tmp/head.txt" 'HTTP/1.1 308 Permanent Redirect'
has "$tmp/head.txt" 'location: /pages/?session=s-1'
has "$tmp/head.txt" 'cache-control: no-store'
# 時系列の画面の前の URL（前の名は相関図）と、callboard の前の URL は送らない（roster の t-u35f）。
test "$(code "$url/graph/network?session=s-1")" = 404
test "$(code "$url/actors/s-1")" = 404
# 移した Four Keys の画面は、four-keys-view（設定の link の頭）へ、引数ごと送る。
curl -s -D "$tmp/head.txt" -o /dev/null "$url/four-keys/?recorded=true"
has "$tmp/head.txt" 'HTTP/1.1 308 Permanent Redirect'
has "$tmp/head.txt" 'location: http://127.0.0.1:9021/?recorded=true'
has "$tmp/head.txt" 'cache-control: no-store'
# 画面が読む物: 型どおりに、gzip で返る。wasm は、代わりの物でなく本物の大きさ。
while read -r path kind; do
  curl -fsS --compressed -D "$tmp/head.txt" -o "$tmp/asset" "$url/static/$path"
  has "$tmp/head.txt" "content-type: $kind"
  has "$tmp/head.txt" 'x-content-type-options: nosniff'
  has "$tmp/head.txt" 'content-encoding: gzip'
done <<'EOF'
app.css text/css; charset=utf-8
boot.js text/javascript; charset=utf-8
surround.bin application/octet-stream
lightboard.js text/javascript; charset=utf-8
lightboard_bg.wasm application/wasm
EOF
test "$(head -c 4 "$tmp/asset" | od -An -tx1 | tr -d ' \n')" = 0061736d
test "$(wc -c <"$tmp/asset")" -gt 1000000
# ブラウザに配る画面に入る、第三者の crate の許しの文（代わりの 1 行でない）。
curl -fsS -o "$tmp/licenses.txt" "$url/static/licenses.txt"
grep 'epaint_default_fonts' "$tmp/licenses.txt" >/dev/null
grep 'Permission is hereby granted' "$tmp/licenses.txt" >/dev/null
# font Hack の分（crate の許しの式に無いので、about.toml で名指している）。
grep 'Source Foundry' "$tmp/licenses.txt" >/dev/null
# 画面に出す GitHub の印の元と商標の断り（NOTICE。頭に置く）。
grep 'trademarks of GitHub, Inc.' "$tmp/licenses.txt" >/dev/null

# 入口の材料: 4 つの上流に、container の名で届き、Host: 127.0.0.1 で聞けている。起きるまで少し待つ。
for _ in $(seq 1 40); do
  curl -fsS -o "$tmp/home.json" "$url/api/home"
  if jq -e '[.services[].status.state] | all(. == "up")' "$tmp/home.json" >/dev/null; then break; fi
  sleep 0.5
done
want=$(printf '%s\n' "castlist $castlist_version" "artifact-shelf $shelf_version" "message-records $records_version" "actions-stopwatch $stopwatch_version")
got=$(jq -r '.services[] | "\(.id) \(.status.version // .status.state)"' "$tmp/home.json")
if [ "$got" != "$want" ]; then
  echo "NG: 上流に届かないか、版が違う:" >&2
  cat "$tmp/home.json" >&2
  exit 1
fi
# 画面ごとの API: 空の上流に聞いて組んだ答え（形は crates/server の試験が見る。ここでは、本物に聞けた事）。
api() {
  curl -fsS -D "$tmp/head.txt" -o "$tmp/api.json" "$url$1"
  has "$tmp/head.txt" 'content-type: application/json'
  jq -e "$2" "$tmp/api.json" >/dev/null || {
    echo "NG: $1 の答えが違う:" >&2
    cat "$tmp/api.json" >&2
    exit 1
  }
}
api /api/messages '.messages == []'
api /api/tasks '.tasks == [] and .partial == false'
api /api/pages '.pages == []'
api /api/network/lanes 'type == "object"'
api /api/board 'type == "object"'
api /api/links '.artifactShelf == "http://127.0.0.1:8801"'
# file を上げ、その並びに出て、見本を読める（1 x 1 の PNG）。
base64 -d >"$tmp/dot.png" <<<'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg=='
folder=/api/artifact-shelf/projects/smoke/keys/K-1/files
test "$(curl -s -o "$tmp/file.json" -w '%{http_code}' -H "Origin: $url" -H 'Content-Type: image/png' --data-binary "@$tmp/dot.png" "$url$folder?name=dot.png")" = 201
jq -e '.name == "dot-1.png" and .media == "image/png"' "$tmp/file.json" >/dev/null
api '/api/pages?project=smoke&key=K-1' '[.files.data.files[].name] == ["dot-1.png"]'
curl -fsS -o "$tmp/back.png" "$url/api/artifact-shelf/files/smoke/K-1/dot-1.png"
cmp "$tmp/dot.png" "$tmp/back.png"
test "$(code "$url/api/tasks/K-1")" = 404
test "$(code "$url/api/tasks?nope=1")" = 400
# 新着の知らせの中継: 本物の artifact-shelf と message-records の流れ（SSE）につながる。流れは終わらないので、頭を見たら切る
# （curl は時間切れの 28 で終わる）。
curl -s -N -D "$tmp/head.txt" -o /dev/null --max-time 2 "$url/api/events" || test $? = 28
has "$tmp/head.txt" 'HTTP/1.1 200 OK'
has "$tmp/head.txt" 'content-type: text/event-stream'

# 止める合図（SIGTERM）で、自分から終わるか（PID 1 は受け口が無いと合図を無視する）。流れを開いたままでも、流れを閉じて終わる
# （閉じないと、docker が 10 秒後に SIGKILL で落とす: 終わりの code が 137 になる）。
curl -s -N -o /dev/null "$url/api/events" &
stream=$!
sleep 1
kill -0 "$stream"
docker stop "$name"
test "$(docker inspect -f '{{.State.ExitCode}}' "$name")" = 0
# 流れを途中で壊さずに閉じれば、curl は 0 で終わる。
wait "$stream"
docker start "$name"
up
# 起きた時の行に、版と聞く先が出る。
docker logs "$name" >"$tmp/logs.txt" 2>&1
grep "lightboard .* listen=0.0.0.0:8080 castlist=http://$name-castlist:8080 message-records=http://$name-records:8080 artifact-shelf=http://$name-shelf:8080 actions-stopwatch=http://$name-stopwatch:8809" "$tmp/logs.txt" >/dev/null
grep 'signal SIGTERM' "$tmp/logs.txt" >/dev/null

# 上流を止めても、lightboard は生きていると答え、入口の材料は、止めた物だけを届かないと言う。
docker stop "$name-shelf" "$name-records" >/dev/null
curl -fsS "$url/healthz" >/dev/null
api /api/home '[.services[] | select(.status.state != "up") | .id] == ["artifact-shelf", "message-records"]'
api /api/network/lanes 'type == "object"'
for path in /api/messages /api/tasks /api/events; do
  test "$(curl -s -D "$tmp/head.txt" -o /dev/null -w '%{http_code}' --max-time 10 "$url$path")" = 503
  has "$tmp/head.txt" 'x-amzn-errortype: Unavailable'
done
echo "image は動く: ${image}"
