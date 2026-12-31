# Creator OS 数据库设计规范 DATABASE V1.2

**文档版本：** V1.2（2026-12-31 补全 V1.1 遗留空章节：4.1、15.1、第十七章；V1.2 修订层未改）  
**对应产品：** Creator OS  
**关联文档：** PRD V1.1、UI/UX 规范 V1.0  
**当前数据库：** SQLite  
**未来迁移目标：** PostgreSQL  
**核心要求：** 数据库可替换、业务逻辑解耦、数据可迁移、历史可追溯、长期可扩展。

---

# 第一章：数据库设计目标

## 1.1 建设目标

Creator OS 的数据库不仅负责保存内容创作数据，还负责支撑整个系统的业务运行。

必须支持：

1. 内容项目全生命周期管理。
2. 多账号、多平台内容管理。
3. 选题、灵感和创作任务管理。
4. 素材、文件及 NAS 存储管理。
5. 研究资料、学术论文和证据管理。
6. 文案、分镜、拍摄和剪辑版本管理。
7. 内容质量评分和评分模型管理。
8. 内容表现预测和预测模型校准。
9. 发布数据、运营分析和创作实验。
10. 商业线索、咨询、成交和 ROI 分析。
11. 知识库和知识关联。
12. AI 客户端、MCP、Skills 和工作流管理。
13. 系统配置、备份、审计和日志。
14. 未来多设备、多用户和更大规模部署。

## 1.2 数据库演进原则

采用：

**第一阶段 SQLite，未来根据业务规模迁移至 PostgreSQL。**

不要求第一期部署 PostgreSQL，也不为了迁移能力增加不必要的运维成本。

但必须从第一天就满足数据库可替换要求。

未来迁移不能要求重写：

- 内容项目业务逻辑。
- 评分业务逻辑。
- 预测业务逻辑。
- AI 工作流。
- 文件管理业务。
- 前端页面。
- 手机端 API。

允许替换：

- 数据库驱动。
- 数据库适配器。
- SQL 实现。
- 数据库迁移脚本。
- 全文检索实现。
- 数据库连接配置。

## 1.3 核心设计原则

---

# 第二章：总体数据存储架构

## 2.1 系统架构

```Plaintext
Creator OS
│
├── 桌面端 UI
│   └── Tauri + React + TypeScript
│
├── Rust 核心业务层
│   ├── Domain 领域模型
│   ├── Service 业务服务
│   ├── Repository 数据访问接口
│   ├── Workflow 工作流
│   ├── API 接口
│   └── Audit 审计
│
├── 数据库适配层
│   ├── SQLite Adapter
│   └── PostgreSQL Adapter（未来）
│
├── 数据库
│   └── SQLite（当前）
│
├── 文件存储服务
│   ├── Windows 本地 SSD
│   └── NAS
│
└── 未来扩展
    ├── 手机端
    ├── 多用户访问
    ├── 云端服务
    └── 独立分析存储
```

## 2.2 数据库存储与文件存储分离

数据库保存：

- 项目和选题。
- 文案、分镜和版本。
- 研究资料元数据。
- 评分和预测。
- 发布和运营数据。
- 商业数据。
- AI 任务。
- 文件索引。
- 系统配置和日志。

文件系统保存：

- 原始视频。
- 图片。
- 音频。
- 录音。
- PDF。
- Word。
- Excel。
- 剪辑工程文件。
- 最终成片。
- 其他附件。

数据库不直接存储大型视频、图片和文档的二进制内容。

## 2.3 存储位置规划

**重要约束：**

SQLite 主数据库不应直接运行在普通 NAS 网络共享目录上。

SQLite 使用 WAL 和文件锁机制，普通网络共享并不适合作为多设备共同访问的数据库服务。

未来手机端不能直接读取 SQLite 数据库文件，而是通过 Creator OS 核心服务 API 访问。

---

# 第三章：SQLite 到 PostgreSQL 的迁移架构

这是本规范最重要的技术要求之一。

## 3.1 必须实现分层数据访问架构

```Plaintext
UI 层
  ↓
API / Command 层
  ↓
业务服务层
  ↓
领域模型层
  ↓
Repository 接口
  ↓
数据库适配层
  ├── SQLite
  └── PostgreSQL
```

业务服务层只能调用 Repository 接口，不能直接依赖数据库专属 SQL。

例如：

```Rust
let project = project_repository
    .find_by_id(project_id)
    .await?;
```

不允许在业务逻辑中直接嵌入 SQLite 专属查询。

## 3.2 Repository 设计

按业务领域划分：

```Plaintext
repositories/
├── account_repository
├── project_repository
├── topic_repository
├── asset_repository
├── research_repository
├── script_repository
├── storyboard_repository
├── scoring_repository
├── prediction_repository
├── publishing_repository
├── analytics_repository
├── experiment_repository
├── commercial_repository
├── knowledge_repository
├── ai_repository
└── system_repository
```

每个 Repository 提供统一业务接口。

例如项目 Repository：

- create()
- find_by_id()
- find_by_filter()
- update()
- archive()
- restore()
- delete()
- list_versions()

SQLite 和 PostgreSQL 分别实现接口。

业务服务不需要知道底层数据库类型。

## 3.3 数据库连接配置

建议配置结构：

```Plaintext
[database]
driver = "sqlite"

[sqlite]
path = "./data/creator_os.db"
busy_timeout_ms = 5000
journal_mode = "WAL"

[postgresql]
host = ""
port = 5432
database = "creator_os"
username = ""
password_ref = ""
ssl_mode = "require"
```

要求：

- 当前默认 SQLite。
- 未来通过配置选择 PostgreSQL。
- 不允许在业务代码中写死数据库类型。
- 数据库密码通过安全凭据管理，不保存明文。
- 数据库切换必须由管理员发起。
- 切换前自动备份。
- 切换失败不影响原数据库。
- 数据库配置必须经过启动时校验。

## 3.4 跨数据库数据类型规范

金额统一采用最小货币单位整数。

例如：

128.50 元保存为 12850 分。

比例、评分权重、模型参数等需要小数精度的字段，必须定义精度和舍入规则，不能依赖不同数据库默认浮点行为。

## 3.5 UUID 规范

所有主要业务对象采用 UUID 主键。

要求：

- 由业务层统一生成。
- 不依赖数据库自增 ID。
- 不使用 SQLite rowid 作为业务标识。
- API 使用稳定 UUID。
- 文件关联使用 UUID。
- 版本记录使用独立 UUID。
- 迁移数据库时保持原 UUID 不变。

## 3.6 SQL 兼容规范

禁止业务层依赖：

- SQLite 专属函数。
- SQLite rowid。
- SQLite 专属触发器作为核心业务逻辑。
- 数据库隐式自增主键。
- 不可移植的隐式类型转换。
- 特定数据库的 JSON 查询语法。

复杂查询通过数据库适配层实现。

允许 SQLite 与 PostgreSQL 使用不同 SQL，但必须返回相同业务结果。

## 3.7 JSON 设计

JSON 适合保存：

- AI 输入和输出。
- 模型参数。
- 外部平台原始响应。
- 可扩展属性。
- 实验配置。
- 动态任务参数。

但不能将所有业务字段都放入 JSON。

规则：

1. 高频筛选字段单独建列。
2. 重要关系使用关系表。
3. JSON 结构必须有 schema_version。
4. 需要定义字段校验规则。
5. JSON 格式升级应有兼容处理。
6. 关键数据应可被迁移工具解析和验证。

SQLite 使用 TEXT 保存合法 JSON。

PostgreSQL 使用 JSONB。

## 3.8 全文检索

第一阶段使用 SQLite FTS5。

未来 PostgreSQL 使用 PostgreSQL 全文检索能力，必要时引入专门搜索服务。

业务层只调用统一 Search Service：

- search_projects()
- search_topics()
- search_scripts()
- search_research()
- search_assets()
- search_knowledge()

切换数据库时更换搜索实现，不修改业务调用接口。

---

# 第四章：数据模块与命名规范

## 4.1 业务模块划分

按数据归属与业务边界划分为以下模块，各模块表清单见第五章对应小节（以 V1.2 修订层为准）：

| 序号 | 模块 | 主要数据表 / 范围 |
|-|-|-|
| 1 | 用户与账号 | users、platforms、creator_accounts、account_metrics、account_platform_settings |
| 2 | 内容项目 | content_projects、project_tags、project_stages、project_tasks、project_relations、project_notes |
| 3 | 选题与灵感 | inspirations、topics、topic_sources、topic_projects、topic_evaluations、inspiration_topic_links |
| 4 | 素材与存储 | assets、storage_roots、asset_locations、asset_tags、project_assets、asset_metadata、file_import_jobs、asset_derivatives、asset_hashes |
| 5 | 研究 | research_tasks、research_sources、research_claims、research_evidence、claim_evidence_links、research_reports、research_report_versions |
| 6 | 文案、分镜与制作 | scripts、script_versions、storyboard_versions、storyboard_shots、shot_assets、production_records、production_versions |
| 7 | 评分 | scoring_models 及其版本、维度、运行、明细、证据关联、模型实验 |
| 8 | 预测 | prediction_models 及其版本、特征、运行、结果、特征快照、误差、校准、基线、人群分段 |
| 9 | 发布与运营 | publish_records、publish_snapshots、performance_metrics、performance_observations、analytics_reports 及其版本 |
| 10 | 创作实验 | experiments、experiment_variants、experiment_projects、experiment_metrics、experiment_results |
| 11 | 商业经营 | customers、leads、deals、business_transactions、business_costs、attribution_records 及 V1.2 增补表 |
| 12 | 知识库 | 知识文档、版本、标签与关联表 |
| 13 | AI 协作与模型管理 | ai_clients、mcp_servers、mcp_tools、skills、ai_tasks、ai_task_runs、ai_task_artifacts、ai_task_approvals、ai_approvals、workflow_*、ai_providers、ai_provider_models、ai_credentials_refs、ai_model_routes、ai_usage_records 等 |

**AI 协作与模型管理模块说明：** 负责管理外部 AI 接入、MCP 工具、AI Provider、模型目录、API 凭据引用、模型调用记录、Token 用量和成本统计。API Key 本身不能进入数据库，只能保存安全存储中的凭据引用。

## 4.2 数据表命名规则

统一使用：

- 英文小写。
- snake_case。
- 表名使用复数或明确的业务集合名称，全文统一采用复数风格。
- 主键统一为 id。
- 外键采用关联对象名称加 `_id`。
- 创建时间统一为 created_at。
- 更新时间统一为 updated_at。
- 删除时间统一为 deleted_at。

不使用中文表名和字段名。

## 4.3 通用字段

重要业务表建议统一包含：

- id
- created_at
- updated_at
- created_by
- updated_by
- deleted_at

并非每张表都必须包含全部字段，例如只读模型结果表可以采用专用审计字段。

---

# 第五章：核心业务数据表设计

## 5.1 用户与账号模块

### users

Creator OS 登录用户。

字段：

- id
- username
- display_name
- email
- status
- created_at
- updated_at

### platforms

平台定义。

字段：

- id
- platform_code
- platform_name
- platform_type
- status

### creator_accounts

实际运营的自媒体账号。

字段：

- id
- name
- platform_id
- account_identifier
- account_type
- description
- status
- created_at
- updated_at

### account_metrics

账号历史指标。

字段：

- id
- creator_account_id
- metric_date
- follower_count
- total_views
- total_interactions
- collected_at
- source_type

用户与自媒体账号必须区分。

一个 Creator OS 用户可以管理多个自媒体账号。

### account_platform_settings

账号的平台参数。

字段：

- id
- creator_account_id
- setting_code
- setting_value_json
- schema_version
- updated_at

## 5.2 内容项目模块

### content_projects

核心业务表。

字段：

- id
- project_code
- project_name
- creator_account_id
- platform_id
- description
- content_type
- primary_goal
- target_audience
- project_status
- current_stage
- planned_publish_at
- actual_publish_at
- created_by
- created_at
- updated_at
- archived_at
- deleted_at

### project_tags

字段：

- id
- project_id
- tag_id

### project_stages

字段：

- id
- project_id
- stage_code
- stage_status
- started_at
- completed_at
- sort_order

### project_tasks

字段：

- id
- project_id
- task_name
- task_type
- task_status
- priority
- due_at
- assigned_to
- created_at
- updated_at

### project_relations

关联不同项目，例如系列视频和上下集。

字段：

- id
- source_project_id
- target_project_id
- relation_type

### project_notes

项目备注。

字段：

- id
- project_id
- content
- note_type
- created_by
- created_at

## 5.3 选题管理模块

### inspirations

原始灵感。

字段：

- id
- title
- content
- source_type
- source_url
- captured_at
- created_at

### topics

选题。

字段：

- id
- title
- core_angle
- target_audience
- audience_need
- content_value
- differentiation
- content_type
- marketing_goal
- topic_status
- created_at
- updated_at

### topic_sources

选题来源。

字段：

- id
- topic_id
- source_type
- source_reference
- description

### topic_projects

选题与项目关联。

