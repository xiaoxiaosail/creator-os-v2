# PostgreSQL 类型映射与兼容性检查清单

| 项 | 内容 |
|-|-|
| 文档性质 | 新增交付物（非冻结规范）：落实 docs/04 V1.2.20 第 7 项「PostgreSQL 类型映射与兼容性检查清单」 |
| 任务卡 | W1-07 迁移校验脚本与 PostgreSQL 映射文档（M1） |
| 依据原文 | docs/04 §3.1–§3.8、V1.2.14–V1.2.20；docs/22 §4.1、附录 D |
| 适用阶段 | P0/P1 仍为 SQLite（V1.2.19：PG 适配器与真实迁移演练属 P2）；本清单在切换前维护，切换时逐项核对 |
| 基线仓库 | crates/infra-sqlite/migrations 0001–0008、0100、0200–0205（15 个迁移，与 main 一致） |

> 本文档不修改任何冻结规范原文；如与 docs/04 正文冲突，以 docs/04 为准并走 W0 文档变更单。

## 1. 迁移架构前提（docs/04 §3.1–§3.3）

- 业务服务层只调用 Repository 接口，不直接依赖数据库专属 SQL；SQLite 与 PostgreSQL 分别实现同一业务接口，返回相同业务结果（§3.1/§3.2）。
- 允许两库 SQL 不同，但禁止业务层依赖 SQLite 专属函数、rowid、隐式自增主键、不可移植隐式转换与特定 JSON 查询语法（§3.6）。
- 通过配置选择数据库（`[database] driver`），不在业务代码写死数据库类型；PG 密码走 `password_ref` 安全凭据引用，`ssl_mode = "require"`；切换由管理员发起、切换前自动备份、失败不影响原库、启动时校验配置（§3.3）。

## 2. 类型映射总表（以当前 15 个迁移的真实用法为准）

| SQLite 用法（当前迁移） | 出现位置示例 | PostgreSQL 映射 | 转换与校验规则 |
|-|-|-|-|
| `TEXT PRIMARY KEY`（UUID，业务层生成） | 全部表 `id` | `UUID PRIMARY KEY` | 导入前校验为合法 UUID；UUID 原值不变（§3.5） |
| `TEXT NOT NULL`（代码/名称/状态/枚举值） | `platform_code`、`log_level`、`task_status` 等 | `TEXT`（定长码值可用 `VARCHAR(n)`，长度按数据字典定） | 枚举取值沿用现有 CHECK 约束，PG 侧同样保留 CHECK 或改 PG ENUM（见 §4） |
| `INTEGER`（金额最小单位 `*_minor`） | `estimated_cost_minor`、`actual_cost_minor`（0203） | `BIGINT` | SQLite INTEGER 为 64 位有符号，PG INTEGER 仅 32 位，金额列必须升 BIGINT，禁止截断（§3.4） |
| `INTEGER`（计数/字节/次数/版本） | `backup_size`、`attempt_count`、`revision`、`run_number` | `BIGINT`（计数/字节类）或 `INTEGER`（小范围计数，如 `progress` 0–100） | 逐列按取值范围定；`>= 0` 类 CHECK 一并迁移 |
| `INTEGER`（迁移管理序号） | `database_migrations.migration_version`、`schema_version` | `INTEGER` | 迁移编号是迁移管理内部序号（UNIQUE、严格递增），不是业务主键，不改自增序列 |
| `TEXT`（ISO-8601 UTC 时间戳） | `created_at`、`applied_at`、`started_at` 等 | `TIMESTAMPTZ` | 见 §5 时间专节 |
| `TEXT`（纯日期） | `account_metrics.metric_date`（0100）、`ai_approvals.approval_date`（0203） | `DATE` | 导入前校验 `YYYY-MM-DD` 格式 |
| `TEXT`（合法 JSON 文本，`*_json` 列） | `setting_value_json`、`payload_json`、`definition_json`、`input_schema_json` 等 | `JSONB` | 见 §6 JSON 专节 |
| `TEXT`（布尔语义，当前迁移未使用） | —（现状无布尔列） | `BOOLEAN` | 见 §7 布尔专节 |
| `TEXT`（外键引用 UUID） | `platform_id`、`ai_task_run_id`、`backup_record_id` 等 | `UUID` + `REFERENCES ... ON DELETE RESTRICT` | 外键与删除策略逐条迁移，先按拓扑顺序建表再补循环引用约束 |
| `CHECK` / `UNIQUE` / 索引 | 全部表 | 同语义 `CHECK` / `UNIQUE` / `CREATE INDEX` | PG 文本比较默认大小写敏感、补空格比较行为与 SQLite 不同，唯一键含文本列时需抽样验证 |
| `DEFAULT CURRENT_TIMESTAMP` | 各 `created_at` | `DEFAULT now()`（`TIMESTAMPTZ` 列） | 两库默认值均为写入时刻 UTC；导入时显式携带原值，不重新生成 |

