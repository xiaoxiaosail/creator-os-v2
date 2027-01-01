# W1-06 交付反馈：系统健康检查与 CredentialStore 凭据存储接口（试用）

| 状态 | 版本 | 基线 commit | 审批 | 日期 |
|-|-|-|-|-|
| 已提交 PR（待审核） | v1.0 | main `9b89bbe`（W1-05 #23 已合并后的最新 main） | 试用窗口交付，待 W10 审核 | 2027-01-01 |

```text
任务包：W1-06（GLM-5.3-Flash 试点）  窗口：W1 平台底座工程师
分支：w1/W1-06-trial-glm53-flash（worktree ~/projects/wt/W1-06-glm53-flash，独立于其他窗口）
固定 commit：见 PR 正文「固定 commit」（CI 全绿后确认，= PR head）
```

## 一、开工复述（已读清单 + 理解）

已读（逐份原文）：仓库 `README.md`；`docs/角色架构与业务流程.md`（§五硬规则、§七分支/PR/环境硬规则）；`team/W1-平台底座工程师/prompt.md`、`guide.md`、`tasks/README.md`、`tasks/W1-06.md` 全文；卡内点名原文——docs/02 AI-008（API Key 仅以凭据引用保存、优先 Windows 凭据管理器、禁止明文入库）与 SYS-003（健康管理显示项）；docs/16 第四章（keyring 适配器、数据库只存 ai_credentials_refs、密钥仅在内存持有、ref 完整值不进日志与界面）与第十一章（依赖锁定、审计、密钥不打印日志）；docs/06 第 13 章（错误三层/脱敏/审计/健康检查面板）、第 14 章（配置与 schema 版本）、第 17 章（启动关闭顺序、运维边界）；docs/17 §5.1（app_health_get 为 P0 必须命令，返回数据库/NAS/后台任务/MCP/AI Provider 健康摘要）；`docs/BASELINE-SHA256.txt` 在基准 9b89bbe 复核全 OK；W1-02/03/05 反馈（依赖与装配先例）。

理解与范围：实现 `app_health_get`（固定 5 项，P0 仅 db 真实探测，其余 disabled 附原因，不伪造成功）与 CredentialStore 端口（set/get/delete/status + 不可用分支明确报错 + CI 内存 mock）；白名单 `crates/infra-security/`、`apps/desktop/src-tauri/`、本反馈文件；不动冻结 docs/01–22、迁移文件、其他 crate、CI 门禁与依赖版本。

## 二、关键裁决记录（开工前发现并已报批）

`keyring` crate 不在 workspace 依赖与 Cargo.lock 内（W1-03 未预配）。真实访问 Windows 凭据管理器必须引入该依赖；按派发指令「新增依赖须先停下报 W0 批准」，已停下报批，主任裁决（2027-01-01，经用户转达）：**本卡不引入 keyring，先交付端口 + 内存 mock + 不可用分支**；真实 OS 适配器作为遗留跟踪项，待 W0 批准 `keyring` 依赖后补齐。处理方式与 W1-03 对 `tracing-subscriber` 的先例一致。

## 三、完成内容（1/2）：crates/infra-security（CredentialStore 端口与适配器）

- `src/port.rs`：`CredentialStore` 端口 trait（set/get/delete/status）+ `SecretValue`（Debug/Display 恒为 REDACTED，明文仅 expose() 显式取出）+ `CredentialReference`（非空/无控制字符校验，Debug/Display 输出掩码，完整值不进日志）+ `CredentialStatus`。
- `src/error.rs`：`CredentialError`（Unavailable/NotFound/InvalidReference/Backend + 归一化内部错误码）；手工实现 Display/Debug，保证无明文。
- `src/memory.rs`：`InMemoryCredentialStore` CI 内存 mock（含 unavailable 模式，用于不可用分支测试）。
- `src/keyring.rs`：`KeyringCredentialStore::try_new()` 占位入口，恒返回明确 Unavailable 错误（依赖获批后在此替换为真实后端，端口契约不变）。

## 三、完成内容（2/2）：apps/desktop/src-tauri（app_health_get 命令与健康检查服务）

- `src/health.rs`：`HealthService` + `HealthPayload/HealthItem/HealthItemStatus` DTO（固定 5 项）；db 项真实探测（查询已成功应用迁移 head，失败归一化 Unreachable）；nas/background_jobs/mcp/ai_provider 按 disabled 附固定原因。
- `src/commands/system.rs` + `commands/mod.rs`：新增并注册 `app_health_get`；服务未装配时返回安全 `INTERNAL_ERROR`。
- `src/state.rs` / `src/lib.rs`：`AppState.health` 句柄在 setup 于连接池与迁移就绪后装配。
- `src/ipc/bindings.ts`：由 `pnpm bindings:generate` 重新生成（W1-02 cargo metadata 同类先例；生成步骤，非验收证据）。