字段：

- id
- topic_id
- project_id
- relation_type

### topic_evaluations

选题评分关联。

字段：

- id
- topic_id
- scoring_run_id
- evaluation_status
- created_at

一个选题可以产生多个内容项目，项目也可以关联多个选题来源。

## 5.4 素材管理模块

### assets

核心素材元数据。

字段：

- id
- file_name
- original_file_name
- file_extension
- mime_type
- file_size
- sha256
- media_type
- duration_ms
- width
- height
- storage_status
- created_at
- updated_at

### storage_roots

存储根目录。

字段：

- id
- storage_name
- storage_type
- root_path
- priority
- status
- last_checked_at

### asset_locations

素材物理位置。

字段：

- id
- asset_id
- storage_root_id
- relative_path
- availability_status
- last_checked_at

一个素材允许有多个存储副本。

### asset_tags

字段：

- id
- asset_id
- tag_id

### project_assets

项目与素材关联。

字段：

- id
- project_id
- asset_id
- usage_type
- description
- created_at

### asset_metadata

可扩展素材属性。

字段：

- id
- asset_id
- metadata_schema_version
- metadata_json
- updated_at

### file_import_jobs

文件导入任务。

字段：

- id
- source_path
- target_storage_id
- import_status
- progress
- error_message
- created_at
- completed_at

### asset_derivatives

缩略图、代理视频等衍生文件。

字段：

- id
- source_asset_id
- derivative_asset_id
- derivative_type
- generation_status

素材去重以 SHA-256 为基础，不能仅根据文件名判断重复。

文件移动、重命名和存储位置变化，不改变素材业务 ID。

## 5.5 研究管理模块

### research_tasks

研究任务。

字段：

- id
- project_id
- title
- research_question
- objective
- scope
- task_status
- created_at
- updated_at

### research_sources

研究来源。

字段：

- id
- source_type
- title
- author
- publisher
- publication_date
- source_url
- doi
- isbn
- document_asset_id
- source_status
- created_at

### research_claims

研究结论。

字段：

- id
- research_task_id
- claim_text
- confidence_level
- verification_status
- limitations
- created_at
- updated_at

### research_evidence

证据记录。

字段：

- id
- research_source_id
- evidence_grade
- methodology
- sample_description
- applicable_scope
- limitations
- verification_status

### claim_evidence_links

结论与证据多对多关联。

字段：

- id
- claim_id
- evidence_id
- support_type
- relevance_note

### research_reports

研究报告。

字段：

- id
- research_task_id
- title
- current_version_id
- report_status
- created_at

### research_report_versions

研究报告版本。

字段：

- id
- report_id
- version_number
- content
- created_at
- created_by

证据等级：

- A：高质量学术证据。
- B：行业研究证据。
- C：实践案例和经验。

证据等级与结论可信度必须分开保存。

## 5.6 文案与分镜模块

### scripts

文案主表。

字段：

- id
- project_id
- title
- current_version_id
- script_status
- created_at
- updated_at

### script_versions

文案版本。

字段：

- id
- script_id
- version_number
- title
- opening
- body
- ending
- call_to_action
- publish_caption
- hashtags_json
- version_source
- change_summary
- created_at
- created_by

### storyboard_versions

分镜版本。

字段：

- id
- project_id
- script_version_id
- version_number
- total_duration_ms
- storyboard_status
- created_at
- created_by

### storyboard_shots

镜头记录。

字段：

- id
- storyboard_version_id
- shot_number
- duration_ms
- shot_size
- camera_movement
- visual_description
- voiceover
- subtitle
- audio_notes
- location
- production_notes

### shot_assets

镜头与素材关联。

字段：

- id
- shot_id
- asset_id
- usage_type

### production_records

制作记录。

字段：

- id
- project_id
- production_type
- production_status
- started_at
- completed_at
- notes

### production_versions

剪辑和成片版本。

字段：

- id
- production_record_id
- asset_id
- version_number
- version_type
- created_at

文案、分镜和成片版本相互独立，通过项目和关联 ID 追溯。

## 5.7 内容评分模块

### scoring_models

评分模型。

字段：

- id
- model_code
- model_name
- model_category
- description
- applicable_scope
- status
- created_at

### scoring_model_versions

评分模型版本。

字段：

- id
- scoring_model_id
- version_number
- version_status
- effective_from
- created_at
- created_by

### scoring_dimensions

评分维度。

字段：

- id
- dimension_code
- dimension_name
- description
- parent_dimension_id

### scoring_model_dimensions

模型与维度关联。

字段：

- id
- model_version_id
- dimension_id
- weight
- scoring_method
- evaluation_rules_json
- sort_order

### scoring_runs

每次评分。

字段：

- id
- project_id
- target_type
- target_id
- target_version_id
- model_version_id
- total_score
- evaluation_status
- evidence_coverage
- created_at

### scoring_items

各维度评分结果。

字段：

- id
- scoring_run_id
- dimension_id
- score
- weight
- weighted_score
- explanation
- confidence_level
- improvement_suggestion

### scoring_evidence_links

评分与研究证据关联。

字段：

- id
- scoring_item_id
- evidence_id
- relevance_note

### scoring_model_experiments

评分模型调整实验。

字段：

- id
- model_version_id
- experiment_name
- hypothesis
- test_method
- experiment_result
- created_at

评分规则：

- 评分模型必须版本化。
- 评分结果必须绑定模型版本。
- 评分结果必须绑定内容版本。
- 历史评分不可被新模型覆盖。
- 缺少证据时允许标记待验证。
- 评分权重的变更必须保留历史依据。

## 5.8 内容表现预测模块

### prediction_models

预测模型。

字段：

- id
- model_code
- model_name
- platform_id
- model_type
- description
- status

### prediction_model_versions

预测模型版本。

字段：

- id
- prediction_model_id
- version_number
- algorithm_type
- feature_schema_version
- model_parameters_json
- training_data_period
- validation_method
- created_at

### prediction_features

预测特征定义。

字段：

- id
- feature_code
- feature_name
- feature_group
- data_type
- description
- availability_rule

特征组包括：

- 账号特征。
- 内容特征。
- 视听特征。
- 受众特征。
- 环境特征。
- 传播特征。

### prediction_runs

每次预测。

字段：

- id
- project_id
- prediction_model_version_id
- target_type
- target_id
- target_version_id
- prediction_time
- prediction_horizon
- platform_id
- prediction_status
- data_cutoff_at
- feature_snapshot_id
- created_at

### prediction_results

预测结果。

字段：

- id
- prediction_run_id
- metric_code
- predicted_value
- lower_bound
- upper_bound
- confidence_level
- scenario_type
- probability
- unit
- created_at

指标可以包括：

- 播放量。
- 点赞量。
- 评论量。
- 收藏量。
- 分享量。
- 涨粉量。
- 咨询量。
- 线索量。
- 成交量。

数据不足时不强制预测全部指标。

### prediction_feature_snapshots

预测特征快照。

字段：

- id
- prediction_run_id
- feature_schema_version
- feature_values_json
- source_summary_json
- created_at

### actual_performance

实际表现数据。

字段：

- id
- project_id
- publish_record_id
- metric_code
- metric_value
- observation_window
- measured_at
- source_type
- source_reference
- created_at

### prediction_errors

预测误差记录。

字段：

- id
- prediction_run_id
- actual_performance_id
- metric_code
- absolute_error
- relative_error
- interval_covered
- calculated_at

### model_calibrations

模型校准记录。

字段：

- id
- prediction_model_version_id
- calibration_period_start
- calibration_period_end
- calibration_method
- calibration_parameters_json
- validation_result_json
- calibration_status
- created_at

### model_experiments

预测模型实验。

字段：

- id
- prediction_model_id
- experiment_name
- hypothesis
- training_dataset_version
- validation_dataset_version
- test_dataset_version
- evaluation_metrics_json
- experiment_status
- created_at

### platform_baselines

平台和账号基准。

字段：

- id
- platform_id
- creator_account_id
- content_type
- metric_code
- baseline_value
- sample_size
- observation_period
- calculation_method
- updated_at

### audience_segments

受众分组。

字段：

- id
- segment_code
- segment_name
- description
- segmentation_method
- criteria_json
- created_at

### prediction_audience_links

预测与受众分组关联。

字段：

- id
- prediction_run_id
- audience_segment_id
- relevance_weight

预测规则：

1. 预测必须绑定模型版本和内容版本。
2. 预测特征必须保存快照。
3. 预测时间和数据截止时间必须记录。
4. 实际表现数据独立保存。
5. 预测误差可重新计算。
6. 不允许将实际结果反向写入历史预测。
7. 预测区间必须保存置信水平。
8. 模型校准必须有独立验证记录。

## 5.9 发布与运营模块

### publish_records

发布记录。

字段：

- id
- project_id
- platform_id
- creator_account_id
- title
- caption
- cover_asset_id
- published_at
- platform_content_id
- content_url
- publish_status
- created_at
- updated_at

### publish_snapshots

发布数据采集批次。

字段：

- id
- publish_record_id
- collected_at
- observation_window
- collection_source
- source_reference
- collection_status

### performance_metrics

实际表现指标定义。

字段：

- id
- metric_code
- metric_name
- metric_category
- unit
- description

### performance_observations

实际表现观测值。

字段：

- id
- publish_snapshot_id
- metric_id
- metric_value
- source_type
- confidence_note

### analytics_reports

运营分析报告。

字段：

- id
- report_name
- creator_account_id
- platform_id
- period_start
- period_end
- report_type
- report_content
- created_at

### analytics_report_versions

分析报告版本。

字段：

- id
- report_id
- version_number
- content
- created_at

同一发布内容可以有多次数据采集。

必须保留每次采集时间，不能用新数据覆盖历史快照。

## 5.10 创作实验模块

### experiments

实验主表。

字段：

- id
- experiment_name
- objective
- hypothesis
- experiment_type
- experiment_status
- start_at
- end_at
- created_at

### experiment_variants

实验组和对照组。

字段：

- id
- experiment_id
- variant_name
- variant_type
- variable_configuration_json

### experiment_projects

参与实验的内容项目。

字段：

- id
- experiment_id
- variant_id
- project_id

### experiment_metrics

实验评价指标。

字段：

- id
- experiment_id
- metric_code
- evaluation_method

### experiment_results

实验结果。

字段：

- id
- experiment_id
- result_summary
- statistical_result_json
- limitations
- conclusion
- created_at

实验结论必须记录样本范围和局限，不得把简单观察直接描述为因果结论。

## 5.11 商业分析模块

### customers

客户信息。

字段：

- id
- customer_name
- customer_type
- contact_reference
- customer_status
- created_at

### leads

商业线索。

字段：

- id
- customer_id
- source_type
- source_project_id
- source_publish_record_id
- lead_status
- estimated_value
- created_at
- updated_at

### lead_activities

线索跟进记录。

字段：

- id
- lead_id
- activity_type
- activity_content
- activity_at
- created_by

### deals

成交记录。

字段：

- id
- customer_id
- lead_id
- deal_value
- currency_code
- deal_status
- signed_at
- created_at

### business_transactions

商业收支记录。

字段：

- id
- project_id
- transaction_type
- amount_minor
- currency_code
- transaction_date
- description
- source_type
- created_at

### business_costs

内容业务成本。

字段：

- id
- project_id
- cost_category
- amount_minor
- currency_code
- cost_date
- description
- created_at

### attribution_records

商业归因记录。

字段：

- id
- lead_id
- project_id
- publish_record_id
- attribution_model
- attribution_weight
- evidence_note
- created_at

必须区分明确归因、辅助归因和无法确认归因。

## 5.12 知识库模块

### knowledge_entities

知识实体。

字段：

- id
- entity_name
- entity_type
- description
- status
- created_at
- updated_at

### knowledge_documents

知识文档。

字段：

- id
- title
- content
- document_type
- source_reference
- status
- created_at
- updated_at

### knowledge_relations

知识实体关系。

字段：

- id
- source_entity_id
- target_entity_id
- relation_type
- description

### knowledge_tags

知识标签。

字段：

- id
- tag_name
- tag_category

### knowledge_document_tags

知识文档与标签关联。

字段：

- id
- document_id
- tag_id

### knowledge_project_links

知识与项目关联。

字段：

- id
- knowledge_document_id
- project_id
- relation_type

## 5.13 AI 协作与模型管理模块

### ai_clients

外部 AI 客户端。

字段：

- id
- client_name
- client_type
- connection_type
- connection_status
- last_connected_at
- created_at

### mcp_servers

MCP 服务配置。

字段：

- id
- server_name
- transport_type
- endpoint
- server_status
- configuration_json
- created_at
- updated_at

### mcp_tools

MCP 工具定义。

字段：

- id
- tool_name
- tool_description
- input_schema_json
- output_schema_json
- tool_status
- version

### skills

Skills 定义。

字段：

- id
- skill_name
- description
- skill_version
- content
- status
- created_at

### ai_tasks

AI 任务主表。用于记录研究、文案、分镜、评分、数据分析等 AI 任务；connection_type 用于区分 MCP 外部客户端任务和直接 API 任务。