## 3. 自增与 UUID（docs/04 §3.5）

- 所有主要业务对象主键为 UUID，由业务层统一生成；不依赖数据库自增 ID，不使用 SQLite rowid 作为业务标识；API 使用稳定 UUID；版本记录使用独立 UUID。
- 迁移数据库时 UUID 原值不变；导入脚本禁止对主键/外键重新编号。
- 当前迁移中不存在 `AUTOINCREMENT`/`SERIAL`；PG 侧禁止引入 `SERIAL`/`BIGSERIAL` 生成业务主键。唯一的全局递增序号是 `migration_version`（迁移管理用），在 PG 中保留 `INTEGER UNIQUE` 语义，由迁移工具维护，不作为业务标识。

## 4. 布尔（现状与规范）

- 当前 15 个迁移中没有布尔列：状态一律用 `TEXT + CHECK`（如 `execution_status IN ('success','failed')`、`active_status IN ('active','inactive')`）。
- 保持该口径：两库状态列统一 `TEXT + CHECK`，避免 SQLite（0/1 整数）与 PG（true/false）布尔字面量转换引入歧义。
- 若未来新增布尔语义字段：SQLite 侧用 `INTEGER CHECK (x IN (0,1))`，PG 侧映射 `BOOLEAN`；转换规则固定 0→FALSE、1→TRUE、NULL→NULL；禁止以字符串形式存储布尔；NULL（未知）语义必须显式写入数据字典。

## 5. 时间（docs/04 §3.4 精度要求、V1.2.14）

- 当前所有时间为 `TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP`，存储 ISO-8601 UTC 字符串。
- PG 侧统一映射 `TIMESTAMPTZ`（带时区，库内统一 UTC），不接受无时区本地时间；导入前逐列校验可解析且为合法 UTC 时间。
- 纯日期列（`metric_date`、`approval_date`）映射 `DATE`，不混入时间戳列。
- 迁移后时间比较由字符串比较变为类型比较，涉及 `created_at` 等列的索引查询需在 PG 上回归验证执行计划；`retention_until` 等保留期限字段语义不变（V1.2.18）。

## 6. JSON（docs/04 §3.7）

- 当前 JSON 列统一为 `TEXT` 存合法 JSON（`setting_value_json`、`payload_json`、`configuration_json`、`definition_json`、`input/output_schema_json`、`*_snapshot_json` 等）；PG 侧统一映射 `JSONB`。
- 导入前逐列校验 JSON 可解析；解析失败即中止迁移，不静默丢弃（关键数据必须可被迁移工具解析和验证）。
- JSON 结构必须带 `schema_version`（现有列如 `system_settings.schema_version`、`account_platform_settings.schema_version` 已按列管理），结构升级有兼容处理。
- 高频筛选字段单独建列、重要关系用关系表，不塞进 JSON；PG 侧如需查询 JSON 内部字段，仅限适配层实现，业务层不写库专属 JSON 语法（§3.6）。
- `NULL` 语义保持：SQLite 中允许 NULL 的 JSON 列，PG 中保持可 NULL，不写空对象或空字符串代替。

## 7. 全文检索（docs/04 §3.8、V1.2.16）

- 第一阶段使用 SQLite FTS5（`connection.rs` 启动时校验 ENABLE_FTS5 编译开关）；业务层只调用统一 Search Service 接口。
- 迁移到 PostgreSQL 时：FTS5 内部索引结构不直接迁移，在目标库用 PG 全文检索能力（`to_tsvector`/`tsquery` + GIN 索引）对源数据**重建索引**；必要时引入专门搜索服务。
- 中文分词、索引更新时机与一致性校验（记录数与抽样命中比对）在 PG 迁移演练中单独验证；切换期间搜索实现可替换，业务调用接口不变。

