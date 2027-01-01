# W1-07 交付反馈 · HY4 Flash 试用

> 试用署名：试用模型：HY4 Flash（WorkBuddy）
> 分支：`w1/W1-07-trial-hy4-flash`｜工作目录：`~/projects/wt/W1-07-hy4-flash`｜基准：`a5115cbc31dc9ef8490a949ea59f9e7af8b25690`

## 一、结论

完成（待 W10 审核）。

## 二、开工复述

**已读清单**
1. `README.md`
2. `docs/角色架构与业务流程.md`（§五硬规则、§七分支/PR 与转交卡、开发与构建环境硬规则）
3. `team/W1-平台底座工程师/prompt.md`、`guide.md`、`tasks/README.md`、`tasks/W1-07.md` 全文
4. `docs/04-数据库设计规范-DATABASE-V1.2.md` 第 3 章、V1.2.14–V1.2.20（含 V1.2.17–V1.2.20）
5. `docs/22-开发实施计划-V1.6.md` §4.1 核心交付物、附录 D（提示词中的 `docs/22-开发实施计划shturl.c` 为笔误；按任务卡点名的实际文件名读取）
6. `team/W0-项目经理/decisions/2026-12-31-M0阶段放行令.md`、`2027-01-01-裁决-M0验收结论与M1放行令.md`（W0-2027-01-01-08，放行 M1 21 张卡，含 W1-07）
7. `sha256sum -c docs/BASELINE-SHA256.txt` → 22/22 OK（在 `~/projects/wt/W1-07-hy4-flash` 根目录执行）

**目标与理解**
- 目标：落实 DATABASE V1.2 对迁移不可变与 PostgreSQL 迁移准备的工程要求。
- 白名单：`scripts/` 迁移校验脚本、`docs/` 下新增 PostgreSQL 映射文档（不改冻结规范）、CI 校验任务、本卡反馈文件。
- 非目标：不改已执行迁移文件修正 checksum；不改 `docs/` 冻结规范原文；不实现业务功能；不引入仅支持 Node ≤ 22 的依赖；不改 `package.json`/`pnpm-lock.yaml`。
- 验收：CI 检测已合并迁移 checksum 变化即失败、新增迁移编号在窗口号段内且递增；PostgreSQL 映射文档覆盖类型映射、自增/UUID、布尔、时间、JSON、FTS、迁移注意事项并与 V1.2.14–V1.2.19 一致；故意改动旧迁移的拦截演示与 CI 通过记录。

**与现有实现的差距分析（W1-02 已落地部分）**
- 已有：`crates/infra-sqlite/migrations/` 15 个迁移（0001–0008、0100、0200–0205）；`scripts/check_migrations.sh` 负责文件名、号段、严格递增、非空与当前 SHA-256 输出；`crates/infra-sqlite/src/migrations/runner.rs` 在运行时按 `database_migrations.checksum` 拒绝已执行迁移被修改；CI `linux-check` 已有 `Migration checksum and range check` 步骤。
- 缺口 1：现有 `check_migrations.sh` 只输出当前 checksum，**未与基准提交（origin/main）比对已合并迁移的 checksum**，无法在 PR/CI 阶段拦截“改旧迁移文件以修正 checksum”。
- 缺口 2：现有号段仅 W1/W2/W3，缺 docs/22 附录 D 的 W6 0300–0399。
- 缺口 3：linux-check 的 checkout 为默认浅克隆，无法取得基准树做跨提交比对。
- 缺口 4：缺 docs/04 V1.2.20 第 7 项要求的 PostgreSQL 类型映射与兼容性检查清单。
- 因此只补上述缺口，不重写/替换 W1-02 的现有校验与 Rust 运行器。

## 三、改动文件清单（白名单核对）

| 文件 | 操作 | 说明 |
|-|-|-|
| `scripts/check_migration_immutability.sh` | 新增 | 以基准提交（默认 `origin/main`，或 `MIGRATION_BASE_SHA`）比对已合并迁移 blob SHA-256；修改/删除/改名/复用已合并编号/越号段/非递增均 fail-closed 失败；输出逐文件 OK 与汇总 |
| `scripts/check_migrations.sh` | 小改 | 补 W6 0300–0399 号段（docs/22 附录 D），保留原逻辑不变 |
| `.github/workflows/ci.yml` | 小改 | linux-check checkout 加 `fetch-depth: 0`；在既有 `Migration checksum and range check` 之后新增 `Migration immutability check` 步骤，传 `MIGRATION_BASE_SHA`（PR base sha / push before） |
| `docs/PostgreSQL-类型映射与迁移注意事项-V1.2.md` | 新增 | 类型映射、自增/UUID、布尔、时间、JSON、FTS、迁移注意事项、V1.2.14–V1.2.19 对照；不修改任何冻结规范 |
| `team/W1-平台底座工程师/feedback/W1-07-trial-hy4-flash.md` | 新增 | 本反馈文件 |

