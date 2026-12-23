#!/usr/bin/env bash
# tag（v<版>）が、repo の release の tag（v* のうち、rc（「-rc.」の付く物）を除いた物）でいちばん新しい版かを出す。
# release の workflow が、image に latest の tag も付けるかを、これで決める（rc と、新しい版を出した後に出した古い版の直しは、latest を動かさない）。
# 出す物: いちばん新しければ `true`、そうでなければ `false`（どちらも exit 0）。tag が空・v で始まらない・repo に無い時は「NG: 」の行を出して exit 1。
# 使い方: ci/is-newest-release.sh <tag> [<repo の folder>]（folder の既定は今の folder。tag を見るので、clone は fetch-depth: 0 で）
set -euo pipefail

ng() {
  echo "NG: $*" >&2
  exit 1
}

tag=${1:-}
dir=${2:-.}
[ -n "$tag" ] || ng "tag が空"
case "$tag" in v*) ;; *) ng "tag が v で始まらない: $tag" ;; esac
tags=$(git -C "$dir" tag -l 'v*') || ng "$dir の tag を読めない"
grep -qxF -- "$tag" <<<"$tags" || ng "$tag が $dir の tag に無い"

case "$tag" in
  *-rc.*)
    echo false
    exit 0
    ;;
esac
# 版の数の大きさで並べる（sort -V。字の並びだと v1.9.0 が v1.10.0 より後になる）。
newest=$(grep -vF -- '-rc.' <<<"$tags" | sort -V | tail -n 1)
if [ "$newest" = "$tag" ]; then echo true; else echo false; fi
