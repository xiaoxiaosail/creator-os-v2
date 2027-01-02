//! 分任务类型验收检查器注册表（docs/12 §4）。
//!
//! 本适配器按任务类型注册结构检查器；通用 9 条检查由 application 规则引擎执行，
//! 注册表只做类型相关的结构性核对（必备部分、编号唯一、数值区间、上下界等），
//! 不接触数据库 / 网络，不写业务表。各 Skill 的字段级 Schema 随 output_schema 冻结
//! （docs/12 §7.2），本卡只落地通用结构骨架，缺信息优先给警告，不设统一硬阈值。

use domain::acceptance::{
    AcceptanceInput, CheckFinding, CheckSeverity, CheckerRegistry, TypeSpecificChecker,
};
use serde_json::Value;

/// 研究类（选题研究 / 深度研究）：结论成稿、来源可追溯、开放问题留档（docs/12 §4.1）。
struct ResearchChecker;
/// 学术核查：主张逐条对应、证据等级 A/B/C/无法判断（docs/12 §4.2）。
struct AcademicChecker;
/// 文案创作 / 修改：标题、正文等必备部分完整（docs/12 §4.3）。
struct CopywritingChecker;
/// 分镜分析 / 设计：镜头编号唯一、时长合法（docs/12 §4.4）。
struct StoryboardChecker;
/// 内容评分：维度分数 0–100，理由与置信度齐备（docs/12 §4.5）。
struct ScoringChecker;
/// 内容预测：上下界合法、单位齐备（docs/12 §4.6）。
struct PredictionChecker;
/// 视频复盘：实际表现数据有快照来源（docs/12 §4.7）。
struct ReviewAnalysisChecker;
/// 竞品分析：竞品观察有来源（docs/12 §4.8）。
struct CompetitorAnalysisChecker;
/// 数据分析：字段、范围与筛选条件说明齐备（docs/12 §4.9）。
struct DataAnalysisChecker;

static RESEARCH: ResearchChecker = ResearchChecker;
static ACADEMIC: AcademicChecker = AcademicChecker;
static COPYWRITING: CopywritingChecker = CopywritingChecker;
static STORYBOARD: StoryboardChecker = StoryboardChecker;
static SCORING: ScoringChecker = ScoringChecker;
static PREDICTION: PredictionChecker = PredictionChecker;
static REVIEW_ANALYSIS: ReviewAnalysisChecker = ReviewAnalysisChecker;
static COMPETITOR: CompetitorAnalysisChecker = CompetitorAnalysisChecker;
static DATA_ANALYSIS: DataAnalysisChecker = DataAnalysisChecker;

static CHECKERS: &[&dyn TypeSpecificChecker] = &[
    &RESEARCH,
    &ACADEMIC,
    &COPYWRITING,
    &STORYBOARD,
    &SCORING,
    &PREDICTION,
    &REVIEW_ANALYSIS,
    &COMPETITOR,
    &DATA_ANALYSIS,
];

/// 按任务类型注册的类型检查器注册表适配器。
pub struct AcceptanceCheckerRegistry {
    checkers: &'static [&'static dyn TypeSpecificChecker],
}

impl AcceptanceCheckerRegistry {
    pub fn new() -> Self {
        Self { checkers: CHECKERS }
    }
}

impl Default for AcceptanceCheckerRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl CheckerRegistry for AcceptanceCheckerRegistry {
    fn checkers_for(&self, task_type: &str) -> Vec<&dyn TypeSpecificChecker> {
        self.checkers
            .iter()
            .copied()
            .filter(|checker| checker.supported_types().contains(&task_type))
            .collect()
    }
}

fn content_object(input: &AcceptanceInput) -> Option<&serde_json::Map<String, Value>> {
    input.content.as_ref().and_then(Value::as_object)
}

fn str_field<'a>(obj: &'a serde_json::Map<String, Value>, key: &str) -> Option<&'a str> {
    obj.get(key).and_then(Value::as_str)
}

fn array_field<'a>(obj: &'a serde_json::Map<String, Value>, key: &str) -> Option<&'a [Value]> {
    obj.get(key).and_then(Value::as_array).map(Vec::as_slice)
}

fn has_any_text(obj: &serde_json::Map<String, Value>, keys: &[&str]) -> bool {
    keys.iter()
        .any(|key| str_field(obj, key).is_some_and(|v| !v.trim().is_empty()))
}

