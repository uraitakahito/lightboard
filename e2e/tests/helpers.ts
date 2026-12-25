// 試験の道具。
//
// 画面は 1 枚の canvas に描くので、字や釦を DOM から拾えない。見るのは 3 つ: 画面が <body> の data- に書く様子（どの画面か・
// 読めたか）・URL と tab の題・画面が server に出した要求。何がどう描かれるかは、crates/app の試験（egui_kittest）が見る。
import { expect, type APIRequestContext, type Page } from '@playwright/test';

const port = (name: string) => `http://127.0.0.1:${process.env[`E2E_${name}_PORT`]}`;
/** 試験の上流（playwright.config.ts が起こす）。記録を置く時に、直に送る。 */
export const CASTLIST = port('CASTLIST');
export const MESSAGE_RECORDS = port('MESSAGE_RECORDS');
export const FOUR_KEYS = port('FOUR_KEYS');
export const ARTIFACT_SHELF = port('ARTIFACT_SHELF');

/** 上流に送って、答えの本文を返す。 */
export async function send(request: APIRequestContext, method: 'post' | 'put', url: string, data: Record<string, unknown>): Promise<Record<string, unknown>> {
  const response = await request[method](url, { data });
  expect(response.ok(), `${url}: ${response.status()} ${await response.text()}`).toBeTruthy();
  return response.json();
}

export const PROJECT = 'e2e-garden';

/** 今から `minutes` 分前の時刻。 */
export const ago = (minutes: number) => new Date(Date.now() - minutes * 60_000).toISOString();

/** メッセージの記録を 1 件置く。`key` は課題のメンバーの Key で、TPM メンバーとのやりとり（`up` なら、メンバーが送った物）。 */
export async function putMessage(request: APIRequestContext, id: string, key: string, heading: string, up: boolean, minutes: number, text: string, replyTo?: string): Promise<void> {
  await send(request, 'put', `${MESSAGE_RECORDS}/api/projects/${PROJECT}/messages/${id}`, {
    key,
    heading,
    from: up ? key : 'tpm',
    to: up ? 'tpm' : key,
    text: `【${heading}】${text}`,
    sentAt: ago(minutes),
    state: 'delivered',
    ...(replyTo ? { replyTo } : {}),
  });
}

/** ページを 1 枚置いて、その path を返す。 */
export async function putPage(request: APIRequestContext, key: string, kind: string, title: string): Promise<string> {
  const response = await request.post(`${ARTIFACT_SHELF}/api/projects/${PROJECT}/keys/${key}/kinds/${kind}/pages?role=gardener`, {
    headers: { 'Content-Type': 'text/html; charset=utf-8' },
    data: `<!DOCTYPE html><html lang="ja"><title>${title}</title><p>${title}</p>`,
  });
  expect(response.status(), await response.text()).toBe(201);
  return (await response.json()).path;
}

/** 置いたページに、返事の状態かレビューの印を書く。 */
export async function mark(request: APIRequestContext, path: string, what: 'reply' | 'review', data: Record<string, unknown>): Promise<void> {
  const [, project, key, kind, n] = /^\/([^/]+)\/([^/]+)\/(.+)-(\d+)\.html$/.exec(path)!;
  const url = `${ARTIFACT_SHELF}/api/projects/${project}/keys/${key}/kinds/${kind}/pages/${n}/${what}`;
  await send(request, what === 'reply' ? 'put' : 'post', url, data);
}

/** console の誤り・script の例外・CSP の違反を集める。 */
export function collectProblems(page: Page): string[] {
  const problems: string[] = [];
  page.on('console', (message) => {
    if (message.type() === 'error') problems.push(`console: ${message.text()}`);
  });
  page.on('pageerror', (error) => problems.push(`pageerror: ${error.message}`));
  void page.addInitScript(() => {
    document.addEventListener('securitypolicyviolation', (e) => console.error(`csp: ${e.violatedDirective} ${e.blockedURI}`));
  });
  return problems;
}

/** 画面の様子の欄（<body> の data-）が、その値になるまで待つ。 */
export const expectState = (page: Page, name: string, value: string) => expect(page.locator('body')).toHaveAttribute(`data-${name}`, value);

/** 開いて、その画面の材料が読めるまで待つ。`name` は様子の欄の名。 */
export async function open(page: Page, url: string, name: string): Promise<void> {
  await page.goto(url);
  await expectState(page, 'state', 'started');
  await expectState(page, 'screen', new URL(url, 'http://x').pathname);
  await expectState(page, name, 'ready');
}

/** 「/」で探す欄に移り、字を打つ。画面が枠を 1 枚描くまで、打った字を受ける欄は出来ない。 */
export async function find(page: Page, text: string): Promise<void> {
  await page.keyboard.press('/');
  await expect.poll(() => page.evaluate(() => document.activeElement?.tagName)).toBe('INPUT');
  await page.keyboard.type(text, { delay: 30 });
}

/** 画面が 2 枚描くまで待つ（受けた鍵が、次の 1 枚に効いた後）。 */
export async function painted(page: Page): Promise<void> {
  await page.evaluate(() => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done))));
}