## 四、改动文件清单与白名单核对

白名单：`crates/infra-security/` CredentialStore 端口、keyring 适配器入口、内存测试适配器；`apps/desktop/src-tauri/` app_health_get 命令与健康检查服务；本反馈文件。**实际改动全部在白名单内：是。**

- 新增：`crates/infra-security/src/{port,error,memory,keyring}.rs`
- 修改：`crates/infra-security/src/lib.rs`（模块声明与再导出）
- 新增：`apps/desktop/src-tauri/src/health.rs`
- 修改：`apps/desktop/src-tauri/src/{commands/system.rs,commands/mod.rs,state.rs,lib.rs}`
- 生成：`apps/desktop/src/ipc/bindings.ts`（bindings:generate 产物）
- 新增：本反馈 `team/W1-平台底座工程师/feedback/W1-06-trial-glm53-flash.md`

未改动：docs/01–22 与 BASELINE-SHA256（复核全 OK）、迁移文件、其他 crate（domain/application/shared/infra-sqlite/infra-ai/infra-storage/worker/mcp-server）、CI 门禁与脚本、`Cargo.toml`/`Cargo.lock`、`package.json`/`pnpm-lock.yaml`、仓库设置。未新增任何依赖；Node 26.15.1 基线不变；错误码全集（35 码冻结契约）未增删，`CredentialError` 为适配器内部错误类型，映射到冻结 `AppError` 码的动作留待组合根装配凭据命令的后续卡。

## 五、测试与脱敏证据（本地 cargo test 输出；验收以 GitHub Actions 为准）

- infra-security 12 用例全过：set/get 往返返回原密钥、覆盖写更新 updated_at、delete 后 get/delete 报 NotFound、status 初始 NotConfigured、**不可用分支四操作全部返回 `CREDENTIAL_STORE_UNAVAILABLE` 明确错误**（不伪造成功）、无效引用（空值/控制字符）被拒、错误 Display/Debug 与 SecretValue Debug/Display 不含明文密钥（测试密钥为伪造 sk- 样式字符串）、引用 Display 为掩码、**日志脱敏检索断言**（raw 日志行经 `shared::redact::redact_str` 后明文被掩码；本适配器自身日志口径仅含归一化错误与掩码引用）、keyring 占位入口 try_new 返回明确 Unavailable。
- src-tauri 5 用例全过（含 2 个新增健康用例）：迁移后库 snapshot 返回 5 项、顺序 db/nas/background_jobs/mcp/ai_provider、db=Healthy 且 detail 含 migration head、其余 4 项=Disabled 附「未接入」原因、无延迟值；未迁移空库 db=Unreachable（不伪造成功）；既有账号装配/未装配用例不受影响。
- 本地工具性检查（不作验收证据）：`cargo fmt`、`cargo clippy --workspace --all-targets -- -D warnings` 通过；`pnpm typecheck` 通过。
- CI：见 PR 正文「验收/测试证据」行回填 run 号与两 job 结论。

## 六、偏离申报与遗留跟踪项

1. **keyring 真实适配器未实现**（依赖未获批，裁决见第二节）：本卡交付端口 + 内存 mock + keyring 占位入口（明确 Unavailable）。遗留：W0 批准 `keyring` 依赖后，在 `crates/infra-security/src/keyring.rs` 内替换 `try_new` 为真实后端（Windows 凭据管理器），端口契约与测试口径不变。
2. **端口归属偏离 M0-N-08**：端口 trait 按本卡白名单放在 infra-security 而非 domain。理由：卡面白名单硬约束；CredentialStore 属适配器层端口（docs/06 §13.1 AdapterError 语境）；domain 边界脚本禁止 keyring 出现在 domain。提请 W10/W0 复核口径。
3. **凭据命令未开**：本卡无凭据 IPC 命令（卡面未列）；CredentialStore 仅落地端口与 CI 可测实现，组合根装配与 ai_credentials_refs 联动归后续凭据卡。
4. **健康 DTO 位于组合根侧**（`src-tauri/src/health.rs`，同 P0 `PongPayload` 先例），未动冻结 `shared` 契约；若 W10 要求迁移到 shared，按意见单走 W14。
5. 本地执行过 cargo check/fmt/clippy/test 与 pnpm bindings:generate/typecheck，均为工具性生成与自查步骤（W1-02 cargo metadata 先例）；验收证据以 GitHub Actions 双绿为准。