字段：

- id
- task_name
- task_type
- provider_id
- model_id
- connection_type
- source_module
- source_object_type
- source_object_id
- related_project_id
- client_id
- task_status
- priority
- input_summary
- created_at
- started_at
- completed_at
- updated_at

### ai_task_runs

AI 执行记录。

字段：

- id
- ai_task_id
- run_number
- input_snapshot_json
- output_snapshot_json
- execution_status
- started_at
- completed_at
- error_message

### ai_task_artifacts

AI 产出物。

字段：

- id
- ai_task_run_id
- artifact_type
- artifact_reference
- artifact_version
- review_status
- created_at

### ai_task_approvals

AI 结果审核。

字段：

- id
- ai_task_run_id
- reviewer_id
- approval_status
- review_comment
- reviewed_at

### workflow_definitions

工作流定义。

字段：

- id
- workflow_code
- workflow_name
- workflow_version
- definition_json
- status
- created_at

### workflow_runs

工作流执行实例。

字段：

- id
- workflow_definition_id
- related_project_id
- execution_status
- current_step
- execution_context_json
- started_at
- completed_at

### workflow_step_runs

工作流步骤执行记录。

字段：

- id
- workflow_run_id
- step_code
- step_status
- input_snapshot_json
- output_snapshot_json
- retry_count
- started_at
- completed_at

AI 任务、AI 执行记录和 AI 产出物必须分开保存，避免任务重试时覆盖之前的结果。

AI 接入采用 MCP 与直接 API 双通道。MCP 外部客户端任务和直接 API 任务通过 ai_tasks.connection_type 区分；AI Provider、模型目录、凭据引用、任务步骤、工具调用、用量记录和操作审批统一纳入本模块管理。

### ai_providers

AI 服务商信息表。用于管理不同 AI 服务商及其接入协议。

字段：

- id
- provider_code
- provider_name
- provider_type
- api_base_url
- protocol_type
- status
- created_at
- updated_at

### ai_provider_models

AI 模型目录表。用于管理不同服务商提供的模型及其能力、上下文窗口和计价信息。

字段：

- id
- provider_id
- model_code
- model_name
- model_type
- supported_capabilities
- context_window
- input_price
- output_price
- currency
- pricing_updated_at
- status
- created_at
- updated_at

模型价格可能变化，应保留价格更新时间，不能把价格视为永久固定值。

### ai_credentials_refs

API 凭据引用表。只保存安全存储引用，不保存 API Key 明文。

字段：

- id
- provider_id
- credential_name
- secure_storage_type
- secure_storage_ref
- credential_status
- created_at
- updated_at
- last_verified_at

API Key 实际内容由操作系统安全存储负责管理，数据库仅记录凭据与服务商之间的关联。删除凭据时，需要考虑安全存储中的实际凭据清理。

### ai_task_steps

AI 任务步骤表。用于记录复杂 AI 工作流中的具体步骤、输入输出引用、执行状态和错误信息。

字段：

- id
- task_id
- step_number
- step_name
- step_type
- input_reference
- output_reference
- step_status
- error_message
- started_at
- completed_at

### ai_tool_calls

AI 工具调用记录表。用于记录 MCP 工具或内部业务工具的调用信息、调用参数摘要、执行结果摘要、执行状态和时间。

字段：

- id
- task_id
- step_id
- tool_name
- tool_source
- call_arguments_summary
- call_result_summary
- call_status
- error_message
- started_at
- completed_at

不得记录 API Key 等敏感凭据。

### ai_usage_records

AI 调用用量记录表。

字段：

- id
- task_id
- provider_id
- model_id
- input_tokens
- output_tokens
- total_tokens
- cached_tokens
- estimated_cost
- actual_cost
- currency
- pricing_snapshot
- usage_status
- created_at

要求：

- 区分输入 Token 和输出 Token。
- 支持缓存 Token 等不同计费项目。
- 记录调用时的价格快照。
- 区分估算成本和实际成本。
- 如果服务商不提供用量信息，允许字段为空。
- 不得凭空估算实际费用。

### ai_approvals

AI 操作审批记录表。用于记录需要人工确认的操作，包括：

- 是否允许 AI 修改文案。
- 是否允许 AI 创建或修改分镜。
- 是否允许 AI 修改项目数据。
- 是否允许 AI 执行发布相关操作。
- 是否允许 AI 执行其他高风险操作。

字段：

- id
- task_id
- operation_type
- target_object_type
- target_object_id
- approval_status
- approver_id
- approval_comment
- approved_at
- created_at

保留审批人、审批时间、审批结果和关联任务。ai_task_approvals 用于 AI 任务产出结果的审核，ai_approvals 用于 AI 操作执行前的审批，两者用途不同。

## 5.14 系统管理模块

### system_settings

系统配置。

字段：

- id
- setting_key
- setting_value_json
- schema_version
- updated_at

### database_migrations

数据库迁移记录。

字段：

- id
- migration_version
- migration_name
- checksum
- applied_at
- execution_status

### database_connections

数据库连接配置元数据。

字段：

- id
- connection_name
- database_type
- configuration_json
- active_status
- created_at

密码和敏感凭据不能保存在普通数据库配置表中。

### backup_records

备份记录。

字段：

- id
- backup_type
- backup_location
- backup_size
- checksum
- backup_status
- created_at
- completed_at

### restore_records

恢复记录。

字段：

- id
- backup_record_id
- restore_target
- restore_status
- started_at
- completed_at
- error_message

### audit_logs

操作审计。

字段：

- id
- actor_type
- actor_id
- action_type
- resource_type
- resource_id
- before_snapshot_json
- after_snapshot_json
- operation_status
- created_at

### system_logs

系统日志。

字段：

- id
- log_level
- module_name
- event_code
- message
- context_json
- created_at

### background_jobs

后台任务。

字段：

- id
- job_type
- job_status
- progress
- input_json
- result_json
- error_message
- created_at
- started_at
- completed_at

---

# 第六章：数据关系设计

## 6.1 核心业务关系

```Plaintext
用户
 └── 创作者账号
      └── 平台

创作者账号
 └── 内容项目
      ├── 选题
      ├── 研究任务
      │    ├── 研究来源
      │    ├── 证据
      │    └── 研究报告
      ├── 素材
      ├── 文案
      │    └── 文案版本
      ├── 分镜
      │    └── 镜头
      ├── 评分
      │    ├── 评分模型版本
      │    └── 评分依据
      ├── 预测
      │    ├── 预测模型版本
      │    ├── 预测特征
      │    └── 预测结果
      ├── 制作记录
      ├── 发布记录
      │    └── 实际表现
      ├── 复盘
      └── 商业线索
```

## 6.2 关键关联要求

- 一个账号可以有多个内容项目。
- 一个项目可以关联多个素材。
- 一个素材可以被多个项目复用。
- 一个项目可以有多个文案版本。
- 一个项目可以有多个分镜版本。
- 一个评分模型可以有多个版本。
- 一个预测模型可以有多个版本。
- 一个项目可以有多次预测。
- 一个发布记录可以有多次数据采集。
- 一个研究结论可以关联多条证据。
- 一个 AI 任务可以有多次执行。
- 一个知识实体可以关联多个项目。

## 6.3 关系约束

重要业务关系必须使用外键或由统一业务层保证关系完整性。

关联表应避免重复记录。

多对多关联表建议设置组合唯一约束，例如：

- project_assets(project_id, asset_id, usage_type)
- claim_evidence_links(claim_id, evidence_id)
- shot_assets(shot_id, asset_id, usage_type)

对于历史版本，不应因主对象删除而自动级联删除。

---

# 第七章：版本管理和历史数据策略

## 7.1 必须版本化的对象

- 选题。
- 文案。
- 分镜。
- 研究报告。
- 评分模型。
- 预测模型。
- 评分规则。
- AI Skills。
- 工作流定义。
- 重要系统配置。

## 7.2 版本记录字段

建议统一包含：

- id
- parent_id
- version_number
- content_snapshot
- version_source
- change_summary
- created_by
- created_at

具体表可根据业务拆分字段。

## 7.3 版本原则

1. 已生成的历史版本不可直接覆盖。
2. 新修改生成新版本。
3. 支持版本对比。
4. 支持恢复历史版本。
5. 恢复历史版本应生成新版本，而不是删除当前历史。
6. AI 修改必须记录来源和执行任务。
7. 模型版本必须与历史计算结果绑定。

## 7.4 软删除

重要业务对象优先采用软删除。

通过 deleted_at 标记删除时间。

软删除后：

- 默认列表隐藏。
- 可在回收站查看。
- 可恢复。
- 历史关联仍然保留。

永久删除必须经过确认，并检查关联对象、审计记录和文件引用。

---

# 第八章：索引与查询性能设计

## 8.1 索引原则

索引应根据真实查询场景设计，不是给每个字段都加索引。

第一阶段重点索引：

- 所有主要表的 id。
- 所有重要外键。
- 项目状态。
- 项目阶段。
- 创建时间。
- 更新时间。
- 发布日期。
- 平台和账号 ID。
- 文件 SHA-256。
- 预测模型版本。
- 评分模型版本。
- 任务状态。

## 8.2 建议索引

示例：

```SQL
CREATE INDEX idx_projects_account
ON content_projects(creator_account_id);

CREATE INDEX idx_projects_status
ON content_projects(project_status);

CREATE INDEX idx_projects_updated
ON content_projects(updated_at);

CREATE INDEX idx_assets_sha256
ON assets(sha256);

CREATE INDEX idx_publish_project
ON publish_records(project_id);

CREATE INDEX idx_prediction_project
ON prediction_runs(project_id);

CREATE INDEX idx_scoring_project
ON scoring_runs(project_id);

CREATE INDEX idx_ai_task_status
ON ai_tasks(task_status);
```

以上是逻辑示例，实际迁移脚本应分别适配 SQLite 和 PostgreSQL。

## 8.3 分页

所有大列表必须支持分页。

禁止一次性加载所有素材、项目和运营数据。

统一分页接口：

- page
- page_size
- sort_by
- sort_order
- filters

未来数据规模扩大时，可逐步采用游标分页。

## 8.4 数据量增长后的处理

当数据规模扩大：

- 高频查询增加索引。
- 大型列表采用分页。
- 统计任务异步化。
- 历史数据可归档。
- 高频分析可以使用汇总表。
- 必要时引入独立分析数据库。

不能因为未来可能有大量数据，就在第一阶段过度设计分布式数据库。

---

# 第九章：数据库迁移实施方案

## 9.1 迁移目标

未来能够将 SQLite 数据库完整迁移到 PostgreSQL，并保证：

- 主键不变。
- 业务关系不变。
- 文件引用不变。
- 版本历史不丢失。
- 评分和预测历史不丢失。
- AI 任务历史不丢失。
- 审计记录不丢失。

## 9.2 迁移工具

建议独立建设 Database Migration Service。

主要功能：

1. 读取源数据库。
2. 检查源数据库结构。
3. 检查数据完整性。
4. 创建目标数据库结构。
5. 执行字段类型转换。
6. 按依赖顺序迁移数据。
7. 校验迁移结果。
8. 生成迁移报告。
9. 支持失败恢复。

迁移工具必须与普通数据库版本升级工具区分。

数据库版本升级是同一数据库内部的结构变更。

数据库迁移是 SQLite 到 PostgreSQL 等不同数据库之间的数据转换。

## 9.3 迁移流程

```Plaintext
准备迁移
   ↓
检查 SQLite 数据库
   ↓
执行完整备份
   ↓
检查数据库结构和数据
   ↓
创建 PostgreSQL 数据库
   ↓
执行目标数据库迁移脚本
   ↓
迁移基础数据
   ↓
迁移业务数据
   ↓
迁移关联关系
   ↓
迁移历史版本和日志
   ↓
迁移文件索引
   ↓
完整性校验
   ↓
业务功能测试
   ↓
切换数据库连接
   ↓
观察运行状态
```

## 9.4 迁移前置检查

至少检查：

- 数据库版本。
- 表数量。
- 记录数量。
- 外键完整性。
- 重复 UUID。
- JSON 格式。
- 非法时间值。
- 金额字段。
- 文件引用。
- 文件哈希。
- 数据库完整性。

## 9.5 数据迁移顺序

按照依赖关系迁移：

1. 用户和平台。
2. 创作者账号。
3. 标签和分类。
4. 内容项目。
5. 选题和灵感。
6. 素材及存储位置。
7. 研究任务和来源。
8. 研究证据和结论。
9. 文案及版本。
10. 分镜及镜头。
11. 评分模型和结果。
12. 预测模型和结果。
13. 发布记录和实际数据。
14. 实验。
15. 商业数据。
16. 知识库。
17. AI 任务和工作流。
18. 审计、系统配置和其他记录。

## 9.6 数据迁移校验

至少检查：

- 每张表记录数量。
- UUID 一致性。
- 外键关联完整性。
- 关键字段值一致性。
- 金额数据一致性。
- 时间数据一致性。
- JSON 数据可解析。
- 文件路径有效性。
- 文件哈希一致性。
- 评分结果一致性。
- 预测历史一致性。

