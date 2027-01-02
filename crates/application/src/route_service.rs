//! 模型路由用例服务：路由 CRUD、默认唯一性与四步解析（docs/08 §7；docs/04 `ai_model_routes`）。
//!
//! 分层约束（docs/06 §5.3）：本层只编排领域端口与仓储端口，不写 SQL、不触网；
//! 事务内不调用 AI / 网络；凭据只引用 Provider 的默认凭据引用，不读取、不回传密钥本体。
//! 解析顺序（docs/08 §7.3）：① 手动显式指定 → ② task_type+purpose 默认（purpose 落空再
//! 兜底 task_type 空 purpose）→ ③ 全局默认 → ④ 无可用路由返回 `ROUTE_NOT_CONFIGURED`，
//! 不静默切换其他模型；P1 不做备用路由静默回退（P2）。

use domain::provider::{
    ModelStatus, ProviderAuditPort, ProviderModelRecord, ProviderRecord, ProviderRepository,
    ProviderStatus,
};
use domain::route::{
    build_connection_snapshot, model_supports_capabilities, normalize_purpose, parse_route_config,
    validate_route_code, ModelRouteRecord, ModelRouteRepository, NewRoute, ResolvedRoute,
    RouteParameters, RouteSource, RouteStatus, UpdateRoute, ALLOWED_TASK_TYPES,
};
use shared::audit::{ActorType, AuditEntry, OperationStatus};
use shared::error::{AppError, ErrorCode};
use shared::id::new_uuid;
use shared::trace::TraceId;

/// 新建路由入参。
#[derive(Debug, Clone)]
pub struct CreateRouteInput {
    pub route_code: String,
    pub task_type: String,
    pub purpose: Option<String>,
    pub provider_id: String,
    pub model_id: String,
    pub priority: i64,
    pub is_default: bool,
    pub route_config_json: Option<String>,
    pub status: Option<String>,
}

/// 更新路由入参；`None` 不改动；`Some(None)` 显式置空可空字段。
#[derive(Debug, Clone)]
pub struct UpdateRouteInput {
    pub purpose: Option<Option<String>>,
    pub provider_id: Option<String>,
    pub model_id: Option<String>,
    pub priority: Option<i64>,
    pub is_default: Option<bool>,
    pub route_config_json: Option<Option<String>>,
    pub status: Option<String>,
}

/// 路由解析入参。
#[derive(Debug, Clone)]
pub struct ResolveRouteInput {
    pub task_type: String,
    pub purpose: Option<String>,
    /// 手动显式指定模型（docs/08 §7.5）；只作用本次任务，不改路由配置。
    pub explicit_model_id: Option<String>,
    /// 本次任务必需能力标签（docs/08 §5.5）。
    pub required_capabilities: Vec<String>,
}

/// 模型路由用例服务。
pub struct RouteService<Repo, ProviderRepo, Audit> {
    repo: Repo,
    providers: ProviderRepo,
    audit: Audit,
}

