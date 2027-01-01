//! 制作记录与版本用例服务（docs/04 §5.6、docs/02 CREA-005；docs/05 §7.6 版本管理）。
//!
//! 编排顺序：输入校验 → 加载项目 / 记录 / 素材并核对归属 → 领域规则（版本号唯一、状态机、
//! 金额最小单位整数、版本不可变）→ 仓储端口 → 审计追加（docs/06 §5.3）。本层不写 SQL、
//! 不接触运行时；错误口径：校验失败 `VALIDATION_FAILED`；项目缺失 `PROJECT_NOT_FOUND`；
//! 记录 / 版本 / 素材缺失 `NOT_FOUND`；非法状态转移 `INVALID_STATE`（均为 shared 冻结错误码）。

use domain::asset::AssetRepository;
use domain::production::{
    ProductionAuditPort, ProductionRecord, ProductionRepository, ProductionStatus, ProductionType,
    ProductionVersion, ProductionVersionType,
};
use domain::project::ProjectRepository;
use serde_json::json;
use shared::audit::{ActorType, AuditEntry, OperationStatus};
use shared::error::{AppError, ErrorCode};
use shared::id::new_uuid;
use shared::pagination::{PageResult, ValidatedPage};
use shared::time::current_timestamp_iso;
use shared::trace::TraceId;

/// 名称类字段最大长度。
const NAME_MAX: usize = 100;
/// 可选文本字段最大长度。
const TEXT_MAX: usize = 500;

// ---------------------------------------------------------------------------
// 入参
// ---------------------------------------------------------------------------

/// 创建制作记录入参（项目 + 记录类型；成本以最小货币单位整数传入）。
#[derive(Debug, Clone)]
pub struct CreateProductionInput {
    pub project_id: String,
    pub production_type: String,
    pub production_status: Option<String>,
    pub shooting_date: Option<String>,
    pub location: Option<String>,
    pub needs_retake: Option<bool>,
    pub duration_ms: Option<i64>,
    pub cost_minor: Option<i64>,
    pub currency_code: Option<String>,
    pub notes: Option<String>,
    pub started_at: Option<String>,
    pub completed_at: Option<String>,
    pub created_by: Option<String>,
}

/// 追加制作版本入参（可基于历史版本恢复；不覆盖历史版本，记录恢复来源）。
#[derive(Debug, Clone)]
pub struct NewProductionVersionInput {
    pub production_record_id: String,
    pub asset_id: String,
    pub version_type: String,
    pub change_summary: Option<String>,
    pub restored_from_version_id: Option<String>,
    pub created_by: Option<String>,
}

/// 制作记录更新入参；`Option<Option<T>>` 区分“未传”与“置空”。
#[derive(Debug, Clone)]
pub struct UpdateProductionRecordInput {
    pub id: String,
    pub production_status: Option<String>,
    pub shooting_date: Option<Option<String>>,
    pub location: Option<Option<String>>,
    pub needs_retake: Option<bool>,
    pub duration_ms: Option<Option<i64>>,
    pub cost_minor: Option<Option<i64>>,
    pub currency_code: Option<Option<String>>,
    pub notes: Option<Option<String>>,
    pub started_at: Option<Option<String>>,
    pub completed_at: Option<Option<String>>,
}

// ---------------------------------------------------------------------------
// 服务
// ---------------------------------------------------------------------------

/// 制作记录 + 版本用例服务。
pub struct ProductionService<Repo, Projects, Assets, Audit> {
    repo: Repo,
    projects: Projects,
    assets: Assets,
    audit: Audit,
}

