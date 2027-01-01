// 説明書（docs/）の画面の写しの、見本の記録を上流の API で置く（pnpm shots の時だけ。ふだんの試験は seed.setup.ts）。どれも作り物。
// 画面が初めて見る人に何の道具かを伝えられるよう、seed.setup.ts より多めに置く: 課題 3 つ・メンバー 5 人・やりとり・返事待ち・使用量。
// 組織の段も描けるよう、上に立つ project（e2e-hq。写しの時の設定 LIGHTBOARD_DIRECTOR_PROJECT）の Director（roster の役 director）と共通の DevOps、Auditor、Managing Editor も置く。
// Director と班の TPM には、roster と同じくラベル tpm.org（ページを置く project の名）を付ける。Director は HUMAN の待ちを持ち、現況の札に返事待ちの確認の数が出る（t-baw9）。
// 字は LIGHTBOARD_E2E_SHOTS_LANG（ja・en）で選ぶ（英語の説明書の写しに、日本語の記録が写らないように）。
// 待ちの字は、現況の球の下で切れない長さにする（英語は 20 字ほどで「…」になる）。
import { test as setup } from '@playwright/test';
import { CASTLIST, PROJECT, ago, mark, putMessage, putPage, send } from './helpers';

const lang = process.env.LIGHTBOARD_E2E_SHOTS_LANG === 'en' ? 'en' : 'ja';
const T = {
  ja: {
    plant: '作業中: 花壇に植える',
    review: 'レビュー中: 花壇の計画',
    pm: '回答待ち(HUMAN): 水やりの時刻',
    next: '回答待ち(TPM): 次の依頼',
    // CPU の割り当て待ち（roster の t-9eh8 の字の頭。local-8 から「割り当て待ち」。現況は頭を印に替えて出す）。
    compare: '割り当て待ち（順番待ち）: 肥料の比べを 5 回。前の割り当ての後に頼み直す。HUMAN の手: 要りません（判じるのは DevOps）',
    director: '作業中: 課題の順を決める',
    audit: '監査中: 記録を読む',
    wording: '作業中: 文言の確認',
    plan: '花壇の計画',
    planReview: '花壇の計画を見た',
    waterPlan: '水やりの計画',
    feedResult: '肥料を比べた結果',
    messages: [
      ['b1', 'EA-1', 'brief', false, 240, '花壇に植える依頼書'],
      ['d1', 'EA-1', 'done', true, 150, '花壇の計画を置いた', 'b1'],
      ['r1', 'EA-1', 'brief', false, 140, '計画のとおりに植える'],
      ['q1', 'EA-1', 'ask-tpm', true, 70, '球根を植える深さは、どれくらいにするか'],
      ['a1', 'EA-1', 'notify', false, 65, '10 cm にする', 'q1'],
      ['m1', 'EA-1', 'merged', true, 20, '1 列目を植えた'],
      ['b2', 'EA-2', 'brief', false, 200, '水やりの時刻を決める依頼書'],
      ['q2', 'EA-2', 'ask-human', true, 45, '朝と夕の、どちらにするか'],
      ['b3', 'EA-3', 'brief', false, 90, '肥料を選ぶ依頼書'],
      ['t3', 'EA-3', 'ask-tpm', true, 8, '有機と化成の、どちらを先に試すか'],
    ],
  },
  en: {
    plant: 'Working: planting',
    review: 'Reviewing: the plan',
    // HUMAN の待ちの頭も roster の字のまま（現況は TPM・Director の札で頭を確認の数に替える。t-baw9）。
    pm: '回答待ち(HUMAN): watering',
    next: 'Waiting (TPM): next',
    // roster の字の頭は日本語のまま（現況は頭を印に替え、残りの字だけを出す）。
    compare: '割り当て待ち（順番待ち）: fertilizer trial ×5. Ask again after the earlier allocation.',
    director: 'Working: priorities',
    audit: 'Auditing: records',
    wording: 'Working: wording',
    plan: 'Flower bed plan',
    planReview: 'Review of the flower bed plan',
    waterPlan: 'Watering plan',
    feedResult: 'Fertilizer comparison',
    messages: [
      ['b1', 'EA-1', 'brief', false, 240, 'Brief: plant the flower bed'],
      ['d1', 'EA-1', 'done', true, 150, 'The plan is up', 'b1'],
      ['r1', 'EA-1', 'brief', false, 140, 'Plant as planned'],
      ['q1', 'EA-1', 'ask-tpm', true, 70, 'How deep should the bulbs go?'],
      ['a1', 'EA-1', 'notify', false, 65, '10 cm', 'q1'],
      ['m1', 'EA-1', 'merged', true, 20, 'Planted the first row'],
      ['b2', 'EA-2', 'brief', false, 200, 'Brief: decide when to water'],
      ['q2', 'EA-2', 'ask-human', true, 45, 'Morning or evening?'],
      ['b3', 'EA-3', 'brief', false, 90, 'Brief: choose a fertilizer'],
      ['t3', 'EA-3', 'ask-tpm', true, 8, 'Organic or chemical first?'],
    ],
  },
}[lang];

