# Creator OS

Creator OS 是面向内容团队的创作操作系统。当前仓库处于 **M0（契约冻结与工程脚手架）** 阶段：已建立可编译、可启动、可跑测试并带 Linux + Windows CI 门禁的 Monorepo 脚手架，以及贯通前后端的示例命令 `app_ping`。

## 仓库地图（团队协作与规范）

| 路径 | 一句话说明 |
|-|-|
| `docs/` | **冻结规范（只读）**：`docs/01`–`22` 产品/技术规范，哈希由 `docs/BASELINE-SHA256.txt` 锁定 |
| `phases/` | **阶段任务书**：`phases/M0.md`、`ROADMAP.md`、`全部任务总表.md` |
| `team/` | **角色窗口**：17 个窗口各一个文件夹，含 `prompt.md`、`guide.md`、`tasks/`、`feedback/`、`notes/` |
| `templates/` | 阶段任务书、任务卡、变更单、缺陷单、验收报告、反馈等统一模板 |

### 窗口分工入口

- W0 项目经理：`team/W0-项目经理/`
- W1 平台底座工程师：`team/W1-平台底座工程师/`（脚手架、Cargo workspace、迁移、安全基础、系统健康后端）
- W2 核心内容域后端工程师、W3 AI 与 MCP 平台工程师：`team/W2-*`、`team/W3-*`
- W4 前端基础与系统线工程师：`team/W4-前端基础与系统线工程师/`（AppShell、设计系统、IPC 客户端、系统管理）
- W5 前端创作线工程师：`team/W5-前端创作线工程师/`
- W8 测试与质量工程师、W9 项目秘书、W10–W13 审核/合并、W14–W16 按需窗口：见 `team/README.md`
- 统一流程与硬规则：`docs/角色架构与业务流程.md`

## 工程结构（Monorepo）

```text
creator-os/
├─ apps/
│  ├─ desktop/              # Tauri 2 桌面应用：src/（React + TS）、src-tauri/（Rust 壳与组合根）
│  └─ mcp-stdio/            # MCP STDIO sidecar 可执行程序骨架
├─ crates/
│  ├─ shared/               # 公共类型、错误、ID、时间
│  ├─ domain/               # 纯领域模型、规则、端口 trait（无基础设施依赖）
│  ├─ application/          # 应用服务、用例编排、DTO 映射
│  ├─ infra-sqlite/         # SQLite / SQLx 仓储、迁移
│  ├─ infra-storage/        # 本地/NAS 文件存储与媒体处理
│  ├─ infra-ai/             # AI Provider 适配器
│  ├─ infra-security/       # 凭据管理与脱敏
│  ├─ mcp-server/           # MCP 工具、资源、提示词
│  └─ worker/               # 后台任务与 Outbox 分发
├─ scripts/                 # 开发脚本（截图占位等）
├─ .github/workflows/       # CI：Linux 静态检查/单测 + Windows 测试/Tauri 构建打包
└─ README.md
```

依赖方向：`apps/*` → `application` → `domain`；`infra-*` 实现 `domain` / `application` 定义的端口；`domain` 不依赖 `sqlx`/`tokio`/`tauri`/`reqwest`/`keyring`/`rmcp`。`apps/desktop/src-tauri` 是组合根，`apps/desktop/src/ipc` 是前端唯一 invoke 入口。

## 工具链与版本锁定

| 项 | 锁定值 | 文件 |
|-|-|-|
| Node.js | `26.15.1`（LTS "Lithium"；`engines.node >= 26.15.1`，已停支的 Node ≤ 22 不再支持） | `.nvmrc` |
| pnpm | `12.31.0`（`packageManager: "pnpm@12.31.0"`） | 根 `package.json`、`pnpm-lock.yaml` |
| Rust | `1.101.0`（含 `rustfmt`、`clippy`，edition 2021） | `rust-toolchain.toml`、`Cargo.lock` |
| Tauri crate | `creator-desktop`（库 `creator_desktop_lib`） | `apps/desktop/src-tauri/Cargo.toml` |

