# Creator OS 系统总体技术架构设计 ARCHITECTURE V1.1

**文档版本：** V1.1  
**对应产品：** Creator OS  
**关联文档：** 产品总体蓝图 V1.1、PRD V1.1、UI/UX 规范 V1.0、DATABASE V1.2  
**文档定位：** 系统总体技术架构、模块边界、AI 协作架构与技术选型冻结建议  
**技术基线：** Tauri 2 + React + TypeScript + Rust + SQLite（SQLx）  
**文档状态：** V1.1（架构基线）

---

# 第一章：文档目标与范围

## 1.1 编写目的

本文档定义 Creator OS 的总体技术架构，回答四个问题：系统由哪些层与模块组成；它们之间如何依赖与通信；数据、文件与 AI 能力如何流转；哪些技术选择已经确认、哪些留待后续评估。本文档作为后续 MCP_SPEC、SKILLS_SPEC、WORKFLOW_SPEC、AI_PROVIDER_SPEC、AI_APPROVAL_SPEC 及开发任务拆分的上位依据。

## 1.2 文档关系

| 文档 | 版本 | 本文使用的内容 |
|-|-|-|
| 产品总体蓝图 | V1.1 | 产品定位、功能范围、技术方向、存储与 AI 接入总体方向 |
| 产品需求文档（PRD） | V1.1 | 14 个一级模块、非功能需求、AI 双通道需求、下一阶段设计任务与待确认事项 |
| UI/UX 交互与界面设计规范 | V1.0 | 界面框架、AI 工作台、AI 协作交互流程与状态 |
| 数据库设计规范（DATABASE） | V1.2 | 数据模型、Repository 边界、事务与一致性、AI 数据表、备份与迁移策略 |

本文不修改 PRD、DATABASE、UI/UX 已确认的需求与数据结构；如出现表述冲突，以更高版本文档或用户确认为准，并回到本文同步修订。

## 1.3 架构约束

1. 保持已确认的技术基线：Tauri 2、React、TypeScript、Rust、SQLite、SQLx、Tokio。
2. 第一阶段单人、单机、Windows 桌面端运行；不引入微服务、消息队列、分布式缓存等额外基础设施。
3. 数据库只由 Rust 核心服务访问；UI 与 MCP 工具不得直接访问数据库。
4. SQLite 为第一阶段数据库，同时保留迁移至 PostgreSQL 的能力；业务层不得依赖 SQLite 专属 SQL。
5. AI 采用双通道：外部 AI 客户端通过 MCP 接入，用户也可通过 API Key 直接调用 AI 服务商；两通道并行、互不依赖。
6. API Key 不得明文进入 SQLite、日志、导出文件；数据库只保存凭据引用。
7. 文件资产由独立文件存储服务管理；数据库只保存索引、元数据与位置引用。
8. 所有长耗时操作（AI 调用、扫描、转码、备份）异步执行，可重试、可恢复、幂等。

## 1.4 设计原则

- **模块化单体：** 一个进程、一个数据库，按业务域划分模块；模块内高内聚、模块间低耦合。
- **端口与适配器：** 领域层定义端口 trait，基础设施层提供适配器；数据库、文件存储、搜索、AI 服务商、凭据存储均可替换。
- **依赖单向：** 表现层 → 接口层 → 应用层 → 领域层；基础设施实现领域端口，只有组合根认识具体实现。
- **事实可追溯：** 不可覆盖版本、快照、审计、来源记录；AI 推断与真实数据严格区分。
- **最小暴露面：** MCP HTTP 默认只监听本机回环；Tauri capability 按需授权；凭据只在适配器内部取用。

## 1.5 术语

| 术语 | 含义 |
|-|-|
| Tauri Core | Tauri 2 应用中的 Rust 核心进程，拥有完整 OS 权限，管理窗口、状态、数据库连接与后台任务 |
| WebView | 前端页面运行环境（Windows 为 WebView2），通过 Tauri IPC 与 Rust 核心通信 |
| 端口（Port） | 领域层定义的 trait，描述业务需要外部提供的能力，不包含具体实现 |
| 适配器（Adapter） | 基础设施层对端口的实现，如 SQLite 仓储、文件系统存储、AI HTTP 客户端 |
| Repository | 面向聚合的持久化端口；业务层按 Repository 使用数据，不直接写 SQL |
| UnitOfWork | 事务边界端口；封装多个 Repository 的同一个数据库事务 |
| Outbox | 事务性发件箱；业务数据与事件同事务写入，由后台分发器异步消费 |
| Provider Adapter | AI 服务商协议适配器；统一请求、响应、错误、用量与成本解析 |
| MCP | Model Context Protocol；外部 AI 客户端与 Creator OS 之间的工具、资源、提示模板协议 |
| Sidecar | 随桌面应用分发、由外部程序拉起的独立可执行文件；本项目用于 MCP STDIO 传输桥接 |
| FSD | Feature-Sliced Design；前端按 app / pages / widgets / features / entities / shared 分层 |
| idempotency_key | 幂等键；重复请求携带同一键时返回同一结果，防止重复执行 |

---

# 第二章：架构总览

## 2.1 架构风格决策

Creator OS 采用**模块化单体 + 端口与适配器（六边形）分层**，部署形态是一个 Tauri 2 桌面应用进程。

- 顶层按业务域划分为 14 个模块，每个模块拥有自己的数据表与对外服务接口。
- 模块内部按 domain（领域）、application（应用）、ports（端口）、adapters（适配器）组织。
- 后台任务、Outbox 分发、MCP 服务均作为接口适配器或运行时组件，与业务模块共用同一应用层。
- 不采用微服务：单用户桌面端没有独立部署与弹性伸缩需求，拆分会引入网络、运维与分布式一致性成本。
- 不采用全局 CQRS / 事件溯源：不可覆盖版本、快照与审计表已满足追溯需求；只在跨模块副作用使用 Outbox 事件。
- 局部使用微内核式扩展点：AI Provider、评分模型、预测模型、导入器通过 trait + 注册表接入。

## 2.2 总体分层

```text
┌──────────────────────────────────────────────────────────┐
│ 表现层 WebView（Tauri 2）                                 │
│ React + TypeScript + Tailwind CSS + shadcn/ui            │
└──────────────────────────┬───────────────────────────────┘
                           │ Tauri IPC：commands / events / Channel
┌──────────────────────────▼───────────────────────────────┐
│ 接口层（apps/desktop）                                    │
│ commands/<域>.rs · DTO 校验 · 权限检查 · 错误映射          │
├──────────────────────────────────────────────────────────┤
│ 应用层（application）                                     │
│ 用例服务 · 事务编排（UnitOfWork）· 审批 · 工作流编排        │
├──────────────────────────────────────────────────────────┤
│ 领域层（domain）                                          │
│ 实体 · 值对象 · 领域规则 · 领域服务 · 端口 trait · 错误     │
├──────────────────────────────────────────────────────────┤
│ 适配器层（infrastructure）                                │
│ SQLite/PG · 文件存储 · FTS5 · AI Provider · 凭据 · MCP ·  │
│ Worker · 备份 · 审计                                      │
└──────────────────────────┬───────────────────────────────┘
                           ▼
      SQLite（WAL）· 本地文件系统 / NAS

外部入口：外部 AI 客户端 ── MCP（STDIO sidecar / HTTP 回环）──▶ 应用层
```

## 2.3 进程与运行视图

| 组件 | 所在进程 | 职责 | 通信方式 |
|-|-|-|-|
| Rust Core（Tauri Core） | 主进程 | 打开数据库、装配应用服务、执行 Tauri commands、运行 Worker、按需监听 MCP HTTP | — |
| WebView | 渲染进程 | 渲染界面与交互；不直接访问数据库与文件系统 | Tauri IPC（commands / events / Channel） |
| Background Worker | 主进程内 Tokio 任务 | 消费 background_jobs、Outbox 事件、AI 任务、文件与备份任务 | SQLite 任务表 + 进程内通知 |
| MCP HTTP Server | 主进程内（可选） | 为本机或经用户允许的局域网 MCP 客户端提供 Streamable HTTP | HTTP；默认 127.0.0.1，需认证令牌 |
| mcp-stdio（sidecar） | 独立子进程 | 把 MCP STDIO 的 JSON-RPC 帧桥接到运行中的 Rust Core；不访问数据库、不含业务逻辑 | stdio ↔ 本地回环端点 |
| 外部 AI 客户端 | 外部进程 | 豆包、WorkBuddy 等；负责自身模型、账号与执行过程 | MCP（stdio 或 HTTP） |

Tauri 2 的多进程安全模型规定：Rust Core 是唯一拥有完整操作系统权限、管理全局状态（包括数据库连接）的组件；WebView 只能通过受 capability 约束的 IPC 命令访问系统能力。Creator OS 的“UI 不直连数据库、MCP 不直连数据库”规则与之一致。

## 2.4 典型调用链路

- **同步业务请求：** 页面操作 → src/ipc 类型化封装 → Tauri command → DTO 校验与权限检查 → application 用例服务 → domain 规则 → Repository / UnitOfWork → SQLite → 返回 DTO → 前端刷新。
- **直接 API AI 任务：** 用户从业务页面或 AI 工作台提交任务 → 创建 ai_task 与 ai_task_run（同事务写入）→ 事务提交 → Worker 领取 run → AI 调度层解析路由 → Provider Adapter 调用模型 → 解析结果、写入 ai_usage_records 与 ai_task_artifacts → 格式与规则校验 → 高风险操作进入 ai_approvals → 用户审核 → 经目标模块应用服务写回并生成版本。
- **MCP 外部客户端任务：** 外部客户端通过 MCP 调用工具 → MCP Server 校验参数与工具权限 → 调用 application 服务 → 走同样的校验、审批、审计路径 → 返回结果；可观测的任务写入 ai_tasks（connection_type = external_mcp）与 ai_tool_calls。
- **后台任务：** 事务内创建 background_jobs（pending）→ 提交 → Worker 租约领取 → 执行外部操作 → 短事务写回结果与状态 → 通过事件 / Channel 推送进度。

## 2.5 依赖规则

