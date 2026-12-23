#!/usr/bin/env bash
# ci/is-newest-release.sh の試験。一時の folder に git の repo を作って tag を打ち、いちばん新しい版・そうでない版・rc・誤った引数の形で打つ。
# 網に触らない。期待と違えば、その場合を出して exit 1。CI の job `test` が流す。
# 使い方: ci/test-is-newest-release.sh
set -euo pipefail

here=$(cd "$(dirname "$0")" && pwd)
script="$here/is-newest-release.sh"

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
fail=0

# repo を作り、引数の tag をみな同じ commit に打つ。
repo() {
  local dir=$1
  shift
  git init -q "$dir"
  git -C "$dir" -c user.name=t -c user.email=t@example.com commit -q --allow-empty -m init
  local t
  for t in "$@"; do git -C "$dir" tag "$t"; done
}
# $1 は場合の名、$2 は期待（true・false か、落ちる時は NG）、残りは script の引数。
expect() {
  local name=$1 want=$2 got code=0
  shift 2
  "$script" "$@" >"$work/out.txt" 2>&1 || code=$?
  if [ "$code" = 0 ]; then
    got=$(cat "$work/out.txt")
  elif [ "$code" = 1 ] && grep -q '^NG: ' "$work/out.txt"; then
    got=NG
  else
    got="exit ${code}"
  fi
  if [ "$got" = "$want" ]; then
    echo "ok: ${name}（${got}）"
  else
    echo "NG: ${name}: ${got}（期待は ${want}）" >&2
    sed 's/^/  /' "$work/out.txt" >&2
    fail=1
  fi
}

repo "$work/r" v1.9.0 v1.10.0 v1.10.1-rc.1 v2.0.0-rc.1 v1.2.3
expect "いちばん新しい版" true v1.10.0 "$work/r"
expect "古い版" false v1.9.0 "$work/r"
expect "数の大きさで比べる（字の並びの v1.9.0 > v1.10.0 にしない）" false v1.2.3 "$work/r"
expect "rc は latest を動かさない" false v2.0.0-rc.1 "$work/r"
expect "rc は比べる相手にもしない" true v1.10.0 "$work/r"

repo "$work/patch" v1.0.0 v1.1.0 v1.0.1
expect "新しい版の後に出した古い版の直し" false v1.0.1 "$work/patch"
expect "直しの後も、新しい版はいちばん新しい" true v1.1.0 "$work/patch"

repo "$work/one" v0.1.0
expect "tag が 1 つだけ" true v0.1.0 "$work/one"

expect "repo に無い tag" NG v9.9.9 "$work/r"
expect "tag が空" NG "" "$work/r"
expect "tag の頭に v が無い" NG 1.10.0 "$work/r"

# folder を渡さなければ、今の folder の repo を見る。
(cd "$work/patch" && "$script" v1.1.0) >"$work/out.txt" 2>&1 || true
if [ "$(cat "$work/out.txt")" = true ]; then
  echo "ok: folder の既定は今の folder（true）"
else
  echo "NG: folder の既定は今の folder: $(cat "$work/out.txt")（期待は true）" >&2
  fail=1
fi

exit "$fail"
