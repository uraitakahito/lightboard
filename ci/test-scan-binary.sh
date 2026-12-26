#!/usr/bin/env bash
# ci/scan-binary.sh の試験。binary の代わりに字の file を渡す。gitleaks は、いつも通る代わりの物にする（掛けるだけの物なので）。
# 使い方: ci/test-scan-binary.sh
set -euo pipefail

here=$(cd "$(dirname "$0")" && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir "$work/bin" "$work/ci"
cp "$here"/scan-binary.sh "$here"/strings-*.txt "$work/ci/"
printf '#!/bin/sh\nexit 0\n' >"$work/bin/gitleaks"
chmod +x "$work/bin/gitleaks"
fail=0

# <試験の名> <期待の終わりの code> <binary の中の字> [<埋め込んだ許しの文>]
expect() {
  local name=$1 want=$2 got=0
  printf '%b\n' "$3" >"$work/binary"
  printf '%b\n' "${4-}" >"$work/licenses"
  PATH="$work/bin:$PATH" "$work/ci/scan-binary.sh" "$work/binary" "$work/licenses" >"$work/out" 2>&1 || got=$?
  if [ "$got" = "$want" ]; then
    echo "ok: ${name}（exit ${got}）"
  else
    echo "NG: ${name}: exit ${got}（期待は ${want}）" >&2
    sed 's/^/  /' "$work/out" >&2
    fail=1
  fi
}

# 作り物の home の path と mail（この file を走査しても当たらないように、組んで作る）。
home="/ho""me/rose/garden"
mail="rose""@garden.example"
allowed=/api/board/routes/{id}/api/home/api/messages
expect "当たる字が無い" 0 "fn main"
expect "home の path" 1 "at $home/src"
expect "mail の形" 1 "by $mail"
expect "通してよい字" 0 "$allowed"
expect "通してよい字と同じ行の、home の path" 1 "$allowed$home"
expect "通してよい字と同じ行の、mail" 1 "$allowed $mail"
expect "埋め込んだ許しの文の行" 0 "one\nauthor: $mail\ntwo" "author: $mail"
expect "許しの文の行に、ほかの字がつながった行" 1 "author: ${mail}more" "author: $mail"
# 一覧の書き誤りで比べられない時は、通さない。
echo '(' >>"$work/ci/strings-allow.txt"
expect "通してよい字の一覧の書き誤り" 1 "at $home/src"
cp "$here/strings-allow.txt" "$work/ci/"
echo '(' >>"$work/ci/strings-deny.txt"
expect "あってはいけない形の一覧の書き誤り" 1 "at $home/src"
echo '# 注だけ' >"$work/ci/strings-deny.txt"
expect "あってはいけない形の一覧が空" 1 "at $home/src"
rm "$work/ci/strings-deny.txt"
expect "あってはいけない形の一覧が無い" 1 "at $home/src"

if [ "$fail" -ne 0 ]; then
  echo "scan-binary.sh の試験に落ちた" >&2
  exit 1
fi
echo "scan-binary.sh の試験: 通った"
