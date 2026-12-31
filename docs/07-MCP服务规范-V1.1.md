# Creator OS MCP 服务规范 MCP_SPEC V1.1

**文档版本：** V1.1  
**对应产品：** Creator OS  
**关联文档：** PRD V1.1、ARCHITECTURE V1.1、DATABASE V1.2、UI/UX 规范 V1.0、交互逻辑规范 V1.0  
**文档定位：** 通道 A 外部 AI 客户端通过 MCP 接入 Creator OS 时的工具、资源、提示模板、权限与审计契约  
**文档状态：** V1.1 初稿

---

# 第一章：文档目标与范围

## 1.1 编写目的

本文档定义 Creator OS MCP Server 的对外契约：提供哪些工具（Tools）、资源（Resources）和提示模板（Prompts），每个工具接受什么输入、返回什么输出、需要什么权限、产生哪些业务记录，以及外部 AI 客户端如何连接与调用。本文档是 PRD V1.1 第 14 章的细化，也是后续 MCP 工具开发与联调验收的直接依据。

## 1.2 适用范围

- 适用于通道 A：外部 AI 客户端（豆包、WorkBuddy 及其他支持 MCP 的客户端）通过 MCP 协议接入 Creator OS。
- 不定义通道 B（直接 API 调用）的服务商接入、模型路由与用量规范，见 AI_PROVIDER_SPEC。
- 不重复定义审批状态机与审计表结构，分别见 AI_APPROVAL_SPEC 与 DATABASE V1.2；本文引用并遵守。
- 不定义 Skills 的完整内容规范，见 SKILLS_SPEC；本文只规定 MCP 如何暴露已启用的 Skill。

## 1.3 设计原则

- **接口适配，不是业务核心：** MCP 工具只做参数校验、权限检查与调用 application 服务；不直连数据库，不直接读写文件。
- **最小暴露：** 只暴露任务需要的业务数据和工具；只读资源不返回密钥、凭据引用、绝对路径与内部配置。
- **调用可追溯：** 写工具进入 ai_tasks / ai_task_runs / ai_tool_calls / audit_logs 链路；只读工具进入 audit_logs。
- **契约先行，版本可查：** 工具定义包含 input_schema、output_schema、permission、version；工具 schema 快照写入 mcp_tools。
- **不假设客户端能力：** 不同客户端的 MCP 能力逐一实测；无法获取的模型、Token、成本保持 NULL / unknown，不推测。
- **写操作不绕过审核：** 任何写回业务数据的操作必须经 application 服务、格式规则校验和必要的人工审核或审批。

## 1.4 术语

| 术语 | 含义 |
|-|-|
| MCP Client | 外部 AI 客户端中发起 MCP 连接与会话的一方（豆包、WorkBuddy 等） |
| MCP Server | Creator OS 提供的 MCP 服务端，暴露 Tools、Resources、Prompts |
| Tool | 可被外部客户端调用的业务动作；只经 application 服务执行 |
| Resource | 只读上下文资源，通过 URI 访问，例如项目背景、历史脚本、评分规则 |
| Prompt | 标准任务模板，外部客户端可直接取用并填入上下文 |
| Skill | 版本化的 AI 工作规范与任务模板内容，与 Prompt / Resource 关联 |
| Sidecar | 随桌面应用分发的独立可执行文件，用于桥接 MCP STDIO 与运行中的 Creator OS 核心服务 |
| ai_task | AI 任务主记录；外部 MCP 通道任务的 connection_type = external_mcp |
| ai_task_run | 一次任务执行或重试；每次重试创建新的 run，不覆盖旧 run |
| approval_id | 执行前操作审批（ai_approvals）的标识；高风险工具调用时校验 |

---

# 第二章：接入架构与传输

## 2.1 角色与责任边界

| 角色 | 负责 | 不负责 |
|-|-|-|
| 外部 AI 客户端 | 自身账号、模型选择、对话上下文、任务规划与执行过程 | 不能绕过 Creator OS 的业务校验、审批与审计 |
| Creator OS MCP Server | 协议处理、参数校验、工具权限与限流、调用 application 服务、记录调用 | 不包含业务规则，不访问数据库，不直接读写文件 |
| Creator OS 应用服务 | 业务规则、事务、版本、审批、审计、返回结果 | 不感知具体客户端协议细节 |

MCP 调用链路：外部客户端 → MCP Server（tools/call 或 resources/read）→ 参数与权限校验 → application 服务 → 领域规则 / Repository / UnitOfWork → 返回 DTO → MCP 响应。

## 2.2 传输方式

- **STDIO：** Creator OS 安装包附带 creator-os-mcp sidecar 可执行文件（Tauri externalBin）。外部客户端拉起 sidecar，sidecar 读取运行中核心服务的本地端点描述，把 stdio 上的 JSON-RPC 帧转发到核心服务。sidecar 不访问数据库、不含业务逻辑。
- **Streamable HTTP：** 由 Rust Core 内按需启动的 MCP HTTP 端点提供。默认只绑定 127.0.0.1，默认关闭；用户在系统管理 / MCP 设置中开启后才可用。
- **局域网 HTTP：** 仅当用户显式开启时绑定局域网地址；必须同时启用认证令牌与来源白名单，并记录连接与调用审计。
- **协议版本：** 在 initialize 阶段协商 MCP 协议版本；服务端声明 tools、resources、prompts 能力；不支持的能力不虚报。
- **实测要求：** 哪种传输方式可被目标客户端使用，以实际客户端版本测试结果为准（PRD T03）；设置界面不展示未经验证的兼容性承诺。

## 2.3 连接与会话