// メンバー: 名の頭・課題の Key・役割・model と effort・待ち・来た時刻（何分前）・使用量（1 時間あたりのリクエストの数と額）。
// 使用量は、来てから今までの 1 時間ごとに置く（額の移りが線になるように）。
const MEMBERS = [
  { id: 'tpm', key: '', role: 'tpm', org: PROJECT, model: 'claude-opus-5-5', effort: 'high', kind: 'work', text: T.director, came: 600, requests: 4, cost: 320_000 },
  { id: 'ea-2-swe', key: 'EA-2', role: 'software-engineer', model: 'claude-sonnet-5-6', effort: 'medium', kind: 'tpm', text: T.next, came: 480, requests: 8, cost: 240_000 },
  { id: 'ea-1-swe', key: 'EA-1', role: 'software-engineer', model: 'claude-opus-5-5', effort: 'high', kind: 'work', text: T.plant, came: 300, requests: 24, cost: 1_900_000 },
  { id: 'ea-1-staff', key: 'EA-1', role: 'staff-engineer', model: 'claude-opus-5-5', effort: 'high', kind: 'work', text: T.review, came: 170, requests: 10, cost: 800_000 },
  { id: 'ea-3-swe', key: 'EA-3', role: 'software-engineer', model: 'claude-sonnet-5-6', effort: 'medium', kind: 'other', text: T.compare, came: 110, requests: 16, cost: 520_000 },
  { id: 'hq-director', key: 'director', role: 'director', project: 'e2e-hq', org: PROJECT, model: 'claude-opus-5-5', effort: 'high', kind: 'pm', text: T.pm, came: 660, requests: 3, cost: 260_000 },
  { id: 'hq-devops', key: 'devops', role: 'devops-engineer', project: 'e2e-hq', model: 'claude-opus-5-5', effort: 'high', kind: 'tpm', text: T.next, came: 640, requests: 2, cost: 120_000 },
  { id: 'audit', key: 'audit', role: 'auditor', model: 'claude-opus-5-5', effort: 'high', kind: 'work', text: T.audit, came: 90, requests: 5, cost: 300_000 },
  // HUMAN の直下の常駐の役。現況では HUMAN の左横に水色の輪で出る。
  { id: 'hq-editor', key: 'managing-editor', role: 'managing-editor', project: 'e2e-hq', model: 'claude-opus-5-5', effort: 'high', kind: 'work', text: T.wording, came: 80, requests: 4, cost: 200_000 },
] as const;

// 現況の扇（班の輪を Director の手前に扇形に並べる）が読めるよう、ほかの班も置く（作り物）。写しの組
// LIGHTBOARD_E2E_SHOTS_SET が compare-8 なら e2e-garden を入れて 8 班、ほか（docs・compare-5）は 5 班。島（課題）の数は、
// 班ごとに 1〜5 で散らす。班の TPM と、課題ごとの SWE を 1 人ずつ。初めの課題の SWE は TPM の答えを待つ。
const SET = process.env.LIGHTBOARD_E2E_SHOTS_SET ?? 'docs';
if (!['docs', 'compare-5', 'compare-8'].includes(SET)) throw new Error(`LIGHTBOARD_E2E_SHOTS_SET は docs・compare-5・compare-8 のどれか（今は ${SET}）`);
const TEAMS = [
  { project: 'e2e-orchard', key: 'OR', tasks: 1 },
  { project: 'e2e-pond', key: 'PO', tasks: 5 },
  { project: 'e2e-meadow', key: 'ME', tasks: 2 },
  { project: 'e2e-terrace', key: 'TE', tasks: 1 },
  { project: 'e2e-hedge', key: 'HE', tasks: 2 },
  { project: 'e2e-well', key: 'WE', tasks: 1 },
  { project: 'e2e-shed', key: 'SH', tasks: 3 },
].slice(0, SET === 'compare-8' ? 7 : 4);

