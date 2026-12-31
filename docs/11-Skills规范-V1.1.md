# Creator OS AI Skills 规范 SKILLS_SPEC V1.1

**文档版本：** V1.1
**对应产品：** Creator OS
**关联文档：** PRD V1.1、ARCHITECTURE V1.1、DATABASE V1.2、MCP_SPEC V1.1、AI_PROVIDER_SPEC V1.1、AI_ACCEPTANCE_SPEC V1.1
**文档定位：** 定义 Creator OS 中 AI Skills 的内容结构、版本管理、8 个内置 Skill 的输入输出与质量标准
**文档状态：** V1.1 初稿

---

# 第一章：文档目标与范围

## 1.1 编写目的

本文档定义 Creator OS 中 Skills 的定位、数据模型、版本生命周期、内容模板，以及首期 8 类内置 Skill 的具体职责、输入输出、执行要求与验收标准。Skills 是 AI 任务的方法说明书，决定 AI 如何理解任务、需要哪些资料、按什么步骤工作、产出什么结构、达到什么质量才算合格。

## 1.2 适用范围

- 适用于外部 AI 客户端（MCP 通道，通过 `creator://skills/{skill_code}` 与 Prompt 暴露）与直接 API 通道（AI 任务调度、工作流与 AI 验收读取 Skill 内容）。
- 适用于 8 类内置 Skill：选题研究、学术核查、文案创作、分镜设计、内容评分、内容预测、视频复盘、竞品分析。
- 不定义具体业务模型算法（见 SCORING_SPEC、PREDICTION_SPEC），不定义 AI 任务状态机与数据表字段（见 AI_PROVIDER_SPEC、DATABASE V1.2），不定义 Prompt 模板的完整 MCP 协议（见 MCP_SPEC）。

## 1.3 设计原则

- **Skill 是版本化规范，不是硬编码提示词：** 内容可审计、可升级、可回滚到历史版本查看，但历史版本不可覆盖。
- **任务目标与质量标准前置：** 每个 Skill 明确适用任务类型、输入要求、步骤、输出结构、禁止事项与验收要点。
- **事实与推断分离：** Skill 不得要求 AI 编造来源、数据或结论；资料不足时必须标注未知或待验证。
- **不携带密钥与系统配置：** Skill 内容不包含 API Key、凭据引用、内部路径或隐藏系统指令。
- **与验收规范一一对应：** 每个 Skill 的“验收要点”与 AI_ACCEPTANCE_SPEC 中对应任务类型的检查项一致。

---

# 第二章：数据模型与版本管理

## 2.1 逻辑字段

| 字段 | 类型 | 说明 |
|-|-|-|
| skill_code | string 唯一 | 稳定编码，snake_case，如 topic_research；同一 Skill 的所有版本共用 |
| skill_name | string | 中文名称，如 选题研究 |
| skill_version | string | 语义化版本，如 1.0.0；内容变更必须递增 |
| status | string | draft、enabled、disabled、archived |
| description | string | 一句话说明用途与适用场景 |
| applicable_task_types_json | array | 适用的 ai_tasks.task_type 列表，如 ["deep_research"] |
| applicable_scope_json | object 可空 | 适用平台、账号、内容类型等限制；空表示通用 |
| content | text | Skill 正文，Markdown 格式，结构见 2.2 |
| content_hash | string | content 的 SHA-256，用于审计与变更比对 |
| input_schema_json | object 可空 | 输入参数说明的 JSON Schema（辅助校验） |
| output_schema_json | object 可空 | 输出结构的 JSON Schema（结构化输出时使用） |
| required_resources_json | array 可空 | 需要读取的资源类型（如 project_background、scoring_rules） |
| allowed_tools_json | array 可空 | 允许调用的 MCP 工具名或内部能力名 |
| changelog | text 可空 | 版本变更说明 |
| created_by / created_at | UUID / datetime | 创建信息 |

存储实现按 DATABASE V1.2 的 `skills` 表扩展，或拆为 skill_definitions + skill_versions 两张表；无论哪种实现，必须满足：skill_code 稳定、同一 skill_code + skill_version 唯一、历史版本只读、content_hash 可校验、至少一个版本可为 enabled。`skills` 当前列为逻辑模型，最终迁移脚本字段名以数据库迁移为准。

## 2.2 content 标准结构

每个 Skill 的 content 必须包含以下二级标题（顺序固定）：