- domain 不依赖任何基础设施：禁止引入 sqlx、tokio、tauri、reqwest、keyring、rmcp 等 crate；只依赖纯 Rust 基础库与共享类型。
- application 只依赖 domain 的模型与端口 trait，不依赖 infra 实现。
- infrastructure 实现 domain 端口，可依赖 sqlx、reqwest、keyring、rmcp 等具体技术。
- 接口层（Tauri commands、MCP tools）只依赖 application 服务与 DTO；不直接调用 Repository 实现。
- 组合根（apps/desktop 启动模块）是唯一同时认识 application 与 infrastructure 的位置。
- 禁止跨模块直接访问对方的数据表、Repository 或内部模型；只能调用对方公开的 application 服务接口。

---

# 第三章：代码组织与模块边界

## 3.1 仓库结构

```text
creator-os/
├── apps/
│   ├── desktop/                  # Tauri 2 应用壳 + 组合根
│   │   ├── src/main.rs
│   │   ├── src/lib.rs
│   │   ├── src/state.rs          # AppServices 装配
│   │   ├── src/commands/         # 按业务域拆分的 IPC 命令
│   │   └── capabilities/         # Tauri 权限清单
│   └── mcp-stdio/                # STDIO MCP 传输桥接（sidecar）
├── crates/
│   ├── domain/                   # 领域模型、规则、端口 trait
│   ├── application/              # 用例服务、事务编排、工作流
│   ├── infra-sqlite/             # SQLx 仓储实现、迁移、FTS5
│   ├── infra-storage/            # 本地 / NAS 文件、哈希、媒体元数据
│   ├── infra-ai/                 # Provider Adapter 与调用记录
│   ├── infra-security/           # Windows 凭据管理器适配
│   ├── mcp-server/               # MCP tools / resources / prompts
│   ├── worker/                   # 后台任务与 Outbox 分发
│   └── shared/                   # 通用类型、错误、ID、时间
└── src/                          # React + TypeScript 前端（FSD）
    ├── app/
    ├── pages/
    ├── widgets/
    ├── features/
    ├── entities/
    ├── shared/
    └── ipc/                      # 唯一类型化 invoke 入口
```

## 3.2 Crate 职责与依赖

| crate | 职责 | 允许依赖 | 禁止依赖 |
|-|-|-|-|
| domain | 实体、值对象、领域规则、领域服务、端口 trait、领域错误 | shared（纯类型） | sqlx、tokio、tauri、reqwest、keyring、rmcp |
| application | 用例服务、事务编排（UnitOfWork）、审批与权限编排、工作流编排、DTO 映射 | domain | infra-\* 实现、tauri、sqlx |
| infra-sqlite | SQLx 仓储实现、migrations、只读 QueryService、FTS5 索引实现 | domain、sqlx、shared | tauri commands、application 服务实现 |
| infra-storage | 本地 / NAS 存储、哈希、文件操作状态机、FFmpeg / ffprobe 封装 | domain、std::fs、tokio process | 业务规则 |
| infra-ai | Provider Adapter（OpenAI 兼容、Claude 等）、HTTP 客户端、用量解析、健康检查 | domain、reqwest、tokio | 业务模块 |
| infra-security | CredentialStore 的 Windows 凭据管理器适配（keyring） | domain、keyring | 日志输出密钥 |
| mcp-server | MCP tools / resources / prompts 定义与协议处理（rmcp） | application、rmcp、shared | 直连 DB / 文件系统 / Repository |
| worker | background_jobs 领取、Outbox 分发、AI 任务执行、文件与备份任务调度 | application、infra-\*、tokio | 业务规则（业务规则仍调 application） |
| shared | 通用 ID、时间、分页、错误基类型、schema_version | 无 | 任何业务 crate |
| apps/desktop | Tauri 应用壳、commands、状态装配（组合根）、capabilities | 全部 crate、tauri | 业务规则 |
| apps/mcp-stdio | STDIO ↔ 本地回环桥接二进制 | tokio、serde、HTTP 客户端 | application、数据库、业务 crate |

说明：第一阶段按“层”分 crate，业务域在 domain、application、infra-sqlite 内按 module 划分（如 domain::project、application::script_service）。当某一域需要独立演进或编译隔离时，再拆成独立领域 crate；依赖规则不因此改变。

## 3.3 业务模块划分

| 序号 | 模块 | 主要职责 | 归属的数据对象 |
|-|-|-|-|
| 1 | workbench（聚合查询） | 工作台汇总、今日工作、进度概览 | 不拥有业务表，读取各模块只读查询 |
| 2 | project | 内容项目生命周期、阶段、项目任务、参与账号 | content_projects 及项目阶段 / 任务表 |
| 3 | topic | 选题与灵感、选题评分、选题采用 | 选题相关表 |
| 4 | asset | 素材索引、标签、收藏、文件位置引用 | 素材、素材位置、标签关联表 |
| 5 | research | 研究资料、学术论文、证据与引用、核查 | 研究资料、证据、引用关系表 |
| 6 | script | 文案版本、分镜版本、镜头、拍摄剪辑版本 | 文案、分镜、镜头表 |
| 7 | scoring | 评分模型、评分运行、评分项与证据 | 评分模型与评分运行表 |
| 8 | prediction | 预测模型、特征快照、预测运行、校准 | 预测模型、预测运行、校准表 |
| 9 | analytics（运营分析） | 发布记录、发布快照、表现指标、运营分析报告 | 发布与指标相关表 |
| 10 | experiment | 创作实验、对照组、实验结论 | 实验相关表 |
| 11 | commercial | 商业线索、咨询、成交、合同、ROI | 商业相关表 |
| 12 | knowledge | 知识条目、知识关联 | 知识库表 |
| 13 | ai | AI 客户端、MCP 服务 / 工具、Provider / 模型 / 凭据引用、路由、任务、用量、审批 | ai\_\* / mcp\_\* / skills 相关表 |
| 14 | system | 系统设置、存储根、备份恢复、审计、日志、后台任务、健康检查 | system_settings、backup_records、audit_logs 等 |

注：具体表清单以 DATABASE V1.2 为准，本表只说明模块所有权；每张表只能有一个拥有模块。

## 3.4 模块间调用规则

1. **数据所有权：** 一个模块拥有自己的数据表；只有本模块的 Repository 与 Service 能写这些表。
2. **跨模块读取：** 调用对方 application 服务的查询接口，或消费对方发布的事件；禁止直接 SQL 联查对方内部表。
3. **跨模块写入：** 通过对方 application 服务；同步调用用于必须立即一致的场景。
4. **异步副作用：** 通知、搜索索引、汇总统计、工作流触发、用量汇总等通过 outbox_events 分发；消费者以 event_id 幂等。
5. **AI 写回：** AI 产出的任何业务数据写回，必须经过目标模块的 application 服务与规则校验，不直接写目标表。
6. **无环：** 模块间依赖必须无环；出现双向依赖时，把共享能力下沉到更底层，或改为事件解耦。

## 3.5 前端模块划分

- src/app：应用初始化、路由、全局 Provider、错误边界、IPC 事件订阅。
- src/pages：对应 14 个一级导航的页面，以及内容项目详情的各标签页。
- src/widgets：跨页面复用的复合区块（如素材选择器、AI 任务面板、版本时间线）。
- src/features：具体用户动作（创建项目、提交 AI 任务、发起审批、导入文件）。
- src/entities：项目、选题、素材、文案版本、评分等前端实体模型与卡片组件。
- src/shared：UI 基础组件、工具函数、图标、通用类型。
- src/ipc：唯一允许调用 Tauri invoke 的位置；按业务域组织，类型来自 Rust 生成的绑定。

规则：上层只能引用下层，禁止反向引用；每个 slice 通过 index 文件暴露公共 API；pages 之间不得互相引用。

## 3.6 命名规范

- Rust：crate 与 module 使用 snake_case；trait 使用能力名词（Repository、StoragePort、AiProvider）；错误枚举使用 thiserror。
- Tauri command 使用“域_动词”的 snake_case 全局唯一命名，如 project_create、ai_task_submit、scoring_run_execute。
- 领域事件使用 module.entity.action 三段式，如 project.created、asset.location_changed、ai.task_completed。
- MCP 工具名与 command 保持同源动作名，便于审计关联；工具版本记录在 mcp_tools.version。
- 数据库对象命名遵循 DATABASE V1.2 第 4 章。

---

# 第四章：桌面端表现层架构

## 4.1 技术栈与运行环境

- 桌面容器：Tauri 2；Windows 端使用系统 WebView2 渲染前端。
- 前端：React + TypeScript + Tailwind CSS + shadcn/ui。
- 构建：Vite + TypeScript 严格模式；lint 与类型检查进入 CI。
- 前端不依赖 Node.js 运行时；全部系统能力经 Rust 核心暴露。

## 4.2 前端分层（Feature-Sliced Design）

| 层 | 职责 | 可依赖 |
|-|-|-|
| app | 应用入口、路由、全局 Provider、错误边界 | 所有下层 |
| pages | 页面级组装，对应 14 个一级导航与项目详情各标签页 | widgets、features、entities、shared |
| widgets | 独立复合区块 | features、entities、shared |
| features | 单个用户交互行为 | entities、shared |
| entities | 业务实体 UI 与数据模型 | shared |
| shared | 基础 UI、工具、通用类型、IPC 基础封装 | 无 |

补充规则：slice 内可包含 ui、model、api、lib 等分段，对外只经 index 暴露；禁止页面之间互相 import；禁止在组件中拼装 SQL 语义或业务规则。

## 4.3 IPC 接口层

1. **类型化绑定：** 使用 tauri-specta 从 Rust command 生成 TypeScript 类型与调用函数；前端不使用 any 手写 command 字符串。
2. **统一入口：** `src/ipc/<domain>.ts` 是唯一 invoke 位置；组件只调用 IPC 层暴露的 hooks 或函数。
3. **命令约定：** 一个 command 对应一个用例；入参与返回值为 DTO，不直接暴露领域模型或数据库行。
4. **错误模型：** Rust 错误统一序列化为 { code, message, details?, trace_id }；错误码稳定、可翻译；不向前端返回堆栈或敏感信息。
5. **长任务：** command 立即返回 task_id 或 job_id，不阻塞等待；进度通过 Channel 或事件推送，状态以数据库记录为准。
6. **事件：** 仅用于状态通知与缓存失效信号；事件载荷包含 schema_version；事件不是业务数据写入的唯一来源。
7. **Capability：** Tauri capabilities 只授权本应用使用的 command 与插件；不启用 remote API；关闭不必要的插件权限。

