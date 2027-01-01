//! Skills 用例服务：内置 Skill 播种、读取与启停（docs/11 §2.3–2.4、§5.1–5.2）。
//!
//! P0 范围：8 个内置 Skill 以 `enabled` 基线播种；支持列表 / 按编码版本读取、
//! 启用 / 停用切换。Skill 的创建、新版本起草、归档、结构与安全校验管理归后续卡；
//! AI / MCP 无创建或修改 Skill 的权限（docs/11 §4.2）。

use domain::repository::{SeedSkill, SkillRecord, SkillRepository};
use domain::status::SkillStatus;
use shared::error::{AppError, ErrorCode};
use shared::trace::TraceId;

/// P0 内置 Skill 基线版本（docs/11 §2.1 语义化版本）。
const P0_SKILL_VERSION: &str = "1.0.0";
const BUILTIN_CREATED_BY: &str = "system";

/// Skills 用例服务。
pub struct SkillService<Repo> {
    repo: Repo,
}

impl<Repo: SkillRepository> SkillService<Repo> {
    pub fn new(repo: Repo) -> Self {
        Self { repo }
    }

    /// 列出全部 Skill（先幂等播种 8 个内置 Skill，按编码排序）。
    pub async fn list_skills(&self, _trace: &TraceId) -> Result<Vec<SkillRecord>, AppError> {
        self.repo.seed_if_missing(&builtin_catalog()).await?;
        let mut records = self.repo.list().await?;
        records.sort_by(|a, b| a.skill_code.cmp(&b.skill_code));
        Ok(records)
    }

    /// 读取指定 Skill；`version` 为空取当前 `enabled` 版本；不存在或已停用返回 `NOT_FOUND`。
    pub async fn get_skill(
        &self,
        code: &str,
        version: Option<&str>,
        trace: &TraceId,
    ) -> Result<SkillRecord, AppError> {
        self.repo.seed_if_missing(&builtin_catalog()).await?;
        self.repo
            .find_by_code(code, version)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))
    }

    /// 启用：`draft` / `disabled` → `enabled`；已是启用态则幂等返回。
    pub async fn enable(&self, code: &str, trace: &TraceId) -> Result<SkillRecord, AppError> {
        let record = self.load_any(code, trace).await?;
        if record.status != SkillStatus::Enabled {
            record
                .status
                .transition(SkillStatus::Enabled)
                .map_err(|_| {
                    AppError::from_code(ErrorCode::WORKFLOW_STATE_INVALID, trace.clone())
                })?;
            self.repo
                .update_status(&record.id, SkillStatus::Enabled)
                .await?;
        }
        self.repo
            .find_any_by_code(code)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))
    }

    /// 停用：`enabled` → `disabled`；已是停用态则幂等返回。
    pub async fn disable(&self, code: &str, trace: &TraceId) -> Result<SkillRecord, AppError> {
        let record = self.load_any(code, trace).await?;
        if record.status != SkillStatus::Disabled {
            record
                .status
                .transition(SkillStatus::Disabled)
                .map_err(|_| {
                    AppError::from_code(ErrorCode::WORKFLOW_STATE_INVALID, trace.clone())
                })?;
            self.repo
                .update_status(&record.id, SkillStatus::Disabled)
                .await?;
        }
        self.repo
            .find_any_by_code(code)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))
    }

    /// 按编码读取任意状态的最新版本（启停等管理操作用；先幂等播种内置 Skill）。
    async fn load_any(&self, code: &str, trace: &TraceId) -> Result<SkillRecord, AppError> {
        self.repo.seed_if_missing(&builtin_catalog()).await?;
        self.repo
            .find_any_by_code(code)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))
    }
}

/// 构造一条待播种内置 Skill；`content_hash` 为 content 的 SHA-256 十六进制摘要。
fn seed(
    code: &str,
    name: &str,
    description: &str,
    task_types: &[&str],
    required_resources: &[&str],
    content: &str,
) -> SeedSkill {
    let content_hash = sha256_hex(content);
    SeedSkill {
        skill_code: code.to_owned(),
        skill_name: name.to_owned(),
        skill_version: P0_SKILL_VERSION.to_owned(),
        description: description.to_owned(),
        applicable_task_types_json: serde_json::to_string(task_types).unwrap_or_default(),
        applicable_scope_json: None,
        content: content.to_owned(),
        content_hash,
        input_schema_json: None,
        output_schema_json: None,
        required_resources_json: serde_json::to_string(required_resources).unwrap_or_default(),
        allowed_tools_json: serde_json::to_string(&[] as &[&str]).unwrap_or_default(),
        changelog: Some("P0 基线 v1.0.0".to_owned()),
        created_by: Some(BUILTIN_CREATED_BY.to_owned()),
    }
}