- 客户端首次连接时登记或更新 ai_clients：client_code（唯一）、client_name、client_type、connection_type（mcp_stdio、mcp_http、manual、other）、endpoint、connection_status、capabilities_json（含 schema_version）、last_connected_at。
- 客户端自报的能力只做记录，不做信任依据；服务端能力以自身注册表为准；无法验证的字段保持 unknown。
- 连接断开时更新 connection_status 与 last_connected_at；不删除历史调用与任务记录。
- 每个请求携带 MCP 协议 request_id；服务端在日志与审计中生成 correlation_id，用于串联同一次调用的 tool call、业务写操作与审计记录。

## 2.4 运行时与本地桥接

- 核心服务启动后生成运行时描述文件（应用数据目录 runtime/mcp_bridge.json），包含 pid、监听端口、随机令牌、协议版本、启动时间；文件权限限制为当前用户可读写。
- sidecar 启动时读取该描述文件并建立回环连接；令牌每次应用启动重新生成，应用退出后文件失效。
- 核心服务不可达时，sidecar 返回明确错误（CORE_UNAVAILABLE），提示用户先启动 Creator OS；不自行启动应用，不尝试直连数据库。
- 令牌错误返回 INVALID_TOKEN；协议版本不兼容返回 PROTOCOL_VERSION_MISMATCH；两类错误都记录 system_logs。

## 2.5 兼容性与能力声明

- Creator OS 不假设所有客户端支持相同的 MCP 能力（Tools / Resources / Prompts / 采样 / 根目录等），按客户端实际能力提供可用入口。
- 客户端兼容矩阵记录在 ai_clients.capabilities_json 与 connection_status；未验证的能力标记 unknown。
- 豆包、WorkBuddy 等客户端的具体接入方式在实测后登记；未通过实测的组合不写入“已支持”清单。

---

# 第三章：通用约定

## 3.1 命名规范

- 工具名：全小写 snake_case，格式为“域_动词”，全局唯一，如 project_query、script_save、ai_task_claim。
- 资源 URI：`creator://<资源类型>/<标识>`，只读；URI 模板在资源清单中声明。
- Prompt 名：全小写 snake_case 场景名，如 topic_research、copywriting、video_review。
- 错误码：全大写 snake_case，与 application 错误码一致，如 VALIDATION_FAILED、APPROVAL_REQUIRED。

## 3.2 数据格式

- 请求与响应均为 JSON（UTF-8）；时间使用 ISO-8601 UTC，如 2026-01-01T08:00:00Z；ID 使用 UUID 字符串。
- 金额以最小货币单位整数表示，并带 currency_code；利率、比例使用确定精度数值。
- 分页参数：page（默认 1）、page_size（默认 20，最大 100）；返回 total、page、page_size。
- 布尔字段使用 true / false；可选字段缺席、null 与空数组语义不同：null 表示未知或未提供，空数组表示明确无数据。

## 3.3 通用输入字段

| 字段 | 类型 | 适用 | 说明 |
|-|-|-|-|
| idempotency_key | string（≤128） | 全部 write 工具 | 幂等键；同一键同一请求返回同一结果；请求体不同返回 CONFLICT |
| ai_task_id / run_id | UUID string | 全部 write 工具（可选） | 在 AI 任务上下文中调用时传入；服务端校验 run 属于当前客户端与任务，并将写入结果关联到该 run；不传则按普通写入记录 |
| project_id | UUID string | 按工具定义 | 业务上下文；必须存在于 content_projects，且未删除 |
| page / page_size | int | 查询类工具 | page 从 1 开始；page_size 最大 100 |
| approval_id | UUID string | high_risk 工具 | 执行前审批标识；本版 17 个工具均非 high_risk，字段为未来工具预留 |

## 3.4 输出封装与错误模型

成功响应统一封装在结构化 JSON 中（MCP structuredContent 与文本内容保持一致）：

```json
{
  "schema_version": "1.1",
  "ok": true,
  "data": { ... },
  "meta": { "request_id": "...", "correlation_id": "..." }
}
```

失败时 MCP 结果标记 isError = true，结构化内容为：

```json
{
  "schema_version": "1.1",
  "ok": false,
  "error": {
    "code": "VALIDATION_FAILED",
    "message": "可读的中文说明",
    "details": { ... },
    "trace_id": "..."
  }
}
```

## 3.5 通用错误码

| 错误码 | 含义 | 客户端处理建议 |
|-|-|-|
| VALIDATION_FAILED | 参数缺失、类型错误或超出范围 | 修正参数后重试，不自动重试 |
| NOT_FOUND | 对象不存在、已删除或对当前客户端不可见 | 提示用户，不要猜测 ID |
| CONFLICT | 幂等键冲突、唯一约束冲突或重复领取 | 读取现状后再决定 |
| VERSION_CONFLICT | 保存所基于的版本已不是当前版本 | 获取最新版本并提示用户确认 |
| PERMISSION_DENIED | 当前密钥或工具未获授权，或工具已停用 | 提示用户在设置中开启对应工具 |
| TOOL_DISABLED | 该工具在 Creator OS 设置中被停用 | 提示用户启用工具 |
| APPROVAL_REQUIRED | 该操作需执行前人工审批，返回 approval_id | 引导用户到 Creator OS 完成审批后重试 |
| PRECONDITION_FAILED | 业务前置条件不满足（如目标状态不允许） | 读取对象状态后再处理 |
| RATE_LIMITED | 超过客户端或工具调用频率上限 | 按 retry_after_ms 等待后重试 |
| PAYLOAD_TOO_LARGE | 输入内容超过大小上限 | 拆分为更小的内容或压缩后重试 |
| DATA_INSUFFICIENT | 进入下一阶段所需的数据不足 | 提示用户补充数据，不生成虚假结果 |
| STORAGE_OFFLINE | 文件存储根离线，无法完成文件操作 | 提示用户检查 NAS 后重试 |
| INTERNAL_ERROR | 未预期的服务端错误 | 提示查看 Creator OS 系统日志与 trace_id |

