# W2-04 交付反馈 · HY4 Flash 试用

> 试用署名：试用模型：HY4 Flash（WorkBuddy）
> 分支：`w2/W2-04-trial-hy4-flash`｜工作目录：`~/projects/wt/W2-04-hy4-flash`｜基准 `b17d9f5`，开工后 merge `origin/main d70e88f`（W2-07 占用 0103，本卡按 W0 裁决顺延迁移号 0104）

## 一、结论

完成（待 W10 审核；PR 保持 OPEN，不合并）。

## 二、开工复述与已读确认

**已读清单（全文/原文，非摘要）**
- `README.md`；`docs/角色架构与业务流程.md` §五硬规则、§七分支/PR 与转交卡、开发与构建环境硬规则
- `team/W2-核心内容域后端工程师/prompt.md`、`guide.md`、`tasks/README.md`、`tasks/W2-04.md`
- `docs/04-数据库设计规范-DATABASE-V1.2.md` §5.4、V1.2.2–V1.2.4（含 V1.2.4 F 文件与存储位置）、V1.2.6、V1.2.9–V1.2.11、V1.2.22
- `docs/02-产品需求文档-PRD-V1.1.md` ASSET-001–003；`docs/06-系统总体技术架构设计-ARCHITECTURE-V1.1.md` 第 7 章（7.1–7.5）、§12.4；`docs/17-前后端通信规范-V1.1.md` §4.2、§5.3、§6.2；`docs/05-交互逻辑规范-V1.0.md` §7.4
- `docs/BASELINE-SHA256.txt`：22/22 OK
- W0 放行令 `2026-12-31-M0阶段放行令.md`、`2027-01-01-裁决-M0验收结论与M1放行令.md`、`2027-01-01-W2-04 裁决`（本轮裁决原文）
- 现有代码：`crates/domain`、`crates/application`、`crates/infra-sqlite`、`crates/infra-storage`、`crates/shared/src/error.rs`、`apps/desktop/src-tauri/src/{lib.rs,state.rs,commands/*}`、`apps/desktop/src/ipc/bindings.ts`

**范围理解**：实现 `storage_roots` 与 `assets`/`asset_locations`/`asset_hashes`/`asset_tags`/`asset_metadata`/`project_assets` 的模型、迁移、Repository、应用服务及 10 个 IPC 命令；逻辑身份与物理副本分离；相对路径基于 root；NAS 离线仅标记不可用不删记录；`application` 不写 SQL、`domain` 不依赖基础设施、事务外做 IO/哈希；10 命令按 W0 裁决不含 `asset_import_start`（W2-05）。

**差距分析**：main 已有 W2-01/02/03/07 分层与 SQLx 仓储模式及全局 `tags` 表（0101 已建，本卡复用不重复建表）；`infra-storage` 仅骨架；无素材域代码/迁移/状态枚举。按 W0 裁决补齐缺口，不重复造轮子、不改已合并迁移、不新增依赖。

## 三、改动文件清单（白名单核对）

| 路径 | 操作 |
|-|-|
| `crates/infra-sqlite/migrations/0104_w2_storage_assets.sql` | 新增（W2 号段 0103 已被 W2-07 占用，取 0104；含 7 张新表：storage_roots、assets、asset_locations、asset_hashes、asset_tags、asset_metadata、project_assets；`tags` 复用 0101；索引按 V1.2.11） |
| `crates/domain/src/asset.rs`、`lib.rs` | 新增/导出 5 套 snake_case 枚举、实体、路径安全校验 `is_safe_relative_path`、状态派生 `AssetStorageStatus::derive`、仓储与探测端口 |
| `crates/application/src/asset_service.rs`、`lib.rs` | 新增/导出用例服务（存储根 CRUD/连接测试、素材查询/详情/标签替换/归档/位置校验，事务外探测与哈希） |
| `crates/infra-storage/src/lib.rs` | 实现 `LocalFsAdapter`（存储根探测、相对路径规范化范围校验、纯 Rust 流式 SHA-256，无新增依赖） |
| `crates/infra-sqlite/src/asset.rs`、`lib.rs`、`audit.rs` | 新增素材仓储适配器、模块导出与 `AssetAuditPort` 实现 |
| `crates/infra-sqlite/tests/asset_integration.rs` | 新增 3 个集成测试 |
| `apps/desktop/src-tauri/src/commands/asset.rs`、`commands/mod.rs`、`state.rs`、`lib.rs` | 新增 10 个 IPC 命令及 DTO、注册、组合根装配 |
| `apps/desktop/src/ipc/bindings.ts` | 由 CI 的 `pnpm bindings:generate` 生成后回填（未手改） |
| `team/W2-核心内容域后端工程师/feedback/W2-04-trial-hy4-flash.md` | 本反馈文件 |

