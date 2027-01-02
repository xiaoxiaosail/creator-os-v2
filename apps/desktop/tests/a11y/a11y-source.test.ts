/**
 * 可访问性源码守卫（docs/20 §6、docs/03 §14、docs/19 §9.1）。
 *
 * 本测试在 CI 的 Vitest（jsdom）阶段运行，对「调用方代码」做静态约束：
 * - 按钮必须有可访问名称（aria-label / aria-labelledby / title，或可见文案 / 表达式子节点）；
 * - 表单控件（input / select / textarea，复选 / 单选除外）必须有 aria-label/aria-labelledby，
 *   或通过 id + `<label htmlFor>` 关联；
 * - 原生 `<button>` 必须显式声明 `type="button"`，避免隐式 submit；
 * - 调用方使用 `<IconButton>` 必须传入 `aria-label`（组件类型层已强制，此处再做 JSX 守卫）。
 *
 * 基础组件库（`shared/ui` 原语）的属性转发与渲染语义由 `controls-a11y.test.tsx` 渲染用例覆盖，
 * 不在本静态扫描范围内，避免对转发 props 的原语误报。
 */
import { readdirSync, readFileSync, statSync } from "node:fs";
import path from "node:path";
import { describe, expect, it } from "vitest";

// vitest 以 apps/desktop 为 cwd 启动（与既有 no-direct-invoke.test.ts 一致）。
const srcRoot = path.join(process.cwd(), "src");

/** 调用方代码目录；基础组件原语除外。 */
const SCAN_DIRS = ["app", "features", "pages", "shared/layout", "shared/notifications"];

function walk(dir: string, out: string[] = []): string[] {
  let entries: string[];
  try {
    entries = readdirSync(dir);
  } catch {
    return out;
  }
  for (const entry of entries) {
    const full = path.join(dir, entry);
    if (statSync(full).isDirectory()) walk(full, out);
    else if (/\.tsx$/.test(entry) && !/\.test\.tsx$/.test(entry)) out.push(full);
  }
  return out;
}

const files = SCAN_DIRS.flatMap((dir) => walk(path.join(srcRoot, dir)));

interface ButtonBlock {
  openTag: string;
  inner: string;
  file: string;
}

function extractButtons(source: string): ButtonBlock[] {
  const blocks: ButtonBlock[] = [];
  const re = /<button\b[^>]*>(?:[\s\S]*?)<\/button>/g;
  let match: RegExpExecArray | null;
  while ((match = re.exec(source))) {
    const closeIdx = match[0].indexOf(">");
    blocks.push({
      openTag: match[0].slice(0, closeIdx + 1),
      inner: match[0].slice(closeIdx + 1, match[0].lastIndexOf("</button>")),
      file: "",
    });
  }
  return blocks;
}

function hasVisibleText(block: string): boolean {
  const withoutTags = block.replace(/<[^>]*>/g, " ");
  const stringLiterals = [...withoutTags.matchAll(/["'`]([^"'`]+)["'`]/g)].map((m) => m[1].trim());
  const hasExpression = /\{[^}]*\}/.test(withoutTags);
  const text = withoutTags
    .replace(/["'`][^"'`]*["'`]/g, " ")
    .replace(/\{[^}]*\}/g, " ")
    .trim();
  return text.length > 0 || stringLiterals.some((s) => s.length > 0) || hasExpression;
}

describe("可访问性源码守卫", () => {
  it("扫描目录内存在被测源码文件", () => {
    expect(files.length).toBeGreaterThan(0);
  });

  it("每个原生按钮都有可访问名称且显式声明 type=button", () => {
    const violations: string[] = [];
    for (const file of files) {
      const source = readFileSync(file, "utf8");
      for (const btn of extractButtons(source)) {
        const named =
          /aria-label=|aria-labelledby=|\btitle=/.test(btn.openTag) || hasVisibleText(btn.inner);
        const typed = /\btype=/.test(btn.openTag);
        if (!named || !typed) {
          violations.push(
            `${path.relative(srcRoot, file)}：${named ? "" : "缺少可访问名称；"}${typed ? "" : "缺少 type=\"button\""} :: ${btn.openTag.slice(0, 100)}`,
          );
        }
      }
    }
    expect(violations).toEqual([]);
  });

  it("每个表单控件都有关联标签或无障碍名称", () => {
    const violations: string[] = [];
    const controlRe = /<(input|select|textarea)\b[^>]*\/?>/g;
    for (const file of files) {
      const source = readFileSync(file, "utf8");
      let match: RegExpExecArray | null;
      while ((match = controlRe.exec(source))) {
        const tag = match[0];
        if (/type=["'](checkbox|radio|hidden)["']/.test(tag)) continue;
        const named = /aria-label=|aria-labelledby=/.test(tag);
        const id = tag.match(/\bid=["']([^"']+)["']/);
        const linked =
          (id && source.includes(`htmlFor="${id[1]}"`)) || (id && source.includes(`htmlFor='${id[1]}'`));
        if (!named && !linked) {
          violations.push(`${path.relative(srcRoot, file)} :: ${tag.slice(0, 100)}`);
        }
      }
    }
    expect(violations).toEqual([]);
  });

  it("调用方使用 IconButton 时传入 aria-label", () => {
    const violations: string[] = [];
    const iconBtnRe = /<IconButton\b[^>]*\/?>/g;
    for (const file of files) {
      const source = readFileSync(file, "utf8");
      let match: RegExpExecArray | null;
      while ((match = iconBtnRe.exec(source))) {
        if (!/aria-label=/.test(match[0])) {
          violations.push(`${path.relative(srcRoot, file)} :: ${match[0].slice(0, 100)}`);
        }
      }
    }
    expect(violations).toEqual([]);
  });
});
