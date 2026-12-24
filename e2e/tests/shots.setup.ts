// 説明書（docs/）の画面の写しの、見本の記録を上流の API で置く（pnpm shots の時だけ。ふだんの試験は seed.setup.ts）。どれも作り物。
// 画面が初めて見る人に何の道具かを伝えられるよう、seed.setup.ts より多めに置く: 課題 3 つ・メンバー 5 人・やりとり・返事待ち・使用量。
// 字は LIGHTBOARD_E2E_SHOTS_LANG（ja・en）で選ぶ（英語の説明書の写しに、日本語の記録が写らないように）。
import { test as setup } from '@playwright/test';
import { CASTLIST, FOUR_KEYS, PROJECT, ago, mark, putMessage, putPage, send } from './helpers';

const lang = process.env.LIGHTBOARD_E2E_SHOTS_LANG === 'en' ? 'en' : 'ja';
const T = {
  ja: {
    plant: '作業中: 花壇に植える',
    review: 'レビュー中: 花壇の計画',
    pm: '回答待ち(PM): 水やりの時刻',
    next: '回答待ち(TPM): 次の依頼',
    compare: '作業中: 肥料を比べる',
    plan: '花壇の計画',
    planReview: '花壇の計画を見た',
    waterPlan: '水やりの計画',
    feedResult: '肥料を比べた結果',
    messages: [
      ['b1', 'EA-1', 'brief', false, 240, '花壇に植える依頼書'],
      ['d1', 'EA-1', 'done', true, 150, '花壇の計画を置いた'],
      ['r1', 'EA-1', 'brief', false, 140, '計画のとおりに植える'],
      ['b2', 'EA-2', 'brief', false, 200, '水やりの時刻を決める依頼書'],
      ['q2', 'EA-2', 'ask-pm', true, 45, '朝と夕の、どちらにするか'],
      ['b3', 'EA-3', 'brief', false, 90, '肥料を選ぶ依頼書'],
      ['t3', 'EA-3', 'ask-tpm', true, 8, '有機と化成の、どちらを先に試すか'],
      ['n3', 'EA-3', 'notify', false, 3, '有機から試す'],
    ],
  },
  en: {
    plant: 'Working: planting the flower bed',
    review: 'Reviewing: the flower bed plan',
    pm: 'Waiting (PM): watering time',
    next: 'Waiting (TPM): next brief',
    compare: 'Working: comparing fertilizers',
    plan: 'Flower bed plan',
    planReview: 'Review of the flower bed plan',
    waterPlan: 'Watering plan',
    feedResult: 'Fertilizer comparison',
    messages: [
      ['b1', 'EA-1', 'brief', false, 240, 'Brief: plant the flower bed'],
      ['d1', 'EA-1', 'done', true, 150, 'The plan is up'],
      ['r1', 'EA-1', 'brief', false, 140, 'Plant as planned'],
      ['b2', 'EA-2', 'brief', false, 200, 'Brief: decide when to water'],
      ['q2', 'EA-2', 'ask-pm', true, 45, 'Morning or evening?'],
      ['b3', 'EA-3', 'brief', false, 90, 'Brief: choose a fertilizer'],
      ['t3', 'EA-3', 'ask-tpm', true, 8, 'Organic or chemical first?'],
      ['n3', 'EA-3', 'notify', false, 3, 'Start with organic'],
    ],
  },
}[lang];