对重要表应进行记录级校验或分批哈希校验。

不能仅凭“迁移成功”提示就认为迁移完成。

## 9.7 迁移期间的数据一致性

第一阶段建议采用停写迁移：

1. 暂停业务写入。
2. 完成 SQLite 备份。
3. 导出一致性数据快照。
4. 迁移到 PostgreSQL。
5. 执行校验。
6. 切换连接。
7. 开放业务写入。

未来若数据量较大、不能长时间停机，再考虑增量同步和双写方案。

第一阶段不建议同时向 SQLite 和 PostgreSQL 双写，因为双写会带来一致性和故障恢复复杂度。

## 9.8 迁移失败处理

迁移失败时：

- 保留原 SQLite 数据库。
- 不自动删除源数据库。
- 不覆盖原始备份。
- 记录失败步骤。
- 生成错误日志。
- 支持重新执行。
- 只有完成校验后才允许切换。

## 9.9 迁移后回退

数据库切换后，如果发现严重问题：

1. 暂停 PostgreSQL 写入。
2. 保存迁移后数据库备份。
3. 判断是否已有新数据写入。
4. 如果没有新增数据，可以回切原 SQLite。
5. 如果已经产生新数据，必须先处理新增数据回迁或差异合并。
6. 校验完成后恢复服务。

不能简单地把旧 SQLite 文件重新覆盖回来，否则会丢失迁移后新增数据。

## 9.10 数据库迁移验收

必须通过：

- 数据数量校验。
- 数据关系校验。
- 业务功能测试。
- 文件访问测试。
- 评分和预测历史测试。
- AI 工作流测试。
- 备份和恢复测试。
- 迁移回退演练。

---

# 第十章：数据库版本升级管理

## 10.1 迁移脚本管理

使用 SQLx Migrations 或统一迁移管理工具。

建议目录：

```Plaintext
migrations/
├── sqlite/
│   ├── 0001_initial.sql
│   ├── 0002_accounts.sql
│   ├── 0003_projects.sql
│   ├── 0004_assets.sql
│   └── ...
│
└── postgresql/
    ├── 0001_initial.sql
    ├── 0002_accounts.sql
    ├── 0003_projects.sql
    ├── 0004_assets.sql
    └── ...
```

两套迁移脚本对应同一逻辑数据库模型。

## 10.2 迁移记录

每次迁移必须记录：

- 迁移编号。
- 迁移名称。
- 文件校验值。
- 执行时间。
- 执行状态。
- 失败信息。

已经执行的迁移脚本不允许直接修改。

结构需要变更时新增迁移脚本。

## 10.3 数据库结构版本

系统应提供：

- 当前数据库版本。
- 当前应用版本。
- 目标数据库版本。
- 是否需要升级。
- 升级执行结果。

应用版本与数据库版本应独立管理。

---

# 第十一章：备份与恢复机制

## 11.1 备份目标

防止：

- Windows 系统损坏。
- SSD 故障。
- 数据库损坏。
- NAS 故障。
- 人工误删。
- AI 错误操作。
- 数据库升级失败。

## 11.2 备份策略

建议第一阶段采用：

- 每日自动备份。
- 重要操作前手动备份。
- 数据库升级前强制备份。
- 数据库迁移前强制备份。
- 重要项目完成后可手动建立快照。

备份文件至少保存：

- 数据库文件。
- 数据库版本信息。
- 应用版本信息。
- 备份时间。
- 文件校验值。
- 必要的系统配置。

## 11.3 SQLite 备份

SQLite 使用正确的在线备份机制或 SQLite Backup API。

不能在数据库运行期间简单复制主数据库文件，并忽略 WAL 文件。

备份需要保证数据一致性。

## 11.4 备份位置

建议：

- 第一份：Windows 本地备份目录。
- 第二份：NAS。
- 第三份：独立外部硬盘或异地备份。

NAS 不应是唯一备份位置。

## 11.5 恢复流程

```Plaintext
选择备份
   ↓
检查备份完整性
   ↓
校验文件哈希
   ↓
确认恢复目标
   ↓
暂停业务写入
   ↓
执行恢复
   ↓
检查数据库结构
   ↓
检查业务数据
   ↓
恢复服务
```

恢复之前必须保留当前数据库副本。

## 11.6 恢复验收

必须能够完成：

- 从本地备份恢复。
- 从 NAS 备份恢复。
- 从独立备份恢复。
- 恢复后打开项目。
- 恢复后访问素材。
- 恢复后查询评分和预测历史。

---

# 第十二章：并发、事务和一致性设计

## 12.1 SQLite 阶段

SQLite 第一阶段采用 WAL 模式。

适合当前单主机、个人使用场景。

但需要：

- 合理设置连接池。
- 设置 busy_timeout。
- 避免长时间占用写事务。
- 将耗时任务放到后台。
- 对写入冲突进行重试。
- 不允许多个设备直接共享数据库文件。

## 12.2 PostgreSQL 阶段

未来迁移 PostgreSQL 后支持：

- 多设备通过服务端访问。
- 多用户并发。
- 更强的并发写入能力。
- 更灵活的事务控制。
- 更丰富的查询能力。

## 12.3 事务规范

以下操作必须考虑事务：

- 创建项目及初始阶段。
- 创建文案及初始版本。
- 创建评分及评分明细。
- 创建预测及预测结果。
- 发布数据批次及指标记录。
- 商业成交及收支记录。
- AI 结果审核及业务写入。

事务失败时不得产生半成品数据。

## 12.4 幂等性

对可能重复提交的操作，应支持幂等机制。

例如：

- 手机端文件上传。
- AI 任务提交。
- 数据采集。
- 发布记录导入。
- 工作流重试。

建议引入 idempotency_key 或等价机制，防止网络重试产生重复数据。

## 12.5 数据冲突

未来多设备同时修改数据时：

- 重要对象保留版本。
- 更新操作检查版本号。
- 冲突时保留双方修改。
- 不允许静默覆盖。
- 由用户选择合并或采用某一版本。

建议主要可编辑业务对象增加 revision 或 version_number。

---

# 第十三章：数据安全与权限设计

## 13.1 敏感数据

以下内容需要特殊保护：

- 用户身份凭据。
- AI 客户端连接凭据。
- MCP 服务密钥。
- 数据库密码。
- 个人客户联系方式。
- 商业交易信息。

不得把密码明文保存到普通数据库字段或日志。

## 13.2 权限设计

第一阶段以单用户为主。

但业务服务层应预留：

- 用户身份。
- 角色。
- 权限。
- 资源访问范围。

未来多用户时，不需要重构所有业务表。

建议预留：

### roles

- id
- role_code
- role_name

### permissions

- id
- permission_code
- permission_name

### user_roles

- id
- user_id
- role_id

### role_permissions

- id
- role_id
- permission_id

## 13.3 审计要求

以下操作必须有审计记录：

- 删除或恢复重要数据。
- 修改评分模型。
- 修改预测模型。
- 数据库迁移。
- 数据库恢复。
- 修改系统配置。
- AI 执行重要写入。
- 人工审核 AI 结果。

## 13.4 AI 接入安全与扩展要求

在原有数据库安全设计中增加：

- API Key 不允许明文保存于 SQLite。
- API Key 必须通过系统安全存储管理。
- 数据库只保存凭据引用。
- AI 调用日志不得包含密钥、密码或其他敏感凭据。
- AI 模型调用必须保留服务商、模型、任务类型和用量记录。
- 未来增加新的 AI 服务商时，不应要求修改核心业务数据表结构。
- 所有 AI 调用记录必须支持按时间、服务商、模型、任务类型和业务项目进行查询统计。
- 数据库设计必须兼容未来 PostgreSQL 迁移。

---

# 第十四章：数据库性能和扩展策略

## 14.1 第一阶段性能目标

在普通 Windows 工作站上，保证：

- 项目列表快速加载。
- 全局搜索可用。
- 常见业务操作响应流畅。
- 文件扫描不阻塞 UI。
- 评分和预测任务后台运行。
- 大文件不进入数据库。
- 数据备份不影响正常使用过久。

具体性能指标应在开发测试阶段结合实际数据规模确定。

## 14.2 数据增长后的扩展

未来可以按需增加：

- PostgreSQL。
- Redis（确有缓存或队列需求时）。
- 独立搜索服务。
- 分析型数据库。
- 对象存储。
- 独立任务调度服务。

不要求第一阶段提前部署这些组件。

## 14.3 统计数据处理

大量历史数据分析时，可以建立汇总表或物化结果。

例如：

- account_daily_summaries
- content_performance_summaries
- prediction_accuracy_summaries
- scoring_dimension_summaries

汇总数据必须能够从原始记录重新生成。

不能把汇总表作为唯一数据来源。

---

# 第十五章：数据库开发规范

## 15.1 技术选型建议

- 数据库引擎：第一阶段 SQLite（WAL、foreign_keys=ON、busy_timeout、FTS5），未来按 06 ARCHITECTURE 迁移 PostgreSQL；迁移路径与约束见第三章及 V1.2 正式修订层。
- 访问方式：Rust 核心服务经 Repository 接口与数据库适配层访问，业务层不写 SQLite 专属 SQL；具体驱动/连接池参数以 06 ARCHITECTURE 与 M0 冻结版本为准。
- 迁移管理：SQLx migrations 编号递增、已执行迁移不可修改，由迁移 checksum 校验；编号号段见 `docs/22-开发实施计划-V1.6.md` 附录 D。
- 检索：SQLite FTS5 经统一 Search Service 暴露，业务层不直接依赖 FTS 表结构。

## 15.2 代码结构建议

```Plaintext
src/
├── domain/
│   ├── project/
│   ├── topic/
│   ├── asset/
│   ├── research/
│   ├── script/
│   ├── scoring/
│   ├── prediction/
│   └── analytics/
│
├── application/
│   ├── services/
│   └── workflows/
│
├── infrastructure/
│   ├── database/
│   │   ├── traits/
│   │   ├── sqlite/
│   │   └── postgresql/
│   ├── storage/
│   ├── search/
│   └── backup/
│
├── repositories/
├── api/
├── audit/
└── main.rs
```

## 15.3 开发禁止事项

- 禁止 UI 直接访问数据库。
- 禁止业务逻辑直接依赖 SQLite SQL。
- 禁止使用 rowid 作为业务 ID。
- 禁止把大量文件内容存入数据库。
- 禁止随意修改已经执行的迁移脚本。
- 禁止静默覆盖历史版本。
- 禁止无校验地切换数据库。
- 禁止只备份数据库文件却不考虑文件资产。
- 禁止在普通 NAS 网络共享上运行 SQLite 主数据库。
- 禁止使用浮点数直接保存财务金额。

---

# 第十六章：数据库验收标准

## 16.1 基础数据库验收

- 能创建、读取、修改、归档和恢复内容项目。
- 项目关联选题、素材、文案和分镜。
- 文案和分镜支持版本管理。
- 研究结论能关联研究证据。
- 评分结果能追溯模型和内容版本。
- 预测结果能追溯模型和特征快照。
- 发布数据能保留多次采集历史。
- AI 任务能保存执行记录和产出物。
- 文件移动后业务 ID 不变。

## 16.2 SQLite 验收

- SQLite 正常启动。
- WAL 模式正常。
- 连接池正常。
- 事务正常。
- 备份正常。
- 恢复正常。
- 数据库损坏检测机制可用。
- NAS 离线不影响本地数据库正常使用。

## 16.3 PostgreSQL 迁移验收

必须完成一次真实迁移演练：

1. 使用实际 SQLite 数据库。
2. 创建 PostgreSQL 目标数据库。
3. 执行结构迁移。
4. 执行全量数据迁移。
5. 验证 UUID。
6. 验证外键关系。
7. 验证 JSON 数据。
8. 验证时间和金额。
9. 验证文案及历史版本。
10. 验证评分和预测历史。
11. 验证文件索引。
12. 验证核心业务功能。
13. 验证迁移失败后的回退流程。

**验收要求：迁移后原有业务功能无需重写，前端无需因数据库更换而修改业务交互。**

## 16.4 数据安全验收

- 能查看备份历史。
- 能恢复指定备份。
- 能校验备份完整性。
- 能查询重要操作审计。
- 能识别文件缺失。
- 能检查数据库结构版本。
- 能进行迁移前后数据校验。

---

# 第十七章：待确认事项

V1.1 起草阶段的待确认事项已在 V1.2 正式修订层与 06 ARCHITECTURE 中处理；仍需在物理设计阶段确定的参数统一记录在 V1.2.22，并按要求以 ADR 留痕，不在本逻辑规范中另行维护。

---

# 最终设计结论

Creator OS 数据库采用：

**SQLite 起步、PostgreSQL 可迁移、业务层与数据库解耦、文件与数据库分离、重要业务全程可追溯。**

这套架构的目标不是第一期就建设大型数据库系统，而是在保持第一期轻量化的同时，避免未来因数据库更换而重写整个产品。