impl<Repo, Projects, Assets, Audit> ProductionService<Repo, Projects, Assets, Audit>
where
    Repo: ProductionRepository,
    Projects: ProjectRepository,
    Assets: AssetRepository,
    Audit: ProductionAuditPort,
{
    /// 以仓储端口与审计端口构造服务。
    pub fn new(repo: Repo, projects: Projects, assets: Assets, audit: Audit) -> Self {
        Self {
            repo,
            projects,
            assets,
            audit,
        }
    }

    /// 创建制作记录（项目必须存在；成本以最小货币单位整数保存）。
    pub async fn create(
        &self,
        input: CreateProductionInput,
        trace: &TraceId,
    ) -> Result<ProductionRecord, AppError> {
        let project_id = require_text("project_id", &input.project_id, NAME_MAX, trace)?;
        let production_type = ProductionType::from_code(input.production_type.trim())
            .ok_or_else(|| validation_failed("production_type", "制作记录类型不合法", trace))?;
        self.projects
            .find_by_id(&project_id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::PROJECT_NOT_FOUND, trace.clone()))?;

        let production_status = match input.production_status {
            Some(raw) => {
                let status = ProductionStatus::from_code(raw.trim()).ok_or_else(|| {
                    validation_failed("production_status", "制作记录状态不合法", trace)
                })?;
                // 新建记录只能从计划态起步；已完成态不允许直接落库。
                if !ProductionStatus::Planned.can_transition(status)
                    && status != ProductionStatus::Planned
                {
                    return Err(validation_failed(
                        "production_status",
                        "新建记录不能直接进入该状态",
                        trace,
                    ));
                }
                status
            }
            None => ProductionStatus::Planned,
        };

        let cost = normalize_cost(input.cost_minor, input.currency_code, trace)?;
        let duration_ms = normalize_duration(input.duration_ms, trace)?;
        let now = current_timestamp_iso();

        let record = ProductionRecord {
            id: new_uuid(),
            project_id,
            production_type,
            production_status,
            shooting_date: optional_text("shooting_date", input.shooting_date, trace)?,
            location: optional_text("location", input.location, trace)?,
            needs_retake: input.needs_retake.unwrap_or(false),
            duration_ms,
            cost_minor: cost.cost_minor,
            currency_code: cost.currency_code,
            notes: optional_text("notes", input.notes, trace)?,
            started_at: optional_text("started_at", input.started_at, trace)?,
            completed_at: optional_text("completed_at", input.completed_at, trace)?,
            created_by: optional_text("created_by", input.created_by, trace)?,
            created_at: now.clone(),
            updated_at: now,
        };
        self.repo.create_record(&record).await?;

        self.record(
            "production.record_create",
            &record.id,
            None,
            Some(record_snapshot(&record)),
            trace,
        )
        .await?;
        Ok(record)
    }

    /// 追加制作版本；提供 `restored_from_version_id` 时基于历史版本恢复（版本号递增，
    /// 记录恢复来源；历史版本不被覆盖）。
    pub async fn create_version(
        &self,
        input: NewProductionVersionInput,
        trace: &TraceId,
    ) -> Result<ProductionVersion, AppError> {
        let record_id = require_text(
            "production_record_id",
            &input.production_record_id,
            NAME_MAX,
            trace,
        )?;
        let record = self
            .repo
            .find_record(&record_id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;

        let asset_id = require_text("asset_id", &input.asset_id, NAME_MAX, trace)?;
        self.assets
            .find_by_id(&asset_id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;

        let version_type = ProductionVersionType::from_code(input.version_type.trim())
            .ok_or_else(|| validation_failed("version_type", "制作版本类型不合法", trace))?;

        let restored_from_version_id = match &input.restored_from_version_id {
            Some(source_id) => {
                let source_id =
                    require_text("restored_from_version_id", source_id, NAME_MAX, trace)?;
                let source = self
                    .repo
                    .find_version(&source_id)
                    .await?
                    .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;
                if source.production_record_id != record.id {
                    return Err(AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()));
                }
                Some(source.id)
            }
            None => None,
        };

        let version_number = self.repo.next_version_number(&record.id).await?;
        let now = current_timestamp_iso();
        let version = ProductionVersion {
            id: new_uuid(),
            production_record_id: record.id.clone(),
            asset_id,
            version_number,
            version_type,
            change_summary: optional_text("change_summary", input.change_summary, trace)?,
            restored_from_version_id,
            created_by: optional_text("created_by", input.created_by, trace)?,
            created_at: now,
        };
        self.repo.add_version(&version).await?;

        self.record(
            "production.version_create",
            &version.id,
            None,
            Some(version_snapshot(&version)),
            trace,
        )
        .await?;
        Ok(version)
    }

    /// 读取记录详情（含版本，版本号升序）。
    pub async fn get_detail(
        &self,
        record_id: &str,
        trace: &TraceId,
    ) -> Result<(ProductionRecord, Vec<ProductionVersion>), AppError> {
        let record_id = require_text("id", record_id, NAME_MAX, trace)?;
        let record = self
            .repo
            .find_record(&record_id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;
        let versions = self.repo.list_versions(&record.id).await?;
        Ok((record, versions))
    }

    /// 分页列出制作记录（可按项目过滤，更新时间倒序）。
    pub async fn list(
        &self,
        query: &domain::production::ProductionRecordListQuery,
        page: &ValidatedPage,
    ) -> Result<PageResult<ProductionRecord>, AppError> {
        let all = self.repo.list_records(query).await?;
        let total = u32::try_from(all.len()).unwrap_or(u32::MAX);
        let offset = ((page.page - 1) * page.page_size) as usize;
        let start = offset.min(all.len());
        let end = (start + page.page_size as usize).min(all.len());
        Ok(PageResult {
            items: all[start..end].to_vec(),
            total,
            page: page.page,
            page_size: page.page_size,
        })
    }

    /// 更新记录可变字段；状态按状态机校验，成本 / 耗时保持非负。
    pub async fn update_record(
        &self,
        input: UpdateProductionRecordInput,
        trace: &TraceId,
    ) -> Result<ProductionRecord, AppError> {
        let id = require_text("id", &input.id, NAME_MAX, trace)?;
        let mut record = self
            .repo
            .find_record(&id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;
        let before = record_snapshot(&record);

        if let Some(raw) = input.production_status {
            let next = ProductionStatus::from_code(raw.trim()).ok_or_else(|| {
                validation_failed("production_status", "制作记录状态不合法", trace)
            })?;
            if next != record.production_status && !record.production_status.can_transition(next) {
                return Err(AppError::new(
                    ErrorCode::INVALID_STATE,
                    format!(
                        "非法状态转移：{} -> {}",
                        record.production_status.as_str(),
                        next.as_str()
                    ),
                    Some(json!({ "field": "production_status" })),
                    trace.clone(),
                ));
            }
            record.production_status = next;
        }

        if let Some(shooting_date) = input.shooting_date {
            record.shooting_date = optional_text("shooting_date", shooting_date, trace)?;
        }
        if let Some(location) = input.location {
            record.location = optional_text("location", location, trace)?;
        }
        if let Some(needs_retake) = input.needs_retake {
            record.needs_retake = needs_retake;
        }
        if let Some(duration_ms) = input.duration_ms {
            record.duration_ms = normalize_duration(duration_ms, trace)?;
        }
        if let Some(cost_minor) = input.cost_minor {
            let cost = normalize_cost(cost_minor, input.currency_code.flatten(), trace)?;
            record.cost_minor = cost.cost_minor;
            record.currency_code = cost.currency_code;
        } else if let Some(currency_code) = input.currency_code {
            record.currency_code = optional_text("currency_code", currency_code, trace)?;
        }
        if let Some(notes) = input.notes {
            record.notes = optional_text("notes", notes, trace)?;
        }
        if let Some(started_at) = input.started_at {
            record.started_at = optional_text("started_at", started_at, trace)?;
        }
        if let Some(completed_at) = input.completed_at {
            record.completed_at = optional_text("completed_at", completed_at, trace)?;
        }
        record.updated_at = current_timestamp_iso();

        let updated = self.repo.update_record(&record).await?;
        if updated == 0 {
            return Err(AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()));
        }
        self.record(
            "production.record_update",
            &record.id,
            Some(before),
            Some(record_snapshot(&record)),
            trace,
        )
        .await?;
        Ok(record)
    }

    // ------------------------------------------------------------------
    // 内部辅助
    // ------------------------------------------------------------------

    async fn record(
        &self,
        action: &str,
        resource_id: &str,
        before: Option<serde_json::Value>,
        after: Option<serde_json::Value>,
        trace: &TraceId,
    ) -> Result<(), AppError> {
        self.audit
            .record(
                AuditEntry::new(
                    ActorType::User,
                    action,
                    "production",
                    OperationStatus::Success,
                    before,
                    after,
                )
                .with_resource_id(resource_id)
                .with_trace_id(trace.as_str()),
            )
            .await
    }
}

// ---------------------------------------------------------------------------
// 校验与快照辅助
// ---------------------------------------------------------------------------

/// 规范化后的成本口径。
struct NormalizedCost {
    cost_minor: Option<i64>,
    currency_code: Option<String>,
}

/// 成本：最小货币单位整数且非负；有成本必须带币种，无成本清空币种。
fn normalize_cost(
    cost_minor: Option<i64>,
    currency_code: Option<String>,
    trace: &TraceId,
) -> Result<NormalizedCost, AppError> {
    match cost_minor {
        Some(value) => {
            if value < 0 {
                return Err(validation_failed("cost_minor", "成本不能为负数", trace));
            }
            let currency_code = require_text(
                "currency_code",
                &currency_code.unwrap_or_default(),
                NAME_MAX,
                trace,
            )?;
            Ok(NormalizedCost {
                cost_minor: Some(value),
                currency_code: Some(currency_code),
            })
        }
        None => Ok(NormalizedCost {
            cost_minor: None,
            currency_code: None,
        }),
    }
}

/// 耗时：非负毫秒；未知保持 `NULL`，不写 0。
fn normalize_duration(duration_ms: Option<i64>, trace: &TraceId) -> Result<Option<i64>, AppError> {
    match duration_ms {
        Some(value) => {
            if value < 0 {
                return Err(validation_failed("duration_ms", "耗时不能为负数", trace));
            }
            Ok(Some(value))
        }
        None => Ok(None),
    }
}

fn record_snapshot(record: &ProductionRecord) -> serde_json::Value {
    json!({
        "id": record.id,
        "project_id": record.project_id,
        "production_type": record.production_type.as_str(),
        "production_status": record.production_status.as_str(),
        "shooting_date": record.shooting_date,
        "location": record.location,
        "needs_retake": record.needs_retake,
        "duration_ms": record.duration_ms,
        "cost_minor": record.cost_minor,
        "currency_code": record.currency_code,
    })
}

fn version_snapshot(version: &ProductionVersion) -> serde_json::Value {
    json!({
        "id": version.id,
        "production_record_id": version.production_record_id,
        "asset_id": version.asset_id,
        "version_number": version.version_number,
        "version_type": version.version_type.as_str(),
        "restored_from_version_id": version.restored_from_version_id,
    })
}

fn require_text(field: &str, value: &str, max: usize, trace: &TraceId) -> Result<String, AppError> {
    let trimmed = value.trim().to_owned();
    if trimmed.is_empty() {
        return Err(validation_failed(field, "不能为空", trace));
    }
    if trimmed.chars().count() > max {
        return Err(validation_failed(
            field,
            &format!("长度不能超过 {max} 字符"),
            trace,
        ));
    }
    Ok(trimmed)
}

fn optional_text(
    field: &str,
    value: Option<String>,
    trace: &TraceId,
) -> Result<Option<String>, AppError> {
    match value {
        Some(raw) => {
            let trimmed = raw.trim().to_owned();
            if trimmed.is_empty() {
                Ok(None)
            } else {
                require_text(field, &trimmed, TEXT_MAX, trace).map(Some)
            }
        }
        None => Ok(None),
    }
}

fn validation_failed(field: &str, reason: &str, trace: &TraceId) -> AppError {
    AppError::new(
        ErrorCode::VALIDATION_FAILED,
        reason,
        Some(json!({ "field": field })),
        trace.clone(),
    )
}