## 启动、测试与构建

> 环境硬规则：所有代码只在本地 Ubuntu Server（`ssh ubuntu-server`，`dev@192.168.250.2`，`~/projects/creator-os-v2`）编写并 push 到 GitHub；编译、类型检查、单测/E2E、打包只在 GitHub Actions 执行，本地不编译、不以本地输出作为验收依据。

### 本地启动（Windows 11 开发/验收环境）

```bash
corepack enable
pnpm install --frozen-lockfile
pnpm --filter @creator-os/desktop tauri dev   # 启动 Tauri 桌面应用（需要 Rust 工具链与 WebView2；自动启动前端 Vite http://localhost:1420）
```

> `apps/desktop/src-tauri/tauri.conf.json` 的 `beforeDevCommand`（`pnpm dev`）会随 `tauri dev` 自动启动 Vite（`devUrl` 为 `http://localhost:1420`）；`apps/desktop/vite.config.ts` 固定 `port: 1420` 且 `strictPort: true`，因此**不要先单独执行 `pnpm dev` 再执行 `tauri dev`**（端口 1420 被占用会导致第二次 Vite 启动失败）。仅需调试纯前端页面时，可在另一个终端单独运行 `pnpm dev`（`http://localhost:1420`），**不要与 `tauri dev` 同时执行**。

### 测试与构建命令

| 命令 | 说明 |
|-|-|
| `pnpm typecheck` | 前端 TypeScript 类型检查（`tsconfig.json` + `tsconfig.node.json`） |
| `pnpm test` | 前端单测（Vitest + jsdom） |
| `pnpm build` | 前端生产构建（输出 `apps/desktop/dist`） |
| `cargo fmt --check` | Rust 格式检查 |
| `cargo clippy --workspace --all-targets -- -D warnings` | Rust lint |
| `cargo test --workspace` | Rust workspace 单测 |
| `pnpm tauri:build` | Windows Tauri 构建与 NSIS 安装包打包 |
| `pnpm test:e2e` / `pnpm screenshot` | Playwright 截图占位脚本（环境变量 `baseURL`，输出 1280×720 与 1440×900 到 `screenshots/`） |
| `pnpm bindings:generate` | 运行 `export_bindings`，生成 `apps/desktop/src/ipc/bindings.ts` |
| `pnpm bindings:check` | 重新生成绑定并校验 `git diff --exit-code -- apps/desktop/src/ipc/bindings.ts` |

### CI 门禁（`.github/workflows/ci.yml`，PR 与 main 均触发）

