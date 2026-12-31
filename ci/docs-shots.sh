#!/usr/bin/env bash
# 説明書（docs/）の画面の写しを撮り直す: workflow docs-shots を起こし、終わるのを待ち、artifact の写し（WebP）を
# docs/src/images/（日本語）と docs/en/images/（英語）に置く。あとは差分を見て PR にする（docs/src/development.md の「画面の写しを撮り直す」）。
# 撮るのは CI（上流の binary が arm64 の Linux なので、手元の Mac では撮れない）。要る物: gh（この repo に workflow を起こせる login）。
# 回の終わりは、roster が在れば roster watch run で、無ければ gh run watch で待つ（どちらも数十分かかりうる。roster のメンバーは裏で起こす）。
# 終了コードは、待ちが 0 でなければ待ちの物のまま。roster の道では roster watch と同じ（10 回が落ちた・20 まだ・1 見張れない）。gh の道では、回が通らない時も見られない時も gh run watch の物（多くは 1）。
# 使い方: ci/docs-shots.sh [<ref>]   ref の既定は main（その commit の画面を撮る）
#         ci/docs-shots.sh --run <回の id>   起こした・PR で動いた回が終わるのを待ち、その写しを取って置く
#         どちらも頭に --set <組> を付けると、説明書の写しでなく比べの写し（組 compare-5・compare-8。現況の図を 5 班・8 班の
#         記録で、2 つの窓で撮る）を撮り、docs/ に置かずに target/docs-shots-<組>/ に置く（説明書の写しを上書きしない）。
#         --run に付ける組は、その回を起こした時の組（回の写しの中身は替えられない。置き場を選ぶだけ）。
set -euo pipefail
repo=uraitakahito/lightboard
cd "$(dirname "$0")/.."

set_name=docs
if [ "${1:-}" = "--set" ]; then
  set_name=${2:?--set の後に組（docs・compare-5・compare-8）を書く}
  shift 2
fi
case "$set_name" in
  docs | compare-5 | compare-8) ;;
  *) echo "組は docs・compare-5・compare-8 のどれか（今は ${set_name}）" >&2; exit 1 ;;
esac
# 打ち直しの案内に付ける組（比べの回を、組を付けずに --run で打ち直すと、説明書の写しを消して比べの写しを置く）。
again=
[ "$set_name" = docs ] || again="--set $set_name "

# 回 $1 が終わるのを待つ。roster が在る所（roster のメンバー）は roster watch run で待つ（上限があり、取り消しの訳を分け、
# runner の付かない取り消しは流し直す。roster の決まりは gh run watch で待たない）。無い所は gh run watch で待つ。
# 通らなければ、写しを置かずに、待ちの終了コードで終える。
wait_run() {
  local code=0
  if ! command -v roster >/dev/null 2>&1; then
    gh run watch "$1" --repo "$repo" --exit-status >/dev/null || code=$?
    [ "$code" -eq 0 ] && return 0
    echo "回が通らなかったか、終わりを見られなかったので、写しを置いていない（gh run watch の終了コード ${code}）: https://github.com/$repo/actions/runs/$1" >&2
    exit "$code"
  fi
  roster watch run "$1" --repo "$repo" || code=$?
  [ "$code" -eq 0 ] && return 0
  case "$code" in
    20) echo "回がまだ終わっていないので、写しを置いていない。ci/docs-shots.sh ${again}--run $1 を（裏で）起こし直せば、続けて待って置く" >&2 ;;
    10) echo "回が通らなかったので、写しを置いていない: https://github.com/$repo/actions/runs/$1" >&2 ;;
    2) echo "待ちが終了コード 2 で終わった。roster が古く watch run が無いなら、roster の main を取り込んでから ${again}--run $1 で打ち直す" >&2 ;;
    *) echo "回の終わりを見られなかったので、写しを置いていない（終了コード ${code}）: https://github.com/$repo/actions/runs/$1" >&2 ;;
  esac
  exit "$code"
}

if [ "${1:-}" = "--run" ]; then
  run=${2:?--run の後に回の id を書く}
else
  ref=${1:-main}
  # 回の名に入れる印。自分の起こした回だけを、この印で引く（いちばん新しい回を取ると、ほかの人や PR の回を取りうる）。
  mark="shots-$(date -u +%Y%m%dT%H%M%SZ)-$$-$RANDOM"
  gh workflow run docs-shots.yml --repo "$repo" --ref "$ref" -f mark="$mark" -f set="$set_name"
  # 起こしてすぐは、新しい回が一覧に無い。印の回が出るまで引く。
  run=
  for _ in $(seq 30); do
    run=$(gh run list --repo "$repo" --workflow docs-shots.yml --event workflow_dispatch --limit 20 \
      --json databaseId,displayTitle --jq ".[] | select(.displayTitle == \"docs-shots $mark\") | .databaseId")
    [ -n "$run" ] && break
    sleep 2
  done
  [ -n "$run" ] || { echo "起こした回（印 ${mark}）が一覧に出ない（gh run list --workflow docs-shots.yml で見る）" >&2; exit 1; }
  echo "回: https://github.com/$repo/actions/runs/$run"
fi
wait_run "$run"

echo "撮った commit: $(gh run view "$run" --repo "$repo" --json headSha,headBranch --jq '.headSha + "（" + .headBranch + "）"')"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
gh run download "$run" --repo "$repo" --name docs-shots --dir "$tmp"
# 組と回の中身を照らす（比べの回の写しは board-wide.webp を持つ。組の付け違いで、説明書の写しを消さないように）。
if [ -e "$tmp/ja/board-wide.webp" ] && [ "$set_name" = docs ]; then
  echo "この回は比べの写し（board-wide.webp が在る）。--set compare-5 か --set compare-8 を付けて打ち直す（説明書には置いていない）" >&2
  exit 1
fi
if [ ! -e "$tmp/ja/board-wide.webp" ] && [ "$set_name" != docs ]; then
  echo "この回は説明書の写し（board-wide.webp が無い）。--set を付けずに打ち直す（${set_name} の置き場には置いていない）" >&2
  exit 1
fi
if [ "$set_name" != docs ]; then
  dest=target/docs-shots-$set_name
  rm -rf "$dest"
  mkdir -p "$dest"
  cp -R "$tmp/ja" "$tmp/en" "$dest/"
  echo "置いた（説明書には置いていない）: $dest/ja・$dest/en"
  exit 0
fi
for lang in ja en; do
  [ "$lang" = ja ] && dest=docs/src/images || dest=docs/en/images
  ls "$tmp/$lang"/*.webp >/dev/null 2>&1 || { echo "artifact に $lang/ の webp が無い" >&2; exit 1; }
  # 前の写しを消してから置く（撮る画面を替えた・減らした時に、古い写しが残らないように。消えた物も git status に出る）。
  mkdir -p "$dest"
  rm -f "$dest"/*.webp
  cp "$tmp/$lang"/*.webp "$dest/"
done
git status --short docs/src/images docs/en/images
echo "置いた。1 枚ずつ開いて見てから commit する（見る所は docs/src/development.md の「画面の写しを撮り直す」）"