// メンバー: 名の頭・課題の Key・役割・model と effort・待ち・使用量（リクエストの数と額）。
const MEMBERS = [
  { id: 'tpm', key: '', role: 'tpm', model: 'claude-opus-5-5', effort: 'high', kind: 'pm', text: T.pm, requests: 40, cost: 3_200_000 },
  { id: 'ea-1-swe', key: 'EA-1', role: 'software-engineer', model: 'claude-opus-5-5', effort: 'high', kind: 'work', text: T.plant, requests: 120, cost: 9_800_000 },
  { id: 'ea-1-staff', key: 'EA-1', role: 'staff-engineer', model: 'claude-opus-5-5', effort: 'high', kind: 'work', text: T.review, requests: 30, cost: 2_400_000 },
  { id: 'ea-2-swe', key: 'EA-2', role: 'software-engineer', model: 'claude-sonnet-5-6', effort: 'medium', kind: 'tpm', text: T.next, requests: 60, cost: 1_900_000 },
  { id: 'ea-3-swe', key: 'EA-3', role: 'software-engineer', model: 'claude-sonnet-5-6', effort: 'medium', kind: 'work', text: T.compare, requests: 80, cost: 2_700_000 },
] as const;

setup('写しの見本の記録を置く', async ({ request }) => {
  const hour = new Date(Math.floor(Date.now() / 3_600_000) * 3_600_000).toISOString();
  for (const [i, m] of MEMBERS.entries()) {
    const by = `claude.session:s-${m.id}`;
    await send(request, 'post', `${CASTLIST}/api/sessions`, {
      issuer: 'tpm',
      kind: 'ai',
      namePrefix: m.id,
      labels: { project: PROJECT, 'tpm.project': PROJECT, 'tpm.role': m.role, ...(m.key ? { 'tpm.key': m.key } : {}) },
      bindings: [{ type: 'claude.session', value: `s-${m.id}` }],
      settings: { model: m.model, effort: m.effort },
      sentAt: ago(0),
    });
    await send(request, 'put', `${CASTLIST}/api/events/e-${m.id}`, { issuer: 'tpm', by, type: 'entered', sentAt: ago(0) });
    await send(request, 'put', `${CASTLIST}/api/waits/w-${m.id}`, {
      issuer: 'tpm',
      by,
      n: 1,
      kind: m.kind,
      text: m.text,
      hand: false,
      changedAt: ago(2 + i * 3),
      sentAt: ago(0),
    });
    await send(request, 'put', `${CASTLIST}/api/usage/u-${m.id}`, {
      issuer: 'tpm',
      by,
      model: m.model,
      speed: 'standard',
      serviceTier: 'standard',
      fromAt: hour,
      toAt: hour,
      apiRequestCount: m.requests,
      inputTokens: m.requests * 900,
      outputTokens: m.requests * 1_400,
      cacheReadTokens: m.requests * 60_000,
      cacheWrite5mTokens: 0,
      cacheWrite1hTokens: m.requests * 3_000,
      webSearchRequests: 0,
      webFetchRequests: 0,
      costMicroUsd: m.cost,
      peakTotalInputTokens: 80_000 + i * 20_000,
      buckets: [{ bucket: 1, apiRequestCount: m.requests, costMicroUsd: m.cost }],
      sentAt: ago(0),
    });
  }

  await send(request, 'put', `${FOUR_KEYS}/api/repos/e2e/garden`, { deployFrom: 'container', image: 'ghcr.io/e2e/garden' });
  for (const [n, minutes] of [
    [1, 60 * 24 * 20],
    [2, 60 * 24 * 13],
    [3, 60 * 24 * 9],
    [4, 60 * 24 * 4],
    [5, 60 * 24 * 1],
  ] as const) {
    await send(request, 'put', `${FOUR_KEYS}/api/deployments/garden-${n}`, { repo: 'e2e/garden', version: `v1.${n}.0`, startedAt: ago(minutes), source: 'roster' });
  }

  const plan = await putPage(request, 'EA-1', 'plan', T.plan);
  const review = await putPage(request, 'EA-1', 'review', T.planReview);
  await mark(request, review, 'review', { verdict: 'approve', targets: [plan] });
  const water = await putPage(request, 'EA-2', 'confirm', T.waterPlan);
  await mark(request, water, 'reply', { state: 'waiting' });
  await putPage(request, 'EA-3', 'result', T.feedResult);

  for (const [id, key, heading, up, minutes, text] of T.messages) {
    await putMessage(request, id, key, heading, up, minutes, text);
  }
});
