/**
 * 静态约束测试（M0-N-03、docs/17 §8.2）：业务 / 页面 / 组件代码不得直接 `invoke`，
 * 只能经统一 `invokeCommand` 封装；直接 `invoke` 与 `__TAURI_INVOKE` 只允许出现在
 * 生成物 `ipc/bindings.ts`（本测试不扫描自身）。
 */

import { readdirSync, readFileSync } from "node:fs";
import { basename, join, resolve } from "node:path";
import { describe, expect, it } from "vitest";

// vitest 以 apps/desktop 为 cwd 启动；src 根目录按 cwd 解析（import.meta.url 在 jsdom 非 file 协议）。
const srcRoot = resolve(process.cwd(), "src");

function walk(dir: string): string[] {
  const entries = readdirSync(dir, { withFileTypes: true });
  return entries.flatMap((entry) => {
    const full = join(dir, entry.name);
    return entry.isDirectory() ? walk(full) : [full];
  });
}

const coreInvokeImport =
  /import\s*\{[^}]*\binvoke\b[^}]*\}\s*from\s*["']@tauri-apps\/api\/core["']/;

const GENERATED_BINDINGS = "bindings.ts";
const SELF_FILE = "no-direct-invoke.test.ts";

describe("不直接调用 Tauri invoke", () => {
  const files = walk(srcRoot).filter((file) => /\.(ts|tsx)$/.test(file));

  it("除生成的 bindings.ts 外，源码不导入 core 的 invoke、不引用 __TAURI_INVOKE", () => {
    for (const file of files) {
      const base = basename(file);
      // 跨平台路径分隔符（/ 与 \）下均按文件名排除生成物与本测试自身。
      if (base === GENERATED_BINDINGS || base === SELF_FILE) continue;
      const content = readFileSync(file, "utf8");
      expect(content, `${base} 不得直接导入 invoke`).not.toMatch(coreInvokeImport);
      expect(content, `${base} 不得引用 __TAURI_INVOKE`).not.toContain("__TAURI_INVOKE");
    }
  });
});