未改 `docs/01`–22、`BASELINE-SHA256.txt`、`scripts/`、`.github/`、`phases/`、`templates/`、`Cargo.toml`/`Cargo.lock`、`package.json`/`pnpm-lock.yaml`、已合并迁移、仓库设置；无新增依赖。

## 四、验收/测试证据

- 本地（Ubuntu Server）：`cargo fmt --check` 通过；核心 crate `cargo clippy -p domain -p application -p infra-storage -p infra-sqlite --all-targets -- -D warnings` 0 warning；`cargo test -p domain -p application -p infra-storage -p infra-sqlite` 全过（含 `asset_integration` 3 例：`storage_root_crud_and_connection_failure`、`asset_locations_and_hash_dedup`、`offline_status_does_not_drop_records`）；`bash scripts/check_dependency_boundaries.sh` 通过；`bash scripts/check_migrations.sh` 19 文件 OK；`sha256sum -c docs/BASELINE-SHA256.txt` 22/22 OK。
- 磁盘受限说明（如实申报）：Ubuntu Server 根分区接近满，本地无法编译 `creator-desktop` 生成 `bindings.ts`；首次 CI run `53118407295` 的 `Windows test, Tauri build and bundle` **pass**，`Linux checks and unit tests` 仅 `Bindings check` 因待生成 `bindings.ts` 差异失败，其余 Linux 步骤全过；已从该 CI 生成的 diff 原样回填 `apps/desktop/src/ipc/bindings.ts`（10 命令全部导出，未手改），随后 CI 复跑结果见 PR #35 正文。
- 事实核对：`tags` 表已由 0101 建好，本卡复用；`assets.archived_at` 依 W0 裁决在 0104 新增可空列；`pending_sync`/`path_invalid`/`migrating` 为合法枚举但本卡未伪造写入，留待后续导入/迁移卡。

## 五、偏离与未实现说明

- 0104 编号相对任务书预期 0103 顺延：因 W2-07（PR #33）在开工期间合并入 main 并占用 0103，按 W0 裁决第 5 条顺延，PR 正文已说明。
- `asset_import_start` 与 `file_import_jobs`/`asset_derivatives`/`asset_metadata` 写入命令属 W2-05/后续卡，本卡仅交付表与 Repository/查询能力，未实现导入任务链路。
- `asset_hashes` 仅 P0 `sha256`；多算法留待后续卡。

## 六、三问

1. **下一步做什么**：等 W10 后端审核工程师审核 PR #35 固定 commit；收到意见则在同一分支追加修复并刷新固定 commit、反馈与 bindings（如命令/DTO 变更）。
2. **下一步的提示词给谁**：→ W10 后端审核工程师。可直接转发：「先重读你的 `prompt.md`/`guide.md`，再读 W0 裁决 W0-2027-01-01-W2-04、任务卡 `team/W2-核心内容域后端工程师/tasks/W2-04.md`、PR #35 固定 commit 与 CI 双绿记录，核对 `docs/BASELINE-SHA256.txt` 后按 W10 审核清单评审素材域迁移、领域/应用/SQLite 仓储、infra-storage 探测、10 个 IPC 命令与集成测试。」
3. **用户是否需要等待**：需要等待（等 W10 审核结论；本窗口不合并、不自审）。

试用署名：试用模型：HY4 Flash（WorkBuddy）