未改 `crates/`、未改任何 `crates/infra-sqlite/migrations/*.sql`、未改 `docs/01`–`22` 与 `BASELINE-SHA256.txt`、未改 `package.json`/`pnpm-lock.yaml`。

## 四、测试与证据

本地服务器仅运行 bash 校验脚本（非编译/打包），结果如下：

1. **正向（当前工作树，base `a5115cbc`）**
   - `bash scripts/check_migrations.sh` → `migration checksum/numbering check passed: 15 file(s)`
   - `bash scripts/check_migration_immutability.sh` → `migration immutability check passed: base=a5115cbc31dc9ef8490a949ea59f9e7af8b25690, immutable=15, current=15, new=0`
   - `sha256sum -c docs/BASELINE-SHA256.txt` → 22 OK
2. **负向演示（临时独立 git 仓库 `/tmp/w1-07-hy4-neg.*`，仅脚本与迁移副本，不触碰项目文件，`MIGRATION_BASE_SHA=HEAD`）**
   - 篡改 `0001_bootstrap_system_settings.sql`：`::error::already-merged migration checksum changed: ...`，base=`67621a73...`，head=`431f0950...`，`migration immutability check FAILED: 1 error(s)`，退出码 1。
   - 删除 `0002_logs_and_audit.sql`：`::error::already-merged migration deleted or renamed: ...`，`FAILED: 1 error(s)`，退出码 1。
   - 新增越号段 `4001_bad.sql`：`::error::migration version 4001 outside allocated segments ...`，`FAILED: 1 error(s)`，退出码 1。
   - 恢复干净树：`migration immutability check passed: base=HEAD, immutable=15, current=15, new=0`。
3. **CI**：PR #24 代码树提交 `532975d81a44e43406f00643d0ee05f6a9f92415` 的 GitHub Actions run **53089754630**，`Linux checks and unit tests` **pass**（1m44s，含 `Migration checksum and range check` 与 `Migration immutability check`）、`Windows test, Tauri build and bundle` **pass**（4m35s）。本反馈补记 CI 证据后仅产生反馈文字提交，代码树与上述提交一致；最终固定 commit 与其 CI run 号见 PR #24 正文与 checks。

## 五、偏离申报

无偏离。补充说明：CI 的 `MIGRATION_BASE_SHA` 在 push main 场景取 `github.event.before`；若为空脚本回退 `origin/main` → `HEAD^1`，均不可得时 fail-closed 报错。

## 六、三问

1. **下一步做什么**：等候 W10 后端审核工程师对本 PR 固定 commit 的审核；若收到意见只在同分支追加修复并刷新固定 commit 与反馈。
2. **下一步提示词给谁**：→ W10 后端审核工程师。可直接转发：「先重读你的 `prompt.md`/`guide.md` 与 `tasks/W1-07.md`，核对 `docs/BASELINE-SHA256.txt`、本 PR 固定 commit 与 CI 双绿后，按 W10 审核清单评审 `scripts/check_migration_immutability.sh`、`scripts/check_migrations.sh`、`.github/workflows/ci.yml` 与新增 PostgreSQL 映射文档，并核对负向拦截证据。」
3. **用户是否需要等待**：需要等待（等 W10 审核结论；若 PASS 再由主控安排 W13 合并）。

## 七、已读确认清单

`README.md`；`docs/角色架构与业务流程.md` §五/§七；`team/W1-平台底座工程师/prompt.md`、`guide.md`、`tasks/README.md`、`tasks/W1-07.md`；`docs/04-数据库设计规范-DATABASE-V1.2.md` 第 3 章及 V1.2.14–V1.2.20；`docs/22-开发实施计划-V1.6.md` §4.1、附录 D；`team/W0-项目经理/decisions/2026-12-31-M0阶段放行令.md` 与 `2027-01-01-裁决-M0验收结论与M1放行令.md`；`docs/BASELINE-SHA256.txt` 校验通过。

试用署名：试用模型：HY4 Flash（WorkBuddy）