## 8. 迁移注意事项（docs/04 V1.2.16–V1.2.19）

- 迁移前冻结 schema 版本并生成不可变备份；建立字段映射表（逻辑字段、SQLite 类型、PG 类型、NULL 规则、默认值、转换规则、校验规则）后再动手。
- 迁移顺序按外键依赖拓扑排序；循环引用先建表、后补约束或分阶段导入。
- 所有记录数、关键字段摘要、关系完整性和文件哈希必须校验；校验不过不切换。
- 第一阶段采用停写迁移，不采用双写；连接配置切换前先做只读验收，切换后保留 SQLite 只读副本。
- 回退前必须判断 PG 是否已产生新写入：有新写入时不能直接恢复旧 SQLite，必须制定差异回迁方案。
- 迁移演练至少覆盖：空库、真实数据集、异常中断、重复执行、回退五个场景；演练报告按 V1.2.20 第 12 项模板归档。
- 已执行迁移不可修改（V1.2.17）：任何修正通过新的前向迁移实现；破坏性变更走 expand-and-contract；数据迁移脚本可重复检测执行状态，不重复插入。
- 凭据安全（V1.2.15、M0-N-11）：PG 密码走安全凭据存储与 `password_ref` 引用，密钥不导出到普通备份；恢复后重新验证凭据。
- 实施时点（V1.2.19）：PG 适配器与真实迁移演练属 P2；P0/P1 阶段本清单只维护不演练，切换由 W0 立卡批准后执行。

## 9. 兼容性检查清单（切换前逐项核对，V1.2.20 第 7 项）

| # | 检查项 | 核对方法 | 结论 |
|-|-|-|-|
| 1 | 全部表/列已按 §2 映射且无遗漏 | 对照 docs/04 数据字典与目标库 information_schema | 待切换时核对 |
| 2 | 主键/外键均为 UUID 且原值不变 | 抽样比对源库与目标库主键、外键值 | 待切换时核对 |
| 3 | 金额列已升 `BIGINT` 且无溢出 | 对 `*_minor` 列做 max/min 校验 | 待切换时核对 |
| 4 | 时间列解析为合法 UTC，日期列为 `DATE` | 逐列解析校验 + 计数 | 待切换时核对 |
| 5 | JSON 列可解析且 `schema_version` 齐全 | 逐列 JSON 解析 | 待切换时核对 |
| 6 | 枚举/状态列 CHECK 约束全部生效 | 目标库约束清单比对 | 待切换时核对 |
| 7 | 唯一约束（含组合唯一）在目标库生效 | 约束清单 + 重复数据探测 | 待切换时核对 |
| 8 | 索引清单一致（含唯一索引） | 源/目标索引清单比对 | 待切换时核对 |
| 9 | FTS 索引在目标库重建且抽样命中一致 | 记录数 + 抽样查询比对 | 待切换时核对 |
| 10 | 记录数、关键字段摘要、关系完整性、文件哈希校验通过 | V1.2.16 校验项 | 待切换时核对 |
| 11 | 迁移演练五场景（空库/真实数据/异常中断/重复执行/回退）全部通过 | 演练报告 | 待切换时核对 |
| 12 | 回退方案与 SQLite 只读副本就绪 | 演练回退场景证据 | 待切换时核对 |

## 10. 当前实现盘点（2027-01-01，main a5115cb）

- 迁移文件 15 个：0001–0008（W1 系统域）、0100（W2 账号域）、0200–0205（W3 AI/MCP/工作流域）；号段 W1 0001–0099、W2 0100–0199、W3 0200–0299（docs/22 附录 D；0300–0399 预留给 W6，当前迁移运行器与校验脚本暂只放行 W1/W2/W3 号段）。
- 已知待补（属后续卡，不在 W1-07 范围）：`users/roles/permissions` RBAC 表（P1）；FTS5 虚表尚未建立（搜索实现属后续卡）；PG 适配器与演练（P2）。
- 迁移不可变校验：`scripts/check_migrations.sh --base origin/main`（本卡新增）+ 运行时 `database_migrations.checksum` 校验（W1-02）双层拦截。