impl TypeSpecificChecker for ResearchChecker {
    fn supported_types(&self) -> &'static [&'static str] {
        &["deep_research", "topic_research"]
    }

    fn check(&self, input: &AcceptanceInput) -> Vec<CheckFinding> {
        let mut findings = Vec::new();
        let Some(obj) = content_object(input) else {
            return vec![CheckFinding::fail(
                "type.research.structure",
                CheckSeverity::Warn,
                Some("content"),
                "研究产出缺少结构化内容，研究要点与来源待人工复核",
            )];
        };

        if !has_any_text(obj, &["answer", "conclusion", "summary", "body"]) {
            findings.push(CheckFinding::fail(
                "type.research.structure",
                CheckSeverity::Hard,
                Some("answer"),
                "研究结论 / 回答主体缺失",
            ));
        }
        if input.references.is_empty() {
            findings.push(CheckFinding::fail(
                "type.research.sources",
                CheckSeverity::Warn,
                Some("references"),
                "未提供研究来源引用，结论真实性待人工复核",
            ));
        }
        if !has_any_text(obj, &["open_questions", "gaps", "remaining_sources"]) {
            findings.push(CheckFinding::fail(
                "type.research.open_questions",
                CheckSeverity::Warn,
                Some("open_questions"),
                "未列出开放问题与待补充资料清单",
            ));
        }

        findings
    }
}

impl TypeSpecificChecker for AcademicChecker {
    fn supported_types(&self) -> &'static [&'static str] {
        &["academic_check"]
    }

    fn check(&self, input: &AcceptanceInput) -> Vec<CheckFinding> {
        let Some(obj) = content_object(input) else {
            return vec![CheckFinding::fail(
                "type.academic.structure",
                CheckSeverity::Warn,
                Some("content"),
                "学术核查缺少结构化内容，主张与证据等级待人工复核",
            )];
        };
        let Some(claims) = array_field(obj, "claims") else {
            return vec![CheckFinding::fail(
                "type.academic.claims",
                CheckSeverity::Warn,
                Some("claims"),
                "未提供逐条待核查主张清单",
            )];
        };

        let mut findings = Vec::new();
        for (index, claim) in claims.iter().enumerate() {
            let Some(claim_obj) = claim.as_object() else {
                findings.push(CheckFinding::fail(
                    "type.academic.claims",
                    CheckSeverity::Hard,
                    Some(&format!("claims[{index}]")),
                    "主张条目不是结构化对象",
                ));
                continue;
            };
            let grade = str_field(claim_obj, "evidence_grade").unwrap_or_default();
            if !["A", "B", "C", "unknown", "无法判断"].contains(&grade) {
                findings.push(CheckFinding::fail(
                    "type.academic.grade",
                    CheckSeverity::Hard,
                    Some(&format!("claims[{index}].evidence_grade")),
                    "证据等级须为 A / B / C / unknown",
                ));
            }
        }
        findings
    }
}

impl TypeSpecificChecker for CopywritingChecker {
    fn supported_types(&self) -> &'static [&'static str] {
        &["copywriting", "copy_revision"]
    }

    fn check(&self, input: &AcceptanceInput) -> Vec<CheckFinding> {
        let Some(obj) = content_object(input) else {
            return vec![CheckFinding::fail(
                "type.copywriting.structure",
                CheckSeverity::Warn,
                Some("content"),
                "文案缺少结构化内容，标题 / 正文待人工复核",
            )];
        };
        let mut findings = Vec::new();
        if !has_any_text(obj, &["title", "headline"]) {
            findings.push(CheckFinding::fail(
                "type.copywriting.title",
                CheckSeverity::Hard,
                Some("title"),
                "文案标题缺失",
            ));
        }
        if !has_any_text(obj, &["body", "script", "caption", "publish_text"]) {
            findings.push(CheckFinding::fail(
                "type.copywriting.body",
                CheckSeverity::Hard,
                Some("body"),
                "文案正文 / 口播稿缺失",
            ));
        }
        findings
    }
}

