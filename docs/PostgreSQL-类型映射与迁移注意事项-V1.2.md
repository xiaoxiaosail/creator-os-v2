# PostgreSQL 类型映射与迁移注意事项（V1.2）

> 新增配套文档（非冻结规范）：落实 `docs/04-数据库设计规范-DATABASE-V1.2.md` V1.2.14–V1.2.19 与 V1.2.20 第 7 项「PostgreSQL 类型映射与兼容性检查清单」，以及 `docs/22-开发实施计划-V1.6.md` §4.1、附录 D。
> 原文冻结条款以 `docs/04` 为准；本文档只提供工程映射与检查口径，不替代或修改冻结规范。当前默认引擎仍为 SQLite（WAL / foreign_keys / busy_timeout），PostgreSQL 适配器属 P2（V1.2.19），本阶段仅交付映射与迁移准备文档。

## 1. 适用范围与原则（docs/04 §3.1–3.7、V1.2.16）

- 分层：业务服务只调用 Repository 接口，SQL 方言差异由数据库适配层吸收；禁止业务层依赖 SQLite 专属函数、`rowid`、隐式自增主键、专属触发器或不可移植隐式类型转换（§3.6）。
- 主键：主要业务对象由业务层统一生成 UUID，不依赖数据库自增 ID，不使用 SQLite `rowid` 作业务标识，迁移时保持原 UUID 不变（§3.5）。
- 金额与精度：金额统一最小货币单位整数；比例、评分权重、模型参数必须显式定义精度与舍入规则，不依赖数据库默认浮点行为（§3.4）。
- 迁移：停写迁移、先冻结 schema 版本并生成不可变备份；按外键依赖拓扑排序；记录数、关键字段摘要、关系完整性与文件哈希校验；切换前只读验收；切换后保留 SQLite 只读副本（V1.2.16）。

## 2. 类型映射表（逻辑字段 → SQLite 实际 → PostgreSQL 目标）

当前 `crates/infra-sqlite/migrations/` 已合并 15 个迁移（0001–0008、0100、0200–0205），实际只使用 `TEXT`、`INTEGER` 与 1 处 `JSON` 声明，无 `BLOB`/`REAL`/FTS5 虚拟表。下表按**语义**给出映射，而不是按 SQLite 动态类型盲转；每个字段必须在数据字典中标注逻辑类型（V1.2.16）。

| 逻辑类型 | 当前 SQLite 物理类型 | PostgreSQL 目标类型 | NULL / 默认值 | 转换与校验规则 |
|-|-|-|-|-|
| UUID 主键/外键 | `TEXT`（36 字符小写连字符格式） | `UUID`（或 `TEXT` 保留原字面值） | `NOT NULL`（外键可 NULL 时按表定） | 校验 `^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$`；迁移前后逐行比对 UUID 字符串，不改值、不重新生成；外键拓扑导入。 |
| 短/长文本、枚举码、路径、状态 | `TEXT`（含 `CHECK (status IN (...))`） | `TEXT` / `VARCHAR(n)`（有明确上限时）或 `CREATE TYPE ... AS ENUM` | 按表 NOT NULL / 可空；默认值逐字对齐 | 枚举建议先以 `TEXT` + `CHECK` 落地，PG 侧保持相同取值集合；`CHECK (length(col) > 0)` 转 `CHECK (char_length(col) > 0)`。 |
| 计数、版本号、乐观锁 `revision`、耗时 ms | `INTEGER`（含 `CHECK (revision >= 1)`、`CHECK (duration >= 0)`） | `INTEGER` / `BIGINT`（计数与毫秒耗时的潜在溢出用 `BIGINT`） | 按表定义 | 逐列核对值域；`INTEGER` 在 SQLite/PG 均为 32 位有符号，`BIGINT` 用于可能超过 2^31 的序号、字节数与耗时。 |
| 金额（最小货币单位分） | `INTEGER`（约定口径） | `BIGINT` | `NOT NULL DEFAULT 0`（按表定义） | 禁止转浮点；保留整数分，展示层换算。 |
| 比例 / 评分权重 / 模型参数 | `REAL`（如后续引入） | `NUMERIC(p,s)`（显式精度与舍入）或 `DOUBLE PRECISION`（仅在明确接受浮点误差时） | 按字段定义 | 必须在数据字典写明 `p,s` 与舍入模式；禁止依赖 SQLite 隐式 REAL 精度；迁移前后按容差校验，不得静默改值。 |
| 布尔 | 以 `INTEGER CHECK (col IN (0,1))` 表达（当前迁移未使用独立 BOOLEAN 列） | `BOOLEAN` | `NOT NULL DEFAULT FALSE` | `0 → FALSE`、`1 → TRUE`；导入前校验无 0/1 以外取值；查询层统一布尔参数，不写 `= 1`。 |
| 时间（UTC ISO-8601 文本） | `TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP`（`created_at`/`updated_at`/`applied_at`/`deleted_at` 等） | `TIMESTAMPTZ`（推荐）或 `TEXT`（保持 ISO-8601 字符串） | 按表定义；`deleted_at` 可空 | 明确解析为 UTC；转换前校验所有值可解析为 ISO-8601（`YYYY-MM-DDTHH:MM:SS(.fff)?Z`）；`CURRENT_TIMESTAMP` 在 SQLite 为 UTC 文本，PG 需显式 `now() AT TIME ZONE 'UTC'` 或 `timestamp with time zone`；排序与比较语义逐列回归。 |
| 日期键（如 `metric_date`） | `TEXT`（`YYYY-MM-DD`） | `DATE` | 按表定义 | 严格校验日期格式，空值保持 NULL 不填 0。 |
| JSON 文档/参数/原始响应 | `TEXT` 或 `JSON`（AI、模型参数、扩展属性） | `JSONB`（需索引/查询）或 `JSON`（仅原样保存） | 按表定义 | 逐行 `json_valid` 校验；PG 侧校验键名/结构一致；不把高频筛选字段留在 JSON 中（§3.7）；查询语法由适配层封装。 |
| 二进制/BLOB | `BLOB`（如后续引入缩略图/小文件） | `BYTEA` | 按表定义 | 校验字节长度与 SHA-256；大文件只存相对路径与哈希，不进数据库。 |
| 全文检索索引 | SQLite FTS5 虚拟表（当前迁移尚未建立，P2 实施） | `tsvector` 列 + GIN 索引（或 PG 全文检索） | 不适用 | **不迁移 FTS5 内部索引结构**；按 V1.2.16 在目标库依据源表数据重建索引并校验检索结果一致性。 |