需要特别强调：

数据库迁移能力必须通过实际演练证明，不能仅凭代码中存在 SQLite 和 PostgreSQL 两个配置选项就认定迁移能力已经实现。

**文档状态：DATABASE V1.1 设计基线，待确认后进入物理数据库设计与系统架构设计阶段。**

---

# DATABASE V1.2 正式修订层（本章及后续附录为权威规范）

**版本说明：** 本文件保留 V1.1 的全部原始设计内容。以下 V1.2 条款对 V1.1 中不完整、存在歧义或需要进一步落地的部分进行补充和明确。若 V1.1 与本修订层冲突，以 V1.2 为准；未被修改的 V1.1 内容继续有效。

**设计状态：** 数据逻辑模型规范。具体 SQL 迁移脚本应在本规范冻结后按 SQLite / PostgreSQL 分别生成，不得由开发人员自行改变业务语义。

## V1.2.1 修订原则与适用范围

1. V1.2 不改变既定总体路线：第一阶段使用 SQLite；未来按实际规模迁移 PostgreSQL；Tauri 2 桌面端内嵌 Rust 核心服务；数据库只由核心服务访问。
2. 当前按单人使用设计，但所有业务数据保留 `created_by`、`updated_by` 等必要的操作者归属能力。不得为了“预留多人”而在第一阶段引入复杂租户隔离或微服务。
3. 数据库只保存业务结构化数据、索引、元数据、文件位置、任务记录和必要快照。原始视频、图片、音频、剪辑工程及大型文档仍由 Storage Service 管理。
4. 业务表字段必须有明确类型、是否可空、默认值、约束、索引和关联说明。下文未列明的通用字段不得机械地添加到每张表，应按数据生命周期确定。
5. 所有业务主键使用 UUID，由应用层生成。时间统一采用 UTC 时间戳；界面按用户时区显示。金额采用最小货币单位整数；比例和评分采用明确精度的定点数或整数刻度。
6. 所有 JSON 列必须注明用途、结构版本和校验责任。JSON 不得替代稳定业务关系、可筛选的高频字段或需要数据库约束的核心属性。
7. 软删除只用于需要恢复的业务实体。不可变历史记录、审计记录、执行记录和财务流水不得通过普通软删除隐藏其历史事实。
8. 重要写入必须有事务边界；跨数据库和文件系统的操作采用状态机、补偿动作和可重试任务，不假设数据库事务可以覆盖文件系统。

## V1.2.2 统一字段类型与值规范

| 逻辑类型 | 规范 | SQLite 实现 | PostgreSQL 实现 |
|-|-|-|-|
| UUID | 标准 UUID 字符串语义 | TEXT | UUID |
| 短文本 | 有长度上限的文本 | TEXT + 应用校验 | VARCHAR(n) 或 TEXT + CHECK |
| 长文本 | 正文、说明、报告 | TEXT | TEXT |
| 整数 | 计数、排序、字节数、毫秒 | INTEGER | BIGINT / INTEGER |
| 金额 | 最小货币单位整数 | INTEGER | BIGINT |
| 精确小数 | 明确精度与舍入规则 | INTEGER 缩放值或规范化 TEXT | NUMERIC(p,s) |
| 布尔 | true / false | INTEGER 0/1 | BOOLEAN |
| 日期 | 业务日历日期 | TEXT，ISO-8601 日期 | DATE |
| 时间戳 | UTC 时间点 | INTEGER，Unix 毫秒 | TIMESTAMPTZ |
| JSON | 版本化结构 | TEXT，合法 JSON | JSONB |
| 哈希 | 算法 + 十六进制摘要 | TEXT | TEXT |
| 枚举 | 稳定代码，不保存展示文案 | TEXT | TEXT + CHECK 或引用字典 |

### 时间规范

- 所有 `*_at` 字段表示 UTC 时间点，使用 Unix 毫秒或等价 UTC 标准表示；同一数据库不得混用秒、毫秒和本地时间。
- `metric_date`、`period_start`、`period_end` 等纯日期字段使用 `YYYY-MM-DD`，不得伪装成 UTC 时间戳。
- `created_at`、`updated_at`、`deleted_at`、`published_at` 等字段命名必须表达时间语义；时间范围统一采用左闭右开 `[start, end)`。
- 由平台返回的原始时间字符串可以作为原始响应的一部分留存，但业务时间字段必须转换为统一 UTC 表示。

### 金额、比例与评分

- 金额字段使用 `amount_minor` 或明确的 `*_minor` 命名，并配套 `currency_code`；不得将不同币种直接相加。
- AI 成本如服务商按美元计价，保存原币金额、币种、计价快照和换算信息；人民币展示值属于派生值。
- 比例字段必须明确采用 0–1 或 0–100 的哪一种刻度，同一字段全系统统一。评分如采用 0–100 分，必须在模型定义中固定量表范围和舍入规则。
- 禁止使用二进制浮点数直接保存财务金额、权重或需要精确复算的指标。

### 状态代码

- 数据库存稳定英文 `snake_case` 代码；中文展示文案由前端或字典层提供。
- 状态值必须有明确状态机，不允许任意字符串写入。
- 状态迁移必须由领域服务校验；数据库 CHECK 约束用于阻止明显非法值，但不代替完整业务状态机。

## V1.2.3 通用主键、外键、审计与删除规范

### 主键与唯一性

- 每张实体表必须有 `id` UUID 主键。
- 业务唯一键（如 `platform_code`、`provider_code`、`model_code`、`project_code`）必须设置唯一约束，并明确是否区分大小写。
- 多对多关联表优先使用独立 UUID 主键，同时对业务组合设置 UNIQUE，避免重复关联。
- 版本表必须设置 `(parent_id, version_number)` 唯一约束。
- 不得使用文件名、URL、平台内容 ID 或 SQLite rowid 作为内部主键。

### 外键删除策略

- 默认采用 `ON DELETE RESTRICT`，防止误删造成历史断链。
- 纯关联表在确认不承载历史意义时可使用 `ON DELETE CASCADE`，但必须在对应表定义中明确。
- 历史版本、评分、预测、发布观测、AI 调用、财务流水和审计记录不得因父对象删除而级联删除。
- 外部平台账号或服务商停用时使用状态字段，不物理删除其历史数据。

### 乐观并发控制

对可编辑主实体增加 `revision`（从 1 开始的整数）或等效版本字段。更新时使用 `WHERE id = ? AND revision = ?`；成功后 revision 加一。影响行数为 0 时返回并发冲突，不允许静默覆盖。

适用对象至少包括：`content_projects`、`topics`、`scripts`、`storyboard_versions` 的可编辑草稿、`knowledge_documents`、`workflow_definitions`、`system_settings` 中需要人工编辑的配置。

### 审计字段

- 业务实体按需包含 `created_at`、`updated_at`、`created_by`、`updated_by`、`deleted_at`。
- `created_by` / `updated_by` 可空仅限系统初始化或迁移导入场景；应记录 actor_type 和来源。
- 历史事实表优先追加记录，不更新旧记录；确需修正时新增更正记录并保留原记录。
- 审计快照必须脱敏，禁止记录 API Key、密码、访问令牌、完整客户敏感联系方式或不必要的个人信息。

## V1.2.4 关键业务模型修订

### A. 发布表现数据：统一事实来源，消除重复模型

V1.1 同时定义了 `actual_performance` 与 `performance_observations`，两者都表达发布后的实际表现，职责重叠。V1.2 统一采用以下模型：

- `publish_records`：一次发布行为及平台内容身份。
- `publish_snapshots`：某次数据采集批次。
- `performance_metrics`：指标字典。
- `performance_observations`：该采集批次中某项指标的观测值。
- `actual_performance`：不再作为独立重复事实表创建。原预测模块对 `actual_performance` 的引用，统一改为引用 `performance_observations`，必要时通过 `publish_snapshots` 关联到发布记录。

`performance_observations` 规范字段：

- `id` UUID PK
- `publish_snapshot_id` UUID FK → `publish_snapshots.id`
- `metric_id` UUID FK → `performance_metrics.id`
- `metric_value` NUMERIC/规范化数值，按指标定义的单位和精度解释
- `metric_value_text` TEXT NULL，仅用于非数值型观测
- `source_type` TEXT
- `confidence_note` TEXT NULL
- `created_at` UTC timestamp

约束：

- UNIQUE (`publish_snapshot_id`, `metric_id`)
- `publish_snapshots` 必须关联 `publish_records`
- 指标单位、数值类型和允许聚合方式由 `performance_metrics` 定义
- 同一发布内容允许多个采集批次；不同批次不得覆盖旧观测
- 预测误差通过 `prediction_errors.actual_observation_id` 关联实际观测；不允许再引用已废止的 `actual_performance_id`

### B. 发布记录与项目时间字段

- `content_projects.actual_publish_at` 仅作为项目层面的汇总/展示字段，不作为发布事实的唯一来源。
- 一项目可有多条 `publish_records`，例如跨平台发布或同平台重新发布。
- `publish_records` 的 `creator_account_id`、`platform_id` 必须与实际发布账号匹配；由服务层校验账号所属平台。
- `platform_content_id` 在平台范围内应尽可能唯一；若平台允许重复或缺失，采用 `(platform_id, creator_account_id, platform_content_id)` 条件唯一策略，并允许 NULL。
- `content_url` 是外部链接，不作为主键。

### C. 预测模型数据关联

- `prediction_runs.feature_snapshot_id` 与 `prediction_feature_snapshots.id` 建立明确外键；创建预测运行与特征快照应在同一事务中完成，或通过先创建 run 再补齐快照的明确状态机实现。
- `prediction_errors` 通过 `actual_observation_id` 关联观测事实，并保存计算版本、计算时间和指标口径。
- 预测误差是派生数据，可重算；原始预测结果和原始观测值不可因重算而覆盖。
- `prediction_results` 的唯一约束建议为 `(prediction_run_id, metric_code, scenario_type)`。
- `confidence_level`、`probability` 的取值范围必须校验；无统计依据时允许 NULL，不得伪造置信度。
- 预测数据集必须记录数据截止时间，避免训练或回测时使用预测时点之后的数据。

### D. 选题与项目关联

- `topics` 与 `content_projects` 通过 `topic_projects` 建立多对多关联。
- `topic_sources` 保存来源信息，不等同于研究证据；若来源需要证据等级和结论验证，必须进入研究模块。
- `inspirations` 可通过独立 `inspiration_topic_links`（V1.2 新增）关联多个选题；不得把原始灵感直接覆盖成选题。
- `topic_evaluations` 仅作为选题与评分运行的关联/业务状态记录，实际评分明细仍以 `scoring_runs` / `scoring_items` 为准。

### E. 文案、分镜与制作版本

- `scripts` 是文案聚合根，`script_versions` 是不可变版本。
- `scripts.current_version_id` 必须引用属于同一 `script_id` 的版本；服务层事务校验该归属。
- `storyboard_versions.script_version_id` 必须引用真实文案版本，不能只引用文案主表。
- `storyboard_shots` 只能属于一个 `storyboard_version`；镜头顺序在版本内唯一：UNIQUE (`storyboard_version_id`, `shot_number`)。
- `production_versions` 记录工程/成片资产版本；`asset_id` 必须引用 `assets`。
- AI 修改文案或分镜时，必须创建新版本或明确的草稿 revision，不得覆盖已审核/已发布版本。

### F. 文件与存储位置

- `assets` 表示逻辑素材身份；`asset_locations` 表示一个素材的物理副本位置。
- `assets.sha256` 可为空（尚未完成哈希时），哈希完成后由后台任务补齐；唯一性策略需允许同一内容有多个文件名和多个副本。
- 推荐建立 `asset_hashes`（V1.2 新增）支持多算法和文件变更核验：`id`、`asset_id`、`algorithm`、`digest`、`verified_at`、`created_at`；UNIQUE (`algorithm`, `digest`, `asset_id`)。
- `asset_locations.relative_path` 必须相对于 `storage_roots.root_path`，数据库不保存依赖某台电脑盘符的绝对路径作为唯一定位。
- `storage_roots` 增加 `last_error`、`checked_at`、`capabilities_json`、`is_default`；路径可访问性是动态状态，不代表素材本体丢失。
- 同一素材可以有多个副本；`asset_locations` 对 `(asset_id, storage_root_id, relative_path)` 设置唯一约束。
- 文件导入/移动/删除使用 `file_import_jobs` 或统一文件操作任务状态机。执行顺序必须可恢复：先登记意图，再执行文件动作，再校验哈希，最后提交完成状态。
- 不允许数据库记录已标记完成但文件尚未落地；失败时保留错误状态并提供重试/补偿。
- NAS 离线只将对应 location 标记为 unavailable，不删除 asset 记录，不影响本地数据库可用。

## V1.2.5 AI 双通道数据模型（权威定义）

AI 接入分为两类，数据库必须同时表达，但不得把两类执行控制能力混为一谈：

**通道 A：外部 AI 客户端 + MCP**