type Seat = {
  id: string;
  key: string;
  role: string;
  project?: string;
  org?: string;
  model: string;
  effort: string;
  kind: string;
  text: string;
  came: number;
  requests: number;
  cost: number;
};
const OTHERS: Seat[] = TEAMS.flatMap(({ project, key, tasks }, t) => [
  { id: `${project}-tpm`, key: '', role: 'tpm', project, org: PROJECT, model: 'claude-opus-5-5', effort: 'high', kind: 'work', text: T.director, came: 400 - t * 20, requests: 3, cost: 200_000 },
  ...Array.from({ length: tasks }, (_, n): Seat => ({
    id: `${key.toLowerCase()}-${n + 1}-swe`,
    key: `${key}-${n + 1}`,
    role: 'software-engineer',
    project,
    model: 'claude-sonnet-5-6',
    effort: 'medium',
    kind: n === 0 ? 'tpm' : 'work',
    text: n === 0 ? T.next : T.plant,
    came: 240 - t * 15 - n * 20,
    requests: 6,
    cost: 300_000,
  })),
]);
const SEATS: readonly Seat[] = [...MEMBERS, ...OTHERS];

const HOUR = 3_600_000;

setup('写しの見本の記録を置く', async ({ request }) => {
  const thisHour = Math.floor(Date.now() / HOUR) * HOUR;
  for (const [i, m] of SEATS.entries()) {
    const by = `claude.session:s-${m.id}`;
    await send(request, 'post', `${CASTLIST}/api/sessions`, {
      issuer: 'tpm',
      kind: 'ai',
      namePrefix: m.id,
      labels: { project: PROJECT, 'tpm.project': m.project ?? PROJECT, 'tpm.role': m.role, ...(m.key ? { 'tpm.key': m.key } : {}), ...(m.org ? { 'tpm.org': m.org } : {}) },
      bindings: [{ type: 'claude.session', value: `s-${m.id}` }],
      settings: { model: m.model, effort: m.effort },
      sentAt: ago(m.came),
    });
    await send(request, 'put', `${CASTLIST}/api/events/e-${m.id}`, { issuer: 'tpm', by, type: 'entered', sentAt: ago(m.came) });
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
    // 来た時刻の時から今の時まで、1 時間ごとに 1 行（時ごとに少し揺らす）。
    for (let at = Math.floor((Date.now() - m.came * 60_000) / HOUR) * HOUR, n = 0; at <= thisHour; at += HOUR, n++) {
      const scale = 0.6 + ((n * 7 + i * 3) % 9) / 10;
      const requests = Math.max(1, Math.round(m.requests * scale));
      const cost = Math.round(m.cost * scale);
      const hour = new Date(at).toISOString();
      await send(request, 'put', `${CASTLIST}/api/usage/u-${m.id}-${n}`, {
        issuer: 'tpm',
        by,
        model: m.model,
        speed: 'standard',
        serviceTier: 'standard',
        fromAt: hour,
        toAt: hour,
        apiRequestCount: requests,
        inputTokens: requests * 900,
        outputTokens: requests * 1_400,
        cacheReadTokens: requests * 60_000,
        cacheWrite5mTokens: 0,
        cacheWrite1hTokens: requests * 3_000,
        webSearchRequests: 0,
        webFetchRequests: 0,
        costMicroUsd: cost,
        peakTotalInputTokens: 60_000 + ((n * 13 + i * 5) % 10) * 12_000,
        buckets: [{ bucket: 1, apiRequestCount: requests, costMicroUsd: cost }],
        sentAt: ago(0),
      });
    }
  }

  const plan = await putPage(request, 'EA-1', 'plan', T.plan);
  const review = await putPage(request, 'EA-1', 'review', T.planReview);
  await mark(request, review, 'review', { verdict: 'approve', targets: [plan] });
  const water = await putPage(request, 'EA-2', 'confirm', T.waterPlan);
  await mark(request, water, 'reply', { state: 'waiting' });
  await putPage(request, 'EA-3', 'result', T.feedResult);

  // 返事には返事の先を付ける（無いと、課題の画面が「返事の先の無い古い記録」と知らせる）。
  // EA-3 の相談（t3）には返事を置かない（現況に、TPM の返事待ちの線が残るように）。
  for (const [id, key, heading, up, minutes, text, replyTo] of T.messages as readonly (readonly [string, string, string, boolean, number, string, string?])[]) {
    await putMessage(request, id, key, heading, up, minutes, text, replyTo);
  }
});