## 4.4 状态管理与数据获取

- 服务端状态由 IPC 查询结果驱动：前端使用查询缓存（如 TanStack Query）按 query key 管理缓存与失效；不把整库数据复制进全局 store。
- 变更后的失效策略：command 返回实体版本或 updated_at；前端按 domain 事件或主动 invalidate 刷新相关 query。
- 本地 UI 状态：页面筛选、标签页、表单草稿等留在页面 / 组件内；跨页面共享的 UI 状态才放入应用级 store。
- 主题、布局宽度等用户偏好存入 system_settings 或前端配置存储；不存放业务事实。
- 长列表（素材、指标、分镜）采用分页 / 游标 + 虚拟滚动；大图与缩略图延迟加载。

## 4.5 路由与导航

- 14 个一级导航对应一级路由；内容项目详情为多标签工作区，子路由固定为概览、选题、研究、素材、文案、分镜、评分、预测、制作、发布、数据、复盘。
- 路由可表达当前项目与标签页（如 /projects/:projectId/scripts/:scriptId），支持深链接与返回恢复。
- 全局 AI 工作台与系统管理为独立路由；AI 任务详情、审批详情支持抽屉或独立页。
- 全局搜索入口调用 SearchPort 的搜索接口，结果按对象类型分组并支持跳转。

## 4.6 界面状态与错误呈现

- 状态四态：加载骨架、空状态、错误状态（附错误码与重试）、数据不足状态（预测 / 评分场景）。
- 错误提示读取 IPC 错误的 code 字段映射中文提示；保留“复制错误编号”供排查。
- 冲突状态（如版本冲突、并发修改）给出对比或重新加载，不静默覆盖。

---

# 第五章：核心业务层架构

## 5.1 分层职责

| 层 | 内容 | 规则 |
|-|-|-|
| domain | 实体、值对象、聚合、领域服务、领域错误、端口 trait | 不知道数据库、网络、界面；纯 Rust，可单测 |
| application | 用例服务、DTO、事务编排、权限与审批编排、工作流编排 | 只依赖 domain 端口；一个方法一个用例；不写 SQL |
| ports | Repository、UnitOfWork、StoragePort、SearchPort、AiProvider、CredentialStore、Clock、IdGenerator | 定义在 domain；按业务能力命名 |
| adapters | SQLx、文件系统、FTS5、HTTP、keyring、rmcp | 实现 ports；由组合根注入 |

## 5.2 领域模型原则

- ID 统一 UUID（应用层生成）；时间统一 UTC 存储、界面本地化显示；金额使用最小货币单位整数；比例 / 评分使用确定精度数值。
- 聚合边界按业务一致性单元划分：如内容项目与阶段 / 任务、文案与版本、分镜与镜头、评分运行与评分项 / 证据。
- 领域对象封装状态转换与不变量：版本不可覆盖（修改即新建版本）、来源必填规则、状态机流转合法性、评分权重合计校验等。
- 领域错误使用 thiserror 枚举，错误码稳定（如 PROJECT_NOT_FOUND、VERSION_CONFLICT、APPROVAL_REQUIRED），不依赖界面文案。
- 领域层不直接序列化给前端或 MCP；统一在接口层转换为响应 DTO。

## 5.3 应用服务与用例

- 每个业务模块对外暴露一个或多个 application service；其他模块与接口层只调用这些服务的公开方法。
- 应用服务职责：校验输入 → 加载聚合 → 调用领域规则 → 通过 UnitOfWork 编排事务 → 写 Outbox（如需）→ 返回 DTO 或查询结果。
- 应用服务不直接使用 reqwest、std::fs、sqlx；一切外部能力通过端口注入。
- 每个用例的权限要求、是否高风险、审计动作在服务入口声明或集中配置，接口层不重复判断。

## 5.4 事务边界与 UnitOfWork

- 事务由 UnitOfWork 端口管理：SQLite 适配器基于 SQLx 事务实现；application 通过闭包传入事务上下文（提供各 Repository），成功提交，异常回滚。
- 以下写入必须在同一事务内（与 DATABASE V1.2.13 一致）：创建内容项目及初始阶段 / 任务；创建文案主表及首个版本；创建分镜版本及镜头明细；创建评分运行及全部评分项、证据关联；创建预测运行、特征快照及预测结果；创建发布采集批次及全部指标观测；创建成交及合同明细；审批通过与业务变更记录。
- 事务内禁止：AI 调用、网络请求、文件 IO、转码、哈希、备份等长耗时操作。
- 写事务保持短小；跨多个聚合且必须最终一致的流程通过“任务 + Outbox”推进，而不是长事务。
- 乐观并发：常用实体带 version 或 updated_at 校验，更新冲突返回 CONFLICT 并提示刷新。
- 幂等：写接口支持 idempotency_key（作用域 + 键 + request_hash），同一键不同请求体返回冲突，不复用旧结果。

## 5.5 领域事件与 Outbox

- 在需要保证“业务数据提交与事件发布”一致时，在同一事务写入 outbox_events（字段遵循 DATABASE V1.2：aggregate_type、aggregate_id、event_type、event_version、payload_json、event_status 等）。
- Outbox Dispatcher 由 Worker 定时唤醒或事务后通知；消费同进程 handler：更新 FTS5 索引、写入 notifications、刷新汇总、触发工作流。
- 消费者以 (handler, event_id) 幂等；失败重试并记录 last_error；事件发布可重复。
- 事件只承载已发生事实的最小必要字段，不把大对象塞进 payload；需要时给引用。
- 第一阶段不引入 Kafka / RabbitMQ 等消息中间件。

## 5.6 版本、快照、软删除与审计

- 版本型业务对象（文案、分镜、评分模型、预测模型、Skill、工作流定义等）：新版本插入新行；current_version_id 或有效标志指向当前版本；恢复历史 = 生成新版本。
- 不可变事实表 append-only：评分运行、预测运行、用量记录、审计日志、ai_task_runs / steps；只增不改。
- 快照字段：评分运行保存模型与权重快照；预测运行保存特征快照；AI 用量保存定价快照；工作流运行保存定义版本快照。
- 软删除只用于允许归档的业务对象（deleted_at + 归档状态）；历史事实与审计不软删除。
- 审计：application 统一写入 audit_logs（actor、actor_source、action、object、result_code、correlation_id、request_id）；before / after 快照必须脱敏；审计表只追加。
- 来源记录：外部数据与 AI 推断必须带 source_type / source_ref 或明确标注为推断；不得将 AI 推断写成实际数据。

---

# 第六章：数据访问与存储架构

## 6.1 Repository 与 QueryService

- 每个业务模块的 Repository 接口定义在 domain，按聚合划分（如 ProjectRepository、ScriptRepository、AiTaskRepository）。
- SQLx 实现放在 infra-sqlite；SQL、索引使用、FTS5 细节都封闭在适配器内。
- 读多写少或跨表聚合的列表查询，可使用模块内的 QueryService（只读）直接执行优化查询，但必须位于 infra 适配器，不进入 application 逻辑。
- 数据访问分层：UI → Command → application → Repository / QueryService → adapter → DB；禁止跨层调用。

## 6.2 SQLite 运行参数与连接管理

- 启动设置：WAL 模式、foreign_keys=ON、可配置 busy_timeout（初始建议 5000ms，压测后调整）、合理的 synchronous。
- 单写者：写事务串行（写连接池上限 1 或显式写锁）；读连接池独立；连接池参数在真实 Windows 工作站测量后确定，不写死未经测试的数字。
- 数据库文件只放本地磁盘，不放在 NAS SMB 共享上。
- 长读与大报表避免阻塞写入，必要时异步生成或分页。
- 启动检查 schema 版本；定期或异常退出后执行完整性检查（PRAGMA quick_check / integrity_check）。
- 数据库文件损坏、磁盘空间不足、WAL 异常、锁等待超时均产生可诊断错误码与用户通知，可在系统健康中查看。

## 6.3 迁移机制

- 使用 SQLx Migrations；migrations 目录按编号前缀管理；已成功执行的迁移不可修改。
- database_migrations 记录版本、checksum、执行耗时、应用版本、数据库引擎与错误信息。
- 升级前自动备份数据库；迁移失败不启动业务，引导恢复。
- 破坏性变更采用 expand-and-contract：先加新列 / 新表 → 回填或双读 → 切换读写 → 再移除旧结构。
- 空库初始化与历史库升级必须走同一条迁移链；CI 执行“空库→最新”和“上一版本→最新”的迁移测试。

## 6.4 PostgreSQL 迁移预留

- 业务层与 SQL 都不依赖 SQLite 特性：不使用 rowid、SQLite 专属函数与专属 JSON 语法；逻辑类型按 DATABASE V1.2.2 的类型规范映射。
- FTS5 封装在 SearchPort 后面，PostgreSQL 阶段使用 PG 全文检索或其他搜索实现替换。
- Repository 契约测试一套用例，SQLite 与未来 PostgreSQL 适配器共用；换库前必须先通过契约测试。
- 迁移执行方式遵循 DATABASE V1.2.16：停写迁移、校验、可回退；不做双写。

## 6.5 搜索架构

- SearchPort 提供搜索与索引方法（索引、删除索引、重建）；返回对象类型、对象 ID、标题、摘要、相关度。
- 第一阶段实现：SQLite FTS5 虚表保存搜索文本与 object_type / object_id 映射；由 Outbox 消费者增量更新，支持全量重建命令。
- 中文检索分词方案在实现阶段验证（FTS5 内置分词对中文支持有限，可采用 trigram 或预分词字段）；SearchPort 接口不受实现影响。
- 搜索结果需按权限与模块过滤；空查询返回最近访问或筛选条件，不做全表模糊扫描。

## 6.6 备份与恢复

- 使用 SQLite Online Backup API 或等价一致性机制；备份包含数据库快照、配置、迁移清单与 manifest（哈希、schema 版本、应用版本、文件资产范围）。
- 自动备份（如每日）与强备份（批量操作、迁移前、恢复前）结合；保留策略与加密状态记录在 backup_records。
- 恢复流程：暂停 Worker 与 MCP 写入 → 先备份当前状态 → 校验 manifest 与备份完整性 → 恢复到隔离位置验证 → 替换 / 切换 → 写 restore_records 与 audit_logs → 恢复服务。
- 文件资产备份与数据库备份分开记录范围与状态。