- 豆包、WorkBuddy 或其他兼容客户端由用户在各自客户端内控制模型、账号和执行过程。
- Creator OS 通过 MCP 暴露工具、资源和提示模板，并记录已知的任务、工具调用、结果引用及人工审批。
- Creator OS 不得假设能够读取外部客户端内部模型名称、Token、成本或完整对话；拿不到的数据必须为 NULL / unknown，不得推测。

**通道 B：Creator OS 直接调用 AI Provider API**

- 用户自行配置 Provider、API Base URL、模型、凭据引用和用途路由。
- Creator OS 的 Provider Adapter 负责调用协议适配、超时、重试、用量解析、成本估算和错误分类。
- 直接 API 为可选能力，不是系统运行前提；不配置 API Key 不影响 MCP 外部客户端模式。
- API Key 只能存 Windows 凭据管理器或系统安全存储；数据库仅保存安全存储引用。

### AI 表结构

#### `ai_clients`

外部 AI 客户端实例。建议字段：

- `id` UUID PK
- `client_code` TEXT
- `client_name` TEXT
- `client_type` TEXT（如 doubao、workbuddy、other）
- `connection_type` TEXT（mcp_stdio、mcp_http、manual、other）
- `endpoint` TEXT NULL
- `connection_status` TEXT
- `capabilities_json` TEXT/JSON，含 schema_version
- `last_connected_at` UTC NULL
- `created_at`、`updated_at`

约束：`client_code` 唯一。客户端内部模型信息不可验证时不得写入伪造模型记录。

#### `mcp_servers`

- `id` UUID PK
- `server_code` TEXT UNIQUE
- `server_name` TEXT
- `transport_type` TEXT
- `endpoint` TEXT NULL
- `command` TEXT NULL
- `arguments_json` JSON NULL
- `environment_ref` TEXT NULL（环境变量凭据引用，不存密钥值）
- `configuration_json` JSON
- `server_status` TEXT
- `last_health_check_at` UTC NULL
- `created_at`、`updated_at`

MCP 传输方式和可用能力必须以实际客户端/服务端实现为准；配置项不可用时保持 NULL，不虚构支持能力。

#### `mcp_tools`

- `id` UUID PK
- `server_id` UUID FK → `mcp_servers.id`
- `tool_name` TEXT
- `tool_description` TEXT
- `input_schema_json` JSON
- `output_schema_json` JSON NULL
- `tool_status` TEXT
- `version` TEXT
- `discovered_at` UTC
- `created_at`、`updated_at`

约束：UNIQUE (`server_id`, `tool_name`, `version`)。工具 schema 应保存发现时快照，便于追溯工具定义变化。

#### `ai_providers`

- `id` UUID PK
- `provider_code` TEXT UNIQUE
- `provider_name` TEXT
- `provider_type` TEXT（hosted_api、compatible_api、local_endpoint 等）
- `api_base_url` TEXT
- `protocol_type` TEXT（具体协议适配器代码）
- `status` TEXT
- `default_credential_ref_id` UUID NULL FK → `ai_credentials_refs.id`
- `created_at`、`updated_at`

Provider 的 API Base URL 不是秘密，但可能含租户信息；日志输出时需按策略脱敏。

#### `ai_provider_models`

- `id` UUID PK
- `provider_id` UUID FK → `ai_providers.id`
- `model_code` TEXT
- `model_name` TEXT
- `model_type` TEXT
- `supported_capabilities_json` JSON
- `context_window` BIGINT NULL
- `max_output_tokens` BIGINT NULL
- `input_price_per_million` NUMERIC / scaled integer NULL
- `output_price_per_million` NUMERIC / scaled integer NULL
- `cached_input_price_per_million` NUMERIC / scaled integer NULL
- `currency_code` TEXT NULL
- `pricing_unit` TEXT NULL
- `pricing_updated_at` UTC NULL
- `model_metadata_json` JSON NULL
- `status` TEXT
- `created_at`、`updated_at`

约束：UNIQUE (`provider_id`, `model_code`)。计价信息必须带币种、计价单位和更新时间；未知价格为 NULL，不可填 0 伪装免费。

#### `ai_credentials_refs`

- `id` UUID PK
- `provider_id` UUID FK → `ai_providers.id`
- `credential_name` TEXT
- `secure_storage_type` TEXT（windows_credential_manager、os_keychain、secret_service 等）
- `secure_storage_ref` TEXT
- `credential_status` TEXT
- `created_at`、`updated_at`
- `last_verified_at` UTC NULL
- `last_error_code` TEXT NULL

禁止字段：`api_key`、`secret_value`、明文 token。安全存储引用本身也应避免在日志中完整输出。删除凭据时，先确认 Provider 不再引用，再调用安全存储适配器清理实际凭据；数据库记录保留必要审计痕迹或按安全策略脱敏。

#### `ai_model_routes`（V1.2 新增）

用途：按任务用途选择 Provider / Model，允许用户手动覆盖。

- `id` UUID PK
- `route_code` TEXT UNIQUE
- `task_type` TEXT
- `purpose` TEXT
- `provider_id` UUID FK
- `model_id` UUID FK → `ai_provider_models.id`
- `priority` INTEGER
- `is_default` BOOLEAN
- `route_config_json` JSON NULL
- `status` TEXT
- `created_at`、`updated_at`

约束：一个任务用途只能有一个有效默认路由（通过部分唯一索引或事务服务实现）；Provider 与 Model 必须匹配同一服务商。路由决策应记录到每次任务执行快照，后续修改路由不改变历史任务事实。

#### `ai_tasks`

- `id` UUID PK
- `task_name` TEXT
- `task_type` TEXT
- `connection_type` TEXT（external_mcp、direct_api、manual 等）
- `provider_id` UUID NULL FK
- `model_id` UUID NULL FK
- `client_id` UUID NULL FK → `ai_clients.id`
- `source_module` TEXT
- `source_object_type` TEXT NULL
- `source_object_id` UUID NULL
- `related_project_id` UUID NULL FK → `content_projects.id`
- `task_status` TEXT（pending_submit、submitted、running、waiting_input、pending_review、accepted、rejected、failed、cancelled）
- `priority` INTEGER
- `input_summary` TEXT NULL
- `input_reference` TEXT NULL
- `created_by` UUID NULL
- `created_at`、`started_at`、`completed_at`、`updated_at`

规则：external_mcp 任务的 provider_id/model_id 可以为空；direct_api 任务必须关联 Provider 和 Model。`source_object_id` 是多态引用，不能伪装成普通外键，必须由领域服务校验。

#### `ai_task_runs`

- `id` UUID PK
- `ai_task_id` UUID FK → `ai_tasks.id`
- `run_number` INTEGER
- `connection_snapshot_json` JSON
- `input_snapshot_json` JSON
- `output_snapshot_json` JSON NULL
- `execution_status` TEXT（pending、running、waiting_input、succeeded、failed、cancelled）
- `idempotency_key` TEXT NULL
- `started_at`、`completed_at`
- `error_code` TEXT NULL
- `error_message` TEXT NULL（脱敏）
- `created_at`

约束：UNIQUE (`ai_task_id`, `run_number`)；若提供幂等键，则在任务作用域内唯一。每次重试创建新 run，不覆盖旧 run。

#### `ai_task_steps`

- `id` UUID PK
- `ai_task_run_id` UUID FK → `ai_task_runs.id`
- `step_number` INTEGER
- `step_name` TEXT
- `step_type` TEXT
- `input_reference` TEXT NULL
- `output_reference` TEXT NULL
- `step_status` TEXT（pending、running、succeeded、failed、skipped、cancelled）
- `retry_count` INTEGER
- `error_code` TEXT NULL
- `error_message` TEXT NULL（脱敏）
- `started_at`、`completed_at`

约束：UNIQUE (`ai_task_run_id`, `step_number`)。

#### `ai_task_artifacts`

- `id` UUID PK
- `ai_task_run_id` UUID FK
- `artifact_type` TEXT
- `artifact_reference` TEXT
- `artifact_version` TEXT NULL
- `target_object_type` TEXT NULL
- `target_object_id` UUID NULL
- `review_status` TEXT（pending、accepted、partial_accepted、rejected）
- `created_at`

产出物大型内容保存在文件系统或对应业务版本表中，artifact_reference 只保存可解析的引用。

#### `ai_tool_calls`

- `id` UUID PK
- `ai_task_run_id` UUID FK
- `step_id` UUID NULL FK → `ai_task_steps.id`
- `tool_name` TEXT
- `tool_source` TEXT（mcp、internal、provider_function 等）
- `tool_definition_version` TEXT NULL
- `call_arguments_summary` TEXT NULL
- `call_result_summary` TEXT NULL
- `call_status` TEXT
- `error_code` TEXT NULL
- `error_message` TEXT NULL（脱敏）
- `started_at`、`completed_at`

不得记录 API Key、密码、完整敏感参数或未经脱敏的客户信息。若需保存完整工具输入输出，应进入受控文件/审计存储并设定保留策略。

#### `ai_usage_records`

- `id` UUID PK
- `ai_task_run_id` UUID FK
- `provider_id` UUID NULL FK
- `model_id` UUID NULL FK
- `usage_source` TEXT（provider_reported、estimated、unknown）
- `input_tokens` BIGINT NULL
- `output_tokens` BIGINT NULL
- `cached_input_tokens` BIGINT NULL
- `reasoning_tokens` BIGINT NULL
- `total_tokens` BIGINT NULL
- `estimated_cost_minor` BIGINT NULL
- `actual_cost_minor` BIGINT NULL
- `currency_code` TEXT NULL
- `pricing_snapshot_json` JSON NULL
- `usage_status` TEXT
- `created_at`

规则：Token 数未知则 NULL；服务商未提供真实账单时 actual_cost_minor 必须 NULL；estimated 与 actual 不可混用。MCP 外部客户端未暴露用量时不创建虚构记录，可创建 usage_source=unknown 的明确未知记录（如确有统计需要）。

#### `ai_approvals`

- `id` UUID PK
- `task_id` UUID FK → `ai_tasks.id`
- `task_run_id` UUID NULL FK → `ai_task_runs.id`
- `operation_type` TEXT
- `target_object_type` TEXT
- `target_object_id` UUID NULL
- `proposed_change_reference` TEXT NULL
- `approval_status` TEXT（枚举：pending、approved、rejected、expired、cancelled、destroyed；仅 approved 且拟执行内容未变化时有效；expired 仅表示内容或目标版本变化导致失效；destroyed 仅保留最小审计元数据）
- `approver_id` UUID NULL
- `approval_comment` TEXT NULL
- `approval_date` TEXT（本地日历日 YYYY-MM-DD；今日 / 历史分组依据）
- `reviewed_at` UTC NULL
- `approved_at` UTC NULL
- `destroyed_at` UTC NULL
- `created_at`

审批必须绑定具体任务执行及拟执行操作；审批通过后若拟执行内容发生变化，原审批失效并重新审批。审批记录按 `approval_date` 与当前本地日期分为今日审批记录与历史审批记录，日期变更自动归入历史；历史中 `approval_status = pending` 且 `reviewed_at IS NULL` 的记录在 `approval_date` + 8 天 00:00 自动销毁（状态置 destroyed，清空载荷，仅保留最小元数据）。发布、删除、覆盖、批量写入等高风险操作必须人工确认。

#### `ai_task_approvals`

继续保留 V1.1 的“产出物审核”用途，与 `ai_approvals` 的“执行前操作审批”分开：

- `id` UUID PK
- `ai_task_run_id` UUID FK
- `reviewer_id` UUID NULL
- `approval_status` TEXT（枚举：pending、accepted、partial_accepted、rejected）
- `review_comment` TEXT NULL
- `reviewed_at` UTC NULL
- `created_at`

#### `ai_provider_health_checks`（V1.2 新增）

- `id` UUID PK
- `provider_id` UUID FK
- `credential_ref_id` UUID NULL FK
- `check_status` TEXT
- `latency_ms` INTEGER NULL
- `error_code` TEXT NULL
- `checked_at` UTC
- `safe_detail` TEXT NULL

只记录健康检查结果，不保存认证请求头或密钥。

### Skills 与工作流版本

- `skills` 必须有稳定 `skill_code`、版本号、状态、内容摘要和 `content_hash`；版本更新创建新版本，不覆盖历史内容。
- 建议拆分 `skill_definitions` 与 `skill_versions`；若第一阶段维持单表，至少 UNIQUE (`skill_name`, `skill_version`)。
- `workflow_definitions` 与 `workflow_runs` 分离；定义变更必须新版本，运行实例保存 definition_version_id 或完整 definition snapshot。
- `workflow_step_runs` 必须关联 `workflow_run_id`，并对 `(workflow_run_id, step_code, attempt_number)` 建立唯一约束。
- 工作流重试必须保留每次 attempt，不得覆盖之前的错误与输出。

## V1.2.6 商业数据与财务事实规范

V1.1 的 `business_transactions` 与 `business_costs` 有重复保存成本/收支的风险。V1.2 采用“业务事实分类 + 统一金额流水”的原则：