impl TypeSpecificChecker for StoryboardChecker {
    fn supported_types(&self) -> &'static [&'static str] {
        &["storyboard_analysis", "storyboard_design"]
    }

    fn check(&self, input: &AcceptanceInput) -> Vec<CheckFinding> {
        let Some(obj) = content_object(input) else {
            return vec![CheckFinding::fail(
                "type.storyboard.structure",
                CheckSeverity::Warn,
                Some("content"),
                "分镜缺少结构化内容，镜头清单待人工复核",
            )];
        };
        let Some(shots) = array_field(obj, "shots") else {
            return vec![CheckFinding::fail(
                "type.storyboard.shots",
                CheckSeverity::Warn,
                Some("shots"),
                "未提供镜头清单",
            )];
        };

        let mut findings = Vec::new();
        let mut seen_ids: Vec<String> = Vec::new();
        for (index, shot) in shots.iter().enumerate() {
            let Some(shot_obj) = shot.as_object() else {
                findings.push(CheckFinding::fail(
                    "type.storyboard.shots",
                    CheckSeverity::Hard,
                    Some(&format!("shots[{index}]")),
                    "镜头条目不是结构化对象",
                ));
                continue;
            };
            let shot_id = str_field(shot_obj, "shot_id")
                .or_else(|| str_field(shot_obj, "id"))
                .unwrap_or_default()
                .trim()
                .to_owned();
            if shot_id.is_empty() {
                findings.push(CheckFinding::fail(
                    "type.storyboard.shot_id",
                    CheckSeverity::Hard,
                    Some(&format!("shots[{index}].shot_id")),
                    "镜头编号缺失",
                ));
            } else if seen_ids.contains(&shot_id) {
                findings.push(CheckFinding::fail(
                    "type.storyboard.shot_id",
                    CheckSeverity::Hard,
                    Some(&format!("shots[{index}].shot_id")),
                    format!("镜头编号重复：{shot_id}"),
                ));
            } else {
                seen_ids.push(shot_id);
            }

            let duration = shot_obj
                .get("duration")
                .and_then(Value::as_f64)
                .or_else(|| shot_obj.get("duration_sec").and_then(Value::as_f64));
            match duration {
                Some(secs) if secs > 0.0 => {}
                Some(_) => findings.push(CheckFinding::fail(
                    "type.storyboard.duration",
                    CheckSeverity::Hard,
                    Some(&format!("shots[{index}].duration")),
                    "镜头时长必须为正数",
                )),
                None => findings.push(CheckFinding::fail(
                    "type.storyboard.duration",
                    CheckSeverity::Warn,
                    Some(&format!("shots[{index}].duration")),
                    "镜头时长缺失，待人工复核",
                )),
            }
        }
        findings
    }
}

impl TypeSpecificChecker for ScoringChecker {
    fn supported_types(&self) -> &'static [&'static str] {
        &["content_scoring"]
    }

    fn check(&self, input: &AcceptanceInput) -> Vec<CheckFinding> {
        let Some(obj) = content_object(input) else {
            return vec![CheckFinding::fail(
                "type.scoring.structure",
                CheckSeverity::Warn,
                Some("content"),
                "评分缺少结构化内容，维度分数待人工复核",
            )];
        };
        let Some(dimensions) = array_field(obj, "dimensions") else {
            return vec![CheckFinding::fail(
                "type.scoring.dimensions",
                CheckSeverity::Warn,
                Some("dimensions"),
                "未提供评分维度清单",
            )];
        };

        let mut findings = Vec::new();
        for (index, dimension) in dimensions.iter().enumerate() {
            let Some(dim) = dimension.as_object() else {
                findings.push(CheckFinding::fail(
                    "type.scoring.dimensions",
                    CheckSeverity::Hard,
                    Some(&format!("dimensions[{index}]")),
                    "维度条目不是结构化对象",
                ));
                continue;
            };
            let score = dim.get("score").and_then(Value::as_f64);
            match score {
                Some(value) if (0.0..=100.0).contains(&value) => {}
                Some(_) => findings.push(CheckFinding::fail(
                    "type.scoring.score",
                    CheckSeverity::Hard,
                    Some(&format!("dimensions[{index}].score")),
                    "维度分数须在 0–100 区间",
                )),
                None => findings.push(CheckFinding::fail(
                    "type.scoring.score",
                    CheckSeverity::Hard,
                    Some(&format!("dimensions[{index}].score")),
                    "维度分数缺失",
                )),
            }
            if !has_any_text(dim, &["reason", "rationale"]) {
                findings.push(CheckFinding::fail(
                    "type.scoring.reason",
                    CheckSeverity::Warn,
                    Some(&format!("dimensions[{index}].reason")),
                    "维度评分理由缺失",
                ));
            }
            if dim.get("confidence").is_none() {
                findings.push(CheckFinding::fail(
                    "type.scoring.confidence",
                    CheckSeverity::Warn,
                    Some(&format!("dimensions[{index}].confidence")),
                    "维度置信度缺失",
                ));
            }
        }
        findings
    }
}

