#!/usr/bin/env bash
# 説明書（docs/）の画面の写しを撮り直す: workflow docs-shots を起こし、終わるのを待ち、artifact の写し（WebP）を
# docs/src/images/（日本語）と docs/en/images/（英語）に置く。あとは差分を見て PR にする（docs/src/development.md の「画面の写しを撮り直す」）。
# 撮るのは CI（上流の binary が arm64 の Linux なので、手元の Mac では撮れない）。要る物: gh（この repo に workflow を起こせる login）。
# 使い方: ci/docs-shots.sh [<ref>]   ref の既定は main（その commit の画面を撮る）
#         ci/docs-shots.sh --run <回の id>   もう終わった回（PR で動いた回など）の写しを取って置くだけ
set -euo pipefail
repo=uraitakahito/lightboard
cd "$(dirname "$0")/.."

if [ "${1:-}" = "--run" ]; then
  run=${2:?--run の後に回の id を書く}
else
  ref=${1:-main}
  # 回の名に入れる印。自分の起こした回だけを、この印で引く（いちばん新しい回を取ると、ほかの人や PR の回を取りうる）。
  mark="shots-$(date -u +%Y%m%dT%H%M%SZ)-$$-$RANDOM"
  gh workflow run docs-shots.yml --repo "$repo" --ref "$ref" -f mark="$mark"
  # 起こしてすぐは、新しい回が一覧に無い。印の回が出るまで引く。
  run=
  for _ in $(seq 30); do
    run=$(gh run list --repo "$repo" --workflow docs-shots.yml --event workflow_dispatch --limit 20 \
      --json databaseId,displayTitle --jq ".[] | select(.displayTitle == \"docs-shots $mark\") | .databaseId")
    [ -n "$run" ] && break
    sleep 2
  done
  [ -n "$run" ] || { echo "起こした回（印 $mark）が一覧に出ない（gh run list --workflow docs-shots.yml で見る）" >&2; exit 1; }
  echo "回: https://github.com/$repo/actions/runs/$run"
  gh run watch "$run" --repo "$repo" --exit-status >/dev/null
fi

echo "撮った commit: $(gh run view "$run" --repo "$repo" --json headSha,headBranch --jq '.headSha + "（" + .headBranch + "）"')"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
gh run download "$run" --repo "$repo" --name docs-shots --dir "$tmp"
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