## 3.6 权限级别

| 级别 | 含义 | 允许的能力 | 记录要求 |
|-|-|-|-|
| read | 只读查询 | 查询项目、选题、素材、研究报告、AI 任务等 | 写 audit_logs（action=`mcp.tool.<name>`） |
| write | 业务写入或创建任务 | 创建项目、选题、研究任务、保存脚本、创建分镜、执行评分 / 预测、录入发布数据、提交 AI 任务结果等 | 写 ai_tasks、ai_task_runs / steps、ai_tool_calls、audit_logs；必要时 ai_task_artifacts |
| high_risk | 高风险写入 | 覆盖现有文案、修改已发布内容的历史记录、变更或覆盖已确认的分镜关键数据、修改评分模型权重、修改预测模型参数、删除重要资料、执行发布相关操作、批量写入等（本版 17 个工具按当前语义均不触发 high_risk；若业务设置将某工具动作纳入高风险，则按 high_risk 处理） | 必须执行前审批（ai_approvals），通过后才可执行，并写审计 |

工具权限由服务端注册表定义，客户端不能自报或修改。工具可在设置中逐项启用 / 停用（mcp_tools.tool_status）；调用需同时经过连接认证、工具启用状态、权限校验与对象级校验。

## 3.7 幂等与并发

- 所有 write 工具必须支持 idempotency_key；同一作用域（tool_name + 客户端）内，相同键且 request_hash 相同返回首次结果；不同请求体返回 CONFLICT。
- 幂等记录存 idempotency_keys 表（UNIQUE(scope, idempotency_key)），过期时间按系统设置；过期前重复调用不重复写入。
- 写操作基于版本号或 updated_at 做并发校验；保存类工具遇到版本冲突返回 VERSION_CONFLICT，不静默覆盖。
- 任务类写操作（ai_task_claim 等）采用乐观更新：状态不满足或已被其他客户端领取时返回 CONFLICT。

## 3.8 工具版本管理

- 每个工具带 version（如 1.0.0）；新增可选字段属于向后兼容变更，可保留主版本；字段重命名、删除、类型变化属于破坏性变更，必须升主版本并保留旧版本过渡期。
- mcp_tools 保存发现时的工具定义快照（input_schema_json、output_schema_json、version、discovered_at）；定义变化新增记录，不覆盖历史快照。
- 工具描述与说明面向模型生成，必须写清边界、前置条件、输出格式与失败处理，不包含隐藏指令。

## 3.9 限流、超时与大小限制

- 按客户端与工具设置调用频率上限，超限返回 RATE_LIMITED 并给出 retry_after_ms；默认值写入 system_settings，可按实测调整。
- 单次工具调用默认超时 30 秒；长耗时业务（评分、预测、报告生成）以任务方式返回 ai_task_id / run_id，不在调用内阻塞。
- 单次请求体上限与字符串字段长度按工具定义约束（如脚本 content 建议不超过 5 MB）；超限返回 PAYLOAD_TOO_LARGE。
- 批量写入只允许工具明确声明的批量字段（如 storyboard shots 数组）；不允许无限量批量。

## 3.10 审计与留痕

| 调用类型 | 记录位置 | 关键内容 |
|-|-|-|
| read 工具 | audit_logs | actor_source=ai_mcp、action=`mcp.tool.<name>`、object_type / object_id（可解析时）、result_code、correlation_id、耗时 |
| write 工具 | ai_tasks、ai_task_runs、ai_task_steps、ai_tool_calls、audit_logs | client_id、connection_type=external_mcp、工具名与版本、参数摘要、结果摘要、执行状态、错误码 |
| high_risk 工具 | 以上 + ai_approvals | approval_id、拟变更内容引用与哈希、审批人、审批日期（approval_date）、所属分组（今日 / 历史）与是否已审核 |
| 资源读取 | audit_logs | resource uri、result_code、correlation_id |

ai_tool_calls 不记录 API Key、密码、完整敏感参数与未脱敏的客户信息；完整参数如需保存，进入受控审计存储并设定保留策略。

---

# 第四章：工具清单

## 4.1 业务工具（PRD 14.2 定义）

| 序号 | 工具名 | 中文名 | 级别 | 用途 |
|-|-|-|-|-|
| 1 | project_query | 查询内容项目 | read | 按条件分页查询内容项目摘要 |
| 2 | project_create | 创建内容项目 | write | 创建内容项目并初始化初始阶段 / 任务 |
| 3 | topic_query | 查询选题 | read | 按项目、状态、关键词查询选题 |
| 4 | topic_create | 创建选题 | write | 创建选题记录（不自动采用） |
| 5 | asset_query | 查询素材 | read | 按条件查询素材索引（不返回绝对路径） |
| 6 | research_task_create | 创建研究任务 | write | 创建研究任务记录 |
| 7 | research_report_query | 查询研究报告 | read | 查询研究报告列表或版本内容 |
| 8 | script_save | 保存脚本 | write | 新建或追加文案版本（不覆盖历史版本） |
| 9 | storyboard_create | 创建分镜 | write | 创建一个分镜版本及其镜头明细 |
| 10 | scoring_execute | 执行评分 | write | 对目标版本执行一次评分运行 |
| 11 | prediction_execute | 执行预测 | write | 对目标版本执行一次预测运行 |
| 12 | publish_record | 录入发布数据 | write | 创建或更新发布记录，可附带初始指标观测 |
| 13 | review_report_generate | 生成复盘报告 | write | 生成复盘报告产出物，进入待审核 |