impl<Repo, ProviderRepo, Audit> RouteService<Repo, ProviderRepo, Audit>
where
    Repo: ModelRouteRepository,
    ProviderRepo: ProviderRepository,
    Audit: ProviderAuditPort,
{
    /// 组合根装配点。
    pub fn new(repo: Repo, providers: ProviderRepo, audit: Audit) -> Self {
        Self {
            repo,
            providers,
            audit,
        }
    }

    /// 列出全部路由。
    pub async fn list_routes(&self, _trace: &TraceId) -> Result<Vec<ModelRouteRecord>, AppError> {
        self.repo.list_routes().await
    }

    /// 按主键读取路由；不存在返回 `NOT_FOUND`。
    pub async fn get_route(&self, id: &str, trace: &TraceId) -> Result<ModelRouteRecord, AppError> {
        self.repo
            .find_route(id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))
    }

    /// 新建路由：编码 / 任务类型 / 归属 / 配置校验后落库；标记默认时同事务内置换默认。
    pub async fn create_route(
        &self,
        input: CreateRouteInput,
        trace: &TraceId,
    ) -> Result<ModelRouteRecord, AppError> {
        let route_code = input.route_code.trim().to_owned();
        if !validate_route_code(&route_code) {
            return Err(AppError::from_code(
                ErrorCode::VALIDATION_FAILED,
                trace.clone(),
            ));
        }
        let task_type = input.task_type.trim().to_owned();
        // 空 task_type 表示全局默认路由（docs/08 §7.3 ③）；其余取值必须在 §7.2 合法集内。
        if !task_type.is_empty() && !ALLOWED_TASK_TYPES.contains(&task_type.as_str()) {
            return Err(AppError::from_code(
                ErrorCode::VALIDATION_FAILED,
                trace.clone(),
            ));
        }
        let purpose = normalize_purpose(input.purpose.as_deref());
        let (provider, model) = self
            .validate_pair(&input.provider_id, &input.model_id, trace)
            .await?;
        parse_route_config(input.route_config_json.as_deref())?;
        let status = match input.status.as_deref() {
            Some(raw) => RouteStatus::from_code(raw)
                .ok_or_else(|| AppError::from_code(ErrorCode::VALIDATION_FAILED, trace.clone()))?,
            None => RouteStatus::Enabled,
        };
        if self.repo.find_route_by_code(&route_code).await?.is_some() {
            return Err(AppError::from_code(ErrorCode::CONFLICT, trace.clone()));
        }

        let created = self
            .repo
            .create_route(NewRoute {
                id: new_uuid(),
                route_code,
                task_type,
                purpose,
                provider_id: provider.id,
                model_id: model.id,
                priority: input.priority,
                // 先以非默认落库，再经事务置换默认，避免部分唯一索引在插入期冲突（docs/08 §7.4）。
                is_default: false,
                route_config_json: input.route_config_json,
                status,
            })
            .await?;

        if input.is_default {
            self.repo
                .set_default(&created.task_type, &created.purpose, &created.id)
                .await?;
        }
        let record = self
            .repo
            .find_route(&created.id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;

        self.write_audit(
            "route.create",
            &record.id,
            OperationStatus::Success,
            Some(serde_json::json!({
                "route_code": record.route_code,
                "task_type": record.task_type,
                "purpose": record.purpose,
                "provider_id": record.provider_id,
                "model_id": record.model_id,
                "is_default": record.is_default,
                "status": record.status.as_str(),
            })),
            trace,
        )
        .await?;
        Ok(record)
    }

    /// 更新路由；变更 Provider / Model 时重新校验归属与启用状态。
    pub async fn update_route(
        &self,
        id: &str,
        input: UpdateRouteInput,
        trace: &TraceId,
    ) -> Result<ModelRouteRecord, AppError> {
        let existing = self.get_route(id, trace).await?;
        let provider_id = input
            .provider_id
            .unwrap_or_else(|| existing.provider_id.clone());
        let model_id = input.model_id.unwrap_or_else(|| existing.model_id.clone());
        let (provider, model) = self.validate_pair(&provider_id, &model_id, trace).await?;

        let purpose = match &input.purpose {
            Some(value) => normalize_purpose(value.as_deref()),
            None => existing.purpose.clone(),
        };
        let priority = input.priority.unwrap_or(existing.priority);
        match &input.route_config_json {
            Some(value) => parse_route_config(value.as_deref())?,
            None => parse_route_config(existing.route_config_json.as_deref())?,
        };
        let route_config_json = match &input.route_config_json {
            Some(value) => value.clone(),
            None => existing.route_config_json.clone(),
        };
        let status = match input.status.as_deref() {
            Some(raw) => RouteStatus::from_code(raw)
                .ok_or_else(|| AppError::from_code(ErrorCode::VALIDATION_FAILED, trace.clone()))?,
            None => existing.status,
        };

        let record = self
            .repo
            .update_route(
                id,
                UpdateRoute {
                    purpose: Some(Some(purpose)),
                    provider_id: Some(provider.id),
                    model_id: Some(model.id),
                    priority: Some(priority),
                    is_default: input.is_default,
                    route_config_json: Some(route_config_json),
                    status: Some(status),
                },
            )
            .await?;

        self.write_audit(
            "route.update",
            &record.id,
            OperationStatus::Success,
            Some(serde_json::json!({
                "route_code": record.route_code,
                "task_type": record.task_type,
                "purpose": record.purpose,
                "provider_id": record.provider_id,
                "model_id": record.model_id,
                "is_default": record.is_default,
                "status": record.status.as_str(),
            })),
            trace,
        )
        .await?;
        Ok(record)
    }

    /// 把指定路由置为其 `task_type + purpose` 的有效默认（同事务置换旧默认）。
    pub async fn set_default(
        &self,
        route_id: &str,
        trace: &TraceId,
    ) -> Result<ModelRouteRecord, AppError> {
        let existing = self.get_route(route_id, trace).await?;
        self.repo
            .set_default(&existing.task_type, &existing.purpose, &existing.id)
            .await?;
        let record = self.get_route(route_id, trace).await?;
        self.write_audit(
            "route.set_default",
            &record.id,
            OperationStatus::Success,
            Some(serde_json::json!({
                "route_code": record.route_code,
                "task_type": record.task_type,
                "purpose": record.purpose,
            })),
            trace,
        )
        .await?;
        Ok(record)
    }

    /// 四步解析（docs/08 §7.3）；返回解析结果与来源，供派发层写入运行快照。
    pub async fn resolve(
        &self,
        input: &ResolveRouteInput,
        trace: &TraceId,
    ) -> Result<ResolvedRoute, AppError> {
        // ① 用户本次显式指定模型：校验存在 / 启用 / 归属 / 能力；不满足直接报错。
        if let Some(model_id) = input.explicit_model_id.as_deref() {
            let model = self
                .providers
                .find_model(model_id)
                .await?
                .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;
            let provider = self
                .providers
                .find_provider(&model.provider_id)
                .await?
                .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;
            self.check_pair_live(&provider, &model, &input.required_capabilities, trace)?;
            let credential_ref_id = provider.default_credential_ref_id.clone();
            return Ok(ResolvedRoute {
                route_code: None,
                route_source: RouteSource::ManualOverride,
                provider,
                model,
                credential_ref_id,
                parameters: RouteParameters::default(),
            });
        }

        let purpose = normalize_purpose(input.purpose.as_deref());
        // ② task_type + purpose 默认；purpose 无匹配时兜底 task_type 下空 purpose 默认。
        let exact = self.repo.find_default(&input.task_type, &purpose).await?;
        let fallback_purpose = if purpose.is_empty() {
            None
        } else {
            self.repo.find_default(&input.task_type, "").await?
        };
        let global = self.repo.find_default("", "").await?;

        let mut ordered: Vec<(ModelRouteRecord, RouteSource)> = Vec::new();
        if let Some(route) = exact {
            ordered.push((route, RouteSource::DefaultRoute));
        }
        if let Some(route) = fallback_purpose {
            ordered.push((route, RouteSource::DefaultRoute));
        }
        if let Some(route) = global {
            ordered.push((route, RouteSource::GlobalDefault));
        }

        for (route, source) in ordered {
            let provider = self
                .providers
                .find_provider(&route.provider_id)
                .await?
                .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;
            let model = self
                .providers
                .find_model(&route.model_id)
                .await?
                .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;
            if self
                .check_pair_live(&provider, &model, &input.required_capabilities, trace)
                .is_err()
            {
                // 停用 / 失配的候选项跳过，继续下一个有效候选（docs/08 §7.3 停用一律跳过）。
                continue;
            }
            let parameters = parse_route_config(route.route_config_json.as_deref())?;
            let credential_ref_id = provider.default_credential_ref_id.clone();
            return Ok(ResolvedRoute {
                route_code: Some(route.route_code),
                route_source: source,
                provider,
                model,
                credential_ref_id,
                parameters,
            });
        }

        // ④ 仍无可用路由：明确报错，不静默切换其他模型。
        Err(AppError::new(
            ErrorCode::ROUTE_NOT_CONFIGURED,
            "未配置模型路由".to_owned(),
            None,
            trace.clone(),
        ))
    }

    /// 把解析结果序列化为运行快照 JSON（docs/08 §7.6）；缺值保持 `null`，不填 0。
    pub fn snapshot_json(resolved: &ResolvedRoute, trace: &TraceId) -> Result<String, AppError> {
        let value = build_connection_snapshot(resolved);
        serde_json::to_string(&value)
            .map_err(|_| AppError::from_code(ErrorCode::INTERNAL_ERROR, trace.clone()))
    }

    /// 将解析快照绑定到既有 run；仅在快照为空时写入，历史快照不回改（docs/08 §7.6/§7.7）。
    pub async fn record_run_snapshot(
        &self,
        run_id: &str,
        resolved: &ResolvedRoute,
        trace: &TraceId,
    ) -> Result<(), AppError> {
        let snapshot = Self::snapshot_json(resolved, trace)?;
        self.repo.attach_run_snapshot(run_id, &snapshot).await
    }

    /// 校验 Provider / Model 归属与启用状态。
    async fn validate_pair(
        &self,
        provider_id: &str,
        model_id: &str,
        trace: &TraceId,
    ) -> Result<(ProviderRecord, ProviderModelRecord), AppError> {
        let provider = self
            .providers
            .find_provider(provider_id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;
        let model = self
            .providers
            .find_model(model_id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;
        if model.provider_id != provider.id {
            return Err(AppError::from_code(ErrorCode::CONFLICT, trace.clone()));
        }
        self.check_pair_live(&provider, &model, &[], trace)?;
        Ok((provider, model))
    }

    /// 校验运行期可用性：Provider / Model 启用、归属一致、能力满足。
    fn check_pair_live(
        &self,
        provider: &ProviderRecord,
        model: &ProviderModelRecord,
        required_capabilities: &[String],
        trace: &TraceId,
    ) -> Result<(), AppError> {
        if provider.status != ProviderStatus::Enabled {
            return Err(AppError::from_code(
                ErrorCode::VALIDATION_FAILED,
                trace.clone(),
            ));
        }
        if model.status != ModelStatus::Enabled {
            return Err(AppError::from_code(
                ErrorCode::VALIDATION_FAILED,
                trace.clone(),
            ));
        }
        if model.provider_id != provider.id {
            return Err(AppError::from_code(ErrorCode::CONFLICT, trace.clone()));
        }
        if !model_supports_capabilities(model, required_capabilities) {
            return Err(AppError::from_code(
                ErrorCode::MODEL_CAPABILITY_MISMATCH,
                trace.clone(),
            ));
        }
        Ok(())
    }

    async fn write_audit(
        &self,
        action: &str,
        resource_id: &str,
        status: OperationStatus,
        snapshot: Option<serde_json::Value>,
        trace: &TraceId,
    ) -> Result<(), AppError> {
        let entry = AuditEntry::new(
            ActorType::User,
            action,
            "ai_model_route",
            status,
            None,
            snapshot,
        )
        .with_resource_id(resource_id)
        .with_trace_id(trace.as_str());
        self.audit.record(entry).await
    }
}