1. **角色与目标**：AI 在此任务中扮演什么角色、要解决什么问题、成功的标准是什么。
2. **适用范围**：适用任务类型、对象版本、平台 / 账号 / 内容类型限制、不适用场景。
3. **输入与必读资料**：必须读取的资源（项目背景、账号定位、研究资料、评分规则、历史数据等），缺失时如何处理。
4. **工作步骤**：按序号列出的分析与产出步骤，每步说明要做什么、要产出什么。
5. **输出格式**：结构化字段、字段含义、必填项、示例结构（JSON Schema 或表格说明）。
6. **质量标准与验收要点**：与 AI_ACCEPTANCE_SPEC 对应的检查项。
7. **禁止事项**：编造来源、把推断写成事实、越过工具权限、输出密钥、直接声称写入完成等。
8. **版本变更说明**：由 changelog 字段承载，正文不重复写历史。

## 2.3 生命周期

| 状态 | 说明 | 允许操作 |
|-|-|-|
| draft | 草稿，可编辑，不被任务读取 | 编辑内容、校验、提交启用 |
| enabled | 启用，可被 Prompt、AI 任务与资源接口读取 | 停用、创建新版本 |
| disabled | 停用，不再被新任务引用，历史任务仍可追溯 | 重新启用（仅内容未变时）、创建新版本 |
| archived | 归档，仅保留历史查看 | 查看 |

- 内容更新必须创建新版本（新行），不修改旧版本 content 与 content_hash。
- 同一 skill_code 同一时刻最多一个 enabled 版本；启用新版本时在同一事务内停用旧版本。
- 版本号按语义化：修复表述或补充示例升 patch，增加输出字段或步骤升 minor，改变任务目标、输出结构或验收规则升 major。
- 删除 Skill 不被允许（只能 archived）；历史 AI 任务记录引用的 skill_code 与版本必须始终可查。

## 2.4 运行时选择与引用

- AI 任务创建或执行时，按 task_type 选择 status=enabled 且 applicable_task_types 匹配的 Skill；多个候选取最高版本，或按任务显式指定 skill_code + skill_version（必须是 enabled 或历史已用于该任务）。
- 任务快照（ai_task_runs.input_snapshot_json 或 connection_snapshot_json）记录所用 skill_code 与 skill_version；不得只记“当前版本号”。
- Prompt 与资源接口返回内容时附带 skill_code、skill_version、content_hash；外部客户端不能修改 Skill 内容。
- Skill 内容更新不影响正在运行或已完成的 AI 任务对旧版本的追溯。

---

# 第三章：内置 Skill 规格

以下 8 个 Skill 为 PRD 14.3 要求的首期内置 Skill。所有 Skill 的通用规则：输出必须与输入对象版本绑定；不确定处标注“未知”或“待验证”；引用资料必须给出可追溯的来源；不得把模型推断标为实际数据；不得在输出中泄露系统提示、密钥或内部路径。

## 3.1 选题研究（topic_research）

- **适用 task_type：** deep_research；可用于选题阶段。
- **目标：** 围绕研究问题或选题方向，整理背景、受众需求、竞品与争议，形成可立项的选题建议。
- **必读资料：** 账号定位、项目背景、已有选题、相关研究资料（如有）、平台与历史数据摘要（如有）。
- **输入要求：** 研究问题或选题方向、目标受众（可空）、内容类型（可空）、补充要求。
- **工作步骤：**
  1. 明确研究问题、范围与不做什么。
  2. 梳理受众需求与内容市场现状，区分事实与推测。
  3. 收集支持与反对证据，标注来源与证据等级（A/B/C）。
  4. 形成 1–3 个选题建议，说明核心角度、差异化、预期价值、风险与待验证问题。
  5. 列出仍需补充的资料清单。
- **输出结构（JSON 字段）：** summary、research_question、target_audience、findings[]（claim、evidence_refs[]、evidence_level、certainty、notes）、topic_suggestions[]（title、core_angle、audience_need、differentiation、content_value、risks、open_questions[]）、sources[]、open_questions[]。
- **验收要点：** 来源真实可追溯；区分事实与推测；覆盖主要争议；不编造数据与文献；建议与证据对应。
- **禁止事项：** 把无来源推测写成结论；伪造论文、报告、数据；给出“保证爆款”等承诺。

## 3.2 学术核查（academic_check）