## 4.2 AI 任务协作工具（为交互逻辑 8.3 的 MCP 交接补充）

UI/UX 与交互逻辑规范要求 MCP 通道支持“等待外部 AI 客户端领取 → 执行中 → 返回结果 → 待审核”的任务交接；PRD 14.2 的 13 个业务工具不能单独完成这一流程。经评估，本规范将 4 个任务协作工具纳入 V1.1 工具冻结清单，与业务工具共同构成 V1.1 工具集（共 17 个）；冻结后新增、改名或改参按 3.8 版本规则处理。

| 序号 | 工具名 | 中文名 | 级别 | 用途 |
|-|-|-|-|-|
| 14 | ai_task_list | 查询 AI 任务 | read | 分页查询可由当前客户端领取的 external_mcp 任务 |
| 15 | ai_task_get | 查看 AI 任务详情 | read | 读取任务摘要、上下文资源、可用工具与输出要求 |
| 16 | ai_task_claim | 领取 AI 任务 | write | 领取任务并创建一次 ai_task_run |
| 17 | ai_task_submit_result | 提交 AI 任务结果 | write | 提交产出物或状态（succeeded / waiting_input / failed） |

冻结评估结论：

- **必要性：** 13 个业务工具只能读写业务对象，无法让外部客户端发现任务、领取任务、回传结果；缺少这 4 个工具，交互逻辑 8.3 的 MCP 交接无法实现。
- **风险可控：** 4 个工具只操作 connection_type=external_mcp 的任务，不直接写业务表；权限仅为 read / write，无 high_risk；提交结果只写入 ai_task_artifacts 并进入 pending_review，由用户审核后才可能写回业务。
- **语义稳定：** 任务协作语义与具体 AI 客户端无关，不绑定特定厂商；后续扩展只通过兼容字段与版本规则处理。
- **冻结结论：** 全部纳入，正式冻结清单 = 13 个业务工具 + 4 个任务协作工具 = 17 个。

## 4.3 工具扩展示例与限制

- 新增工具必须走“注册表登记 + Schema + 权限 + 审计 + 版本”的完整流程，并在本规范的后续版本中列出。
- 本版 17 个工具中无 high_risk 工具。未来新增发布、覆盖、删除、批量写入类工具时，必须标记 high_risk 并按 AI_APPROVAL_SPEC 执行执行前审批。
- 不提供任意 SQL、任意文件路径、直接 HTTP 代理或系统命令类工具。

---

# 第五章：工具详细定义

以下输入 / 输出字段列出主要字段；完整 JSON Schema 在工具注册表与 mcp_tools.input_schema_json / output_schema_json 中保存。未列出的扩展字段如需增加，按 3.8 的版本规则处理。

## 5.1 project_query（查询内容项目）

- 权限级别：read。
- 输入：keyword（string，可选，匹配项目名称或编码）；project_status（string，可选）；page（int，可选，默认 1）；page_size（int，可选，默认 20，最大 100）。
- 输出：items[]（id、project_code、project_name、project_status、content_type、current_stage、updated_at）；total；page；page_size。
- 行为：按 updated_at 倒序；只返回未删除项目；不返回项目内部备注等无关字段。
- 错误码：VALIDATION_FAILED、PERMISSION_DENIED、INTERNAL_ERROR。

## 5.2 project_create（创建内容项目）

- 权限级别：write。
- 输入：project_name（必填，≤200 字）；description；content_type；primary_goal；target_audience；creator_account_id；platform_id；planned_publish_at（ISO 8601）；idempotency_key。
- 输出：id、project_code、project_name、project_status、current_stage、created_at。
- 行为：调用 project 应用服务，在一个事务内创建项目及初始阶段 / 任务；操作者记为 AI 代理（actor_source=ai_mcp）；不自动创建账号或平台。
- 错误码：VALIDATION_FAILED、NOT_FOUND（账号或平台不存在）、CONFLICT（幂等键冲突）、INTERNAL_ERROR。

## 5.3 topic_query（查询选题）

- 权限级别：read。
- 输入：project_id（可选）；topic_status（可选）；keyword（可选）；page；page_size。
- 输出：items[]（id、project_id、title、core_angle、topic_status、updated_at）；total；page；page_size。
- 行为：按 updated_at 倒序；topic 未关联项目时 project_id 为 null；只返回未删除选题。
- 错误码：VALIDATION_FAILED、INTERNAL_ERROR。

## 5.4 topic_create（创建选题）

- 权限级别：write。
- 输入：project_id（可选，提供则关联项目）；title（必填）；core_angle；target_audience；audience_need；content_value；differentiation；content_type；marketing_goal；source_note（可选，来源说明）；idempotency_key。
- 输出：id、project_id、title、topic_status、created_at。
- 行为：创建选题记录；如提供 source_note，写入来源记录并标记 source_type=ai；只创建不自动采用，不修改项目当前选题。
- 错误码：VALIDATION_FAILED、NOT_FOUND、CONFLICT、INTERNAL_ERROR。

## 5.5 asset_query（查询素材）

- 权限级别：read。
- 输入：keyword（可选）；media_type（可选）；storage_status（可选）；tag（可选）；project_id（可选，按项目关联过滤）；page；page_size。
- 输出：items[]（id、file_name、media_type、file_size、duration_ms、width、height、storage_status、updated_at）；total；page；page_size。
- 行为：只返回素材元数据与相对位置引用，不返回盘符路径、完整 UNC 路径或存储根配置；NAS 离线时仍可查询索引，storage_status 如实返回 offline。
- 错误码：VALIDATION_FAILED、PERMISSION_DENIED、INTERNAL_ERROR。

## 5.6 research_task_create（创建研究任务）