- `linux-check`：`pnpm install --frozen-lockfile`、`cargo fmt --check`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo test --workspace`、`pnpm typecheck`、`pnpm test`、`pnpm build`。
- `windows-build`：同上前端/Rust 检查 + `pnpm tauri:build`（Tauri 构建与 Windows 安装包打包）。
- 不提交构建产物、数据库文件、密钥、`.env`；`Cargo.lock` 与 `pnpm-lock.yaml` 必须入库。

## 命令注册与 tauri-specta 绑定约定

- `apps/desktop/src-tauri/src/lib.rs` 只做一次 Builder 装配并调用 `commands::register(builder)`；`commands/mod.rs` 集中注册命令；`state.rs` 预留 `AppState` 注入点。
- 临时示例命令 `app_ping` 位于 `commands/system.rs`（非冻结命令，后续卡替换/删除并重生成绑定）。
- `apps/desktop/src-tauri/src/bin/export_bindings.rs` 导出绑定到固定路径 `apps/desktop/src/ipc/bindings.ts`；该文件只允许由 `pnpm bindings:generate` 写入，禁止手改。
- 前端 `apps/desktop/src/App.tsx` 当前为脚手架临时示例，通过 `commands.appPing()` 展示返回值，不直接调用 `@tauri-apps/api/core` 的 `invoke`、不 mock；后续由 W4 页面任务替换/移除。

## 分支与提交约定

- 一卡一分支一 PR：开发卡分支 `w{n}/{task_id}`（本卡 `w1/W1-01`）；只推自己分支，不直接 push `main`。
- 提交信息：`{type}({scope}): {summary}`（`feat` / `fix` / `test` / `docs` / `refactor` / `chore`），例如 `feat(scaffold): initialize monorepo workspace`。
- PR 正文固定 7 行：放行令 / 任务卡 / W0 批准文件 / 基准 commit / 固定 commit / 改动白名单核对 / 转交；交接使用标准转交卡并经用户转发。
- 审核只认固定 commit SHA；修复在提交新 SHA 后复审。

## 依赖清单（直接依赖）

### Rust（Cargo workspace，版本统一在根 `Cargo.toml` 声明）

| 名称 | 版本 | 用途 | 所在 crate |
|-|-|-|-|
| `tauri` | `=2.13.1`（features 含 `specta`） | Tauri 2 桌面应用框架 | `apps/desktop/src-tauri` |
| `tauri-build` | `=2.8.1` | Tauri 构建脚本 | `apps/desktop/src-tauri` |
| `tauri-specta` | `=2.0.0`（features: `derive`, `typescript`） | 命令绑定生成 | `apps/desktop/src-tauri` |
| `specta-typescript` | `=0.1.0` | TypeScript 绑定导出器 | `apps/desktop/src-tauri` |
| `specta` | `=2.0.0`（features: `derive`） | 类型元数据 / DTO derive（`collect_commands!` 展开需要） | `crates/shared`、`crates/application`、`apps/desktop/src-tauri` |
| `serde` | `=1.0.230`（features: `derive`） | 序列化/反序列化 | `crates/shared`、`crates/application`、`apps/desktop/src-tauri`、`apps/mcp-stdio` |
| `serde_json` | `=1.0.158` | JSON 处理 | `crates/shared`、`apps/desktop/src-tauri`、`apps/mcp-stdio` |
| `uuid` | `=1.30.1`（features: `v4`, `serde`） | ID 生成（UUID v4） | `crates/shared` |
| `chrono` | `=0.4.46`（features: `serde`） | UTC 时间处理 | `crates/shared` |
| `thiserror` | `=2.0.28` | 错误类型 derive | `crates/shared` |

### 前端（`apps/desktop`）

- 运行依赖：`react` `19.3.1`、`react-dom` `19.3.1`、`@tauri-apps/api` `2.13.0`、`lucide-react` `1.98.0`、`react-router-dom` `7.18.8`、`@tanstack/react-query` `5.109.0`、`zod` `4.6.7`、`react-hook-form` `7.94.0`、`@hookform/resolvers` `7.1.2`、`@radix-ui/react-slot` `1.5.6`、`class-variance-authority` `0.7.1`、`clsx` `2.1.1`、`tailwind-merge` `3.7.3`。
- 开发依赖：`@tauri-apps/cli` `2.13.1`、`typescript` `5.9.3`、`vite` `6.4.6`、`@vitejs/plugin-react` `4.7.0`、`tailwindcss` `3.4.19`、`tailwindcss-animate` `1.0.7`、`postcss` `8.5.35`、`autoprefixer` `10.7.1`、`vitest` `3.2.7`、`@testing-library/react` `16.3.3`、`@testing-library/user-event` `14.6.15`、`@testing-library/jest-dom` `6.10.0`、`jsdom` `26.1.0`、`playwright` `1.66.1`、`@types/node` `26.6.12`、`@types/react` `19.3.4`、`@types/react-dom` `19.3.0`。

> 后续 W1-02/W1-03 将按规范引入 SQLx、Tokio、tracing 等依赖；本卡仅建立脚手架与贯通链路，不引入未批准基础设施。