---

# 第七章：文件存储与媒体处理架构

## 7.1 存储抽象

- StoragePort 定义：列出 / 扫描存储根、stat、读取元数据、打开流、计算哈希、检测在线状态。
- 实现：LocalFsAdapter（Windows 本地磁盘 / SSD）与 NasAdapter（用户配置的 NAS / SMB 路径）；差异封装在适配器内。
- 存储根配置存 storage_roots；素材位置存 asset_locations（asset_id、root_id、相对路径、可用状态）；数据库不依赖某台电脑的绝对盘符路径作为唯一定位。

## 7.2 文件索引与引用原则

- 默认只扫描与索引，不复制、不移动用户原始素材；只有用户显式发起“导入 / 复制 / 迁移”才产生文件操作任务。
- 文件身份：asset UUID + 内容哈希（大小、修改时间辅助）；扫描可识别移动 / 重命名并更新位置，不改变 asset_id。
- NAS 离线不等于删除：存储根离线时标记 offline，索引保留；文件操作失败返回 STORAGE_OFFLINE 并支持稍后重试。
- 缩略图与预处理文件写入受管缓存目录，可重建，不存数据库 BLOB。
- 删除素材先检查引用关系（项目引用、分镜引用、发布记录等），再进入待删除流程。

## 7.3 文件操作状态机

- 状态：pending → copying → verifying → completed；失败进入 failed；人工取消进入 cancelled（与 DATABASE V1.2.13 一致）。
- 由 Worker 执行；任务带幂等键与进度；重试不得产生不可控重复副本。
- 删除：先标记待删除 → 检查引用 → 可恢复删除（回收站 / 备份）或确认物理删除 → 更新位置状态。
- 禁止假设“数据库事务回滚会回滚文件操作”：文件系统副作用需独立的补偿与状态推进。
- 同一路径的并发操作需要互斥租约，避免复制 / 删除竞争。

## 7.4 媒体元数据与转码

- FFmpeg、ffprobe 与适合 Rust 的图像库封装在 infra-storage（或独立 media 适配器）；业务层只调用 MediaPort（探测、缩略图、转码任务）。
- 调用外部进程必须使用固定可执行路径与参数数组，不拼接 shell 字符串；设置超时、取消与输出解析。
- 元数据（时长、分辨率、编码、帧率、大小、哈希）写入素材元数据；缩略图生成作为后台任务。
- 媒体处理失败不阻塞素材索引；失败原因可在素材详情与系统日志查看。

## 7.5 NAS 与本地存储的协同

- 扫描与索引可在 NAS 离线时继续使用已有索引；涉及读取文件的预览 / 转码提示离线并支持重试。
- 存储根健康检查（启动时、定时、操作失败后）更新 storage_roots 状态；工作台与系统管理展示。
- 备份与恢复流程不假设 NAS 持续在线；离线时记录待补备份或在恢复校验中标记。

---

# 第八章：AI 协作架构

Creator OS 的 AI 能力采用“双通道并行、同一业务底座”的架构：通道 A 通过 MCP 为外部 AI 客户端提供工具、资源与提示模板；通道 B 由 Creator OS 使用用户配置的 API Key 直接调用 AI 服务商。两条通道共用业务服务、权限检查、审批、审计与任务记录，但执行控制边界不同，不得混为一谈。

## 8.1 双通道 AI 接入架构

**通道 A：外部 AI 客户端接入**

- 支持通过 MCP 协议接入外部 AI 客户端，包括但不限于豆包、腾讯 WorkBuddy 以及其他支持 MCP 协议的 AI 客户端。
- Creator OS 提供 MCP Server，通过 MCP Tools、Resources、Prompts（及版本化 Skills）向外部 AI 客户端提供业务能力。
- 外部 AI 客户端使用自身的账号、模型和权限体系；Creator OS 负责提供业务数据、工具能力和执行接口。
- 不假设所有 AI 客户端都支持相同的 MCP 能力，具体客户端需要逐一验证兼容性。
- Creator OS 不假设能读取外部客户端内部的模型名称、Token、成本与完整对话；无法获得的数据必须为 NULL / unknown，不得推测或伪造记录。
- 传输形态：STDIO 由随应用分发的 mcp-stdio sidecar 桥接到核心服务；HTTP 默认只监听 127.0.0.1，局域网访问需用户显式开启并配置令牌。具体以目标客户端实测为准（PRD T03）。

**通道 B：直接 AI API 接入**

- 支持配置不同 AI 服务商；支持自定义 API 地址、API Key 和模型名称。
- 支持 OpenAI API、Claude API 以及符合兼容协议的其他服务；不同服务商的协议、参数和能力差异通过 Provider Adapter 适配，不假设完全兼容。
- 支持连接测试、启用、停用和 API Key 轮换；支持模型列表和模型用途管理。
- 支持根据不同任务选择不同模型（详见 8.3）；支持调用日志、Token 用量统计和成本统计。
- 在能够获取可靠计价信息时，支持预算管理和费用预警（P2）。
- 支持未来增加新的 AI 服务商，不需要修改核心业务模块。
- 直接 API 为可选能力，不配置 API Key 不影响通道 A 使用；不提供通用聊天界面，只承载结构化 AI 任务、模型配置与调用记录。

**两通道对比**

| 维度 | 通道 A：外部客户端 + MCP | 通道 B：直接 API |
|-|-|-|
| 发起与控制 | 用户在外部客户端发起；模型、上下文与执行由客户端控制 | 用户在 Creator OS 发起任务，由 Creator OS 调度与执行 |
| 协议与传输 | MCP（STDIO / HTTP） | HTTPS + 服务商 API（OpenAI 兼容 / Claude 等） |
| 身份与凭据 | 外部客户端自身账号；Creator OS 只校验本地连接令牌 | 用户配置的 API Key（存 Windows 凭据管理器） |
| 模型与用量信息 | 客户端未暴露则为 NULL / unknown | Provider Adapter 解析 usage 并记录 |
| 失败与重试 | 以客户端侧重试为主；Creator OS 记录已知调用与结果 | Worker 按任务策略重试，保留每次 run 与 step |
| 共同点 | 经同一 application 服务、同一审批与审计 | 同左 |

## 8.2 AI Provider Adapter 设计

新增 AI Provider Adapter 模块，作为 infra-ai 适配器实现；与业务模块解耦，统一不同 AI 服务商的接入方式与模型调用接口。

- **端口定义（domain）：** AiProvider trait 统一 chat / completion、流式调用（按需）、列出模型、健康检查；请求与响应使用内部统一结构，不透传服务商原始对象。
- **首批适配器：** OpenAI 兼容协议适配器（覆盖 OpenAI 及兼容服务）与 Claude API（Anthropic Messages）适配器。
- **ProviderRegistry：** 按 protocol_type 管理适配器工厂；ai_providers.protocol_type 指向具体适配器代码；Provider 类型支持 hosted_api、compatible_api、local_endpoint。
- **统一职责：** 处理不同服务商的请求参数与返回格式；处理超时、重试、限流和异常；记录模型调用信息；统计 Token 用量和调用成本；为未来新增服务商提供标准接口。
- **错误分类：** 认证失败、限流、超时、参数错误、内容过滤、服务不可用、未知错误；输出稳定 error_code，并区分可重试与不可重试。
- **用量与成本：** 解析 input_tokens、output_tokens、cached_input_tokens、reasoning_tokens、total_tokens；缺失字段为 NULL；按 ai_provider_models 的价格快照估算 estimated_cost_minor；未知价格不按 0 处理。
- **健康检查：** 调用轻量接口测试连接，结果写入 ai_provider_health_checks，不保存认证头与密钥。
- **安全边界：** API Key 只在适配器内部通过 CredentialStore 取用；返回给应用层与前端的结果不包含密钥。
- **调用关系：** 文案创作、分镜分析、内容评分、研究分析等业务模块不直接依赖某一家 AI 服务商，而是通过统一的 AI 调度层（AiDispatchService）调用模型能力。

```rust
pub trait AiProvider: Send + Sync {
    fn protocol_type(&self) -> &'static str;
    async fn complete(&self, request: AiRequest)
        -> Result<AiResponse, AiProviderError>;
    async fn list_models(&self) -> Result<Vec<ProviderModel>, AiProviderError>;
    async fn health_check(&self) -> Result<HealthCheckResult, AiProviderError>;
}
```

选型建议：内部自研 trait + 注册表；可参考 Rust 生态成熟的多 Provider 抽象库实现细节，但业务层只依赖自己的端口，避免被第三方类型渗透。

## 8.3 AI 模型路由与任务分配

系统支持根据任务类型选择模型，同时支持用户手动指定模型与按预设规则路由；模型选择规则不写死在业务代码中。

- **路由表：** ai_model_routes 保存 route_code、task_type、purpose、provider_id、model_id、priority、is_default、route_config_json、status；一个任务用途只能有一个有效默认路由。
- **任务类型示例：** 深度研究（长文本分析与复杂推理）、文案创作（语言表达与内容创作）、分镜分析（视觉理解）、内容评分（结构化分析）、数据分析（数据分析和逻辑推理）。
- **路由选择顺序：** ① 用户本次显式指定模型（仍校验可用性与权限）→ ② 匹配 task_type + purpose 的有效默认路由 → ③ 全局默认模型 → ④ 无可用路由时任务失败并给出“未配置模型路由”的明确错误，不静默换模型。
- **路由决策快照：** 每次 ai_task_runs 写入 connection_snapshot_json（含 provider、model、protocol_type、价格快照引用、路由来源）；后续修改路由不改变历史任务事实。
- **能力校验：** 校验模型 supported_capabilities_json 是否满足任务要求（如视觉理解、长上下文、JSON 输出）；不满足时拒绝路由并提示。
- **可扩展参数：** route_config_json 保存温度、最大输出、超时等参数；优先级与回退策略由 AI 调度层按配置执行。
- **模型目录：** 用户手动维护或由适配器列出模型；保存 ai_provider_models 的价格、上下文窗口等信息及 pricing_updated_at，未知字段留 NULL。

