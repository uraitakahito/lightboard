// 説明書（docs/）の画面の写しを撮る（pnpm shots の時だけ。試験ではない）。見本の記録は shots.setup.ts が置く。
// 置き場は LIGHTBOARD_E2E_SHOTS の folder、名は <画面>.webp。言葉は LIGHTBOARD_E2E_SHOTS_LANG（ja・en）で、ブラウザの言葉として渡す
// （画面は cookie が無ければブラウザの言葉で選ぶ。crates/server/web-src/boot.js）。撮り直し方は docs/src/development.md。
import { test, type Page } from '@playwright/test';
import { mkdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { PROJECT, collectProblems, open, painted } from './helpers';

const out = process.env.LIGHTBOARD_E2E_SHOTS!;
const lang = process.env.LIGHTBOARD_E2E_SHOTS_LANG === 'en' ? 'en' : 'ja';
test.use({ locale: lang === 'en' ? 'en-US' : 'ja-JP' });

// 画面・開く URL・読めた印の名。
// 時系列は撮らない（castlist はセッションの来た時刻を受けた時刻で置くので、見本の記録ではみな今に固まり、図が何も言わない）。
// 写しの組（LIGHTBOARD_E2E_SHOTS_SET）が compare-5・compare-8 の時は、説明書の写しでなく、現況の図の比べ（AI-137）の 2 枚だけを撮る:
// 1600×900 の窓と、幅 900 の窓（図は高さの決まった帯になる）。記録の班の数は shots.setup.ts が組で分ける。
const SET = process.env.LIGHTBOARD_E2E_SHOTS_SET ?? 'docs';
const COMPARE = [
  { name: 'board-wide', url: '/board', state: 'board', viewport: { width: 1600, height: 900 } },
  { name: 'board-narrow', url: '/board', state: 'board', viewport: { width: 900, height: 1200 } },
] as const;
const DOCS = [
  { name: 'board', url: '/board', state: 'board' },
  { name: 'task', url: `/messages/tasks/EA-1?project=${PROJECT}`, state: 'task' },
  { name: 'settings-sound', url: '/settings/sound', state: 'settings' },
  // 覚えている物は、作り物の値を覚えさせてから撮る（何も無いと、みな「無し」になる）。
  {
    name: 'settings-saved',
    url: '/settings/saved',
    state: 'settings',
    storage: { 'lightboard-density': 'dense', 'lightboard-hidden-projects': '["sample-project"]', 'board-folded': 'done' },
  },
] as const;
const SHOTS = SET.startsWith('compare-') ? COMPARE : DOCS;

/**
 * 画面の写しを、ブラウザの中で WebP（質 0.9）にする。png のままだと 1 枚 150〜560 KB あり、WebP なら字を崩さずに 1/5 ほどになる。
 * 変えるのは、別に開いた空のページ（画面の CSP が data: の絵を断りうるので、画面のページでは描かない）。
 */
async function webp(page: Page): Promise<Buffer> {
  const png = (await page.screenshot()).toString('base64');
  const blank = await page.context().newPage();
  const url = await blank.evaluate(async (data) => {
    const image = new Image();
    image.src = `data:image/png;base64,${data}`;
    await image.decode();
    const canvas = document.createElement('canvas');
    canvas.width = image.naturalWidth;
    canvas.height = image.naturalHeight;
    canvas.getContext('2d')!.drawImage(image, 0, 0);
    return canvas.toDataURL('image/webp', 0.9);
  }, png);
  await blank.close();
  if (!url.startsWith('data:image/webp;base64,')) throw new Error(`WebP にできなかった: ${url.slice(0, 40)}`);
  return Buffer.from(url.slice('data:image/webp;base64,'.length), 'base64');
}

for (const shot of SHOTS) {
  test(`写し: ${shot.name}`, async ({ page }) => {
    const problems = collectProblems(page);
    if ('viewport' in shot) await page.setViewportSize(shot.viewport);
    if ('storage' in shot) {
      await page.addInitScript((values) => {
        for (const [name, value] of Object.entries(values)) localStorage.setItem(name, value);
      }, shot.storage);
    }
    await open(page, shot.url, shot.state);
    // 3D の図は、読めた後に置き場所を寄せていくので、落ち着くまで少し待つ（試験でないので、時間で待ってよい）。
    await page.waitForTimeout(3_000);
    await painted(page);
    mkdirSync(out, { recursive: true });
    writeFileSync(join(out, `${shot.name}.webp`), await webp(page));
    if (problems.length) throw new Error(problems.join('\n'));
  });
}
