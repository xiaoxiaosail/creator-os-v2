//! 创作者账号用例服务（创建 / 读取 / 编辑 / 归档 / 分页）。
//!
//! 编排顺序：输入校验 → 加载聚合 → 领域规则 → 仓储端口 → 审计追加（docs/06 §5.3）。
//! 本层不写 SQL、不接触运行时；事务边界与持久化由 `infra-sqlite` 适配器实现。
//! 错误口径：校验失败 `VALIDATION_FAILED`；平台缺失/停用 `PRECONDITION_FAILED`；
//! 账号不存在 `NOT_FOUND`；唯一冲突 `CONFLICT`；版本不符 `OPTIMISTIC_LOCK_FAILED`；
//! 已归档再操作 `INVALID_STATE`（均为 shared 冻结错误码，不新增码）。

use domain::account::{
    AccountAuditPort, AccountListQuery, AccountStatus, CreatorAccount, CreatorAccountRepository,
    PlatformRepository,
};
use serde_json::{json, Value};
use shared::audit::{ActorType, AuditEntry, OperationStatus};
use shared::error::{AppError, ErrorCode};
use shared::id::new_uuid;
use shared::pagination::{PageResult, ValidatedPage};
use shared::time::current_timestamp_iso;
use shared::trace::TraceId;

/// 账号名最大长度。
const NAME_MAX: usize = 100;
/// 可选文本字段最大长度。
const TEXT_MAX: usize = 500;

/// 创建账号入参。
#[derive(Debug, Clone)]
pub struct CreateAccountInput {
    pub name: String,
    pub platform_id: String,
    pub account_identifier: Option<String>,
    pub account_type: Option<String>,
    pub homepage_url: Option<String>,
    pub positioning: Option<String>,
    pub content_direction: Option<String>,
    pub target_audience: Option<String>,
    pub content_style: Option<String>,
    pub operation_goal: Option<String>,
    pub business_goal: Option<String>,
    pub update_frequency: Option<String>,
    pub description: Option<String>,
    pub note: Option<String>,
}

/// 编辑账号入参（平台与账号标识不在本用例修改）。
#[derive(Debug, Clone)]
pub struct UpdateAccountInput {
    pub id: String,
    pub expected_revision: i64,
    pub name: Option<String>,
    pub account_type: Option<String>,
    pub homepage_url: Option<String>,
    pub positioning: Option<String>,
    pub content_direction: Option<String>,
    pub target_audience: Option<String>,
    pub content_style: Option<String>,
    pub operation_goal: Option<String>,
    pub business_goal: Option<String>,
    pub update_frequency: Option<String>,
    pub description: Option<String>,
    pub note: Option<String>,
}

/// 归档账号入参。
#[derive(Debug, Clone)]
pub struct ArchiveAccountInput {
    pub id: String,
    pub expected_revision: i64,
}

/// 创作者账号用例服务。
pub struct CreatorAccountService<Acc, Plat, Audit> {
    accounts: Acc,
    platforms: Plat,
    audit: Audit,
}