## 8.4 API Key 安全管理

1. **安全存储：** Windows 桌面端优先使用 Windows 凭据管理器或系统安全存储能力，通过 CredentialStore 端口 + keyring 适配器访问；未来其他操作系统使用 os_keychain、secret_service 等对应适配器。
2. **只存引用：** SQLite 只保存凭据引用、服务商信息和必要元数据（ai_credentials_refs：secure_storage_type、secure_storage_ref、credential_status、last_verified_at、last_error_code）；禁止保存 api_key、secret_value、明文 token。
3. **读取边界：** 只有 Provider Adapter 在发起调用时通过 CredentialStore 读取密钥；普通 MCP 工具、业务查询与前端查询不得直接读取 API Key。
4. **前端遮蔽：** 界面只显示“已配置 / 未配置”与凭据状态，不明文回显；录入或轮换时通过专用设置区经 IPC 传给 Rust 核心，不进入前端全局状态、不写入日志。
5. **日志脱敏：** 日志、审计、错误消息、诊断包禁止输出完整 API Key、Authorization 头与完整 secure_storage_ref。
6. **权限控制：** API Key 的新增、修改、删除和轮换只能由本地用户在系统管理 / AI 工作台设置中操作，必须经过权限控制；AI 客户端与 MCP 工具无此权限；所有变更写 audit_logs。
7. **轮换与删除：** 更新时先写入新密钥并健康检查成功，再替换引用；删除时先确认没有 Provider 引用，再调用凭据适配器清理实际凭据，保留必要的脱敏审计记录。
8. **导出：** 数据导出与备份清单不包含密钥值；导出的设置文件只带 secure_storage_ref 或脱敏占位。

## 8.5 AI 接入原则

- Creator OS 不依赖自建大模型，也不强制使用付费模型 API。
- 系统优先支持外部 AI 客户端通过 MCP 接入，同时预留用户自有 API Key 的直接调用能力。
- 直接 API 接入为可选功能，用户可以自行决定是否配置、使用哪些模型以及承担相应费用。
- 第一阶段不要求完整实现直接 API 调用系统，但必须在架构和数据库层面预留扩展能力。
- 阶段安排：P0 完成架构与数据模型预留、AI 接入抽象层基础设计、MCP 基础服务与 AI 任务记录；P1 完善 MCP 工具、Provider 管理、API Key 配置、至少一个直接 API Provider 接入验证、模型选择与任务分配、Token 用量统计；P2 扩展更多服务商、路由策略、成本分析与预算预警。
- 不控制外部客户端的模型与执行过程；不伪造无法获得的模型、Token 与成本数据。
- 业务数据写入始终经授权业务接口与人工确认规则；AI 默认“建议优先、写入需确认”。

## 8.6 AI 任务执行与用量记录

- 数据链：ai_tasks（业务任务）→ ai_task_runs（每次执行或重试）→ ai_task_steps（步骤）→ ai_task_artifacts（产出物引用）→ ai_tool_calls（工具调用）。
- 任务状态采用 UI/UX 7.3 的定义：待提交、已提交、执行中、等待用户输入、待审核、已接受、已拒绝、执行失败、已取消；run 与 step 记录各自状态与时间。
- 每次重试创建新的 run，不覆盖旧 run；幂等键在任务作用域内唯一。
- 用量记录写入 ai_usage_records：usage_source（provider_reported / estimated / unknown）、各类 Token 字段、estimated_cost_minor / actual_cost_minor、currency_code、pricing_snapshot_json；未知字段必须为 NULL。
- 通道 A（MCP）无法从外部客户端得到用量时不创建虚构记录；确需统计时写入 usage_source = unknown 的明确未知记录。
- 预算与费用预警属于 P2：基于 ai_usage_records 与当前价格快照估算，不承诺未经服务商确认的实际账单。

## 8.7 AI 操作审批与权限

- 区分两个审批概念：ai_task_approvals 用于产出物审核（pending、accepted、partial_accepted、rejected）；ai_approvals 用于执行前操作审批（pending、approved、rejected、expired、cancelled、destroyed）。
- 高风险操作（执行前必须审批）：覆盖现有文案、修改已发布内容的历史记录、创建或修改分镜关键数据、修改评分模型权重、修改预测模型参数、删除重要资料、执行发布相关操作、批量写入与其他不可逆操作。
- 审批绑定 task_id、task_run_id、operation_type、target_object_type、target_object_id、proposed_change_reference 与审批日期 approval_date；审批通过后拟执行内容发生变化则原审批失效并重新审批；审批记录按本地日期归属今日 / 历史，跨日自动流转，历史中超过 7 天未审核的记录自动销毁。
- 执行时校验：审批记录未被销毁、状态为 approved、拟执行内容哈希一致、当前用户具备操作权限；审批不按时间过期；审批通过不豁免格式与业务规则校验。
- 低风险操作在用户授权后可自动执行（如创建普通任务、新增资料记录、添加标签、生成草稿），但仍写审计与任务记录。
- AI 主体与用户主体区分：审计记录 actor_source（user / ai_mcp / ai_direct_api / system）；MCP 与直接 API 没有本地用户会话时按 AI 代理身份审计。

## 8.8 MCP 服务边界（概要）

- MCP Server 是接口适配器，不包含业务规则；工具、资源、提示模板的实现只做参数校验 → 调用 application 服务 → 输出 DTO。
- 工具、资源的详细清单、Schema 与版本管理在 MCP_SPEC 中定义；本架构只约束边界与传输（详见第十章）。
- Skills 与工作流模板作为版本化内容管理，不在代码中硬编码；内容哈希与版本不可覆盖。

## 8.9 AI 服务运行边界

- AI 调用全部由 Worker 执行，不占用 UI 线程；并发受队列并发上限控制。
- 单机单用户阶段不提供多租户 AI 配额；保留预算控制字段与数据结构，多用户阶段启用。
- 外部客户端断开或 Provider 不可用时，任务记录明确失败原因并支持重试；不丢失输入快照。

---

# 第九章：工作流与任务调度架构

## 9.1 任务分类

| 类型 | 执行方式 | 示例 | 记录载体 |
|-|-|-|-|
| 同步交互 | command 内即时完成（限短操作） | 查询、简单写入、校验 | 无独立任务表 |
| 后台任务 | background_jobs + Worker | 扫描、哈希、转码、备份、报告生成 | background_jobs |
| AI 任务 | ai_tasks / runs + Worker | 直接 API 任务、MCP 已知任务留痕 | ai_tasks 与 ai\_\* 表 |
| 工作流 | workflow_definitions / runs / step_runs | 多步骤编排流程 | workflow_runs、workflow_step_runs |

## 9.2 后台任务队列模型

- 表 background_jobs 字段（DATABASE V1.2）：job_code、queue_name、idempotency_key、job_status、progress、input_json、result_json、error_code、error_message、attempt_count、max_attempts、next_retry_at、locked_at、locked_by、heartbeat_at、cancel_requested_at、created_at、started_at、completed_at。
- 领取：使用单条 UPDATE ... WHERE 条件（job_status = pending 或租约超时）把任务置为 running 并写 locked_by / locked_at / heartbeat_at，保证多 Worker 并发下唯一领取。
- 租约回收：Worker 定期心跳；心跳超时（进程崩溃）后任务可被重新领取，attempt_count 增加。
- 重试：next_retry_at 控制退避；max_attempts 设上限；不可重试错误直接 failed。
- 取消：设置 cancel_requested_at，Worker 在步骤边界检查并进入 cancelled。
- 索引：按 (job_status, next_retry_at)、(queue_name, job_status) 与队列幂等键建立索引，以 DATABASE V1.2 第 18 章为准。

## 9.3 Worker 运行时

- 运行在 Rust Core 的 Tokio 运行时内；按 queue_name 分配并发额度（如 default、ai、media、backup）。
- Worker 不使用全局大锁；通过数据库租约与原子状态更新协调。
- 优雅退出：停止领取新任务 → 等待运行中任务到安全点或标记可回收 → checkpoint WAL → 关闭连接池。
- 崩溃恢复：重启后先回收超时租约任务，再开始领取。
- 进度推送：写入 progress 并通过 Tauri 事件 / Channel 通知前端；前端断线后可通过任务查询恢复显示。

## 9.4 工作流引擎

- workflow_definitions 与 workflow_runs 分离：定义变更创建新版本；run 保存 definition_version_id 或完整定义快照。
- workflow_step_runs 关联 workflow_run_id，并对 (workflow_run_id, step_code, attempt_number) 建唯一约束；每次重试保留 attempt。
- 第一阶段支持顺序步骤与条件分支：步骤类型包括调用 application 服务、等待人工审批或输入、创建 AI 任务、发送通知、等待事件或定时。
- 工作流由 Worker 驱动；等待状态持久化在数据库，进程重启后可继续。
- 不引入外部工作流引擎；后续确有需要再评估。

## 9.5 调度触发与时间

- 触发来源：用户界面操作、Outbox 事件、应用运行期间的本地定时器、重试到期。
- 第一阶段不保证应用未运行时的定时任务；相关任务在下次启动后按补跑策略执行（记录 last_run、幂等）。
- 所有调度时间以 UTC 存储，界面按本地时区展示。

## 9.6 幂等、重试与错误

- idempotency_keys 表：UNIQUE(scope, idempotency_key)；request_hash 不同则拒绝并返回冲突。
- 任务重试策略按任务类型配置：最大次数、退避基数、是否指数退避、哪些错误码可重试。
- 外部副作用（调用 AI、写文件、发送通知）必须可幂等或可补偿；失败保存错误码与可恢复上下文。
- 超时：AI 调用、媒体处理、文件操作分别设超时；超时归入可重试错误分类。

---

# 第十章：MCP 服务架构

## 10.1 定位与责任划分

- MCP Server 属于接口层适配器：负责协议处理、参数校验、工具 / 资源 / 提示模板的描述与发现；不包含业务规则，不访问数据库，不直接读写文件。
- 外部客户端负责模型选择、对话上下文、任务规划与执行过程；Creator OS 负责业务数据、业务规则、权限、审批、审计与结果校验。
- 任何 MCP 调用都以 AI 代理身份记录在 ai_tasks、ai_tool_calls 与 audit_logs 中（能关联到任务时）。

