// どの画面も、本物の上流から読んで、本物のブラウザで起きる。
import { expect, test } from '@playwright/test';
import { ARTIFACT_SHELF, PROJECT, collectProblems, expectState, find, open, painted, putMessage } from './helpers';

// 画面と、その画面が読む API の答えに在るはずの物（seed.setup.ts が置いた記録）。画面の様子は「lightboard の答えが読めたか」だけを
// 言う。節ごとに読む画面（入口）は、上流に届かなくても「読めた」になるので、中身も見る。
const SCREENS: { path: string; state: string; title: string; api: string; saw: (answer: any) => unknown; want: unknown }[] = [
  {
    path: '/',
    state: 'home',
    title: '入口',
    api: '/api/home',
    saw: ({ services }) => Object.fromEntries(services.map((service: any) => [service.id, service.status.state])),
    want: { castlist: 'up', 'artifact-shelf': 'up', 'message-records': 'up', 'actions-stopwatch': 'unset' },
  },
  {
    path: '/board',
    state: 'board',
    title: '現況',
    api: '/api/board',
    saw: ({ members, messages, pages, ci }) => [
      members.data.map(({ task, wait, still }: any) => [task, wait.kind, wait.text, still.told]),
      messages.data.recent.map((hop: any) => [hop.id, hop.fromId !== null]),
      pages.data.waiting.length,
      ci,
    ],
    want: [[['EA-1', 'work', '作業中: 花壇に植える', true]], [['q2', false], ['b2', false], ['e1', true], ['x1', false], ['d1', true], ['b1', false]], 1, null],
  },
  {
    path: '/timeline',
    state: 'network',
    title: '時系列',
    api: '/api/network/lanes',
    saw: ({ lanes, sessions, cost, ci }) => [lanes.map((lane: any) => lane.key), sessions.length, cost.data.total, ci],
    want: [['EA-1'], 1, 1_500_000, null],
  },
  {
    path: '/messages',
    state: 'messages',
    title: 'メッセージ',
    api: '/api/messages',
    saw: ({ messages }) => messages.map((message: any) => message.id),
    want: ['q2', 'b2', 'e1', 'x1', 'd1', 'b1'],
  },
  {
    path: '/pages/',
    state: 'pages',
    title: '返事待ち 1 件 ・ ページ',
    api: '/api/pages',
    saw: ({ pages, reviews, counts }) => [pages.map((page: any) => page.path), reviews.data[0].path, counts.data.waiting],
    want: [[`/${PROJECT}/EA-1/review-1.html`, `/${PROJECT}/EA-1/plan-1.html`], `/${PROJECT}/EA-1/review-1.html`, 1],
  },
  {
    path: '/messages/tasks',
    state: 'tasks',
    title: '課題',
    api: '/api/tasks',
    saw: ({ tasks }) => tasks.map((task: any) => [task.key, task.count]).sort(),
    want: [
      ['EA-1', 4],
      ['EA-2', 2],
    ],
  },
  {
    path: '/messages/tasks/EA-2',
    state: 'task',
    title: 'EA-2',
    api: '/api/tasks/EA-2',
    saw: ({ messages, status }) => [messages.map((message: any) => message.id), status.waiting?.holder],
    want: [['b2', 'q2'], 'pm'],
  },
];

for (const { path, state, title, api, saw, want } of SCREENS) {
  test(`${path} が起きて、上流から読める。console の誤りも CSP の違反も無い`, async ({ page }) => {
    const problems = collectProblems(page);
    const answer = page.waitForResponse((r) => new URL(r.url()).pathname === api);
    await open(page, path, state);
    expect(saw(await (await answer).json()), `${api} の中身`).toEqual(want);
    await expect(page).toHaveTitle(`${title} · lightboard`);
    // 描けている（一色のままでない）。
    const picture = await page.screenshot();
    expect(picture.length, '画面の絵の大きさ').toBeGreaterThan(10_000);
    expect(problems).toEqual([]);
  });
}

test('起こしたブラウザの言語が英語なら、英語で出す', async ({ browser }) => {
  const context = await browser.newContext({ locale: 'en-US' });
  const page = await context.newPage();
  await open(page, '/timeline', 'network');
  await expect(page).toHaveTitle('Timeline · lightboard');
  await context.close();
});

test('課題の一覧で Key を探して開き、戻る・進むで行き来できる', async ({ page }) => {
  await open(page, '/messages/tasks', 'tasks');
  await find(page, 'EA-1');
  await page.keyboard.press('Enter');
  await expect(page).toHaveURL(/\/messages\/tasks\/EA-1\?project=e2e-garden$/);
  await expectState(page, 'task', 'ready');
  await expect(page).toHaveTitle('EA-1 · lightboard');
  await page.goBack();
  await expectState(page, 'screen', '/messages/tasks');
  await page.goForward();
  await expectState(page, 'screen', '/messages/tasks/EA-1');
});