- 权限级别：write。
- 输入：project_id（必填）；title（必填）；research_question；objective；scope；idempotency_key。
- 输出：id、project_id、title、task_status、created_at。
- 行为：创建 research_tasks 记录，task_status 为初始状态；不假装研究已开始或已完成；研究报告内容不由本工具写入。
- 错误码：VALIDATION_FAILED、NOT_FOUND、CONFLICT、INTERNAL_ERROR。

## 5.7 research_report_query（查询研究报告）

- 权限级别：read。
- 输入：report_id（可选；提供时返回详情）；research_task_id（可选）；project_id（可选）；include_content（bool，可选，默认 false）；page；page_size。
- 输出（列表）：items[]（id、research_task_id、title、report_status、current_version_id、updated_at）；total；page；page_size。
- 输出（详情）：id、research_task_id、title、report_status、version_number、content（仅 include_content=true 时返回）、truncated（超过返回上限时为 true）、updated_at。
- 行为：列表只返回每个报告的最新有效版本摘要；内容只读，不返回已删除报告；超过长度上限时截断并标记 truncated。
- 错误码：VALIDATION_FAILED、NOT_FOUND、PERMISSION_DENIED、INTERNAL_ERROR。

## 5.8 script_save（保存脚本）

- 权限级别：write。
- 输入：project_id（必填）；script_id（可选，不传则新建脚本）；title（可选）；content（必填，Markdown 或纯文本）；version_note（可选）；based_on_version_id（可选，乐观并发基准）；idempotency_key。
- 输出：script_id、version_id、version_number、script_status、created_at。
- 行为：调用 script 应用服务；每次保存新建 script_versions 行并更新 current_version_id，不覆盖历史版本；若提供 based_on_version_id 且与当前版本不一致，返回 VERSION_CONFLICT；不自动覆盖人工已确认的发布版本。
- 错误码：VALIDATION_FAILED、NOT_FOUND、VERSION_CONFLICT、PAYLOAD_TOO_LARGE、CONFLICT、INTERNAL_ERROR。

## 5.9 storyboard_create（创建分镜）

- 权限级别：write。
- 输入：project_id（必填）；script_version_id（可选，关联文案版本）；title（可选）；summary（可选）；version_note（可选）；shots（必填数组，1–500 项；每项包含 shot_number 必填、shot_type、description、dialogue、duration_ms、camera_note、visual_prompt）；idempotency_key。
- 输出：storyboard_version_id、project_id、version_number、shot_count、created_at。
- 行为：在一个事务内创建分镜版本及全部镜头；shot_number 在版本内唯一且按升序校验；不修改已有分镜版本；镜头超过 500 项返回 PAYLOAD_TOO_LARGE。
- 错误码：VALIDATION_FAILED、NOT_FOUND、CONFLICT、PAYLOAD_TOO_LARGE、INTERNAL_ERROR。

## 5.10 scoring_execute（执行评分）

- 权限级别：write。
- 输入：project_id（必填）；target_type（必填，如 script_version、storyboard_version、video_version）；target_version_id（必填）；scoring_model_version_id（可选，默认当前启用的评分模型版本）；idempotency_key。
- 输出：scoring_run_id、evaluation_status、total_score（可为空）、created_at。
- 行为：调用 scoring 应用服务创建并执行一次评分运行；评分维度、权重、证据与版本机制以 SCORING_SPEC 为准；数据不足或无法评分时如实返回状态与空分数，不伪造分数；不修改被评版本。
- 错误码：VALIDATION_FAILED、NOT_FOUND、PRECONDITION_FAILED、CONFLICT、INTERNAL_ERROR。

## 5.11 prediction_execute（执行预测）

- 权限级别：write。
- 输入：project_id（必填）；target_type（必填）；target_version_id（必填）；platform_id（可选）；prediction_horizon（可选，如 24h、7d）；prediction_model_version_id（可选）；idempotency_key。
- 输出：prediction_run_id、prediction_status、created_at。
- 行为：调用 prediction 应用服务创建预测运行；特征口径、模型与回测规则以 PREDICTION_SPEC 为准；数据不足时返回 DATA_INSUFFICIENT，不生成虚假精确预测；不修改历史预测。
- 错误码：VALIDATION_FAILED、NOT_FOUND、DATA_INSUFFICIENT、CONFLICT、INTERNAL_ERROR。

## 5.12 publish_record（录入发布数据）

- 权限级别：write。
- 输入：project_id（必填）；platform_id（必填）；creator_account_id（可选）；title；caption；cover_asset_id；published_at；platform_content_id；content_url；publish_status；initial_metrics（可选数组：metric_code、value、observed_at）；idempotency_key。
- 输出：publish_record_id、project_id、publish_status、snapshot_id（生成快照时）、created_at。
- 行为：创建或更新 publish_records；以 project_id + platform_id + platform_content_id 或幂等键判重；提供 initial_metrics 时创建 publish_snapshots 并写入指标观测；不执行任何自动发布操作；指标口径以 DATA_GOVERNANCE 规范为准。
- 错误码：VALIDATION_FAILED、NOT_FOUND、CONFLICT、INTERNAL_ERROR。

## 5.13 review_report_generate（生成复盘报告）

- 权限级别：write。
- 输入：project_id（必填）；review_scope（可选：full、publish、prediction，默认 full）；publish_record_ids（可选数组）；include_prediction_comparison（bool，可选，默认 true）；extra_instructions（可选）；idempotency_key。
- 输出：ai_task_id、ai_task_run_id、artifact_id、report_summary（可选）、status。
- 行为：创建一个 connection_type=external_mcp 的 AI 任务和产物引用（artifact_type=review_report）；报告内容保存为 ai_task_artifacts；review_status 初始为 pending，不直接写回或覆盖业务报告。
- 错误码：VALIDATION_FAILED、NOT_FOUND、DATA_INSUFFICIENT、CONFLICT、INTERNAL_ERROR。