impl TypeSpecificChecker for PredictionChecker {
    fn supported_types(&self) -> &'static [&'static str] {
        &["prediction_explanation"]
    }

    fn check(&self, input: &AcceptanceInput) -> Vec<CheckFinding> {
        let Some(obj) = content_object(input) else {
            return vec![CheckFinding::fail(
                "type.prediction.structure",
                CheckSeverity::Warn,
                Some("content"),
                "预测缺少结构化内容，上下界与单位待人工复核",
            )];
        };
        let lower = obj.get("lower_bound").and_then(Value::as_f64);
        let upper = obj.get("upper_bound").and_then(Value::as_f64);
        let mut findings = Vec::new();
        if let (Some(l), Some(u)) = (lower, upper) {
            if l > u {
                findings.push(CheckFinding::fail(
                    "type.prediction.bounds",
                    CheckSeverity::Hard,
                    Some("upper_bound"),
                    "预测下界不能大于上界",
                ));
            }
        }
        if !has_any_text(obj, &["unit", "metric"]) {
            findings.push(CheckFinding::fail(
                "type.prediction.unit",
                CheckSeverity::Warn,
                Some("unit"),
                "预测结果单位缺失",
            ));
        }
        findings
    }
}

impl TypeSpecificChecker for ReviewAnalysisChecker {
    fn supported_types(&self) -> &'static [&'static str] {
        &["review_analysis"]
    }

    fn check(&self, input: &AcceptanceInput) -> Vec<CheckFinding> {
        let Some(obj) = content_object(input) else {
            return vec![CheckFinding::fail(
                "type.review.structure",
                CheckSeverity::Warn,
                Some("content"),
                "复盘缺少结构化内容，实际数据来源待人工复核",
            )];
        };
        if has_any_text(
            obj,
            &["actual_data_source", "snapshot_ref", "observation_ref"],
        ) {
            Vec::new()
        } else {
            vec![CheckFinding::fail(
                "type.review.actual_data",
                CheckSeverity::Warn,
                Some("actual_data_source"),
                "实际表现数据未标注快照 / 观察记录来源",
            )]
        }
    }
}

impl TypeSpecificChecker for CompetitorAnalysisChecker {
    fn supported_types(&self) -> &'static [&'static str] {
        &["competitor_analysis"]
    }

    fn check(&self, input: &AcceptanceInput) -> Vec<CheckFinding> {
        let Some(obj) = content_object(input) else {
            return vec![CheckFinding::fail(
                "type.competitor.structure",
                CheckSeverity::Warn,
                Some("content"),
                "竞品分析缺少结构化内容，观察来源待人工复核",
            )];
        };
        let Some(competitors) = array_field(obj, "competitors") else {
            return vec![CheckFinding::fail(
                "type.competitor.competitors",
                CheckSeverity::Warn,
                Some("competitors"),
                "未提供竞品观察清单",
            )];
        };
        let mut findings = Vec::new();
        for (index, competitor) in competitors.iter().enumerate() {
            let Some(comp) = competitor.as_object() else {
                findings.push(CheckFinding::fail(
                    "type.competitor.competitors",
                    CheckSeverity::Hard,
                    Some(&format!("competitors[{index}]")),
                    "竞品条目不是结构化对象",
                ));
                continue;
            };
            if !has_any_text(comp, &["source", "evidence_ref", "reference"]) {
                findings.push(CheckFinding::fail(
                    "type.competitor.source",
                    CheckSeverity::Warn,
                    Some(&format!("competitors[{index}].source")),
                    "竞品观察未标注来源",
                ));
            }
        }
        findings
    }
}