## 10.2 MCP 组成

- **Tools：** 对应业务动作（查询内容项目、创建选题、查询素材、创建研究任务、查询研究报告、保存文案、创建分镜、执行评分、执行预测、记录发布数据、生成复盘报告等）；工具定义包含名称、描述、input_schema、output_schema、权限、风险级别、版本。
- **Resources：** 只读资源（账号定位、历史脚本、研究资料、评分规则、历史数据、项目背景），通过 URI 模板暴露；不返回密钥与内部敏感配置。
- **Prompts：** 标准任务提示模板（选题研究、学术核查、文案创作、分镜设计、内容评分、内容预测、视频复盘、竞品分析等），模板版本化、可配置。
- **Skills：** 规范与提示模板内容，以版本化内容项管理；skill 内容哈希与版本号不可覆盖。
- **工具注册表：** 代码注册工具，数据库 mcp_tools 保存发现时的定义快照（UNIQUE(server_id, tool_name, version)）；工具定义变化需新增版本。

## 10.3 传输方式

- **STDIO：** 随应用分发的 creator-os-mcp sidecar 二进制（Tauri externalBin）。外部客户端拉起 sidecar → sidecar 读取运行中核心服务的本地端点描述（端口、随机令牌、协议版本）→ 把 stdio 的 JSON-RPC 帧转发到核心服务；核心服务不可达时返回明确错误，不自行启动应用、不修改数据。
- **HTTP：** Rust Core 内按需启动 MCP Streamable HTTP 端点；默认只绑定 127.0.0.1，默认关闭，用户在系统管理 / MCP 设置中开启后才能使用。
- **局域网访问：** 仅当用户显式开启时绑定局域网地址；必须启用认证令牌与来源白名单，记录连接与调用审计；界面给出安全提示。
- **实测要求：** 具体传输方式能否被目标客户端支持以实测为准（PRD T03）；文档与设置界面不得宣称未经验证的兼容性。

## 10.4 本地桥接与运行描述

- 核心服务启动后生成运行时描述文件（应用数据目录下 runtime/mcp_bridge.json）：pid、监听端口、随机令牌、协议版本、启动时间；文件权限限制为当前用户可读写。
- sidecar 每次启动读取该文件并建立回环连接；令牌每次应用启动重新生成，应用退出时文件失效。
- 回环端点只接受本机连接并校验令牌；请求带 request_id 与客户端标识，便于审计关联。

## 10.5 工具权限与审计

- 工具注册表声明权限级别：read（只读查询）、write（创建 / 修改业务数据）、high_risk（需执行前审批）。
- 设置中可逐项启用 / 停用工具（mcp_tools.tool_status）；未启用的工具调用返回 PERMISSION_DENIED。
- 写操作仍按业务规则校验与审批；工具本身不得绕过 application 层的权限校验。
- 调用记录写入 ai_tool_calls：tool_name、tool_source、tool_definition_version、参数摘要、结果摘要、状态、错误码；完整敏感参数不落库。
- 按客户端 / 工具设置每分钟调用上限，防止外部客户端循环调用拖垮系统；超限返回明确错误。

## 10.6 协议版本与兼容

- 使用官方 Rust SDK rmcp 实现 MCP Server 与 stdio、Streamable HTTP 两种传输。
- 协议版本在 initialize 阶段协商；工具 schema 带版本快照；向后兼容的字段变更不改变工具名。
- 客户端兼容矩阵由 ai_clients 表记录（client_type、connection_type、capabilities_json、connection_status）；未验证的能力标记 unknown。

---

# 第十一章：搜索与检索架构

## 11.1 SearchPort 接口

- 提供搜索、索引文档、删除索引、重建索引方法；返回 document_type、object_id、title、snippet、rank、updated_at。
- scope 与 14 个一级模块对齐（项目、选题、素材、研究、脚本、评分、预测、运营分析、实验、商业、知识库、AI 等）；不返回无权访问的对象。

## 11.2 FTS5 实现

- 虚表字段：document_type、object_id、project_id、title、body、tags、updated_at；与业务表通过类型 + ID 关联，不复制完整业务数据。
- 索引更新由 Outbox 消费者的 IndexHandler 完成：事件幂等 upsert / delete；系统管理可执行全量重建。
- 查询支持按类型、项目、时间筛选；排序按相关度或更新时间；高亮摘要由 FTS5 snippet 生成。
- 中文分词方案在实现阶段评估并压测；索引失败不影响业务写入，可重建。

## 11.3 索引一致性

- 业务写入成功即视为事实；搜索索引为最终一致，事件重试直到成功。
- 对账任务可比较索引数量与业务表数量（抽检或全量）；索引重建期间界面可提示“索引重建中”。

## 11.4 语义检索预留

语义检索 / 向量检索不进入 P0 / P1；SearchPort 保留实现替换空间。未来可增加 embedding 记录与向量索引适配器，不改变调用方。

---

# 第十二章：安全架构

## 12.1 信任边界

| 边界 | 信任等级 | 约束 |
|-|-|-|
| 本地用户 | 最高 | 拥有本机数据完全权限；仍不能绕过审计与审批记录 |
| WebView 前端 | 受限 | 只能通过 capability 白名单的 Tauri command 访问系统；不直接访问 DB / 文件系统 |
| MCP HTTP / sidecar 客户端 | 受限 | 需令牌认证；工具级权限与审批；调用留痕 |
| 外部模型服务 | 外部 | 只发送完成任务所需的最小上下文；不发送 API Key、凭据引用与其他服务商密钥 |
| 外部 AI 客户端 | 外部 | 通过 MCP 获取授权能力；不能读取密钥与内部配置 |

## 12.2 进程与 IPC 安全

- Tauri capabilities 按窗口与命令最小授权；不启用 remote domain；禁用不使用的插件。
- 前端内容安全策略（CSP）限制脚本与外部资源；不把远程页面加载进主窗口；外部链接用系统浏览器打开。
- commands 对所有入参做类型与范围校验；禁止把用户输入拼进 SQL、文件路径或命令行。
- 事件与 Channel 不传递密钥、凭据引用完整值或未脱敏的敏感数据。

## 12.3 凭据与密钥

- 详见 8.4。本地设置界面录入的 API Key 经 IPC 传给 Rust 核心后立即写入 Windows 凭据管理器；命令返回只含 credential_status 与掩码。
- 开发 / 测试环境不得使用生产密钥；日志与诊断包导出前执行脱敏规则。

## 12.4 文件与路径安全

- 所有文件路径在 storage_roots 允许范围内规范化校验；拒绝路径穿越（..）与不安全的 UNC 设备路径。
- 数据库中的文件引用一律校验根 ID + 相对路径；不使用来自文件的元数据拼接命令参数。
- FFmpeg / ffprobe 使用固定可执行文件与参数数组，超时与资源限制生效。
- 导入外部文件时校验类型与大小；不自动执行文件中的脚本或宏。

## 12.5 网络与监听

- 默认无入站监听；MCP HTTP 默认关闭，开启后默认仅 127.0.0.1。
- 开启局域网访问需用户显式操作，启用认证令牌与来源白名单，并记录安全审计；不提供匿名访问。
- 出站网络仅限用户配置的 AI Provider 地址与必要的更新检查；不发送业务数据到未配置的服务。
- TLS 证书校验不可关闭；代理设置由系统配置或应用设置决定。

## 12.6 数据与审计

- 本地数据库文件权限继承当前用户目录；备份可选加密（encryption_status 记录）。
- 审计表 append-only；普通用户不能修改或删除；敏感 before / after 快照脱敏。
- 数据导出（JSON / Markdown）不包含密钥、凭据引用完整值或会话令牌。
- 单用户阶段权限模型简化，但 application 层保留权限检查入口，为未来多用户与角色权限留扩展点。

---

# 第十三章：错误处理与可观测性

## 13.1 错误分类与错误码

| 层级 | 类型 | 示例错误码 | 处理方式 |
|-|-|-|-|
| 领域层 | DomainError | PROJECT_NOT_FOUND、VERSION_CONFLICT、INVALID_STATE、APPROVAL_REQUIRED | 不吞错，向上返回 |
| 应用层 | AppError | VALIDATION_FAILED、PERMISSION_DENIED、NOT_FOUND、CONFLICT、STORAGE_OFFLINE、AI_PROVIDER_ERROR | 映射为统一 IPC / MCP 错误 |
| 适配器层 | AdapterError | DB_BUSY、DB_CORRUPT、PROVIDER_TIMEOUT、PROVIDER_RATE_LIMITED、CREDENTIAL_NOT_CONFIGURED | 归类为可重试 / 不可重试 |
| 接口层 | ErrorDto | { code, message, details?, trace_id } | 前端按 code 映射提示 |

- 错误码稳定、可文档化；新增错误码须进入错误码清单；不在 UI 显示技术堆栈。
- 内部错误用 tracing 记录完整上下文（脱敏）；对外只返回安全 message。

## 13.2 日志

- 结构化日志字段：时间（UTC）、级别、模块、事件、correlation_id、request_id、actor_source、耗时、错误码。
- 敏感信息脱敏清单：API Key、Authorization 头、凭据引用完整值、用户隐私字段、完整原始提示词（默认只记摘要或引用）。
- 日志分级与轮转：system_logs 表 + 文件日志；级别可在设置中调整；保留策略防止无限增长。
- 前端错误经统一通道进入日志体系，并携带错误码与 trace_id。

## 13.3 审计

- 审计对象：所有业务写操作、审批、凭据变更、权限变更、备份恢复、数据库迁移、AI 写入、MCP 写工具调用。
- 字段：actor_id、actor_source、action、object_type、object_id、result_code、correlation_id、request_id、before / after 脱敏摘要、created_at。
- 审计只追加；查询入口在系统管理与 AI 工作台操作记录。

## 13.4 健康检查与诊断

- 系统健康面板检查项：数据库连接与完整性、schema 版本、磁盘空间、存储根在线状态、Worker 心跳、MCP 服务状态、AI Provider 最近一次健康检查。
- 诊断包导出：脱敏日志、配置摘要、迁移记录、系统信息；不包含密钥与完整业务数据。
- 崩溃或异常退出：启动时执行完整性检查并记录事件，提示查看诊断。

---

# 第十四章：配置与版本管理