## 5.14 ai_task_list（查询 AI 任务）

- 权限级别：read。
- 输入：task_status（可选）；task_type（可选）；project_id（可选）；page；page_size。
- 输出：items[]（id、task_name、task_type、task_status、source_module、related_project_id、created_at、updated_at）；total；page；page_size。
- 行为：只返回 connection_type=external_mcp 且对当前客户端可见的任务：①尚未被领取的 submitted 任务（assigned_client_id 为空，所有已连接客户端可见）；②已分配给当前客户端的任务（assigned_client_id 为当前客户端）。pending_submit（用户尚未确认提交）不返回；其他客户端已领取的任务不返回；直接 API 通道任务不返回。默认按 updated_at 倒序。
- 错误码：VALIDATION_FAILED、PERMISSION_DENIED、INTERNAL_ERROR。

## 5.15 ai_task_get（查看 AI 任务详情）

- 权限级别：read。
- 输入：ai_task_id（必填）。
- 输出：id、task_name、task_type、task_status、source_module、source_object_type、source_object_id、related_project_id、input_summary、context_resources（资源 URI 列表）、allowed_tools（工具名列表）、output_requirements、latest_run（run_number、execution_status）、created_at。
- 行为：用于解析“任务引用”；返回上下文摘要与资源入口，不内联未授权的大对象；可见范围与 ai_task_list 一致（未领取的 submitted 任务或已分配给当前客户端的任务）；任务不存在或当前客户端不可见返回 NOT_FOUND。
- 错误码：VALIDATION_FAILED、NOT_FOUND、PERMISSION_DENIED、INTERNAL_ERROR。

## 5.16 ai_task_claim（领取 AI 任务）

- 权限级别：write。
- 输入：ai_task_id（必填）；idempotency_key（可选）。
- 输出：ai_task_id、run_id、run_number、execution_status、claimed_at。
- 行为：仅允许 pending_submit → submitted 由用户完成、submitted → running 由客户端领取的合法迁移；只能领取 assigned_client_id 为空或等于当前客户端的 submitted 任务；使用乐观更新，同一任务只能被一个客户端领取，领取后 assigned_client_id 记为当前客户端；创建 ai_task_run 并在 connection_snapshot_json 记录 client_id、transport、claimed_at；重复领取返回已有 run（同一客户端、幂等）或 CONFLICT（被其他客户端领取）。
- 错误码：VALIDATION_FAILED、NOT_FOUND、CONFLICT、PRECONDITION_FAILED、INTERNAL_ERROR。

## 5.17 ai_task_submit_result（提交 AI 任务结果）

- 权限级别：write。
- 输入：ai_task_id（必填）；run_id（必填）；result_status（必填：succeeded、waiting_input、failed）；artifact（可选对象：artifact_type、content、summary、target_object_type、target_object_id）；question（result_status=waiting_input 时必填）；error_message（result_status=failed 时可选）；idempotency_key。
- 输出：artifact_id（可选）、task_status、execution_status、review_required（bool）。
- 行为：写入 ai_task_artifacts（review_status=pending）与 ai_task_steps 结果；更新 run 的 execution_status；succeeded 且需要人工审核时任务进入 pending_review；waiting_input 时任务进入 waiting_input；failed 时记录失败原因并允许重试；不直接写入任何业务表（写回由用户审核后的 application 服务完成）。
- 错误码：VALIDATION_FAILED、NOT_FOUND、CONFLICT、PRECONDITION_FAILED、PAYLOAD_TOO_LARGE、INTERNAL_ERROR。

---

# 第六章：Resources 规范

## 6.1 通用规则

- Resources 只读；URI 使用 creator:// 方案；每次读取写 audit_logs（actor_source=ai_mcp、action=mcp.resource.read）。
- 返回结构统一为 JSON：schema_version、resource_type、data、meta（含 truncated、updated_at）；文本类内容可同时给 markdown 文本字段。
- 单个资源默认上限 1 MB；超过时返回截断版本并标记 truncated=true，完整内容通过分页参数或对应查询工具获取。
- 不返回 API Key、凭据引用、绝对路径、系统配置、其他客户端的会话信息；按对象级权限过滤。

## 6.2 资源清单与 URI 模板

| 资源类型 | URI 模板 | 内容 | 对应 PRD 资源 |
|-|-|-|-|
| 账号定位 | creator://accounts；creator://accounts/{account_id}/positioning | 账号名称、平台、定位、内容方向、目标受众、内容风格 | 账号定位 |
| 项目背景 | creator://projects/{project_id}/background | 项目基础信息、目标、当前阶段、关联账号与平台 | 项目背景 |
| 历史脚本 | creator://projects/{project_id}/scripts；creator://projects/{project_id}/scripts/{script_id}/versions/{version_number} | 脚本版本列表与指定版本内容 | 历史脚本 |
| 研究资料 | creator://projects/{project_id}/research；creator://projects/{project_id}/research/reports/{report_id} | 研究任务、来源摘要、研究报告版本 | 研究资料 |
| 评分规则 | creator://scoring/rules；creator://scoring/model-versions/{version_id} | 评分维度、权重、证据要求与版本说明 | 评分规则 |
| 历史数据 | creator://projects/{project_id}/history；creator://accounts/{account_id}/history | 发布记录、表现指标摘要、历史评分与预测摘要 | 历史数据 |
| AI 任务上下文 | creator://ai-tasks/{ai_task_id} | 任务摘要、上下文资源列表、允许工具、输出要求 | 任务交接（交互逻辑 8.3） |
| Skill 内容 | creator://skills/{skill_code} | 已启用 Skill 的当前版本说明与适用 task_type | Skills |