## 六A、W10 审核意见整改记录（v1.1，2027-01-01）

W10 审核结论 FAIL（4 项阻塞）。01（PR 正文固定 commit 回填）与 02（CI run/双绿回填）按意见已在 PR 正文落实（固定 commit fc34a62a…、run 53100906257），保留；03、04 整改如下：

- **03（契约分层，W0 裁决不豁免）**：将 CredentialStore trait、CredentialError（端口错误类型）、SecretValue、CredentialReference、CredentialStatus 全部下沉到 `crates/domain/src/port.rs`（M0-N-08、docs/08 §6.1）；domain 不依赖 infra-security，端口错误为 domain 自有类型、Debug/Display 手工实现（无明文、掩码引用），与既有 domain 端口分层口径一致；`crates/infra-security` 改为实现该 trait 的适配器（InMemoryCredentialStore 实现 `domain::port::CredentialStore`，keyring 占位入口同样基于 domain 端口错误），并从 domain 再导出同名类型保持适配器调用面稳定。domain 侧新增 6 个端口契约测试（错误渲染无明文、错误码稳定、引用掩码、SecretValue 脱敏、无效引用拒绝、日志脱敏检索断言）。白名单临时增补仅触及 `crates/domain/src/port.rs`（W10 授权），未改 domain 其他业务逻辑。

- **04（生产代码 expect）**：`crates/infra-security/src/memory.rs` 四个方法不再调用 lock().expect(...)，新增 lock_entries() 助手把锁中毒（持锁线程崩溃）映射为 CredentialError::Backend 明确错误（code=CREDENTIAL_STORE_LOCK_POISONED）；新增测试 poisoned_lock_maps_to_backend_error_instead_of_panic：持锁 panic 使互斥量中毒后，set/get/delete/status 四操作全部返回该 Backend 错误、不 panic、不伪造成功。生产代码（impl 块、keyring 入口、health 服务）已无 expect/panic；测试代码内 expect 不受此约束。
- **整改后自查与 CI**：cargo fmt、cargo clippy --workspace --all-targets -- -D warnings 通过；cargo test --workspace 全过（domain 15 例、infra-security 7 例、src-tauri 25 例、W2-02 全部用例）；CI 双绿 run 编号随本次 push 回填至 PR 正文固定 commit 行。
## 七、完成后三问

1. **下一步做什么**：本卡交付已提交，等候 W10 后端审核本 PR；本窗口无进行中的下一张卡。
2. **下一步的提示词给谁**：→ W10 后端审核工程师（经用户转发）。短提示词：先重读 W10 的 prompt.md/guide.md，再读放行令 `2027-01-01-裁决-M0验收结论与M1放行令.md`、任务卡 `W1-06.md` 与 PR 固定 commit，核对 `docs/BASELINE-SHA256.txt` 后按卡验收：app_health_get 五项口径（仅 db 真实探测、其余 disabled 附原因）、CredentialStore 四操作与不可用分支、凭据/日志脱敏断言、白名单核对；注意反馈第二节 keyring 依赖裁决与第六节偏离申报。
3. **用户是否需要等待**：需要等待（等 W10 审核回执；PASS 后 W13 合并；本窗口不轮询，结果由主控唤醒告知）。

## 八、已读确认清单

- `team/W1-平台底座工程师/prompt.md`（全文）、`guide.md`（全文）、`tasks/README.md`、`tasks/W1-06.md`（全文）
- `docs/角色架构与业务流程.md`（§五硬规则、§七分支/PR/环境硬规则）
- `docs/02-产品需求文档-PRD-V1.1.md`：AI-008、SYS-003
- `docs/16-安全规范-V1.1.md`：第四章、第十一章
- `docs/06-系统总体技术架构设计-ARCHITECTURE-V1.1.md`：第 13–14 章、第 17 章
- `docs/17-前后端通信规范-V1.1.md`：§5.1 app_health_get
- `README.md`、`docs/BASELINE-SHA256.txt`（基线全 OK）
- W0 裁决：M0 阶段放行令、M0 验收结论与 M1 放行令、子智能体按需唤醒调度
- W1-02/W1-03/W1-05 反馈（依赖预配、端口归属、装配先例）

## 九、试用署名

试用模型：GLM 5.3 Flash（WorkBuddy）
