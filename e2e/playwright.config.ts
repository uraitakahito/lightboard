// 画面のブラウザの試験の設定。出した版の上流 3 つと、同じ commit の lightboard を、それぞれが自分で取った port（127.0.0.1:0）で
// 起こして向ける。
//   LIGHTBOARD_E2E_UPSTREAM  上流の binary（castlist-server・artifact-shelf-server・message-records-server）を置いた
//                            folder（必ず書く。ci/upstream-binaries.sh が、出した版の image から取り出す）
//   LIGHTBOARD_E2E_SERVER    起こす lightboard-server の binary（既定は ../target/debug/lightboard-server）。画面（wasm）を
//                            埋め込んだ物でなければならない（ci/build-web.sh の後に build する）
//   LIGHTBOARD_E2E_SHOTS     書くと、試験でなく、説明書の画面の写しを撮って、この folder に置く（pnpm shots。e2e/tests/docs.shots.ts）
//   LIGHTBOARD_E2E_SHOTS_LANG 写しの言葉（ja か en。既定は ja）
// 上流は一時の DB で起こし、記録は、試験が上流の API で置く。actions-stopwatch は、設定に無い時の姿を見るため、起こさない。
// 試験では、現況の図の看板のモデルも置く（ここで作る小さい .glb。台座（actions-stopwatch）が無くても描く。repo にモデルの file は置かない）。説明書の写しでは置かない
// （モデルが写った写しを説明書に載せないため）。スキンの folder も同じく、試験でだけ置く（同じ .glb を持つスキン 1 つ）。
import { defineConfig } from '@playwright/test';
import { mkdirSync, mkdtempSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';

const folder = process.env.LIGHTBOARD_E2E_UPSTREAM;
if (!folder) throw new Error('LIGHTBOARD_E2E_UPSTREAM に、上流の binary を置いた folder を書く（e2e/playwright.config.ts の頭）');
const server = resolve(process.env.LIGHTBOARD_E2E_SERVER ?? '../target/debug/lightboard-server');

// port は、server が 127.0.0.1:0 で待ち受けて自分で取り、起きた行（listen=127.0.0.1:<port>）で知らせる。webServer の wait が
// その行から port を読み、環境変数（名は wait の組の名を大文字にした物）に置く。後に起こす server と、試験を流す worker は、
// その環境変数を読む（webServer は並びの順に 1 つずつ起き、worker はみな起きた後に起きる）。
// 試験の側で空いた port を取って放してから渡すと、渡すまでの間に、ほかの物に同じ port が渡ることがある。
// port の後に、空白か行の終わりが要る（届きかけの行の頭の数字だけを port と読まないため）。
const listening = (name: string) => ({ stdout: new RegExp(` listen=127\\.0\\.0\\.1:(?<${name}>[1-9][0-9]*)\\s`) });

/** 上流 1 つ。DB は、起こすたびに新しい folder に作る（設定は worker の中でも読み直されるが、起こすのは初めの 1 度だけ）。 */
function upstream(name: string) {
  const id = name.replaceAll('-', '_');
  const env = id.toUpperCase();
  return {
    command: `exec "${join(resolve(folder!), `${name}-server`)}"`,
    env: { [`${env}_LISTEN`]: '127.0.0.1:0', [`${env}_DB`]: join(mkdtempSync(join(tmpdir(), `lightboard-e2e-${name}-`)), 'e2e.db') },
    wait: listening(`e2e_${id}_port`),
    timeout: 60_000,
    reuseExistingServer: false,
  };
}
/** 2 × 2 の PNG（赤・緑・青・透けた白）。 */
const PNG = Buffer.from(
  'iVBORw0KGgoAAAANSUhEUgAAAAIAAAACCAYAAABytg0kAAAAE0lEQVR42mP4z8DwHwyBNAgwAABIyQj4xTT9BQAAAABJRU5ErkJggg==',
  'base64',
);

/** 四面体の .glb（位置と絵の座標と番号。面の向きは画面が計算する）に、材質と絵を付けて置き、その path を返す。 */
function model(): string {
  const path = join(mkdtempSync(join(tmpdir(), 'lightboard-e2e-model-')), 'e2e.glb');
  writeFileSync(path, glb());
  return path;
}

/** スキンの folder（スキン e2e が、看板のモデルに model() と同じ .glb を持つ。直下に README も置く）を作り、その path を返す。 */
function skins(): string {
  const dir = mkdtempSync(join(tmpdir(), 'lightboard-e2e-skins-'));
  mkdirSync(join(dir, 'e2e'));
  writeFileSync(join(dir, 'e2e', 'skin.json'), JSON.stringify({ name: { ja: 'e2e', en: 'e2e' }, sign: 'e2e.glb' }));
  writeFileSync(join(dir, 'e2e', 'e2e.glb'), glb());
  writeFileSync(join(dir, 'README.md'), '# e2e skins\n');
  return dir;
}

/** 四面体の .glb の byte（位置と絵の座標と番号。面の向きは画面が計算する）に、材質と絵を付けた物。 */
function glb(): Buffer {
  const positions = new Float32Array([0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 1]);
  // どの面も、外から見て反時計回り。
  const indices = new Uint16Array([0, 2, 1, 0, 1, 3, 0, 3, 2, 1, 2, 3]);
  const uvs = new Float32Array([0, 0, 1, 0, 0, 1, 1, 1]);
  const parts = [positions, uvs, indices].map((part) => Buffer.from(part.buffer));
  const shape = Buffer.concat(parts);
  const bin = Buffer.concat([shape, PNG, Buffer.alloc((4 - (PNG.length % 4)) % 4)]);
  const [first, second] = [parts[0].length, parts[0].length + parts[1].length];
  const json = JSON.stringify({
    asset: { version: '2.0' },
    scene: 0,
    scenes: [{ nodes: [0] }],
    nodes: [{ mesh: 0 }],
    meshes: [{ primitives: [{ attributes: { POSITION: 0, TEXCOORD_0: 1 }, indices: 2, material: 0 }] }],
    // 地の色・金属と粗さ・凹凸・光る色と、切り抜きの道をみな通す。
    materials: [
      {
        pbrMetallicRoughness: { baseColorTexture: { index: 0 }, metallicRoughnessTexture: { index: 0 } },
        normalTexture: { index: 0 },
        emissiveTexture: { index: 0 },
        emissiveFactor: [0.1, 0.1, 0.1],
        alphaMode: 'MASK',
      },
    ],
    textures: [{ source: 0 }],
    images: [{ bufferView: 3, mimeType: 'image/png' }],
    buffers: [{ byteLength: bin.length }],
    bufferViews: [
      { buffer: 0, byteOffset: 0, byteLength: positions.byteLength },
      { buffer: 0, byteOffset: first, byteLength: uvs.byteLength },
      { buffer: 0, byteOffset: second, byteLength: indices.byteLength },
      { buffer: 0, byteOffset: shape.length, byteLength: PNG.length },
    ],
    accessors: [
      { bufferView: 0, componentType: 5126, type: 'VEC3', count: 4, min: [0, 0, 0], max: [1, 1, 1] },
      { bufferView: 1, componentType: 5126, type: 'VEC2', count: 4 },
      { bufferView: 2, componentType: 5123, type: 'SCALAR', count: indices.length },
    ],
  });
  // 塊は 4 byte の境に詰める（JSON は空白で）。
  const text = Buffer.from(json.padEnd(Math.ceil(Buffer.byteLength(json) / 4) * 4, ' '));
  const head = Buffer.alloc(20);
  head.write('glTF', 0);
  head.writeUInt32LE(2, 4);
  head.writeUInt32LE(12 + 8 + text.length + 8 + bin.length, 8);
  head.writeUInt32LE(text.length, 12);
  head.write('JSON', 16);
  const chunk = Buffer.alloc(8);
  chunk.writeUInt32LE(bin.length, 0);
  chunk.write('BIN\0', 4);
  return Buffer.concat([head, text, chunk, bin]);
}

// 先に起きた上流の port（wait が置いた環境変数）は、起こす時の shell が読む。
const urls = [
  'LIGHTBOARD_CASTLIST_URL="http://127.0.0.1:$E2E_CASTLIST_PORT"',
  'LIGHTBOARD_ARTIFACT_SHELF_URL="http://127.0.0.1:$E2E_ARTIFACT_SHELF_PORT"',
  // 写しでは、ブラウザが開く link の頭を既定の値にする（毎回違う port が写らないように）。
  process.env.LIGHTBOARD_E2E_SHOTS
    ? 'LIGHTBOARD_ARTIFACT_SHELF_LINK_URL="http://127.0.0.1:8801"'
    : 'LIGHTBOARD_ARTIFACT_SHELF_LINK_URL="http://127.0.0.1:$E2E_ARTIFACT_SHELF_PORT"',
  'LIGHTBOARD_MESSAGE_RECORDS_URL="http://127.0.0.1:$E2E_MESSAGE_RECORDS_PORT"',
  // 試験では、token-usage-view の link の頭を書く（時系列のセッションのパネルの link を見る）。起こさないので、開いても届かない。
  // 写しでは書かない（上の帯の並びが、説明書の写しと変わらないように）。
  ...(process.env.LIGHTBOARD_E2E_SHOTS ? [] : ['LIGHTBOARD_TOKEN_USAGE_VIEW_LINK_URL="http://127.0.0.1:8822"']),
  ...(process.env.LIGHTBOARD_E2E_SHOTS ? [] : [`LIGHTBOARD_SIGN_MODEL_FILE="${model()}"`]),
  // 試験では、スキンの folder も置く（スキンの一覧と、選んだスキンの看板のモデルを、画面から読む道を見る）。写しでは置かない。
  ...(process.env.LIGHTBOARD_E2E_SHOTS ? [] : [`LIGHTBOARD_SKINS_DIR="${skins()}"`]),
  // 写しでは、組織の段を描く（見本の記録の上に立つ project。e2e/tests/shots.setup.ts）。
  ...(process.env.LIGHTBOARD_E2E_SHOTS ? ['LIGHTBOARD_DIRECTOR_PROJECT="e2e-hq"'] : []),
].join(' ');

export default defineConfig({
  testDir: 'tests',
  // 上流の記録は、どの試験も同じ物を見るので、1 本ずつ順に流す。
  fullyParallel: false,
  workers: 1,
  // やり直さない（時々落ちる試験を隠さない）。
  retries: 0,
  forbidOnly: !!process.env.CI,
  // 画面を開いて読めるまでに、CI の runner では 3 秒ほどかかる（既定は 5 秒）。
  expect: { timeout: 15_000 },
  outputDir: 'test-results',
  reporter: process.env.CI ? [['list'], ['html', { open: 'never', outputFolder: 'playwright-report' }]] : 'list',
  use: {
    // main の process で読む時は、まだ port が無い（使うのは、port を受けた後に起きる worker）。
    baseURL: `http://127.0.0.1:${process.env.E2E_LIGHTBOARD_PORT}`,
    viewport: { width: 1280, height: 800 },
    timezoneId: 'Asia/Tokyo',
    locale: 'ja-JP',
    trace: 'retain-on-failure',
    screenshot: 'only-on-failure',
    // 画面は WebGPU か WebGL2 で描く。GPU の無い runner でも描けるよう、WebGL をソフト（SwiftShader）で描かせる。
    launchOptions: { args: ['--enable-unsafe-swiftshader', '--use-angle=swiftshader', '--ignore-gpu-blocklist'] },
  },
  // 説明書の画面の写し（pnpm shots。LIGHTBOARD_E2E_SHOTS を書いた時だけ）は、試験と別の見本の記録で撮る。
  // 上流は playwright test を打つたびに新しい DB で起きるので、試験の記録と混ざらない。
  projects: process.env.LIGHTBOARD_E2E_SHOTS
    ? [
        { name: 'shots-seed', testMatch: /shots\.setup\.ts/ },
        { name: 'shots', testMatch: /docs\.shots\.ts/, dependencies: ['shots-seed'] },
      ]
    : [
        { name: 'seed', testMatch: /seed\.setup\.ts/ },
        { name: 'chromium', testMatch: /\.spec\.ts/, dependencies: ['seed'] },
      ],
  webServer: [
    ...['castlist', 'artifact-shelf', 'message-records'].map(upstream),
    {
      command: `${urls} exec "${server}"`,
      env: { LIGHTBOARD_LISTEN: '127.0.0.1:0' },
      wait: listening('e2e_lightboard_port'),
      timeout: 60_000,
      reuseExistingServer: false,
    },
  ],
});