1. `leads` 表示线索，不表示收入。
2. `deals` 表示合同/成交事实，不等同于实际收款。
3. `business_transactions` 表示实际发生的资金收付或经确认的财务流水。
4. `business_costs` 表示成本业务明细；若已生成财务支出流水，应通过 source_type/source_id 关联，不能在 ROI 汇总时重复计算。
5. 应收、应付、已收、已付和合同额必须分开统计；合同金额不能直接当作现金收入。

### `business_transactions` 补充字段

- `id` UUID PK
- `project_id` UUID NULL FK
- `deal_id` UUID NULL FK
- `transaction_type` TEXT（income、expense、refund、transfer、adjustment）
- `amount_minor` BIGINT
- `currency_code` TEXT
- `transaction_date` UTC/date
- `payment_status` TEXT
- `counterparty_id` UUID NULL FK → customers.id
- `source_type` TEXT NULL
- `source_id` UUID NULL
- `description` TEXT
- `created_at`

约束：金额必须大于 0；方向由 transaction_type 表达；冲销采用新流水，不修改已确认历史流水。内部转账不得计入经营收入/成本。

### V1.2 建议新增商业表

#### `deal_items`

成交/合同明细：`id`、`deal_id`、`item_name`、`quantity`、`unit`、`unit_price_minor`、`amount_minor`、`description`。用于拆分不同产品/服务项目，不将明细 JSON 作为唯一结构。

#### `receivables`

应收款计划：`id`、`deal_id`、`due_date`、`amount_minor`、`currency_code`、`receivable_status`、`created_at`。

#### `payables`

应付款计划：`id`、`project_id` NULL、`deal_id` NULL、`due_date`、`amount_minor`、`currency_code`、`payable_status`、`created_at`。

#### `transaction_allocations`

收付款与应收/应付分配：`id`、`transaction_id`、`receivable_id` NULL、`payable_id` NULL、`allocated_amount_minor`、`created_at`。用于支持分期收款、部分付款和一笔款项分配到多项应收应付。

#### `business_costs`

成本明细必须增加 `cost_status`、`source_transaction_id` NULL、`quantity` NULL、`unit` NULL、`unit_cost_minor` NULL、`currency_code`。成本确认和现金支付是不同事实；成本确认不等于付款完成。

#### `customer_contacts`

若客户有多个联系人，单独保存：`id`、`customer_id`、`contact_name`、`contact_method`、`contact_value_encrypted_ref` 或受控安全引用、`is_primary`、`created_at`。联系方式不得无保护写入审计日志或 AI 调用日志。

### ROI 口径

- 必须在报告/分析模型中明确采用合同额、确认收入、实际回款或毛利中的哪一种。
- ROI 计算需要指定归因窗口、归因模型、成本口径和币种。
- 归因不确定性必须保留；不能把相关性或最后触点直接描述为确定因果。
- 汇总表可重建，原始流水不可被汇总结果取代。

## V1.2.7 用户、权限与单人模式

当前单人模式下：

- 初始化创建一个本地 owner 用户；本地桌面使用不强制引入在线注册体系。
- `users` 保留稳定 UUID、username、display_name、status、created_at、updated_at。
- `roles`、`permissions`、`user_roles`、`role_permissions` 可以在第一阶段建立最小结构或作为 P1 实施；但服务层必须使用统一授权接口，不能把“当前只有一个用户”写死在每个业务模块中。
- `created_by`、`updated_by` 对本地 owner 写入其 user UUID；系统自动任务使用明确的 actor_type=system 和系统 actor 标识。
- 多人协作上线前必须补齐登录认证、会话管理、资源授权和数据隔离策略；不能仅凭已有 users 表就宣称多用户安全能力已经完成。

## V1.2.8 系统管理表补充

V1.1 已有 `system_settings`、`database_migrations`、`database_connections`、`backup_records`、`restore_records`、`audit_logs`、`system_logs`、`background_jobs`。V1.2 明确以下字段和新增表。

### `database_migrations`

增加 `execution_duration_ms`、`error_code`、`error_message`、`app_version`、`database_engine`。迁移编号和 checksum 必须唯一；已成功执行的迁移脚本不可修改。

### `backup_records`

增加 `backup_scope`、`source_database_engine`、`database_schema_version`、`app_version`、`manifest_reference`、`encryption_status`、`verified_at`、`retention_until`、`error_message`。备份 manifest 应列明数据库快照、配置、文件资产范围、哈希和版本。

### `restore_records`

增加 `pre_restore_backup_id`、`verification_status`、`restored_schema_version`、`operator_id`。恢复前必须先备份当前状态。

### `audit_logs`

增加 `correlation_id`、`request_id`、`actor_source`、`reason`、`result_code`。before/after 快照必须脱敏；审计表原则上只追加，不允许普通用户修改或删除。

### `background_jobs`

增加 `job_code`、`queue_name`、`idempotency_key`、`attempt_count`、`max_attempts`、`next_retry_at`、`locked_at`、`locked_by`、`heartbeat_at`、`cancel_requested_at`、`error_code`。约束和索引必须支持崩溃后恢复、租约超时回收和重复任务防护。

### V1.2 新增表

#### `idempotency_keys`

- `id` UUID PK
- `scope` TEXT
- `idempotency_key` TEXT
- `request_hash` TEXT
- `response_reference` TEXT NULL
- `operation_status` TEXT
- `expires_at` UTC NULL
- `created_at`
- UNIQUE (`scope`, `idempotency_key`)

同一幂等键若 request_hash 不同，必须拒绝并返回冲突，不能复用旧结果。

#### `outbox_events`

- `id` UUID PK
- `aggregate_type` TEXT
- `aggregate_id` UUID
- `event_type` TEXT
- `event_version` INTEGER
- `payload_json` JSON
- `event_status` TEXT
- `created_at`
- `published_at` UTC NULL
- `attempt_count` INTEGER
- `last_error` TEXT NULL

仅在需要保证“业务数据提交与事件发布”一致性时启用 Outbox。事件发布可重复，消费者必须幂等。

#### `notifications`

- `id` UUID PK
- `recipient_user_id` UUID NULL FK
- `notification_type` TEXT
- `title` TEXT
- `body` TEXT
- `related_object_type` TEXT NULL
- `related_object_id` UUID NULL
- `read_at` UTC NULL
- `created_at`
- `expires_at` UTC NULL

#### `sync_jobs`

用于未来多设备同步，不代表第一阶段必须上线同步功能：

- `id` UUID PK
- `device_id` UUID NULL
- `sync_direction` TEXT
- `sync_status` TEXT
- `cursor_token` TEXT NULL
- `started_at`、`completed_at`
- `error_message` TEXT NULL

#### `devices`

未来设备登记：

- `id` UUID PK
- `device_name` TEXT
- `device_type` TEXT
- `device_status` TEXT
- `last_seen_at` UTC NULL
- `created_at`

#### `data_export_jobs`

- `id` UUID PK
- `export_type` TEXT
- `filter_snapshot_json` JSON
- `export_status` TEXT
- `output_asset_id` UUID NULL FK → assets.id
- `created_at`、`completed_at`
- `error_message` TEXT NULL

## V1.2.9 标签、分类与通用字典补充

V1.1 引用了 `tag_id`，但未定义统一标签表。V1.2 增加：

### `tags`

`id`、`tag_code`、`tag_name`、`tag_category`、`description`、`status`、`created_at`、`updated_at`。`tag_code` 唯一。

`project_tags`、`asset_tags` 统一引用 `tags.id`。知识库的 `knowledge_tags` 若需要独立知识标签体系，应明确其与全局 tags 的关系；第一阶段优先复用统一 tags，避免同一标签重复维护。

### `inspiration_topic_links`

`id`、`inspiration_id`、`topic_id`、`relation_type`、`created_at`；UNIQUE (`inspiration_id`, `topic_id`, `relation_type`)。

### 通用字典原则

平台、指标、任务类型等稳定枚举可使用代码常量与数据库 CHECK 约束，不必为每个枚举建立字典表。需要用户动态维护、排序、多语言或扩展属性的分类才建立独立字典表。

## V1.2.10 关系完整性与核心约束清单

以下为必须落实的约束，不限于示例索引：

| 表 | 约束 |
|-|-|
| platforms | UNIQUE(platform_code) |
| creator_accounts | FK(platform_id)；平台内账号标识按业务规则唯一 |
| account_metrics | UNIQUE(creator_account_id, metric_date, collected_at) 或按采集批次定义唯一 |
| content_projects | FK(account_id, platform_id)；项目代码在规定作用域内唯一 |
| project_stages | UNIQUE(project_id, stage_code) |
| project_relations | source_project_id != target_project_id |
| topics | 状态值 CHECK；重要对象启用 revision |
| topic_projects | UNIQUE(topic_id, project_id, relation_type) |
| assets | file_size >= 0；duration_ms >= 0（允许 NULL） |
| asset_locations | UNIQUE(asset_id, storage_root_id, relative_path) |
| research_sources | DOI/ISBN 可空；来源 URL 不作为主键 |
| claim_evidence_links | UNIQUE(claim_id, evidence_id, support_type) |
| script_versions | UNIQUE(script_id, version_number) |
| storyboard_versions | UNIQUE(project_id, version_number) 或在聚合根内定义唯一作用域 |
| storyboard_shots | UNIQUE(storyboard_version_id, shot_number) |
| scoring_model_versions | UNIQUE(scoring_model_id, version_number) |
| scoring_items | UNIQUE(scoring_run_id, dimension_id) |
| prediction_model_versions | UNIQUE(prediction_model_id, version_number) |
| prediction_results | UNIQUE(prediction_run_id, metric_code, scenario_type) |
| publish_snapshots | FK(publish_record_id)；采集时间必填 |
| performance_observations | UNIQUE(publish_snapshot_id, metric_id) |
| experiment_projects | UNIQUE(experiment_id, project_id) |
| deals | 金额非负；currency_code 必填 |
| business_transactions | amount_minor > 0；currency_code 必填 |
| knowledge_relations | source_entity_id != target_entity_id（若业务允许自指则显式例外） |
| ai_provider_models | UNIQUE(provider_id, model_code) |
| ai_credentials_refs | secure_storage_ref 必填且非空；不得存 secret_value |
| ai_task_runs | UNIQUE(ai_task_id, run_number) |
| ai_task_steps | UNIQUE(ai_task_run_id, step_number) |
| ai_usage_records | Token 数不得为负；成本可空 |
| workflow_definitions | UNIQUE(workflow_code, workflow_version) |
| idempotency_keys | UNIQUE(scope, idempotency_key) |
| database_migrations | UNIQUE(migration_version)、checksum 必填 |

数据库层无法表达的跨行或跨表约束，必须在领域服务层实现并通过集成测试验证。

## V1.2.11 索引规范

除主键和唯一约束自动/显式产生的索引外，第一阶段至少评估并建立以下索引：

- `content_projects(creator_account_id, project_status, updated_at)`
- `content_projects(platform_id, planned_publish_at)`
- `project_tasks(task_status, due_at, priority)`
- `topics(topic_status, updated_at)`
- `asset_locations(storage_root_id, availability_status)`
- `assets(sha256)`（允许 NULL；按实际重复检测策略）
- `research_sources(doi)`（非空时唯一性按业务需要）
- `research_claims(research_task_id, verification_status)`
- `script_versions(script_id, version_number DESC)`
- `storyboard_shots(storyboard_version_id, shot_number)`
- `scoring_runs(project_id, created_at DESC)`
- `prediction_runs(project_id, prediction_time DESC)`
- `publish_records(creator_account_id, published_at DESC)`
- `publish_snapshots(publish_record_id, collected_at DESC)`
- `performance_observations(metric_id, publish_snapshot_id)`
- `leads(lead_status, created_at DESC)`
- `lead_activities(lead_id, activity_at DESC)`
- `business_transactions(project_id, transaction_date)`
- `ai_tasks(task_status, priority, created_at)`
- `ai_tasks(related_project_id, created_at DESC)`
- `ai_task_runs(ai_task_id, run_number DESC)`
- `ai_usage_records(provider_id, model_id, created_at)`
- `background_jobs(job_status, next_retry_at)`
- `audit_logs(resource_type, resource_id, created_at DESC)`
- `system_logs(log_level, created_at DESC)`

索引必须通过实际查询计划与测试数据验证。不得无差别给所有字段建立索引。SQLite 与 PostgreSQL 的部分索引、全文索引等实现可以不同，但业务查询结果必须一致。

## V1.2.12 全文检索与向量检索边界

- SQLite FTS5 用于第一阶段关键词检索；检索索引是可重建派生数据，不是业务事实。
- PostgreSQL 全文检索由 Search Service 适配；业务层不得依赖 FTS5 特有语法。
- 语义/向量检索不是第一阶段数据库必需项。若未来启用，向量数据必须保存 embedding_model、embedding_version、dimension、source_object_id、source_version_id、created_at；模型或维度变更时重新生成，不覆盖旧版本。
- 原始文档、切片和向量索引应保留来源引用、页码/段落位置、哈希和处理版本，确保知识检索可以追溯原文。
- 不得把模型生成的摘要当作原始证据。

