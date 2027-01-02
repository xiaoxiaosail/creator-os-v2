/**
 * P0 页面截图基线采集脚本（docs/19 §9.2、docs/20 §7.2 第 6 条）。
 *
 * 矩阵：P0 一级页面 × 两档视口（1440×900 基准 / 1280×720 最小窗口）。
 * 运行前提：本地已启动前端 dev/preview 服务（默认 http://localhost:1420），
 * 且 IPC 层按验收需要接 Mock（空 / 加载 / 错误 / 数据不足状态由 Mock 驱动）。
 *
 * 用法：
 *   BASE_URL=http://localhost:1420 node apps/desktop/tests/visual-baseline/capture.mjs
 *
 * 输出：`apps/desktop/tests/visual-baseline/baseline/<页面>-<视口>.png`（该目录被本目录 `.gitignore` 忽略，
 * 截图产物不入库；基线定义与差异走查口径见同目录 README.md）。
 *
 * 说明：CI Linux / Windows job 不启动浏览器，本脚本不在 CI 门禁内执行；
 * 截图回归在具备桌面浏览器的验收环境（W8-02 M1 独立验收 / Win11 实机走查）采集与比对，
 * 不在无浏览器环境伪造基线截图。
 */
import { mkdir } from "node:fs/promises";
import path from "node:path";
import { chromium } from "playwright";

const baseURL = process.env.BASE_URL ?? process.env.baseURL ?? "http://localhost:1420";
const outDir =
  process.env.SCREENSHOT_DIR ?? path.join(process.cwd(), "apps/desktop/tests/visual-baseline/baseline");

/** P0 一级页面（对齐 docs/18 §2.2 与导航 priority=P0）。 */
const routes = [
  { path: "/", name: "dashboard" },
  { path: "/projects", name: "project-list" },
  { path: "/topics", name: "topic-center" },
  { path: "/assets", name: "asset-center" },
  { path: "/research", name: "research-center" },
  { path: "/studio", name: "studio-center" },
  { path: "/ai", name: "ai-workbench" },
  { path: "/settings", name: "settings" },
  { path: "/projects/new", name: "new-project-wizard" },
];

const viewports = [
  { width: 1440, height: 900, tag: "1440x900" },
  { width: 1280, height: 720, tag: "1280x720" },
];

await mkdir(outDir, { recursive: true });

const browser = await chromium.launch();
const captured = [];
try {
  for (const viewport of viewports) {
    const context = await browser.newContext({ viewport: { width: viewport.width, height: viewport.height } });
    const page = await context.newPage();
    for (const route of routes) {
      await page.goto(`${baseURL}${route.path}`, { waitUntil: "networkidle" }).catch(() => undefined);
      const fileName = `${route.name}-${viewport.tag}.png`;
      await page.screenshot({ path: path.join(outDir, fileName), fullPage: false });
      captured.push(fileName);
    }
    await context.close();
  }
} finally {
  await browser.close();
}

console.log(`截图基线已采集 ${captured.length} 张 → ${outDir}（baseURL=${baseURL}）`);
for (const file of captured) console.log(`  - ${file}`);
