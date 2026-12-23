// どの画面も、本物の上流から読んで、本物のブラウザで起きる。
import { expect, test } from '@playwright/test';
import { collectProblems, expectState, find, open, putMessage } from './helpers';

const SCREENS = [
  { path: '/', state: 'home', title: '入口' },
  { path: '/usage/', state: 'usage', title: '使用量' },
  { path: '/four-keys/', state: 'four-keys', title: 'Four Keys' },
  { path: '/messages', state: 'messages', title: 'メッセージ' },
  { path: '/messages/tasks', state: 'tasks', title: '課題' },
  { path: '/messages/tasks/EA-2', state: 'task', title: 'EA-2' },
];

for (const { path, state, title } of SCREENS) {
  test(`${path} が起きて、上流から読める。console の誤りも CSP の違反も無い`, async ({ page }) => {
    const problems = collectProblems(page);
    await open(page, path, state);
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
  await open(page, '/usage/', 'usage');
  await expect(page).toHaveTitle('Usage · lightboard');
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

test('画面を取れない時は、訳を出す', async ({ page }) => {
  await page.route('**/static/lightboard_bg.wasm', (route) => route.abort());
  await page.goto('/');
  await expectState(page, 'state', 'error');
  await expect(page.locator('#message')).toContainText('画面を起こせません');
});