## V1.2.13 事务、任务与文件一致性规范

### 事务边界

以下业务写入应在一个数据库事务内完成：

- 创建内容项目及初始阶段/任务。
- 创建文案主表及首个版本。
- 创建分镜版本及镜头明细。
- 创建评分运行及全部评分项、证据关联。
- 创建预测运行、特征快照及预测结果。
- 创建发布采集批次及全部指标观测。
- 创建成交及合同明细。
- 审批通过与业务变更记录（业务变更和审批消费应具备幂等保护）。

### 长耗时任务

AI 调用、视频转码、文件哈希、NAS 扫描、备份、报告生成不得在数据库事务中执行。流程为：

1. 事务内创建任务和待处理状态。
2. 提交事务。
3. 后台 worker 执行外部操作。
4. 再开启短事务写入结果和状态。
5. 失败时保存错误码、重试次数和可恢复上下文。

### 文件操作状态机

文件导入/移动/删除应使用明确状态：  
`pending → copying → verifying → completed`；失败进入 `failed`，人工取消进入 `cancelled`。重试必须安全，重复执行不得产生不可控重复副本。删除文件应先标记待删除并检查引用，成功后再更新位置状态；禁止因数据库事务回滚假设文件操作也会回滚。

### Outbox 与事件

需要将业务变更通知工作流、索引或统计服务时，采用同事务写入 `outbox_events`。消费者以 event_id 幂等处理；失败可重试。第一阶段不部署 Kafka/RabbitMQ，数据库 Outbox + 后台 worker 足够。

## V1.2.14 SQLite 运行参数与并发策略

第一阶段建议：

- WAL 模式。
- `foreign_keys=ON`。
- `busy_timeout` 可配置，初始建议 5000ms，压测后调整。
- `synchronous` 按数据安全与性能权衡设置，不得为了性能随意降低持久性。
- 限制写事务时间；读操作与后台任务合理分离。
- SQLite 写入仍然是单写者模型；连接池不能被理解为可无限并行写入。
- 备份使用 SQLite Online Backup API 或等价一致性机制。
- 启动时执行 schema version 检查；定期或在异常退出后执行完整性检查。
- 不将 SQLite 主数据库放在普通 NAS SMB 共享上。
- 数据库文件损坏、磁盘空间不足、WAL 异常、锁等待超时均应产生可诊断错误与用户通知。

SQLite 连接池大小、后台并发数和缓存参数属于部署配置，应在真实 Windows 工作站上测量后确定，不将未经测试的数值写成硬性性能承诺。

## V1.2.15 备份、恢复与文件资产一致性

备份必须区分：

1. 数据库一致性快照。
2. 系统配置和迁移版本清单。
3. 文件资产备份范围。
4. AI 凭据安全存储的恢复策略（密钥不得导出到普通备份；恢复后需重新验证或重新配置）。
5. 备份 manifest、哈希和校验状态。

建议备份策略：

- 数据库每日自动备份。
- 数据库结构升级、批量导入、批量删除、迁移前强制备份。
- 原始素材和成片按 Storage Root 的备份策略执行；数据库备份不能被误认为已备份所有视频文件。
- NAS 是副本位置之一，不是唯一备份。
- 至少定期进行恢复演练，验证数据库、文件引用、项目版本、AI 任务历史和权限配置。
- 保留策略由用户配置；清理旧备份前先校验至少存在规定数量的有效副本。

恢复顺序：

1. 暂停业务写入和后台 worker。
2. 备份当前数据库及配置。
3. 校验备份 manifest 和哈希。
4. 恢复数据库到隔离位置。
5. 检查 schema version、外键、完整性和核心记录数。
6. 校验文件根目录映射及关键文件可访问性。
7. 重新验证外部 Provider 凭据，不恢复明文密钥。
8. 通过验收后切换为活动数据库。
9. 记录 restore_records 与 audit_logs。
10. 恢复后台 worker 和业务访问。

## V1.2.16 SQLite → PostgreSQL 迁移细则

- 迁移前冻结 schema 版本并生成不可变备份。
- 建立字段映射表：逻辑字段、SQLite 类型、PostgreSQL 类型、NULL 规则、默认值、转换规则、校验规则。
- UUID、时间、金额、JSON、布尔、枚举必须逐项验证。
- 迁移顺序按外键依赖拓扑排序；循环引用采用先建表、后补约束或分阶段导入。
- 所有记录数、关键字段摘要、关系完整性和文件哈希必须校验。
- FTS5 索引在目标库重建，不直接迁移内部索引结构。
- 数据库连接配置切换前先进行只读验收；切换后保留 SQLite 只读副本。
- 第一阶段采用停写迁移，不采用双写。
- 回退前必须判断 PostgreSQL 是否已产生新写入；有新写入时不能直接恢复旧 SQLite，必须制定差异回迁方案。
- 迁移演练至少覆盖空库、真实数据集、异常中断、重复执行和回退场景。

## V1.2.17 数据库版本升级规范

- 数据库结构版本与应用版本独立管理。
- 每个迁移脚本有唯一编号、名称、checksum、目标引擎和兼容应用版本。
- 已执行迁移不可修改；任何修正都通过新的前向迁移实现。
- 升级前检查磁盘空间、备份状态、数据库版本和应用兼容范围。
- 升级脚本必须支持明确的失败检测；不能保证安全回滚的 DDL 不得伪装成可逆迁移。
- 破坏性变更采用 expand-and-contract：先新增兼容字段/表，迁移数据，切换读写，确认稳定后再移除旧结构。
- 数据迁移脚本必须可重复检测执行状态，不得重复插入或破坏数据。

## V1.2.18 数据保留与清理

- 项目、选题、文案、分镜、知识文档等可恢复业务对象采用软删除。
- 发布快照、评分运行、预测运行、AI 执行记录、审计日志、财务流水属于历史事实，默认只追加，不随父对象删除。
- 日志与临时任务输出可以设置保留期限；清理前必须确认不会影响审计、错误诊断、预测回测或合规要求。
- 资产文件删除前必须检查所有业务引用、衍生文件、备份状态和回收站策略。
- 永久删除必须记录操作者、对象、范围、原因和结果；AI 不得自行执行不可逆永久删除。

## V1.2.19 P0 / P1 / P2 数据库实施优先级

### P0：第一阶段必须完成

- SQLite schema、迁移框架、Repository 边界和 UUID。
- 用户/平台/账号、项目、选题、素材、研究、文案、分镜、制作、评分、预测、发布、商业基础、知识库基础表。
- `publish_snapshots` + `performance_observations` 统一表现数据模型。
- AI 双通道基础表：ai_clients、mcp_servers、mcp_tools、ai_providers、ai_provider_models、ai_credentials_refs、ai_tasks、ai_task_runs、ai_task_steps、ai_task_artifacts、ai_tool_calls、ai_usage_records、ai_approvals。
- Windows 系统安全存储凭据引用适配器；禁止数据库明文密钥。
- 基础索引、外键、唯一约束、事务和幂等机制。
- 本地数据库备份、恢复、审计和文件位置索引。
- NAS 离线状态处理。
- SQLite WAL、foreign_keys、busy_timeout 和错误诊断。
- 数据库迁移脚本不可变规则。

### P1：核心系统稳定后实施

- AI 模型路由、Provider 健康检查、预算/用量统计。
- 商业应收应付、分期收款、成本流水关联。
- Outbox 事件、通知、后台任务租约与自动重试。
- 完整的权限 RBAC 表和管理界面。
- 运营汇总表、预测校准汇总、实验分析。
- 数据导入导出任务、增强型数据校验和恢复演练。

### P2：有明确需求后实施

- 手机端同步、设备登记和多端冲突解决。
- PostgreSQL 适配器及真实迁移演练。
- 向量检索、独立搜索服务、分析数据库。
- 多用户隔离、团队/组织空间和细粒度权限。
- 复杂多 Provider 路由策略和成本预算自动控制。

优先级表示实施时间，不表示可以破坏逻辑模型。P1/P2 表可按迁移脚本分阶段创建，但接口和数据语义必须保持兼容。

## V1.2.20 开发交付物清单

进入编码前，开发团队必须生成并纳入版本控制：

1. 逻辑 ER 图（按业务模块分图，并提供总览图）。
2. 数据字典（表、字段、逻辑类型、物理类型、NULL、默认值、约束、说明）。
3. 外键关系清单与删除策略。
4. 唯一约束和索引清单。
5. 状态机定义（项目、任务、文件操作、AI 任务、工作流、发布、备份、迁移）。
6. SQLite 初始 schema 与后续 migration scripts。
7. PostgreSQL 类型映射与兼容性检查清单。
8. Repository 接口及事务边界清单。
9. 备份 manifest 规范和恢复演练脚本。
10. API Key 安全存储接口与威胁模型。
11. 自动化测试数据集和数据库验收用例。
12. 数据库迁移演练报告模板。

## V1.2.21 验收标准补充

除 V1.1 第十六章原有标准外，V1.2 还必须通过：

### 数据完整性

- 所有外键关系可验证。
- 所有业务唯一键与组合唯一约束生效。
- 非法状态、负数 Token、负数文件大小和无效金额被拒绝。
- 删除主对象不会误删历史版本、发布观测、AI 执行或审计记录。
- 乐观锁可检测并发更新冲突。

### 发布与预测

- 同一发布记录支持多次采集。
- 新采集不会覆盖旧快照。
- 预测误差引用实际观测，不存在第二套重复表现事实表。
- 预测历史不会因后续实际表现变化而被改写。

### AI 安全与追溯

- 未配置 API Key 时 MCP 模式仍可正常使用。
- API Key 不出现在数据库、日志、审计快照和导出文件中。
- 直接 API 任务可以追溯 Provider、Model、凭据引用、路由快照和执行版本。
- 外部 MCP 客户端未提供的模型、Token、成本字段保持未知，不生成虚构值。
- 重试生成新的 ai_task_runs，不覆盖之前执行。
- 高风险操作在执行前必须存在有效审批记录。
- 修改拟执行内容后旧审批不能继续复用。

### 文件一致性

- NAS 离线不会删除素材业务记录。
- 文件导入中断后可恢复或安全重试。
- 哈希校验失败不会把导入标记为 completed。
- 删除文件前检查引用和备份策略。
- 数据库恢复后能识别缺失文件和失效存储根目录。

### 备份恢复

- 能从本地、NAS 和独立副本恢复数据库。
- 恢复后能校验 manifest、schema、外键、关键记录和文件位置。
- 凭据恢复不会把密钥明文写入数据库；必须重新验证凭据引用。
- 完成定期恢复演练并留存报告。

### PostgreSQL 迁移

- SQLite 与 PostgreSQL 对同一 Repository 契约执行相同业务测试。
- 迁移后记录数、UUID、金额、时间、JSON、外键、历史版本和文件引用一致。
- 迁移失败可保留源库并重新执行。
- 切换后回退方案能正确处理新写入，不丢失数据。

## V1.2.22 仍需在物理设计阶段确认的参数

以下项目不应在逻辑规范阶段凭空固定，应在开发验证时确定并记录 ADR：

- SQLx 版本、SQLite 驱动特性和迁移工具的最终组合。
- SQLite 连接池上限、后台任务并发数、busy_timeout 最终值。
- 数据库文件、缓存、日志和备份的实际目录。
- NAS 协议、断线重连和文件校验策略。
- 各类日志与备份保留期限。
- 预测指标精度、采集窗口及平台数据可用性。
- AI Provider 的具体协议兼容范围、模型价格更新机制和预算告警阈值。
- 多用户上线时的认证、授权、组织隔离和同步冲突策略。

任何参数确认都应记录依据、测试环境、结果和变更日期；未经验证的性能数字不得作为产品承诺。

---

# DATABASE V1.2 最终结论

Creator OS 数据库继续采用 **SQLite 起步、PostgreSQL 可迁移、业务层与数据库解耦、文件与数据库分离、历史事实可追溯** 的总体方案。

V1.2 的关键改进是：将 V1.1 的模块和表清单进一步收敛为可实施的数据规范，明确字段类型、约束、关系、状态、事务、文件一致性和验收规则；统一发布表现数据事实来源；明确 AI 外部 MCP 与直接 API 两条通道的数据边界；并将商业流水、系统任务、幂等、备份恢复和迁移过程纳入完整的数据治理范围。

**V1.2 采用规则：**

1. V1.1 原文中未被 V1.2 修订层覆盖的设计继续有效。
2. V1.2 修订层与 V1.1 冲突时，以 V1.2 为准。
3. 开发人员不得自行改变本规范定义的业务事实、关系和历史追溯规则。
4. 具体物理 SQL、索引执行计划和参数须通过迁移脚本、自动化测试和实际运行验证。
5. 任何后续结构调整必须通过新版本迁移脚本和 ADR 留痕，不得静默修改已发布规范。

**文档状态：DATABASE V1.2 逻辑设计规范，作为后续物理数据库设计、ER 图、迁移脚本和数据库实现的基准。**
