import { mkdir } from "node:fs/promises";
import path from "node:path";
import { chromium } from "playwright";

const baseURL = process.env.baseURL ?? process.env.BASE_URL ?? "http://localhost:1420";
const outDir = process.env.SCREENSHOT_DIR ?? "screenshots";

const viewports = [
  { width: 1280, height: 720, fileName: "screenshot-1280x720.png" },
  { width: 1440, height: 900, fileName: "screenshot-1440x900.png" },
];

await mkdir(outDir, { recursive: true });

const browser = await chromium.launch();
try {
  for (const viewport of viewports) {
    const context = await browser.newContext({
      viewport: { width: viewport.width, height: viewport.height },
    });
    const page = await context.newPage();
    await page.goto(baseURL, { waitUntil: "networkidle" });
    await page.screenshot({ path: path.join(outDir, viewport.fileName) });
    await context.close();
  }
} finally {
  await browser.close();
}

console.log(`Screenshots saved to ${outDir} (baseURL=${baseURL})`);