## 14.1 配置分类与优先级

- 数据库 system_settings：业务配置、默认值、开关（MCP 开关、AI 路由等）；修改写审计。
- 本地配置文件：仅启动必需项（数据目录、实例锁等）；不放密钥。
- 环境变量：仅开发与测试使用（日志级别、数据库路径覆盖）；安装后的生产环境不使用环境变量配置业务。
- 密钥 / 凭据：只存系统安全存储（见 8.4）。
- 优先级：显式用户设置（数据库）> 配置文件默认值；环境变量仅覆盖开发环境。

## 14.2 应用版本与 Schema 版本

- 应用版本使用 SemVer（主.次.修订）；数据库 schema 版本由 migrations 链唯一确定。
- database_migrations 记录 version、checksum、execution_duration_ms、error_code、app_version、database_engine。
- 启动校验 schema 版本：低于当前应用要求则执行迁移；高于当前应用支持（应用降级）则拒绝启动并提示。

## 14.3 升级流程

1. 停止 Worker 新任务领取与 MCP 写入，等待短事务结束。
2. 自动备份数据库并生成备份清单。
3. 执行待应用迁移（每个迁移事务化）。
4. 校验 schema、quick_check 与关键配置。
5. 成功则记录迁移与审计并恢复服务；失败则回滚该迁移，提示恢复备份并保留诊断信息。
6. 升级后首次启动检查搜索索引等派生数据是否需要重建。

## 14.4 配置修改与生效

- 影响运行时的配置（Worker 并发、MCP 开关、AI 路由等）通过应用服务修改、写审计，并通知运行时组件重新加载。
- 敏感配置不提供明文导出；配置导出为 JSON 时执行键白名单与脱敏。

---

# 第十五章：性能与资源

## 15.1 性能目标（对齐 PRD 17.1）

| 指标 | 目标 |
|-|-|
| 冷启动 | ≤ 3 秒 |
| 常规页面切换与操作响应 | ≤ 200 毫秒 |
| 10 万条素材检索 | ≤ 1 秒 |
| 10 万条指标记录统计查询 | ≤ 800 毫秒 |
| 1,000 条分镜保存 | ≤ 1 秒 |
| 1,000 条分镜画面渲染 | ≤ 2 秒 |
| AI 任务提交响应 | ≤ 300 毫秒 |
| 稳定运行 | ≥ 24 小时 |
| 崩溃率 | ＜ 每 7 天 1 次 |

以上为产品级目标；具体达成需在目标 Windows 工作站上压测验证，未经验证的数值不作为硬性承诺（DATABASE V1.2.14）。

## 15.2 性能设计策略

- 查询：按业务入口建索引（见 DATABASE V1.2 第 18 章）；列表分页 / 游标；避免全表扫描与 N+1 查询（应用服务批量查询）。
- 大列表与图表：前端虚拟滚动、按需加载；聚合查询走汇总表 / 物化统计，实时统计走 SQLite 索引查询。
- 写入：短事务、批量提交、WAL；避免在事务内做外部 IO。
- 后台：耗时操作全部交给 Worker；并发上限按队列配置；避免启动时集中全量扫描。
- 缓存：前端查询缓存 + 后端短期只读缓存（按需）；不缓存事实写入。
- 资源：大文件流式读取 / 哈希；缩略图按需生成并复用，不常驻内存。

## 15.3 启动与资源占用

- 启动顺序优化：先打开窗口与关键数据，再后台执行健康检查与索引补齐（异步）。
- 只启动一个 Rust 核心进程 + WebView；Worker 在同一进程内，不额外常驻子进程（mcp-stdio 仅被外部客户端拉起时运行）。
- 空闲时低 CPU；定时任务间隔合理；日志与缓存的磁盘占用有上限与清理策略。
- 不将大型二进制或本地模型内置到安装包；AI 能力走外部服务或用户配置。

---

# 第十六章：测试与质量保障

## 16.1 测试分层

| 层级 | 测试对象 | 方式 | 说明 |
|-|-|-|-|
| 领域单元测试 | 实体、值对象、规则、状态机 | 纯 Rust 单测，无 DB | 覆盖不变量与错误码 |
| 应用服务测试 | 用例、权限、事务编排 | 内存 fake ports | 不依赖真实数据库与网络 |
| 仓储契约测试 | Repository 实现 | 同一套用例对 SQLite（未来 PostgreSQL）执行 | 换适配器前必须通过 |
| 迁移测试 | migrations | 空库→head、上一版本→head、失败恢复 | CI 执行 |
| IPC 契约测试 | Tauri commands 与 TS 绑定 | tauri-specta 生成 + 编译检查 | 防止前后端类型漂移 |
| MCP 契约测试 | tools / resources / prompts | Schema 校验 + 调用 application fake | 校验权限与错误输出 |
| 集成测试 | 关键业务链路 | 临时数据目录 + 真实 SQLite + 测试 Worker | 不连接真实 AI 服务 |
| 端到端冒烟 | 核心流程 | Tauri 应用自动化或手工脚本 | 新建项目→AI 任务→审批→写回 |

## 16.2 测试环境与数据隔离

- 测试使用独立临时目录与临时 SQLite 数据库；不读取用户真实数据。
- 外部服务（AI Provider、MCP 客户端）使用 stub 适配器；不把真实 API Key 写入测试。
- 测试结束后清理临时目录。

## 16.3 质量门槛

- 提交前：cargo fmt --check、cargo clippy、tsc --noEmit、ESLint、单元测试。
- CI 必跑：Rust 测试、迁移测试、前端测试、依赖方向检查（禁止 domain 引入基础设施 crate、禁止 application 引入 infra 实现）。
- 架构规则守护：用 cargo tree 或自定义脚本检查依赖；违反即失败。
- 数据库约束测试：外键、唯一约束、部分唯一索引（默认路由）在迁移后验证。

## 16.4 验收映射

- PRD 19.2 数据验收 → 版本、来源、不可覆盖等测试用例覆盖。
- PRD 19.3 AI 验收 → 双通道留痕、审批失效、Key 不落库、NULL 不虚构等用例覆盖。
- PRD 19.4 系统验收 → 备份恢复、NAS 离线索引保留、重启恢复等用例覆盖。

---

# 第十七章：部署与运维架构

## 17.1 安装、目录与组件

- 安装包：Tauri bundler 生成 Windows 安装程序；同时安装桌面应用与 mcp-stdio sidecar 二进制。
- 运行环境：Windows 10 / 11，WebView2 运行时（缺少时引导安装）。
- 应用数据目录：SQLite 数据库、日志、运行时描述文件、受管缓存、备份清单。
- 用户文件：保留在原位或用户配置的存储根（本地磁盘 / NAS），不受安装目录影响。
- 单实例：启动时获取单实例锁；重复启动聚焦已有窗口。

## 17.2 启动与关闭顺序

**启动顺序：**

1. 单实例检查 → 加载配置 → 打开数据库（WAL、外键、busy_timeout）。
2. schema 版本检查与迁移（必要时先备份）。
3. 初始化应用服务与适配器，装配 AppServices。
4. 启动 Worker（先回收过期租约）。
5. 按配置启动 MCP HTTP（默认关闭或仅回环）并写入运行时描述文件。
6. 创建主窗口并恢复上次会话；NAS 远程连接、健康检查与索引补齐在后台进行，不阻塞启动，连接失败时在状态栏显示离线状态。

**关闭顺序：**

1. 停止领取新任务并通知 Worker 优雅退出。
2. 关闭 MCP 监听并清理运行时描述文件。
3. checkpoint WAL、关闭连接池。
4. 退出进程。

## 17.3 备份、恢复与运维

- 备份策略与恢复流程见 6.6；备份入口在系统管理；恢复属于高风险操作，需确认与审计。
- 日志轮转与清理；诊断包导出；数据库完整性检查计划（启动时 + 定期）。
- 升级与降级遵循 14.2 / 14.3；降级只允许在兼容 schema 范围内，超出则提示恢复备份。

## 17.4 运维边界

- 第一阶段不提供独立后台服务或系统服务常驻；应用未运行时不做定时任务与网络监听。
- 不自动上传遥测；错误报告由用户主动导出诊断包。

---

# 第十八章：扩展与演进的架构

## 18.1 新增 AI 服务商与模型

- 新增服务商：注册 ai_providers → 配置凭据引用 → 健康检查 → 在 ai_provider_models 增加模型 → 配置 ai_model_routes；无需修改业务模块。
- 新增协议：在 infra-ai 增加实现 AiProvider trait 的适配器，并在 ProviderRegistry 注册 protocol_type；domain 与 application 不变。
- 新增模型能力：在 supported_capabilities_json 声明能力，路由校验自动生效。

## 18.2 新增评分 / 预测模型与计算模块

- 评分 / 预测模型通过模型注册与版本表管理；算法实现放在独立端口（ScoringEngine / PredictionEngine）后；业务层只传输入快照、取输出与依据。
- 需要 Python 等独立计算时，用子进程适配器实现同一端口，不改变调用方与数据模型。
- 模型版本、权重、参数变更均新建版本并记审计；回测与校准不改历史运行。

## 18.3 新增业务模块

1. domain 模块（模型 / 规则 / 端口）→ application 服务 → infra-sqlite 仓储与迁移。
2. 注册 Tauri commands 与（如需）MCP tools。
3. 前端增加 route 与 FSD slice。
4. 更新模块清单与所有权表，纳入 DATABASE 文档。

新模块禁止修改其他模块的表，只通过对方 application 服务交互。

## 18.4 SQLite → PostgreSQL

1. 实现 infra-postgres crate 并通过 Repository 契约测试。
2. 在组合根切换数据源。
3. 按 DATABASE V1.2.16 的停写迁移流程迁移数据，并保留 SQLite 备份。

SearchPort、UnitOfWork、迁移 runner 均已抽象，不绑定 SQLite。

## 18.5 手机端与多设备

- 手机端不直连 SQLite；通过统一业务服务 API（本机 / 局域网 HTTP 服务暴露 application 层 JSON 接口）访问，认证与权限后续设计。
- 保留 devices、sync_jobs 表与同步游标设计；第一阶段不实施同步。
- 多端访问需保证同一时间只有一个写主库（单写者），同步策略另行设计。

## 18.6 多用户与权限