## 3. 自增与 UUID（docs/04 §3.5、V1.2.17）

- 当前所有表主键为 `id TEXT PRIMARY KEY NOT NULL`，业务层用 UUID v4 生成；`database_migrations.migration_version` 是迁移编号（INTEGER UNIQUE），不是业务主键。
- 严禁 `AUTOINCREMENT`、`rowid` 作为业务标识；PG 侧不引入 `SERIAL`/`GENERATED ALWAYS AS IDENTITY` 替代业务主键。
- 导入顺序按外键依赖拓扑排序；`ON DELETE RESTRICT` 必须在 PG 保持同等约束；循环引用采用先建表、后补外键约束。

## 4. 布尔与时间（docs/04 §3.6、V1.2.14）

- 布尔统一契约：物理层 `0/1` 与 PG `BOOLEAN` 双向转换由适配层完成；不依赖 SQLite 对 `TRUE`/`FALSE` 的亲和转换。
- 时间统一 UTC：SQLite 运行时 `CURRENT_TIMESTAMP` 生成 `YYYY-MM-DD HH:MM:SS` 文本，PG 侧转换时统一按 UTC 解释并统一输出格式（含毫秒与 `Z`）；对 `updated_at` 等客户端写入字段执行格式校验，禁止本地时区混入。
- 删除标记 `deleted_at` 保持 NULL 语义，缺失值显示 `—` 不显示 0（软删除口径 V1.2.18）。

## 5. JSON（docs/04 §3.7）

- 适用场景：AI 输入输出、模型参数、外部平台原始响应、可扩展属性、实验配置、动态任务参数；高频筛选字段独立建列，重要关系用关系表。
- 迁移前逐行验证 JSON 合法性；PG 侧按查询需求选 `JSONB`（需按键筛选/索引）或 `JSON`（原样保留）；禁止在业务层写 SQLite 专属 `json_extract`/`json_each` 语法。

## 6. FTS 与检索（docs/04 V1.2.12、V1.2.16）

- SQLite FTS5 索引在目标库重建，不直接迁移内部表结构；重建后对同一组查询词比对命中集合与排序。
- 向量检索与独立搜索服务属 P2，不在本阶段实现。

## 7. 迁移注意事项与检查清单（V1.2.16–V1.2.19）

1. **不可变**：已执行迁移不可修改；任何修正通过新的前向迁移实现（V1.2.17）。CI 的 `scripts/check_migrations.sh` 校验号段与递增，`scripts/check_migration_immutability.sh` 对比基准提交的 SHA-256，改动或删除已合并迁移即失败。
2. **号段**：W1 0001–0099、W2 0100–0199、W3 0200–0299、W6 0300–0399（docs/22 附录 D）；新增迁移只在主责窗口号段内递增，不跨号段借用。
3. **演练**：至少覆盖空库、真实数据集、异常中断、重复执行与回退；校验记录数、关键字段摘要、关系完整性与文件哈希；失败检测明确，不伪装可逆 DDL（V1.2.17）。
4. **停写与回退**：第一阶段停写迁移，不双写；切换前只读验收，切换后保留 SQLite 只读副本；回退前确认 PG 是否有新写入，有新写入必须制定差异回迁方案（V1.2.16）。
5. **备份与凭据**：迁移前强制备份并生成 manifest 与哈希；AI 凭据安全存储不导出明文，恢复后重新验证（V1.2.15）。
6. **配置与切换**：数据库驱动由配置选择，不在业务代码写死；密码通过凭据引用，不落库/日志；切换由管理员发起，切换前自动备份（docs/04 §3.3）。
7. **优先级边界**：PostgreSQL 适配器及真实迁移演练属 P2；本阶段只冻结逻辑模型与映射口径（V1.2.19）。

## 8. 与 V1.2.14–V1.2.19 条款对照

| 条款 | 本映射文档对应章节 |
|-|-|
| V1.2.14 SQLite 运行参数与并发策略 | §4（UTC 时间与 UTC 文本）、§7.1（迁移不可变与 CI 校验） |
| V1.2.15 备份、恢复与文件资产一致性 | §7.5（备份、凭据与 manifest） |
| V1.2.16 SQLite → PostgreSQL 迁移细则 | §2、§3、§4、§5、§6、§7.1–7.4 |
| V1.2.17 数据库版本升级规范 | §3、§7.1、§7.3 |
| V1.2.18 数据保留与清理 | §4（软删除 NULL 语义） |
| V1.2.19 P0/P1/P2 实施优先级 | §1、§7.7 |