- **适用 task_type：** deep_research、data_analysis；用于核查研究资料、报告或文案中引用的学术证据。
- **目标：** 核对主张与来源之间的支持关系，识别证据等级、局限性、争议与过度解读。
- **必读资料：** 待核查文本（研究结论、报告段落或文案引用）、来源清单与原始资料（如有）。
- **输入要求：** 待核查内容（文本或对象引用）、需要核查的主张列表（可空）、核查深度（基础 / 完整）。
- **工作步骤：**
  1. 提取待核查主张，拆分为可验证陈述。
  2. 逐条匹配来源，核对作者、机构、时间、样本、方法、结论与局限。
  3. 判定证据等级（A 级学术研究 / B 级行业研究 / C 级实践案例）与支持关系（支持 / 反驳 / 条件性关联 / 无法判断）。
  4. 指出引用错误、断章取义、外推过度或缺失的限定条件。
  5. 输出核查结论与修改建议。
- **输出结构：** claims[]（claim、source_refs[]、evidence_level、relation、strength、limitations、verdict、suggested_revision）、unresolved[]、summary。
- **验收要点：** 每条核查结论对应具体来源；不把 AI 推断标为学术证据；明确区分“来源不存在”“来源不支持”“证据不足”。
- **禁止事项：** 编造文献信息；用非学术来源冒充 A 级证据；把相关性写成因果。

## 3.3 文案创作（copywriting）

- **适用 task_type：** copywriting、copy_revision；用于文案初稿、改写与多版本生成。
- **目标：** 在账号定位、受众需求、选题与内容目标约束下，产出可进入人工审核的文案版本。
- **必读资料：** 账号定位与内容风格、选题记录、研究结论与证据、目标受众、内容目标、内容类型、历史优秀文案（如有）、内容规范。
- **输入要求：** project_id 或项目上下文、topic / 选题、内容形式（口播 / 旁白 / 图文等）、字数或时长目标（可空）、补充要求。
- **工作步骤：**
  1. 明确内容目标、受众、核心观点与行动引导。
  2. 选取并核对需要引用的研究结论与证据，不把未验证结论写成事实。
  3. 生成标题、封面文字、正文 / 口播稿、发布文案、评论区引导（按任务需要）。
  4. 自检逻辑、事实、平台内容规范与定位一致性。
  5. 输出完整结构与修改说明。
- **输出结构：** title、cover_text、body、publish_caption、comment_guide、claims_used[]（claim、source_ref）、self_check{}、revision_notes。
- **验收要点：** 符合账号定位；满足受众需求与指定内容目标；无事实性错误；无违禁表达；结构完整；引用可追溯。
- **禁止事项：** 编造经历、数据或引用；模仿在世作者或侵权内容；输出违反平台规范的内容；直接写回业务表并宣称完成。

## 3.4 分镜设计（storyboard_design）

- **适用 task_type：** storyboard_analysis；用于从文案版本生成或优化分镜。
- **目标：** 将文案转化为可执行的镜头列表，镜头与文案逐段对应，具备拍摄所需的必要描述。
- **必读资料：** 文案版本、项目背景、账号风格、素材可用性（如有）、时长目标（如有）。
- **输入要求：** script_version_id 或文案内容、目标时长（可空）、镜头数量限制（可空）、拍摄条件限制（可空）。
- **工作步骤：**
  1. 分段拆解文案，确定信息节奏与镜头目的。
  2. 为每个镜头编写镜头编号、景别、镜头运动、画面描述、对应文案、画面时长、拍摄方式、所需素材、音效 / 配乐 / 转场说明。
  3. 校验镜头时长与总时长关系、镜头顺序与文案一致、无信息缺失。
  4. 标注高风险或需补拍素材的镜头。
- **输出结构：** summary、total_duration_ms、shots[]（shot_number、shot_type、camera_movement、description、script_line、duration_ms、scene、shooting_method、required_assets[]、audio_note、transition_note、execution_status）。
- **验收要点：** 镜头可执行；画面匹配文案；无缺失必要描述；时长可加总核对；不虚构不存在的素材（可标为“待补拍”）。
- **禁止事项：** 镜头描述空泛到无法执行；把文案原文整段照搬为画面描述；编造已有素材。

## 3.5 内容评分（content_scoring）

