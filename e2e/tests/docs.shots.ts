// 説明書（docs/）の画面の写しを撮る（pnpm shots の時だけ。試験ではない）。見本の記録は shots.setup.ts が置く。
// 置き場は LIGHTBOARD_E2E_SHOTS の folder、名は <画面>.png。言葉は LIGHTBOARD_E2E_SHOTS_LANG（ja・en）で、ブラウザの言葉として渡す
// （画面は cookie が無ければブラウザの言葉で選ぶ。crates/server/web-src/boot.js）。撮り直し方は docs/src/development.md。
import { test } from '@playwright/test';
import { join } from 'node:path';
import { collectProblems, open, painted } from './helpers';

const out = process.env.LIGHTBOARD_E2E_SHOTS!;
const lang = process.env.LIGHTBOARD_E2E_SHOTS_LANG === 'en' ? 'en' : 'ja';
test.use({ locale: lang === 'en' ? 'en-US' : 'ja-JP' });

// 画面・開く URL・読めた印の名。
const SHOTS = [
  { name: 'board', url: '/board', state: 'board' },
  { name: 'network', url: '/graph/network', state: 'network' },
  { name: 'usage', url: '/usage/', state: 'usage' },
] as const;

for (const shot of SHOTS) {
  test(`写し: ${shot.name}`, async ({ page }) => {
    const problems = collectProblems(page);
    await open(page, shot.url, shot.state);
    // 3D の図は、読めた後に置き場所を寄せていくので、落ち着くまで少し待つ（試験でないので、時間で待ってよい）。
    await page.waitForTimeout(3_000);
    await painted(page);
    await page.screenshot({ path: join(out, `${shot.name}.png`) });
    if (problems.length) throw new Error(problems.join('\n'));
  });
}
