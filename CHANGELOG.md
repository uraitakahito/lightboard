# 変えたこと

版ごとに、画面と、上流（castlist・artifact-shelf・pagetray・four-keys・actions-stopwatch）の要る版と、動かし方（設定・image）が変わったかを書く。release の workflow は、tag の版の節（`## <版>`）が無いと何も出さない（`ci/check-release-version.sh`）。出す前の変更は `## Unreleased` の節に書き、出す時にその節を版の節にする。

## 0.1.0

初めの版。callboard と並べて、別の port で動かして見るための物。

- 画面: 入口・使用量・Four Keys・メッセージ・課題の一覧・課題 1 つのやりとり。盤面・相関図・ページは、まだ無い
- 上流の要る版: castlist 5.1.1・artifact-shelf 2.0.1・pagetray 4.0.1・four-keys 0.2.1・actions-stopwatch 0.1.0（つなぐ試験を通した版）。初めの 3 つの URL は要る。後の 2 つは、書かなければその所に「設定が無い」と出る
- 動かし方: `README.md` の「動かす」。data は持たない