/// 8 个 P0 内置 Skill 目录（docs/11 第三章）。
fn builtin_catalog() -> Vec<SeedSkill> {
    vec![
        seed(
            "topic_research",
            "选题研究",
            "围绕研究问题或选题方向整理背景、受众需求、竞品与争议，形成可立项的选题建议。",
            &["deep_research"],
            &["account_positioning", "project_background", "existing_topics", "research_materials", "platform_history_summary"],
            include_str!("skills/topic_research.md"),
        ),
        seed(
            "academic_check",
            "学术核查",
            "核对主张与来源之间的支持关系，识别证据等级、局限性、争议与过度解读。",
            &["deep_research", "data_analysis"],
            &["claim_text", "source_list", "source_materials"],
            include_str!("skills/academic_check.md"),
        ),
        seed(
            "copywriting",
            "文案创作",
            "在账号定位、受众需求、选题与内容目标约束下，产出可进入人工审核的文案版本。",
            &["copywriting", "copy_revision"],
            &["account_positioning", "topic_record", "research_conclusions", "target_audience", "content_goal", "content_type", "history_copywriting", "content_guidelines"],
            include_str!("skills/copywriting.md"),
        ),
        seed(
            "storyboard_design",
            "分镜设计",
            "将文案转化为可执行的镜头列表，镜头与文案逐段对应，具备拍摄所需的必要描述。",
            &["storyboard_analysis"],
            &["script_version", "project_background", "account_style", "asset_availability", "duration_target"],
            include_str!("skills/storyboard_design.md"),
        ),
        seed(
            "content_scoring",
            "内容评分",
            "依据指定评分模型版本的维度、权重、评分标准与证据要求，给出可解释、可追溯的评分。",
            &["content_scoring"],
            &["scoring_model_version", "target_object", "evidence_materials", "account_positioning", "content_goal"],
            include_str!("skills/content_scoring.md"),
        ),
        seed(
            "content_prediction",
            "内容预测",
            "基于预测运行的特征快照、模型版本与结果，解释主要影响因素、风险与不确定性，并给出可执行建议。",
            &["prediction_explanation"],
            &["prediction_run", "feature_snapshot", "model_version", "scoring_result", "platform_baseline", "history_performance"],
            include_str!("skills/content_prediction.md"),
        ),
        seed(
            "video_review",
            "视频复盘",
            "对比预测与实际表现、评分与内容执行，识别差距原因，形成下一次可验证的改进建议。",
            &["review_analysis"],
            &["content_project", "script_storyboard_version", "scoring_records", "prediction_records", "actual_performance_data", "publish_records", "history_review"],
            include_str!("skills/video_review.md"),
        ),
        seed(
            "competitor_analysis",
            "竞品分析",
            "在明确范围内对比竞品账号或内容，提炼可验证的差异与机会，不输出未经证实的断言。",
            &["deep_research", "data_analysis"],
            &["project_background", "competitor_refs", "public_sources", "own_history_data"],
            include_str!("skills/competitor_analysis.md"),
        ),
    ]
}

/// SHA-256 十六进制摘要（content 审计与变更比对，docs/11 §2.1）。
fn sha256_hex(input: &str) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(input.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use domain::skill::missing_headings;

    #[test]
    fn catalog_has_eight_builtin_skills() {
        let catalog = builtin_catalog();
        assert_eq!(catalog.len(), 8);
        let codes: Vec<&str> = catalog.iter().map(|s| s.skill_code.as_str()).collect();
        assert_eq!(
            codes,
            vec![
                "topic_research",
                "academic_check",
                "copywriting",
                "storyboard_design",
                "content_scoring",
                "content_prediction",
                "video_review",
                "competitor_analysis",
            ]
        );
    }

    #[test]
    fn builtin_content_has_required_structure_and_hash() {
        for skill in builtin_catalog() {
            let missing = missing_headings(&skill.content);
            assert!(
                missing.is_empty(),
                "{} 缺少标题: {:?}",
                skill.skill_code,
                missing
            );
            assert_eq!(skill.content_hash, sha256_hex(&skill.content));
            assert!(!skill.applicable_task_types_json.is_empty());
            assert!(!skill.required_resources_json.is_empty());
        }
    }
}