impl TypeSpecificChecker for DataAnalysisChecker {
    fn supported_types(&self) -> &'static [&'static str] {
        &["data_analysis"]
    }

    fn check(&self, input: &AcceptanceInput) -> Vec<CheckFinding> {
        let Some(obj) = content_object(input) else {
            return vec![CheckFinding::fail(
                "type.data_analysis.structure",
                CheckSeverity::Warn,
                Some("content"),
                "数据分析缺少结构化内容，口径与筛选条件待人工复核",
            )];
        };
        let stated = has_any_text(
            obj,
            &["fields", "scope", "filters", "time_range", "dimensions"],
        );
        if stated {
            Vec::new()
        } else {
            vec![CheckFinding::fail(
                "type.data_analysis.scope",
                CheckSeverity::Warn,
                Some("scope"),
                "未说明使用的数据字段、时间范围与筛选条件",
            )]
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use domain::acceptance::AcceptanceReference;
    use serde_json::json;

    fn input_with(content: Value, task_type: &str) -> AcceptanceInput {
        AcceptanceInput {
            task_type: task_type.to_owned(),
            connection_type: "external_mcp".to_owned(),
            target_object_present: true,
            target_object_type: Some("report".to_owned()),
            target_object_id: Some("r1".to_owned()),
            target_object_version: Some("1".to_owned()),
            run_id: Some("run-1".to_owned()),
            skill_version: Some("v1.0.0".to_owned()),
            model_version: None,
            artifact_reference: "artifact-1".to_owned(),
            content: Some(content),
            context_confirmed: true,
            certainty_declared: true,
            inference_in_actual_data: false,
            references: vec![AcceptanceReference {
                reference: "src-1".to_owned(),
                external: false,
                resolved: true,
                verifiable_note: None,
            }],
            insufficient_data: false,
            security_flags: Vec::new(),
            usage_unknown: true,
            direct_business_write: false,
        }
    }

    #[test]
    fn registry_looks_up_checkers_by_task_type() {
        let registry = AcceptanceCheckerRegistry::new();
        let research = registry.checkers_for("deep_research");
        assert_eq!(research.len(), 1);
        let academic = registry.checkers_for("academic_check");
        assert_eq!(academic.len(), 1);
        let unknown = registry.checkers_for("not_registered");
        assert!(unknown.is_empty());
    }

    #[test]
    fn storyboard_accepts_valid_shots_and_rejects_duplicate_or_invalid_duration() {
        let registry = AcceptanceCheckerRegistry::new();
        let checker = registry
            .checkers_for("storyboard_design")
            .into_iter()
            .next()
            .expect("应有分镜检查器");

        let valid = input_with(
            json!({"shots": [
                {"shot_id": "s1", "duration": 3.5},
                {"shot_id": "s2", "duration": 2.0}
            ]}),
            "storyboard_design",
        );
        let findings = checker.check(&valid);
        assert!(
            findings.iter().all(|f| f.passed),
            "有效分镜不应有失败: {findings:?}"
        );

        let invalid = input_with(
            json!({"shots": [
                {"shot_id": "s1", "duration": 3.5},
                {"shot_id": "s1", "duration": 0.0}
            ]}),
            "storyboard_design",
        );
        let findings = checker.check(&invalid);
        assert!(findings
            .iter()
            .any(|f| !f.passed && f.severity == CheckSeverity::Hard));
    }

    #[test]
    fn scoring_rejects_out_of_range_score() {
        let registry = AcceptanceCheckerRegistry::new();
        let checker = registry
            .checkers_for("content_scoring")
            .into_iter()
            .next()
            .expect("应有评分检查器");
        let invalid = input_with(
            json!({"dimensions": [{"score": 150.0, "reason": "x", "confidence": 0.8}]}),
            "content_scoring",
        );
        let findings = checker.check(&invalid);
        assert!(findings
            .iter()
            .any(|f| f.check_id == "type.scoring.score" && !f.passed));
    }

    #[test]
    fn prediction_rejects_reversed_bounds() {
        let registry = AcceptanceCheckerRegistry::new();
        let checker = registry
            .checkers_for("prediction_explanation")
            .into_iter()
            .next()
            .expect("应有预测检查器");
        let invalid = input_with(
            json!({"lower_bound": 80.0, "upper_bound": 60.0, "unit": "播放量"}),
            "prediction_explanation",
        );
        let findings = checker.check(&invalid);
        assert!(findings
            .iter()
            .any(|f| f.check_id == "type.prediction.bounds" && !f.passed));
    }
}