test('時系列で選んだ課題とセッションは、右に開き、図は読み直さない', async ({ page }) => {
  const problems = collectProblems(page);
  const lanes: string[] = [];
  page.on('request', (r) => {
    if (new URL(r.url()).pathname === '/api/network/lanes') lanes.push(r.url());
  });
  const task = page.waitForResponse((r) => new URL(r.url()).pathname === '/api/network/tasks/EA-1');
  await open(page, '/timeline?task=EA-1', 'network');
  await expectState(page, 'panel', 'ready');
  const panel = await (await task).json();
  expect(panel.messages.data).toMatchObject({ count: 4, project: PROJECT });
  await page.keyboard.press('Escape');
  await expectState(page, 'panel', '');
  expect(new URL(page.url()).searchParams.get('task')).toBeNull();
  const session = page.waitForResponse((r) => new URL(r.url()).pathname.startsWith('/api/network/sessions/'));
  const links = page.waitForResponse((r) => new URL(r.url()).pathname === '/api/links');
  await page.goto(`/timeline?session=${panel.lane.sessions[0].id}`);
  await expectState(page, 'panel', 'ready');
  // 使用量は token-usage-view で見る。パネルの答えに使用量の欄は無く、link の頭は /api/links から読む。
  const answer = await (await session).json();
  expect(answer.id).toBe(panel.lane.sessions[0].id);
  expect(answer).not.toHaveProperty('usage');
  expect((await (await links).json()).tokenUsageView).toBe('http://127.0.0.1:8822');
  expect(lanes.length).toBe(2);
  expect(problems).toEqual([]);
});

test('開いたページの本文は、置き場から枠に出る。枠の中からは、画面に触れない', async ({ page }) => {
  const problems = collectProblems(page);
  await open(page, `/pages/?open=/${PROJECT}/EA-1/plan-1.html`, 'pages');
  const frame = page.locator('iframe');
  await expect(frame).toHaveAttribute('sandbox', 'allow-scripts');
  await expect(frame).toHaveAttribute('src', `${ARTIFACT_SHELF}/${PROJECT}/EA-1/plan-1.html`);
  await expect(frame.contentFrame().locator('p')).toHaveText('花壇の計画');
  // 枠は、絞り込みの列と一覧の右に在る。
  expect((await frame.boundingBox())!.x).toBeGreaterThan(500);
  expect(problems).toEqual([]);
});

test('メッセージの一覧で探すと、server に聞き直し、URL に残る', async ({ page }) => {
  await open(page, '/messages', 'messages');
  const asked = page.waitForResponse((r) => new URL(r.url()).searchParams.get('q') === '水やり');
  await find(page, '水やり');
  await page.keyboard.press('Enter');
  const found = await (await asked).json();
  expect(found.messages.map((m: { id: string }) => m.id)).toEqual(['b2']);
  expect(new URL(page.url()).searchParams.get('q')).toBe('水やり');
});

test('新しい記録が置かれると、押さなくても読み直す', async ({ page, request }) => {
  const live = page.waitForResponse((r) => r.url().endsWith('/api/events') && r.status() === 200);
  await open(page, '/messages/tasks', 'tasks');
  await live;
  const again = page.waitForResponse(async (r) => {
    if (new URL(r.url()).pathname !== '/api/tasks') return false;
    const { tasks } = await r.json();
    return tasks.some((task: { key: string }) => task.key === 'EA-3');
  });
  await putMessage(request, 'b3', 'EA-3', 'brief', false, 0, '新しい依頼書');
  await again;
});

test('メッセージを 1 通送ると、現況で飛び、流れと待ちの数が替わる。開いた時に在った物は飛ばない', async ({ page, request }) => {
  const problems = collectProblems(page);
  const live = page.waitForResponse((r) => r.url().endsWith('/api/events') && r.status() === 200);
  await open(page, '/board', 'board');
  await live;
  await expectState(page, 'flown', '0');
  const again = page.waitForResponse(async (r) => {
    if (new URL(r.url()).pathname !== '/api/board') return false;
    const { messages } = await r.json();
    return messages.data.recent[0].id === 'q4';
  });
  await putMessage(request, 'q4', 'EA-1', 'ask-tpm', true, 0, '種が足りない');
  const { messages } = await (await again).json();
  expect(messages.data.recent[0]).toMatchObject({ from: 'EA-1', to: 'tpm', heading: 'ask-tpm' });
  expect(messages.data.tasks).toMatchObject([{ key: 'EA-1', status: { waiting: { holder: 'tpm', count: 1 } } }]);
  await expectState(page, 'flown', '1');
  expect(problems).toEqual([]);
});