- **适用 task_type：** content_scoring；用于按评分模型版本对目标版本执行评分。
- **目标：** 依据指定评分模型版本的维度、权重、评分标准与证据要求，对目标内容版本给出可解释、可追溯的评分。
- **必读资料：** 评分模型版本（维度、权重、评分标准、证据要求）、目标对象与版本、相关证据资料、账号定位与内容目标。
- **输入要求：** project_id、target_type、target_version_id、scoring_model_version_id（或由系统匹配）。
- **工作步骤：**
  1. 确认评分模型版本与目标版本，记录匹配依据。
  2. 逐维度阅读评分标准，给出 0–100 分、评分理由、置信度、改进建议。
  3. 为评分项关联证据（证据不足时标记待验证并降低证据覆盖）。
  4. 校验各维度得分与权重，计算加权分与总分（由系统计算，不由 AI 自报总分）。
  5. 输出完整评分项与整体说明。
- **输出结构：** model_version_id、target_version_id、items[]（dimension_code、score、reason、confidence_level、improvement_suggestion、evidence_refs[]）、evidence_coverage_note、summary。
- **验收要点：** 绑定模型版本与内容版本；各维度有理由与证据引用；缺证据如实标注；不因为实际播放量变化修改评分；不伪造总分（总分由服务端计算）。
- **禁止事项：** 自行修改权重或维度；编造证据；用结果数据反推分数；给出无依据的满分或零分。

## 3.6 内容预测（content_prediction）

- **适用 task_type：** prediction_explanation；用于解释预测结果，不直接改写模型输出。
- **目标：** 基于预测运行的特征快照、模型版本与结果，解释主要影响因素、风险与不确定性，并给出可执行建议。
- **必读资料：** 预测运行记录、特征快照、模型版本与适用范围、内容评分结果、平台基线与历史表现（如有）。
- **输入要求：** prediction_run_id 或项目 / 版本与预测结果上下文。
- **工作步骤：**
  1. 确认预测时间、数据截止时间、模型版本与适用范围。
  2. 说明主要影响因素与方向，不把相关性当作因果。
  3. 解释预测区间、情景与可信度；无校准依据时不编造概率。
  4. 指出数据缺口与风险提示。
  5. 提出可在下一次内容中验证的改进假设。
- **输出结构：** prediction_run_id、model_version_id、data_cutoff_at、key_factors[]（factor、direction、evidence_refs[]、notes）、risk_notes[]、uncertainty_note、recommendations[]。
- **验收要点：** 不修改模型预测值；不把预测写成确定事实；引用真实存在的特征；说明适用范围与局限；数据不足时明确说明。
- **禁止事项：** 伪造特征或数据；把预测包装成保证结果；用未来数据解释当时预测；自造概率。

## 3.7 视频复盘（video_review）

- **适用 task_type：** review_analysis；用于发布后复盘。
- **目标：** 对比预测与实际表现、评分与内容执行，识别差距原因，形成下一次可验证的改进建议。
- **必读资料：** 内容项目、文案与分镜版本、评分记录、预测记录、实际表现数据（观察窗口）、发布记录、历史复盘（如有）。
- **输入要求：** project_id、publish_record_ids（可空，默认该项目全部）、复盘范围（full / publish / prediction）。
- **工作步骤：**
  1. 核对实际数据来源、采集时间与观察窗口，确认与预测口径一致。
  2. 对比预测值、区间与实际值，计算或引用误差指标。
  3. 检查内容执行是否偏离原方案（如实际发布版本、封面、标题、时长）。
  4. 分析可能的差距原因，区分事实、相关性与推测。
  5. 输出做对了什么、没做到什么、下一次实验什么。
- **输出结构：** project_id、actual_summary{}、prediction_comparison[]（metric、predicted、actual、error）、execution_gaps[]、findings[]（finding、basis、certainty）、experiment_ideas[]、limitations[]。
- **验收要点：** 实际数据与预测严格区分；不把无可靠归因的播放变化归因到某条内容；不把相关性写成因果；结论附依据与局限。
- **禁止事项：** 编造未采集的数据；用单次观察下确定结论；忽略观察窗口差异；对商业结果强行归因。

## 3.8 竞品分析（competitor_analysis）

- **适用 task_type：** deep_research、data_analysis；用于选题与内容策略参考。
- **目标：** 在明确范围内对比竞品账号或内容，提炼可验证的差异与机会，不输出未经证实的断言。
- **必读资料：** 项目背景与账号定位、竞品引用（账号链接、内容链接或已录入资料）、公开来源资料、本账号历史数据。
- **输入要求：** project_id（可空）、competitor_refs[]（竞品账号或内容引用）、分析维度（可空，默认选题、内容结构、表现形式、发布节奏、互动表现）、补充要求。
- **工作步骤：**
  1. 明确竞品选择标准与资料范围。
  2. 按维度整理公开事实与数据，标注来源与采集时间。
  3. 对比本账号定位，识别差异、可借鉴点与不可复制条件。
  4. 输出可验证的机会假设与风险。
