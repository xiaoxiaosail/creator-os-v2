#!/usr/bin/env node
/**
 * 前端依赖许可证扫描（W1-09 / SEC-04）。
 *
 * 零第三方运行时依赖：读取 pnpm 安装后的 `node_modules` 中各 package.json 的
 * license 字段，对照允许清单（SPDX）。
 *
 * 退出策略（与既有 `pnpm audit -P --audit-level high` 口径对齐、首轮接入偏保守）：
 *  - 明确的 Copyleft / 商业限制许可证（GPL/AGPL/LGPL/SSPL/BUSL/Elastic/Commons Clause 等）→ 失败，阻断合并；
 *  - 许可证字段存在但无法识别的 SPDX 表达式 → 告警（unknown），不阻断，列入反馈跟踪；
 *  - 缺许可证字段 → 告警（missing），不阻断，列入反馈跟踪。
 *
 * 用法：在仓库根目录执行 `node scripts/check_frontend_licenses.mjs`
 * （依赖 `pnpm install --frozen-lockfile` 已生成 node_modules）。
 */

import { readFileSync, readdirSync, existsSync } from "node:fs";
import { join } from "node:path";

const root = process.cwd();
const nodeModulesDir = join(root, "node_modules");

/** 允许的宽松许可证（SPDX 3.11 短标识符，与 deny.toml Rust 侧清单对齐）。 */
const ALLOWED = new Set([
  "MIT",
  "MIT-0",
  "APACHE-2.0",
  "APACHE-2.0 WITH LLVM-EXCEPTION",
  "BSD-2-CLAUSE",
  "BSD-3-CLAUSE",
  "ISC",
  "ZLIB",
  "0BSD",
  "UNICODE-DFS-2016",
  "UNICODE-3.0",
  "CC0-1.0",
  "MPL-2.0",
  "NCSA",
  "PYTHON-2.0",
  "OPENSSL",
]);

/** 明确的 Copyleft / 商业限制族，命中即失败。 */
const RESTRICTED = [
  /\bAGPL\b/,
  /\bGPL(-|\b)/,
  /\bLGPL\b/,
  /\bSSPL\b/,
  /\bBUSL(-|\b)/,
  /ELASTIC-2\.0/,
  /COMMONS\sCLAUSE/,
  /\bRSAL\b/,
];

/** 工作区自有包（link: 依赖）不对外发布，跳过许可证判定。 */
const SKIP_PREFIX = "@creator-os/";

/** 递归收集目录下所有 package.json 路径（限制深度，避免死循环）。 */
function collectPackageJson(dir, out, depth = 0) {
  if (depth > 8) return;
  let entries;
  try {
    entries = readdirSync(dir, { withFileTypes: true });
  } catch {
    return;
  }
  for (const entry of entries) {
    const full = join(dir, entry.name);
    if (entry.isDirectory()) {
      collectPackageJson(full, out, depth + 1);
    } else if (entry.name === "package.json") {
      out.push(full);
    }
  }
}

/** 从 manifest 提取许可证声明字符串（兼容 license 对象 / licenses 数组旧格式）。 */
function extractLicenses(manifest) {
  const out = [];
  const push = (value) => {
    if (typeof value === "string" && value.trim()) out.push(value.trim());
  };
  if (typeof manifest.license === "string") push(manifest.license);
  else if (manifest.license && typeof manifest.license === "object") push(manifest.license.type);
  if (Array.isArray(manifest.licenses)) {
    for (const item of manifest.licenses) {
      if (typeof item === "string") push(item);
      else if (item && typeof item === "object") push(item.type);
    }
  }
  return out;
}

/** 拆分 SPDX 表达式为成员并归一化（去括号、统一大写、去空白）。 */
function splitMembers(expression) {
  return expression
    .replace(/[()]/g, " ")
    .split(/\s+OR\s+|\/|;/i)
    .map((s) => s.trim().toUpperCase())
    .filter(Boolean);
}

function classify(manifest) {
  const declarations = extractLicenses(manifest);
  if (declarations.length === 0) return "missing";

  const members = declarations.flatMap(splitMembers);
  if (members.some((m) => ALLOWED.has(m))) return "allowed";
  if (members.some((m) => RESTRICTED.some((re) => re.test(m)))) return "restricted";
  return "unknown";
}

function main() {
  if (!existsSync(nodeModulesDir)) {
    console.error("::error::node_modules 不存在，请先执行 pnpm install --frozen-lockfile");
    process.exit(1);
  }

  const manifests = [];
  collectPackageJson(nodeModulesDir, manifests);

  const seen = new Set();
  const allowed = [];
  const restricted = [];
  const unknown = [];
  const missing = [];

  for (const file of manifests) {
    let manifest;
    try {
      manifest = JSON.parse(readFileSync(file, "utf8"));
    } catch {
      continue;
    }
    const name = manifest.name ?? "(unknown)";
    const version = manifest.version ?? "(unknown)";
    const key = `${name}@${version}`;
    if (seen.has(key)) continue;
    seen.add(key);

    if (name.startsWith(SKIP_PREFIX)) continue;
    if (manifest.private === true) continue;

    const status = classify(manifest);
    const entry = { key, license: manifest.license ?? manifest.licenses ?? null };
    if (status === "allowed") allowed.push(entry);
    else if (status === "restricted") restricted.push(entry);
    else if (status === "unknown") unknown.push(entry);
    else missing.push(entry);
  }

  console.log(`前端许可证扫描：共 ${seen.size} 个包（允许 ${allowed.length}，未知 ${unknown.length}，缺许可证 ${missing.length}，受限 ${restricted.length}）`);

  if (unknown.length > 0) {
    console.warn("::warning::未识别许可证（首轮接入告警，需人工复核登记）：");
    for (const e of unknown) console.warn(`  - ${e.key}: ${JSON.stringify(e.license)}`);
  }
  if (missing.length > 0) {
    console.warn("::warning::缺少许可证字段（首轮接入告警，需人工复核登记）：");
    for (const e of missing) console.warn(`  - ${e.key}`);
  }

  if (restricted.length > 0) {
    console.error("::error::发现受限 Copyleft / 商业限制许可证：");
    for (const e of restricted) console.error(`  - ${e.key}: ${JSON.stringify(e.license)}`);
    process.exit(1);
  }

  console.log("前端许可证扫描通过：无受限许可证。");
}

main();