test('画面で選んだ図は、見て印を付けて送ると、置き場に置かれ、並びに見本が出る。ほかの所からは上げられない', async ({ page, request }) => {
  const problems = collectProblems(page);
  const png = Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==', 'base64');
  await open(page, `/pages/?project=${PROJECT}&key=EA-1`, 'pages');
  await page.locator('input[type=file]').setInputFiles({ name: '花壇 Dot.PNG', mimeType: 'image/png', buffer: png });
  await expectState(page, 'upload', 'ready');
  const upload = `/api/artifact-shelf/projects/${PROJECT}/keys/EA-1/files?name=dot.png`;
  const placed = page.waitForResponse((r) => r.url().endsWith(upload));
  const image = page.waitForResponse((r) => r.url().endsWith(`/api/artifact-shelf/files/${PROJECT}/EA-1/dot-1.png`));
  // 焦点は、秘密が写っていないか見た印に在る。
  await page.keyboard.press('Space');
  await expectState(page, 'upload', 'reviewed');
  // 「送る」は、印の次に描いた 1 枚から押せる。鍵 1 つごとに、画面が受けて描くのを待つ。
  await painted(page);
  await page.keyboard.press('Tab');
  await painted(page);
  await page.keyboard.press('Enter');
  const answer = await placed;
  expect(answer.status()).toBe(201);
  expect(await answer.json()).toMatchObject({ path: `/${PROJECT}/EA-1/files/dot-1.png`, role: 'product-manager', sender: null });
  await expectState(page, 'upload', 'placed');
  expect((await image).status()).toBe(200);
  expect(problems).toEqual([]);
  const outside = await request.post(upload, { headers: { 'content-type': 'image/png' }, data: png });
  expect(outside.status()).toBe(403);
});

test('現況の板のたたみ方は、ブラウザが覚えた値で戻り、読めない名は捨てて開いた形で出す', async ({ page }) => {
  const problems = collectProblems(page);
  // members は前の版のメンバーの板の名（AI-134 で外した）、flow は今の流れの板の名（local-87 で外した）。今は知らない名なので捨てる。
  await page.addInitScript(() => localStorage.setItem('board-folded', 'flow,???,members,waiting,done'));
  await open(page, '/board', 'board');
  await expectState(page, 'folded', 'waiting,done');
  // 読めない値だけなら、みな開いた形。
  await page.addInitScript(() => localStorage.setItem('board-folded', '{"broken": true}'));
  await open(page, '/board', 'board');
  await expectState(page, 'folded', '');
  expect(problems).toEqual([]);
});

test('現況の図は、設定で置いたモデルを読んで、看板のモデルとして描く（台座が無くても）。console の誤りも無い', async ({ page }) => {
  const problems = collectProblems(page);
  const answer = page.waitForResponse((r) => new URL(r.url()).pathname === '/api/sign-model');
  const surround = page.waitForResponse((r) => new URL(r.url()).pathname === '/static/surround.bin');
  await open(page, '/board', 'board');
  const response = await answer;
  expect(response.status()).toBe(200);
  expect(response.headers()['content-type']).toBe('model/gltf-binary');
  // 材質が在るので、まわりの映り込みの絵も取る。
  expect((await surround).status()).toBe(200);
  // 画面が中身を読み、絵も解けた（読めなければ unread、絵を解けなければ partial。看板のモデルの shader が組めなければ、console に誤りが出る）。
  await expectState(page, 'model', 'ready');
  await painted(page);
  await painted(page);
  expect(problems).toEqual([]);
});

test('選んだスキンが看板のモデルを持てば、画面はスキンの一覧を読み、そのモデルを読んで描く。console の誤りも無い', async ({ page }) => {
  const problems = collectProblems(page);
  // 設定の「見た目」で選んだスキンは、この鍵に覚える（crates/app/src/settings/mod.rs の SKIN）。
  await page.addInitScript(() => localStorage.setItem('lightboard-skin', 'e2e'));
  const listing = page.waitForResponse((r) => new URL(r.url()).pathname === '/api/skins');
  const sign = page.waitForResponse((r) => new URL(r.url()).pathname === '/api/skins/e2e/sign');
  await open(page, '/board', 'board');
  // 一覧には、読めたスキン e2e だけが並ぶ（folder の直下の README は、スキンでないので並ばない）。
  const skins = await (await listing).json();
  expect(skins.skins.map((skin: { id: string; unread?: unknown }) => [skin.id, skin.unread ?? null])).toEqual([['e2e', null]]);
  const response = await sign;
  expect(response.status()).toBe(200);
  expect(response.headers()['content-type']).toBe('model/gltf-binary');
  await expectState(page, 'model', 'ready');
  await painted(page);
  expect(problems).toEqual([]);
});

test('画面を取れない時は、訳を出す', async ({ page }) => {
  await page.route('**/static/lightboard_bg.wasm', (route) => route.abort());
  await page.goto('/');
  await expectState(page, 'state', 'error');
  await expect(page.locator('#message')).toContainText('画面を起こせません');
});
