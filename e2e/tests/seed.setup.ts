// 見本の記録を、上流の API で置く（ほかの試験より先に 1 度だけ。lightboard の書く道は、file を上げる 1 つだけ）。どれも作り物。
//   使用量と相関図: 登場したセッション 1 つ・数の行 1 つ（2 リクエスト・$1.50）
//   盤面: そのセッションの待ち 1 つ（道具の呼びは無い）
//   Four Keys: repo 1 つ・デプロイ 2 つ
//   ページ: EA-1 の計画（Product Manager の返事待ち）と、それを見たレビュー（よい）
//   メッセージ: 課題 EA-1（依頼書 → 結果 → 片付け → 終わり）と EA-2（依頼書 → PM への確認。返事待ち）
import { test as setup } from '@playwright/test';
import { CASTLIST, FOUR_KEYS, PROJECT, ago, mark, putMessage, putPage, send } from './helpers';

setup('見本の記録を置く', async ({ request }) => {
  const by = 'claude.session:s-e2e';
  await send(request, 'post', `${CASTLIST}/api/sessions`, {
    issuer: 'tpm',
    kind: 'ai',
    namePrefix: 'ea-1-swe',
    labels: { project: PROJECT, 'tpm.project': PROJECT, 'tpm.key': 'EA-1' },
    bindings: [{ type: 'claude.session', value: 's-e2e' }],
    settings: { model: 'claude-opus-5-5', effort: 'high' },
    sentAt: ago(0),
  });
  await send(request, 'put', `${CASTLIST}/api/events/e-in`, { issuer: 'tpm', by, type: 'entered', sentAt: ago(0) });
  await send(request, 'put', `${CASTLIST}/api/waits/w-e2e`, {
    issuer: 'tpm',
    by,
    n: 1,
    kind: 'work',
    text: '作業中: 花壇に植える',
    hand: false,
    changedAt: ago(5),
    sentAt: ago(0),
  });
  const hour = new Date(Math.floor(Date.now() / 3_600_000) * 3_600_000).toISOString();
  await send(request, 'put', `${CASTLIST}/api/usage/u-e2e`, {
    issuer: 'tpm',
    by,
    model: 'claude-opus-5-5',
    speed: 'standard',
    serviceTier: 'standard',
    fromAt: hour,
    toAt: hour,
    apiRequestCount: 2,
    inputTokens: 10,
    outputTokens: 20,
    cacheReadTokens: 30,
    cacheWrite5mTokens: 0,
    cacheWrite1hTokens: 40,
    webSearchRequests: 0,
    webFetchRequests: 0,
    costMicroUsd: 1_500_000,
    peakTotalInputTokens: 30_000,
    buckets: [{ bucket: 1, apiRequestCount: 2, costMicroUsd: 1_500_000 }],
    sentAt: ago(0),
  });

  await send(request, 'put', `${FOUR_KEYS}/api/repos/e2e/demo`, { deployFrom: 'container', image: 'ghcr.io/e2e/demo' });
  for (const [id, version, minutes] of [
    ['e2e-1', 'v1.0.0', 2],
    ['e2e-2', 'v1.1.0', 1],
  ] as const) {
    await send(request, 'put', `${FOUR_KEYS}/api/deployments/${id}`, { repo: 'e2e/demo', version, startedAt: ago(minutes), source: 'roster' });
  }

  const plan = await putPage(request, 'EA-1', 'plan', '花壇の計画');
  await mark(request, plan, 'reply', { state: 'waiting' });
  const review = await putPage(request, 'EA-1', 'review', '花壇の計画を見た');
  await mark(request, review, 'review', { verdict: 'approve', targets: [plan] });

  await putMessage(request, 'b1', 'EA-1', 'brief', false, 180, '花壇の依頼書');
  await putMessage(request, 'd1', 'EA-1', 'done', true, 120, '花壇に植えた', 'b1');
  await putMessage(request, 'x1', 'EA-1', 'dismiss', false, 110, '続きは無い');
  await putMessage(request, 'e1', 'EA-1', 'end', true, 100, '残り: なし', 'x1');
  await putMessage(request, 'b2', 'EA-2', 'brief', false, 90, '水やりの依頼書');
  await putMessage(request, 'q2', 'EA-2', 'ask-pm', true, 60, '朝と夕の、どちらにするか');
});