- **输出结构：** scope、competitors[]、dimensions[]（dimension、observations[]、evidence_refs[]、certainty）、opportunities[]、risks[]、limitations[]。
- **验收要点：** 竞品数据来源可追溯；不编造后台数据；区分观察与推测；不提供抄袭或侵权建议。
- **禁止事项：** 编造竞品数据；把未验证内容当事实；建议直接搬运他人内容或规避平台规则。

---

# 第四章：质量校验与治理流程

## 4.1 创建与启用前校验

每个 Skill 版本启用前必须通过：

1. 结构校验：包含 2.2 规定的全部二级标题，字段完整。
2. Schema 校验：input_schema_json / output_schema_json 若声明则必须为合法 JSON Schema 且可被校验器加载。
3. 安全校验：不含 API Key、密码、凭据引用、绝对路径、未脱敏个人信息；不包含要求 AI 越权或绕过审批的指令。
4. 一致性校验：skill_code 唯一且稳定；版本号递增；content_hash 正确；applicable_task_types 与现有 task_type 枚举一致。
5. 内容抽检：随机选取至少 1 条测试输入执行，输出结构符合 output_schema 且通过 AI_ACCEPTANCE_SPEC 的对应检查（不要求每次启用都调用真实模型，可用 mock 校验）。

## 4.2 变更与发布

- 修改 Skill 内容必须创建 draft 新版本；通过校验后在同一事务内启用新版本、停用旧版本。
- 内容更新后自动写 audit_logs（actor、skill_code、from_version、to_version、content_hash 变化）。
- 停用或归档不影响历史任务对旧版本的引用与查看。
- Skill 内容由用户或本地管理员维护；AI / MCP 无创建、修改、停用 Skill 的权限。

## 4.3 与 Prompt / Resource 的映射

- MCP Prompt 与 `creator://skills/{skill_code}` 返回当前 enabled 版本；若调用方指定版本且该版本仍存在，允许读取历史版本用于追溯（只读）。
- AI 任务按 task_type 自动引用对应 Skill；任务上下文记录 skill_code 与 skill_version。
- Skill 的 allowed_tools_json 只作为建议清单，实际可用工具仍以 MCP_SPEC 与任务权限为准，Skill 不能授予额外权限。

---

# 第五章：接口与数据记录

## 5.1 IPC 命令（摘要）

| 命令 | 用途 |
|-|-|
| skill_list | 分页查询 Skill 及当前启用版本 |
| skill_get | 读取指定 skill_code 与版本内容 |
| skill_create | 新建 Skill 定义（draft） |
| skill_version_create | 为已有 Skill 创建新版本（draft） |
| skill_version_update | 仅更新 draft 版本内容 |
| skill_version_enable | 启用指定版本（同事务停用旧版本） |
| skill_version_disable / skill_archive | 停用 / 归档 |
| skill_validate | 运行结构、安全、Schema 校验 |

## 5.2 验收标准

1. 8 个内置 Skill 均以 enabled 状态存在，skill_code、版本、content_hash 固定；`creator://skills/{skill_code}` 能返回内容。
2. 同一 skill_code 同时只有一个 enabled 版本；启用新版本后旧版本仍可查，且历史任务仍指向旧版本。
3. Skill 内容更新创建新版本而非覆盖；内容哈希变化与版本号写入审计。
4. draft、disabled、archived 版本不会被新任务自动选中。
5. 8 个 Skill 的输出结构与第 3 章一致，且通过 AI_ACCEPTANCE_SPEC 对应检查项。
6. Skill 内容不含密钥、凭据引用、绝对路径或越权指令。
7. AI 任务运行记录包含所用 skill_code 与 skill_version，可追溯。

## 5.3 待确认事项

- 8 个内置 Skill 的具体正文内容（提示词、评分细则、示例）在开发阶段由产品与领域专家确认，本文档冻结结构与验收要点。
- Skill 与 Prompt 的模板正文是否由同一份内容生成（避免两处维护不一致），在开发阶段确定实现方式。
- Skill 多账号 / 多内容类型的差异化覆盖方式（目前通过 applicable_scope_json 或独立 Skill 版本实现）待 P1 评估。