## 6.3 资源访问边界

- 资源读取不创建业务任务，不改变业务状态。
- 历史数据只返回已确认的观测与运行结果；AI 推断结果必须带明确标记，不得混作实际数据。
- 找不到资源或无权访问时统一返回 NOT_FOUND，不泄露对象是否存在。

---

# 第七章：Prompts 与 Skills 规范

## 7.1 Prompts 清单

Prompts 提供标准任务模板，外部 AI 客户端可直接取用；模板内只包含任务说明、可用工具清单、应读取的资源 URI、输出格式与验收要求，不包含密钥与隐藏指令。

| Prompt 名 | 中文名 | 主要输入参数 | 关联 Skill |
|-|-|-|-|
| topic_research | 选题研究 | project_id、account_id、extra_instructions | 选题研究 |
| academic_check | 学术核查 | research_task_id 或 source_ids、extra_instructions | 学术核查 |
| copywriting | 文案创作 | project_id、topic_id、target_script_id、extra_instructions | 文案创作 |
| storyboard_design | 分镜设计 | project_id、script_version_id、extra_instructions | 分镜设计 |
| content_scoring | 内容评分 | project_id、target_type、target_version_id | 内容评分 |
| content_prediction | 内容预测 | project_id、target_type、target_version_id | 内容预测 |
| video_review | 视频复盘 | project_id、publish_record_ids | 视频复盘 |
| competitor_analysis | 竞品分析 | project_id、competitor_refs、extra_instructions | 竞品分析 |

## 7.2 Prompt 输出约定

- 每个 Prompt 明确要求外部客户端：只使用工具清单内的工具；引用资源时使用资源 URI；输出结构化结果（JSON Schema 或明确字段表）。
- Prompt 要求客户端区分“事实、研究对象原话、推测”，不得把推测写成事实；不确定数据不得编造。
- Prompt 产出涉及业务写入时，要求调用对应 write 工具并遵循审核 / 审批要求，不直接声称已完成写入。

## 7.3 Skills 的 MCP 暴露

- Skill 以版本化内容项管理：skill_code、skill_name、skill_version、status、content、content_hash、适用 task_type；内容更新创建新版本，不覆盖历史。
- 仅 status 为启用（enabled）的 Skill 可通过 creator://skills/{skill_code} 与对应 Prompt 暴露；停用或草稿版本不可见。
- Prompt 引用 Skill 时记录所引用的 skill_code 与版本；Skill 内容变更后 Prompt 的使用记录仍可追溯旧版本。
- Skills 的内容规范、评审与发布流程见 SKILLS_SPEC。

---

# 第八章：权限、审批与安全

## 8.1 调用校验顺序

1. 连接认证：校验 MCP 会话 / 令牌（STDIO 回环令牌或 HTTP 认证令牌）。
2. 工具存在性与启用状态：未注册或 mcp_tools.tool_status 停用 → TOOL_DISABLED / PERMISSION_DENIED。
3. 权限级别校验：read / write / high_risk 对应权限。
4. 输入 Schema 校验：类型、必填、范围、长度。
5. 对象级校验：目标对象存在、未删除、属于允许访问的范围。
6. 业务前置条件：状态机允许、版本一致、数据充足。
7. high_risk 操作：校验 approval_id 对应审批记录存在且未被销毁、approval_status 为 approved、拟变更内容哈希一致；审批不按时间过期（今日 / 历史分组仅用于展示与 7 天未审核自动销毁）；不满足 → APPROVAL_REQUIRED。
8. 调用 application 服务执行；写 audit_logs 与 ai_tool_calls 等记录；返回结果。

## 8.2 审批衔接

- 本版 17 个工具不含 high_risk 工具（storyboard_create 只创建新分镜版本，不覆盖已确认分镜关键数据）；未来 high_risk 工具必须声明 risk_level=high_risk，并接受 approval_id 参数。
- 如系统设置将某工具的具体动作纳入高风险清单（如批量写入、覆盖已确认数据），即使工具默认级别为 write，也按 high_risk 处理并校验 approval_id。
- 审批流程与状态机（pending、approved、rejected、expired、cancelled）见 AI_APPROVAL_SPEC；审批记录存 ai_approvals；审批通过后拟执行内容变化则原审批失效。
- 工具调用遇到未审批或审批失效时返回 APPROVAL_REQUIRED，并在 details 中给出 approval_id（新审批）或失效原因，不执行写操作。

## 8.3 安全要求

- HTTP 监听默认关闭；默认仅绑定 127.0.0.1；局域网访问须显式开启并配置令牌与来源白名单。
- 令牌每次应用启动重新生成，不写入日志、不返回给客户端列表接口。
- 工具参数禁止直接拼接 SQL、文件路径或命令行；由 application 服务与适配器做参数化处理。
- 返回内容不包含 API Key、凭据引用、内部绝对路径与系统配置；资源与查询结果按对象级权限过滤。
- 限制单客户端调用频率与请求体大小；对异常高频调用记录安全日志。
- 外部客户端及其模型输出均视为不可信输入：写操作必须先经 Schema 校验、业务规则校验与审核。

## 8.4 工具调用与任务边界

- read 工具不创建 ai_tasks；write 工具与 ai_task\_\* 工具关联 ai_tasks / ai_task_runs / ai_tool_calls。
- AI 任务结果只有经 ai_task_artifacts 审核（ai_task_approvals）或执行前审批（ai_approvals）后，才能由 application 服务写回业务表。
- 外部客户端未提供的模型名、Token、成本，不写入任务记录的对应字段（保持 NULL / unknown），不推测。

