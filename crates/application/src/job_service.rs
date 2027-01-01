//! 后台任务用例服务（docs/10 §6、docs/06 §9.2）。
//!
//! 职责：输入校验、幂等键登记/重放/冲突判定、任务入队与取消/重试编排；
//! 领取、心跳、退避重试与崩溃恢复由 `worker` 运行时经仓储端口执行。
//! 本层不写 SQL、不接触运行时；外部副作用（AI / 文件 / 网络）不得在事务内调用。

use domain::repository::{
    BackgroundJobRecord, BackgroundJobRepository, IdempotencyOutcome, IdempotencyRepository,
    NewBackgroundJob,
};
use domain::status::{BackgroundJobStatus, IdempotencyStatus};
use serde_json::json;
use shared::error::{AppError, ErrorCode};
use shared::id::new_uuid;
use shared::time::current_timestamp_iso;
use shared::trace::TraceId;

/// 幂等键作用域（background_jobs 维度）。
const IDEMPOTENCY_SCOPE: &str = "background_job";
/// 默认最大尝试次数（docs/10 §5.3 默认 3 次）。
const DEFAULT_MAX_ATTEMPTS: i32 = 3;
/// 允许的最大尝试次数上限。
const MAX_ATTEMPTS_CAP: i32 = 10;
/// 允许的后台任务队列（docs/10 §6.3：default / ai / import / backup / index）。
const ALLOWED_QUEUES: [&str; 5] = ["default", "ai", "import", "backup", "index"];

/// 提交后台任务入参。
#[derive(Debug, Clone)]
pub struct SubmitJobInput {
    pub job_code: String,
    pub queue_name: Option<String>,
    pub idempotency_key: Option<String>,
    pub max_attempts: Option<i32>,
    pub input_json: Option<String>,
}

/// 后台任务用例服务。
pub struct JobService<JobRepo, IdemRepo> {
    jobs: JobRepo,
    idem: IdemRepo,
}

impl<JobRepo, IdemRepo> JobService<JobRepo, IdemRepo>
where
    JobRepo: BackgroundJobRepository,
    IdemRepo: IdempotencyRepository,
{
    pub fn new(jobs: JobRepo, idem: IdemRepo) -> Self {
        Self { jobs, idem }
    }

    /// 提交任务：带幂等键时先登记；同哈希重放不重复入队，异哈希冲突拒绝。
    pub async fn submit(
        &self,
        input: SubmitJobInput,
        trace: &TraceId,
    ) -> Result<BackgroundJobRecord, AppError> {
        let job_code = input.job_code.trim().to_owned();
        if job_code.is_empty() {
            return Err(AppError::new(
                ErrorCode::VALIDATION_FAILED,
                "job_code 不能为空",
                Some(json!({ "field": "job_code" })),
                trace.clone(),
            ));
        }
        let queue_name = input
            .queue_name
            .filter(|q| !q.trim().is_empty())
            .map(|q| q.trim().to_owned())
            .unwrap_or_else(|| "default".to_owned());
        if !ALLOWED_QUEUES.contains(&queue_name.as_str()) {
            return Err(AppError::new(
                ErrorCode::VALIDATION_FAILED,
                "queue_name 不在允许的队列集合",
                Some(json!({ "field": "queue_name", "allowed": ALLOWED_QUEUES })),
                trace.clone(),
            ));
        }
        let max_attempts = input
            .max_attempts
            .unwrap_or(DEFAULT_MAX_ATTEMPTS)
            .clamp(1, MAX_ATTEMPTS_CAP);

        let fingerprint = serde_json::to_string(&json!({
            "job_code": job_code,
            "queue": queue_name,
            "input": input.input_json,
        }))
        .unwrap_or_default();
        let request_hash = sha256_hex(&fingerprint);

        let Some(idempotency_key) = input.idempotency_key.filter(|k| !k.trim().is_empty()) else {
            let job = self
                .jobs
                .create(NewBackgroundJob {
                    id: new_uuid(),
                    job_code,
                    queue_name,
                    idempotency_key: None,
                    max_attempts,
                    input_json: input.input_json,
                })
                .await?;
            return Ok(job);
        };

        let outcome = self
            .idem
            .register(IDEMPOTENCY_SCOPE, &idempotency_key, &request_hash, None)
            .await?;

        match outcome {
            IdempotencyOutcome::Conflict => Err(AppError::new(
                ErrorCode::CONFLICT,
                "幂等键冲突：同一幂等键的请求内容不一致",
                Some(json!({ "field": "idempotency_key" })),
                trace.clone(),
            )),
            IdempotencyOutcome::Replayed(record) => {
                let job = match record.response_reference {
                    Some(job_id) => self.jobs.find_by_id(&job_id).await?,
                    None => None,
                };
                job.ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))
            }
            IdempotencyOutcome::Fresh(record) => {
                let job = self
                    .jobs
                    .create(NewBackgroundJob {
                        id: new_uuid(),
                        job_code,
                        queue_name,
                        idempotency_key: Some(idempotency_key),
                        max_attempts,
                        input_json: input.input_json,
                    })
                    .await?;
                self.idem
                    .complete(&record.id, Some(&job.id), IdempotencyStatus::Completed)
                    .await?;
                Ok(job)
            }
        }
    }

    /// 按 ID 查询任务；不存在返回 `Ok(None)`。
    pub async fn get(&self, id: &str) -> Result<Option<BackgroundJobRecord>, AppError> {
        self.jobs.find_by_id(id).await
    }

    /// 列出任务（可按队列过滤），最新在前。
    pub async fn list(
        &self,
        queue: Option<&str>,
        limit: u32,
    ) -> Result<Vec<BackgroundJobRecord>, AppError> {
        self.jobs.list(queue, limit).await
    }

    /// 请求取消任务：排队 / 退避等待中的任务直接落 `cancelled`；运行中的任务
    /// 写取消标记，由 Worker 在步骤边界检查后落终态。
    pub async fn cancel(&self, id: &str, trace: &TraceId) -> Result<(), AppError> {
        let existing = self
            .jobs
            .find_by_id(id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;
        if existing.cancel_requested_at.is_some() {
            return Ok(());
        }
        let now = current_timestamp_iso();
        match existing.status {
            BackgroundJobStatus::Running => self.jobs.request_cancel(id, &now).await,
            BackgroundJobStatus::Pending | BackgroundJobStatus::RetryScheduled => {
                self.jobs.request_cancel(id, &now).await?;
                self.jobs.mark_cancelled(id, &now).await
            }
            _ => Err(AppError::new(
                ErrorCode::TASK_CANCELLED,
                "任务当前状态不接受取消",
                None,
                trace.clone(),
            )),
        }
    }

    /// 手动重试失败任务；终态任务返回 `JOB_NOT_RETRYABLE`，任务不存在返回 `NOT_FOUND`。
    /// 仓储层错误按原错误码透传，不再统一掩盖为 `JOB_NOT_RETRYABLE`。
    pub async fn retry(&self, id: &str, _trace: &TraceId) -> Result<BackgroundJobRecord, AppError> {
        self.jobs.retry(id, &current_timestamp_iso()).await
    }
}

/// SHA-256 十六进制摘要（请求指纹；不涉及凭据明文，docs/16 §4.1）。
fn sha256_hex(input: &str) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(input.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}