- DATABASE 已预留 users、roles、permissions、user_roles 结构；第一阶段单用户仍保留 actor_source 与操作审计。
- 权限检查入口集中在 application 服务；界面仅做展示级隐藏，最终以服务端校验为准。

---

# 第十九章：架构决策记录（ADR）

| 编号 | 决策 | 理由 | 状态 |
|-|-|-|-|
| ADR-001 | 采用模块化单体 + 端口与适配器分层 | 单机单用户、单库强事务、可替换点多（DB / 存储 / 搜索 / AI），避免分布式复杂度 | 已采纳 |
| ADR-002 | Tauri 2 + Rust 核心服务 + React / TS 前端；数据库只由 Rust Core 访问 | 已确认技术基线；Tauri 安全模型隔离 WebView 与系统能力 | 已采纳 |
| ADR-003 | SQLite + SQLx + Repository / UnitOfWork + SQLx Migrations | 第一阶段本地单文件；保留 PostgreSQL 迁移；事务边界可控 | 已采纳 |
| ADR-004 | 第一阶段不引入微服务与消息队列 | 无独立部署需求；Outbox + 后台 Worker 满足异步与最终一致 | 已采纳 |
| ADR-005 | 跨模块副作用采用事务性 Outbox + background_jobs | 保证业务与事件一致性；可重试、可恢复、可审计 | 已采纳 |
| ADR-006 | AI 采用双通道（MCP 外部客户端 + 直接 API），业务层统一经 AI 调度层与 Provider Adapter | 不绑定单一模型；不依赖自建模型；可追溯 | 已采纳 |
| ADR-007 | MCP 传输：STDIO 通过 sidecar 桥接；HTTP 默认仅回环，局域网需显式开启与令牌 | 兼容外部客户端；避免默认网络暴露 | 已采纳 |
| ADR-008 | API Key 只存 Windows 凭据管理器，数据库只存凭据引用 | 满足不落明文要求；轮换与审计可控 | 已采纳 |
| ADR-009 | 本地优先、单写者；第一阶段不做 CRDT / 多端同步 | 产品为单机桌面；手机端后续经统一服务 API | 已采纳 |
| ADR-010 | 文件默认原地引用，不复制不移动；文件操作独立状态机 | 避免素材库复制膨胀；与数据库事务解耦 | 已采纳 |
| ADR-011 | 前端采用 FSD 分层与类型化 IPC 边界 | 14 个一级模块的大型界面需要稳定边界与可维护性 | 已采纳 |

---

# 第二十章：架构约束清单（禁止事项）

- 禁止 UI 或 MCP 工具直接访问 SQLite、文件系统或 Repository 实现。
- 禁止在 domain 引入 sqlx、tokio、tauri、reqwest、keyring、rmcp 等基础设施依赖。
- 禁止在 application 中写 SQL 或直接调用 reqwest、std::fs。
- 禁止跨模块直接查询或写入对方数据表。
- 禁止在数据库事务中执行 AI 调用、网络请求、文件 IO、转码、哈希、备份。
- 禁止覆盖历史版本、修改或删除审计记录、修改 append-only 事实表。
- 禁止在 SQLite、日志、导出文件、诊断包中出现 API Key 明文或完整凭据引用。
- 禁止 AI / MCP 工具修改 API Key、凭据或绕过审批。
- 禁止把外部 AI 客户端无法提供的模型、Token、成本写成推测值或伪造记录。
- 禁止默认对局域网 / 公网监听 MCP HTTP；禁止无令牌的 HTTP MCP 访问。
- 禁止提前引入微服务、消息队列、分布式缓存等非必要运维负担。
- 禁止未经用户确认的破坏性迁移；禁止无备份升级数据库。

---

# 第二十一章：架构验收标准

| 验收项 | 验证方法 | 通过标准 |
|-|-|-|
| 依赖方向 | cargo tree / 依赖检查脚本 + CI | domain 无基础设施依赖；application 无 infra 实现依赖；无模块环 |
| 数据库只经核心服务访问 | 代码检索 + 评审 | UI / MCP 代码中无 SQL 调用；只有 infra adapter 含 SQL |
| SQLite 可替换性 | Repository 契约测试 + 静态检查 | 除 infra-sqlite 外无 SQLite 专属 SQL / 函数 |
| 事务一致性 | 集成测试覆盖 5.4 清单场景 | 多表写入同事务提交，失败整体回滚 |
| 长任务不占事务 | 集成测试：AI / 文件 / 备份任务期间无长事务 | 任务创建提交后才执行外部操作 |
| 崩溃恢复 | 杀掉 Worker 进程或模拟租约超时 | 任务被重新领取，不重复写入（幂等键生效） |
| AI 双通道留痕 | 走查 + 集成测试 | 两种通道均生成 ai_tasks 记录；无法获取字段为 NULL |
| 审批有效性 | 集成测试 | 内容变化后旧审批失效；未审批高风险操作被拒绝 |
| API Key 安全 | 数据库检索、日志检索、导出检查 | 无明文 Key；仅见安全存储引用与掩码 |
| MCP 边界 | 工具测试 | 工具全部经 application；无直连 DB / 文件 |
| 迁移 | CI 迁移测试 | 空库→head、上一版本→head 均通过；失败可回退 |
| 性能 | 基准测试（目标工作站） | 达到 15.1 目标，或报告中有差异说明与结论 |
| 搜索一致性 | 索引重建 + 对账 | 全量重建后索引数量与业务数据一致 |
| 备份恢复 | 演练脚本 | 从备份恢复后完整性检查通过、应用可启动 |

---

# 第二十二章：技术选型冻结建议

## 22.1 已确认的技术选型（冻结）

| 层面 | 选型 | 状态 | 说明 |
|-|-|-|-|
| 桌面框架 | Tauri 2 | 已冻结 | PRD 待确认 T01 的当前建议；Rust Core + WebView |
| 前端 | React + TypeScript + Tailwind CSS + shadcn/ui | 已冻结 | 与 UI/UX V1.0 一致 |
| 核心语言 | Rust（stable） | 已冻结 | 业务、数据访问、后台任务 |
| 异步运行时 | Tokio | 已冻结 | Worker 与异步 IO |
| 数据库（第一阶段） | SQLite | 已冻结 | 单文件本地数据库，WAL |
| 数据访问 | SQLx + SQLx Migrations | 已冻结 | Repository 适配器与迁移 |
| 全文检索 | SQLite FTS5（SearchPort 封装） | 已冻结 | 后续可换 PG 全文或语义检索 |
| 媒体处理 | FFmpeg + ffprobe | 已冻结 | 通过 MediaPort 封装 |
| 进程通信 | Tauri IPC（commands / events / Channel） | 已冻结 | 前端唯一入口 |

## 22.2 AI 接入技术选型（本版新增）

| 项目 | 选型 | 说明 |
|-|-|-|
| 外部 AI 客户端接入 | MCP | Creator OS 提供 MCP Server（Tools / Resources / Prompts）；客户端逐一实测兼容性 |
| 直接模型调用 | AI Provider Adapter | 通过统一 AI 调度层调用；业务模块不直接依赖服务商 |
| 模型服务商 | 可扩展 Provider 注册机制 | provider 记录 + protocol_type 适配器 + ProviderRegistry |
| API Key 存储 | Windows 凭据管理器 / 系统安全存储 | 数据库只保存凭据引用；普通工具与查询不可读取 |
| 模型路由 | 统一 AI 调度层 + ai_model_routes | 默认路由唯一；支持手动指定；规则不写死在业务代码 |
| 调用记录 | 统一 AI Usage 记录机制 | ai_usage_records 记录 Token、成本快照与 usage_source；未知留 NULL |
| MCP 服务端实现 | 官方 Rust SDK rmcp | 支持 stdio 与 Streamable HTTP |
| MCP STDIO 形态 | 独立 sidecar 二进制（Tauri externalBin）+ 本地回环桥接 | sidecar 不访问数据库；核心服务未启动时明确报错 |
| MCP HTTP 形态 | Rust Core 内 Streamable HTTP，默认 127.0.0.1；局域网需显式开启 + 令牌 | 默认关闭 |
| 直接 API 首批协议 | OpenAI 兼容协议 + Claude API（Messages） | 通过 Provider Adapter 实现，不把厂商类型带入业务层 |
| 审批 | ai_task_approvals 与 ai_approvals 分离 | 产出物审核与执行前操作审批分开 |
| 类型化 IPC 绑定 | tauri-specta | Rust commands 生成 TS 类型，避免双写 DTO |
| 日志 | tracing + tracing-subscriber | 结构化日志，含 correlation_id / request_id / 错误码 |

技术架构必须同时支持 MCP 和直接 API 两种接入方式。第一阶段优先完成 MCP 基础能力和 AI 接入抽象层；直接 API 调用、模型管理、Token 统计和成本分析可分阶段实现。

## 22.3 暂不冻结、后续评估

- 语义检索 / 向量检索与 embedding 存储方案。
- 评分 / 预测的独立计算模块实现语言（Rust 或 Python 子进程）。
- 多设备同步与手机端 API 的具体协议与认证方式。
- 更多 AI 服务商协议适配器与路由策略（预算控制、回退、按历史表现优化）。
- 前端额外的状态管理库与更细的前端测试框架选型。

## 22.4 待确认事项（继承 PRD T01–T09）

- T03 MCP 接入方式：STDIO 与局域网 HTTP 需逐一实测目标客户端（豆包、WorkBuddy 等）；本文按“默认回环、局域网显式开启”设计，待实测校准。
- T04 首期 AI 客户端：以实际可稳定连接的客户端为准。
- T02 数据库：SQLite 为第一阶段默认；PostgreSQL 为后续迁移目标。
- 其他待确认项（文件预览、手机端、自动采集、预测算法、评分权重）不影响本文架构骨架，进入相应专项设计时细化。

## 22.5 文档生效与修订

- 本文经用户确认后作为 Creator OS 技术架构基线；任何偏离第二十章约束或本章冻结项的实现，都需先修订本文并说明理由。
- 后续专项规范（MCP_SPEC、SKILLS_SPEC、WORKFLOW_SPEC、AI_PROVIDER_SPEC、AI_APPROVAL_SPEC 等）须与本文保持一致；冲突时以较新版本且经用户确认的文档为准。