---

# 第九章：数据记录与映射

## 9.1 表映射

| 数据对象 | 表 | 写入时机 | 关键字段 / 约束 |
|-|-|-|-|
| 外部客户端 | ai_clients | 连接登记 / 配置更新 | client_code 唯一；connection_type；capabilities_json；connection_status |
| MCP 服务 | mcp_servers | 配置 / 启动 | server_code 唯一；transport_type；endpoint / command；server_status；last_health_check_at |
| MCP 工具 | mcp_tools | 工具发现 / 启动 | server_id；tool_name；input_schema_json；output_schema_json；version；tool_status；UNIQUE(server_id, tool_name, version) |
| AI 任务 | ai_tasks | write 工具 / 任务协作工具 | connection_type=external_mcp；client_id；source_module；task_status |
| 任务执行 | ai_task_runs | 领取 / 每次重试 | ai_task_id、run_number；connection_snapshot_json；execution_status；UNIQUE(ai_task_id, run_number) |
| 任务步骤 | ai_task_steps | 步骤推进 | ai_task_run_id、step_number；step_status；error_code |
| 产出物 | ai_task_artifacts | 提交结果 / 生成报告 | ai_task_run_id；artifact_type；artifact_reference；review_status |
| 工具调用 | ai_tool_calls | write / 任务协作工具调用 | ai_task_run_id；tool_name；tool_source=mcp；tool_definition_version；call_status |
| 审批 | ai_approvals | high_risk 工具执行前 | task_id；task_run_id；approval_status；approval_date；reviewed_at；destroyed_at；proposed_change_reference |
| 审计 | audit_logs | read / write / 资源读取 | actor_source=ai_mcp；action；result_code；correlation_id；request_id |

## 9.2 状态流转

- ai_tasks.task_status 使用 DATABASE V1.2 枚举：pending_submit、submitted、running、waiting_input、pending_review、accepted、rejected、failed、cancelled。
- ai_task_runs.execution_status：pending、running、waiting_input、succeeded、failed、cancelled。
- ai_task_steps.step_status：pending、running、succeeded、failed、skipped、cancelled。
- ai_task_artifacts.review_status：pending、accepted、partial_accepted、rejected。
- ai_approvals.approval_status：pending、approved、rejected、expired、cancelled、destroyed（仅 approved 且拟执行内容未变化时有效；expired 仅表示内容或目标版本变化失效；历史中超过 7 天未审核的记录由系统置为 destroyed）。

## 9.3 任务交接流程（MCP 通道）

1. 用户在 Creator OS 中提交 AI 任务并选择 MCP 通道：任务为 pending_submit，确认提交后变为 submitted。
2. 外部客户端通过 ai_task_list / ai_task_get 获取任务与上下文资源，调用 ai_task_claim 领取：任务变为 running，生成 ai_task_run。
3. 客户端按 ai_task_get 返回的 allowed_tools 调用业务工具（write 工具传入 ai_task_id / run_id，将写入结果关联到该 run），或直接通过 ai_task_submit_result 提交产出物。
4. 提交 succeeded 后，ai_task_artifacts 的 review_status=pending，任务进入 pending_review；用户接受、部分接受或拒绝后进入 accepted / rejected。
5. waiting_input 时任务进入 waiting_input，用户补充输入后回到 running；failed 时记录错误并允许重试（新 run）。

---

# 第十章：验收标准与待确认事项

## 10.1 验收标准

1. 外部客户端可完成 initialize、tools/list、tools/call、resources/list、resources/read、prompts/list、prompts/get（分别验证 STDIO 与 HTTP，按客户端实际支持）。
2. 17 个工具均在 tools/list 中可见，input_schema / output_schema 与注册表一致；mcp_tools 快照保存版本。
3. 工具停用或未授权时返回 TOOL_DISABLED / PERMISSION_DENIED；read 工具不返回绝对路径与敏感配置。
4. write 工具均要求 idempotency_key：同键同请求返回首次结果，不同请求体返回 CONFLICT。
5. script_save 不覆盖历史版本；based_on_version_id 过期返回 VERSION_CONFLICT。
6. storyboard_create 在一个事务内创建版本与镜头；shot_number 重复被拒绝。
7. scoring_execute / prediction_execute 数据不足时返回 DATA_INSUFFICIENT，不生成虚假分数或预测。
8. ai_task_list → ai_task_get → ai_task_claim → ai_task_submit_result 流程状态迁移正确；重复领取返回既有 run 或 CONFLICT；不伪造进度。
9. 工具调用产生的 ai_tasks / ai_task_runs / ai_tool_calls / audit_logs 记录完整、可追溯，不含 API Key 与敏感参数。
10. 资源读取有审计记录；AI 推断标记不混作实际数据。
11. 限流生效，超限返回 RATE_LIMITED 与 retry_after_ms。
12. MCP 未提供的模型、Token、成本字段保持 NULL / unknown。

## 10.2 待确认事项

- 目标客户端（豆包、WorkBuddy 等）对 MCP 协议版本、传输方式、Resources / Prompts 支持的实际范围，需按 PRD T03 逐一实测后回填兼容矩阵。
- 工具名与中文名映射表为 V1.1 初稿，联调后如需调整，按 3.8 版本规则处理。
- HTTP 端口、令牌策略与局域网访问开关的默认值，待安全评审后确定。
- 限流默认值与 page_size 上限待压测后确定，当前值为建议初始值。

## 10.3 文档生效

本文档经用户确认后作为 MCP 工具开发与外部客户端联调的基线；新增或变更工具须先修订本文档并更新 MCP_SPEC 版本号，再更新 mcp_tools 快照与测试用例。