impl<Acc, Plat, Audit> CreatorAccountService<Acc, Plat, Audit>
where
    Acc: CreatorAccountRepository,
    Plat: PlatformRepository,
    Audit: AccountAuditPort,
{
    /// 以账号仓储、平台仓储与审计端口构造服务。
    pub fn new(accounts: Acc, platforms: Plat, audit: Audit) -> Self {
        Self {
            accounts,
            platforms,
            audit,
        }
    }

    /// 创建新账号。
    pub async fn create(
        &self,
        input: CreateAccountInput,
        trace: &TraceId,
    ) -> Result<CreatorAccount, AppError> {
        let name = require_text("name", &input.name, NAME_MAX, trace)?;
        let platform_id = require_text("platform_id", &input.platform_id, NAME_MAX, trace)?;
        let account_identifier =
            optional_text("account_identifier", input.account_identifier, trace)?;
        let profile = ProfileFields::from_optional(
            input.account_type,
            input.homepage_url,
            input.positioning,
            input.content_direction,
            input.target_audience,
            input.content_style,
            input.operation_goal,
            input.business_goal,
            input.update_frequency,
            input.description,
            input.note,
            trace,
        )?;

        // 前置条件：所选平台必须存在且处于 active。
        let _platform = self
            .platforms
            .find_active_by_id(&platform_id)
            .await?
            .ok_or_else(|| {
                AppError::new(
                    ErrorCode::PRECONDITION_FAILED,
                    "所选平台不存在或已停用",
                    Some(json!({ "field": "platform_id" })),
                    trace.clone(),
                )
            })?;

        let now = current_timestamp_iso();
        let account = CreatorAccount {
            id: new_uuid(),
            name,
            platform_id,
            account_identifier,
            account_type: profile.account_type,
            homepage_url: profile.homepage_url,
            positioning: profile.positioning,
            content_direction: profile.content_direction,
            target_audience: profile.target_audience,
            content_style: profile.content_style,
            operation_goal: profile.operation_goal,
            business_goal: profile.business_goal,
            update_frequency: profile.update_frequency,
            description: profile.description,
            note: profile.note,
            status: AccountStatus::Active,
            revision: 1,
            created_at: now.clone(),
            updated_at: now,
            deleted_at: None,
        };

        self.accounts.create(&account).await?;

        self.record_audit(
            "account.create",
            &account.id,
            None,
            Some(snapshot(&account)),
            trace,
        )
        .await?;

        Ok(account)
    }

    /// 按 id 读取账号。
    pub async fn get(&self, id: &str, trace: &TraceId) -> Result<CreatorAccount, AppError> {
        let id = require_text("id", id, NAME_MAX, trace)?;
        self.accounts
            .find_by_id(&id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))
    }

    /// 分页查询账号。
    pub async fn list(
        &self,
        query: &AccountListQuery,
        page: &ValidatedPage,
    ) -> Result<PageResult<CreatorAccount>, AppError> {
        self.accounts.list(query, page).await
    }

    /// 编辑账号资料；已归档账号不可编辑。
    pub async fn update(
        &self,
        input: UpdateAccountInput,
        trace: &TraceId,
    ) -> Result<CreatorAccount, AppError> {
        let id = require_text("id", &input.id, NAME_MAX, trace)?;
        if input.expected_revision < 1 {
            return Err(validation_failed(
                "expected_revision",
                "版本号必须 ≥ 1",
                trace,
            ));
        }
        let name = match input.name {
            Some(value) => Some(require_text("name", &value, NAME_MAX, trace)?),
            None => None,
        };
        let profile = ProfileFields::from_optional(
            input.account_type,
            input.homepage_url,
            input.positioning,
            input.content_direction,
            input.target_audience,
            input.content_style,
            input.operation_goal,
            input.business_goal,
            input.update_frequency,
            input.description,
            input.note,
            trace,
        )?;

        let existing = self
            .accounts
            .find_by_id(&id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;

        if existing.status == AccountStatus::Archived {
            return Err(AppError::new(
                ErrorCode::INVALID_STATE,
                "已归档账号不可编辑",
                Some(json!({ "resource_id": id })),
                trace.clone(),
            ));
        }

        let now = current_timestamp_iso();
        let before = snapshot(&existing);
        let updated = CreatorAccount {
            name: name.unwrap_or(existing.name),
            account_type: profile.account_type.or(existing.account_type),
            homepage_url: profile.homepage_url.or(existing.homepage_url),
            positioning: profile.positioning.or(existing.positioning),
            content_direction: profile.content_direction.or(existing.content_direction),
            target_audience: profile.target_audience.or(existing.target_audience),
            content_style: profile.content_style.or(existing.content_style),
            operation_goal: profile.operation_goal.or(existing.operation_goal),
            business_goal: profile.business_goal.or(existing.business_goal),
            update_frequency: profile.update_frequency.or(existing.update_frequency),
            description: profile.description.or(existing.description),
            note: profile.note.or(existing.note),
            revision: input.expected_revision + 1,
            updated_at: now,
            ..existing
        };

        let affected = self
            .accounts
            .update(&updated, input.expected_revision)
            .await?;
        if affected == 0 {
            return Err(AppError::from_code(
                ErrorCode::OPTIMISTIC_LOCK_FAILED,
                trace.clone(),
            ));
        }

        self.record_audit(
            "account.update",
            &updated.id,
            Some(before),
            Some(snapshot(&updated)),
            trace,
        )
        .await?;

        Ok(updated)
    }

    /// 归档账号（软删除；不物理删除历史数据）。
    pub async fn archive(
        &self,
        input: ArchiveAccountInput,
        trace: &TraceId,
    ) -> Result<CreatorAccount, AppError> {
        let id = require_text("id", &input.id, NAME_MAX, trace)?;
        if input.expected_revision < 1 {
            return Err(validation_failed(
                "expected_revision",
                "版本号必须 ≥ 1",
                trace,
            ));
        }

        let existing = self
            .accounts
            .find_by_id(&id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;

        if existing.status == AccountStatus::Archived {
            return Err(AppError::new(
                ErrorCode::INVALID_STATE,
                "账号已归档",
                Some(json!({ "resource_id": id })),
                trace.clone(),
            ));
        }

        let now = current_timestamp_iso();
        let before = snapshot(&existing);
        let affected = self
            .accounts
            .archive(&id, input.expected_revision, &now)
            .await?;
        if affected == 0 {
            return Err(AppError::from_code(
                ErrorCode::OPTIMISTIC_LOCK_FAILED,
                trace.clone(),
            ));
        }

        let archived = CreatorAccount {
            status: AccountStatus::Archived,
            revision: input.expected_revision + 1,
            updated_at: now.clone(),
            deleted_at: Some(now),
            ..existing
        };

        self.record_audit(
            "account.archive",
            &archived.id,
            Some(before),
            Some(snapshot(&archived)),
            trace,
        )
        .await?;

        Ok(archived)
    }

    async fn record_audit(
        &self,
        action: &str,
        resource_id: &str,
        before: Option<Value>,
        after: Option<Value>,
        trace: &TraceId,
    ) -> Result<(), AppError> {
        let entry = AuditEntry::new(
            ActorType::User,
            action,
            "creator_account",
            OperationStatus::Success,
            before,
            after,
        )
        .with_resource_id(resource_id)
        .with_trace_id(trace.as_str());
        self.audit.record(entry).await
    }
}

/// 可选资料字段集合（编辑/创建共用校验）。
struct ProfileFields {
    account_type: Option<String>,
    homepage_url: Option<String>,
    positioning: Option<String>,
    content_direction: Option<String>,
    target_audience: Option<String>,
    content_style: Option<String>,
    operation_goal: Option<String>,
    business_goal: Option<String>,
    update_frequency: Option<String>,
    description: Option<String>,
    note: Option<String>,
}

impl ProfileFields {
    #[allow(clippy::too_many_arguments)]
    fn from_optional(
        account_type: Option<String>,
        homepage_url: Option<String>,
        positioning: Option<String>,
        content_direction: Option<String>,
        target_audience: Option<String>,
        content_style: Option<String>,
        operation_goal: Option<String>,
        business_goal: Option<String>,
        update_frequency: Option<String>,
        description: Option<String>,
        note: Option<String>,
        trace: &TraceId,
    ) -> Result<Self, AppError> {
        Ok(Self {
            account_type: optional_text("account_type", account_type, trace)?,
            homepage_url: optional_text("homepage_url", homepage_url, trace)?,
            positioning: optional_text("positioning", positioning, trace)?,
            content_direction: optional_text("content_direction", content_direction, trace)?,
            target_audience: optional_text("target_audience", target_audience, trace)?,
            content_style: optional_text("content_style", content_style, trace)?,
            operation_goal: optional_text("operation_goal", operation_goal, trace)?,
            business_goal: optional_text("business_goal", business_goal, trace)?,
            update_frequency: optional_text("update_frequency", update_frequency, trace)?,
            description: optional_text("description", description, trace)?,
            note: optional_text("note", note, trace)?,
        })
    }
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

/// 账号审计快照（不含凭据类敏感字段；本域无 token/密钥）。
fn snapshot(account: &CreatorAccount) -> Value {
    json!({
        "id": account.id,
        "name": account.name,
        "platform_id": account.platform_id,
        "account_identifier": account.account_identifier,
        "account_type": account.account_type,
        "homepage_url": account.homepage_url,
        "positioning": account.positioning,
        "content_direction": account.content_direction,
        "target_audience": account.target_audience,
        "content_style": account.content_style,
        "operation_goal": account.operation_goal,
        "business_goal": account.business_goal,
        "update_frequency": account.update_frequency,
        "description": account.description,
        "note": account.note,
        "status": account.status.as_str(),
        "revision": account.revision,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use domain::account::{Platform, PlatformStatus};
    use shared::audit::AuditEntry;
    use shared::pagination::PageRequest;
    use std::collections::HashMap;
    use std::sync::Mutex;
    use std::task::{Context, Poll, Waker};

    /// 同步执行一个已就绪的测试 future（fake 仓储仅操作 std 集合，无真实 I/O，
    /// 因此无需在 application 层引入 tokio 运行时；边界脚本禁止 application
    /// 依赖 tokio，异步端口的真实调度由 infra 适配器在其运行时内完成）。
    fn block_on<F: std::future::Future>(future: F) -> F::Output {
        let waker = Waker::noop();
        let mut cx = Context::from_waker(waker);
        let mut future = std::pin::pin!(future);
        loop {
            match future.as_mut().poll(&mut cx) {
                Poll::Ready(output) => return output,
                Poll::Pending => std::thread::yield_now(),
            }
        }
    }

    struct FakePlatformRepo {
        active: HashMap<String, Platform>,
    }

    impl FakePlatformRepo {
        fn new(platforms: Vec<Platform>) -> Self {
            let active = platforms.into_iter().map(|p| (p.id.clone(), p)).collect();
            Self { active }
        }
    }

    impl PlatformRepository for FakePlatformRepo {
        async fn list_active(&self) -> Result<Vec<Platform>, AppError> {
            Ok(self.active.values().cloned().collect())
        }

        async fn find_active_by_id(&self, id: &str) -> Result<Option<Platform>, AppError> {
            Ok(self.active.get(id).cloned())
        }
    }

    struct FakeAccountRepo {
        inner: Mutex<HashMap<String, CreatorAccount>>,
    }

    impl FakeAccountRepo {
        fn new() -> Self {
            Self {
                inner: Mutex::new(HashMap::new()),
            }
        }
    }

    impl CreatorAccountRepository for FakeAccountRepo {
        async fn create(&self, account: &CreatorAccount) -> Result<(), AppError> {
            let mut map = self.inner.lock().expect("lock");
            for existing in map.values() {
                if existing.platform_id == account.platform_id
                    && existing.account_identifier == account.account_identifier
                {
                    return Err(AppError::from_code(
                        ErrorCode::CONFLICT,
                        TraceId::generate(),
                    ));
                }
            }
            map.insert(account.id.clone(), account.clone());
            Ok(())
        }

        async fn update(
            &self,
            account: &CreatorAccount,
            expected_revision: i64,
        ) -> Result<u64, AppError> {
            let mut map = self.inner.lock().expect("lock");
            let Some(existing) = map.get(&account.id) else {
                return Ok(0);
            };
            if existing.revision != expected_revision {
                return Ok(0);
            }
            map.insert(account.id.clone(), account.clone());
            Ok(1)
        }

        async fn archive(
            &self,
            id: &str,
            expected_revision: i64,
            archived_at: &str,
        ) -> Result<u64, AppError> {
            let mut map = self.inner.lock().expect("lock");
            let Some(existing) = map.get_mut(id) else {
                return Ok(0);
            };
            if existing.revision != expected_revision {
                return Ok(0);
            }
            existing.status = AccountStatus::Archived;
            existing.revision += 1;
            existing.updated_at = archived_at.to_owned();
            existing.deleted_at = Some(archived_at.to_owned());
            Ok(1)
        }

        async fn find_by_id(&self, id: &str) -> Result<Option<CreatorAccount>, AppError> {
            let map = self.inner.lock().expect("lock");
            Ok(map.get(id).cloned())
        }

        async fn list(
            &self,
            query: &AccountListQuery,
            page: &ValidatedPage,
        ) -> Result<PageResult<CreatorAccount>, AppError> {
            let map = self.inner.lock().expect("lock");
            let mut items: Vec<CreatorAccount> = map
                .values()
                .filter(|a| match &query.platform_id {
                    Some(p) => a.platform_id == *p,
                    None => true,
                })
                .filter(|a| match query.status {
                    Some(s) => a.status == s,
                    None => true,
                })
                .cloned()
                .collect();
            items.sort_by(|a, b| b.created_at.cmp(&a.created_at));
            let total = u32::try_from(items.len()).unwrap_or(u32::MAX);
            let start = usize::try_from((page.page - 1) * page.page_size).unwrap_or(0);
            let end = (start + usize::try_from(page.page_size).unwrap_or(0)).min(items.len());
            Ok(PageResult {
                items: if start < end {
                    items[start..end].to_vec()
                } else {
                    Vec::new()
                },
                total,
                page: page.page,
                page_size: page.page_size,
            })
        }
    }

    struct FakeAudit {
        entries: Mutex<Vec<AuditEntry>>,
    }

    impl FakeAudit {
        fn new() -> Self {
            Self {
                entries: Mutex::new(Vec::new()),
            }
        }
    }

    impl AccountAuditPort for FakeAudit {
        async fn record(&self, entry: AuditEntry) -> Result<(), AppError> {
            self.entries.lock().expect("lock").push(entry);
            Ok(())
        }
    }

    fn platform(id: &str) -> Platform {
        Platform {
            id: id.to_owned(),
            platform_code: "douyin".to_owned(),
            platform_name: "抖音".to_owned(),
            platform_type: "video".to_owned(),
            status: PlatformStatus::Active,
            created_at: "2027-01-01T00:00:00Z".to_owned(),
            updated_at: "2027-01-01T00:00:00Z".to_owned(),
        }
    }

    fn build_service() -> CreatorAccountService<FakeAccountRepo, FakePlatformRepo, FakeAudit> {
        CreatorAccountService::new(
            FakeAccountRepo::new(),
            FakePlatformRepo::new(vec![platform("plat-1")]),
            FakeAudit::new(),
        )
    }

    fn base_create() -> CreateAccountInput {
        CreateAccountInput {
            name: "我的账号".to_owned(),
            platform_id: "plat-1".to_owned(),
            account_identifier: Some("handle-1".to_owned()),
            account_type: None,
            homepage_url: None,
            positioning: None,
            content_direction: None,
            target_audience: None,
            content_style: None,
            operation_goal: None,
            business_goal: None,
            update_frequency: None,
            description: None,
            note: None,
        }
    }

    #[test]
    fn create_succeeds_and_records_audit() {
        let service = build_service();
        let trace = TraceId::generate();
        let account = block_on(service.create(base_create(), &trace)).expect("create ok");
        assert_eq!(account.status, AccountStatus::Active);
        assert_eq!(account.revision, 1);

        let audits = service.audit.entries.lock().expect("lock");
        assert_eq!(audits.len(), 1);
        assert_eq!(audits[0].action_type, "account.create");
        assert_eq!(audits[0].resource_type, "creator_account");
        assert!(audits[0].after_snapshot.is_some());
        assert_eq!(audits[0].trace_id.as_deref(), Some(trace.as_str()));
    }

    #[test]
    fn create_rejects_empty_name() {
        let service = build_service();
        let trace = TraceId::generate();
        let mut input = base_create();
        input.name = "   ".to_owned();
        let err = block_on(service.create(input, &trace)).expect_err("must reject");
        assert_eq!(err.code, "VALIDATION_FAILED");
    }

    #[test]
    fn create_rejects_missing_platform() {
        let service = build_service();
        let trace = TraceId::generate();
        let mut input = base_create();
        input.platform_id = "no-such".to_owned();
        let err = block_on(service.create(input, &trace)).expect_err("must reject");
        assert_eq!(err.code, "PRECONDITION_FAILED");
    }

    #[test]
    fn get_not_found_returns_not_found() {
        let service = build_service();
        let trace = TraceId::generate();
        let err = block_on(service.get("missing", &trace)).expect_err("must reject");
        assert_eq!(err.code, "NOT_FOUND");
    }

    #[test]
    fn update_bumps_revision_and_audits_before_after() {
        let service = build_service();
        let trace = TraceId::generate();
        let created = block_on(service.create(base_create(), &trace)).expect("create ok");

        let updated = block_on(service.update(
            UpdateAccountInput {
                id: created.id.clone(),
                expected_revision: 1,
                name: Some("新名字".to_owned()),
                account_type: None,
                homepage_url: None,
                positioning: None,
                content_direction: None,
                target_audience: None,
                content_style: None,
                operation_goal: None,
                business_goal: None,
                update_frequency: None,
                description: None,
                note: None,
            },
            &trace,
        ))
        .expect("update ok");
        assert_eq!(updated.revision, 2);
        assert_eq!(updated.name, "新名字");

        let audits = service.audit.entries.lock().expect("lock");
        let last = audits.last().expect("audit recorded");
        assert_eq!(last.action_type, "account.update");
        assert!(last.before_snapshot.is_some());
        assert!(last.after_snapshot.is_some());
    }

    #[test]
    fn update_stale_revision_is_optimistic_lock_failed() {
        let service = build_service();
        let trace = TraceId::generate();
        let created = block_on(service.create(base_create(), &trace)).expect("create ok");
        let err = block_on(service.update(
            UpdateAccountInput {
                id: created.id.clone(),
                expected_revision: 99,
                name: Some("新名字".to_owned()),
                account_type: None,
                homepage_url: None,
                positioning: None,
                content_direction: None,
                target_audience: None,
                content_style: None,
                operation_goal: None,
                business_goal: None,
                update_frequency: None,
                description: None,
                note: None,
            },
            &trace,
        ))
        .expect_err("must reject");
        assert_eq!(err.code, "OPTIMISTIC_LOCK_FAILED");
    }

    #[test]
    fn archive_then_archive_again_is_invalid_state() {
        let service = build_service();
        let trace = TraceId::generate();
        let created = block_on(service.create(base_create(), &trace)).expect("create ok");

        let archived = block_on(service.archive(
            ArchiveAccountInput {
                id: created.id.clone(),
                expected_revision: 1,
            },
            &trace,
        ))
        .expect("archive ok");
        assert_eq!(archived.status, AccountStatus::Archived);
        assert_eq!(archived.revision, 2);

        let err = block_on(service.archive(
            ArchiveAccountInput {
                id: created.id.clone(),
                expected_revision: 2,
            },
            &trace,
        ))
        .expect_err("must reject");
        assert_eq!(err.code, "INVALID_STATE");
    }

    #[test]
    fn archived_account_cannot_be_edited() {
        let service = build_service();
        let trace = TraceId::generate();
        let created = block_on(service.create(base_create(), &trace)).expect("create ok");
        block_on(service.archive(
            ArchiveAccountInput {
                id: created.id.clone(),
                expected_revision: 1,
            },
            &trace,
        ))
        .expect("archive ok");

        let err = block_on(service.update(
            UpdateAccountInput {
                id: created.id.clone(),
                expected_revision: 2,
                name: Some("改名".to_owned()),
                account_type: None,
                homepage_url: None,
                positioning: None,
                content_direction: None,
                target_audience: None,
                content_style: None,
                operation_goal: None,
                business_goal: None,
                update_frequency: None,
                description: None,
                note: None,
            },
            &trace,
        ))
        .expect_err("must reject");
        assert_eq!(err.code, "INVALID_STATE");
    }

    #[test]
    fn list_filters_by_status() {
        let service = build_service();
        let trace = TraceId::generate();
        let created = block_on(service.create(base_create(), &trace)).expect("create ok");
        block_on(service.archive(
            ArchiveAccountInput {
                id: created.id.clone(),
                expected_revision: 1,
            },
            &trace,
        ))
        .expect("archive ok");

        let page = PageRequest {
            page: None,
            page_size: None,
            sort_by: None,
            sort_order: None,
        }
        .validated(&TraceId::generate())
        .expect("page");
        let active = block_on(service.list(
            &AccountListQuery {
                platform_id: None,
                status: Some(AccountStatus::Active),
            },
            &page,
        ))
        .expect("list ok");
        assert_eq!(active.total, 0);

        let archived = block_on(service.list(
            &AccountListQuery {
                platform_id: None,
                status: Some(AccountStatus::Archived),
            },
            &page,
        ))
        .expect("list ok");
        assert_eq!(archived.total, 1);
    }
}
