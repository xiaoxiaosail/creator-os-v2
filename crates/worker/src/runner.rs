//! Worker 运行时：后台任务领取 / 心跳 / 退避重试 / 取消 / 崩溃恢复，Outbox 派发。
//!
//! 口径（docs/10 §6、§7；docs/06 §9.2、§9.4）：
//! - 领取为单条原子条件更新；租约心跳超时的在跑任务在启动时回收重领；
//! - 可重试错误按指数退避进入 `retry_scheduled`，达 `max_attempts` 落终态；
//!   不可重试错误（业务校验、配置缺失、未注册处理器）直接落 `failed` 终态，不再入队；
//! - 处理器注册表按 `job_code` / `event_type` 分发；P0 单 Worker 轮询模型；
//! - 本层不直接读写业务表，副作用幂等由调用方经幂等键兜底。

use std::collections::HashMap;
use std::sync::Arc;

use domain::repository::{
    BackgroundJobRecord, BackgroundJobRepository, OutboxEventRecord, OutboxRepository,
};
use shared::error::{AppError, ErrorCode};
use shared::time::current_timestamp_iso;
use shared::trace::TraceId;

/// Worker 运行配置。
#[derive(Debug, Clone)]
pub struct WorkerConfig {
    /// 本 Worker 标识（写入 `locked_by`）。
    pub worker_id: String,
    /// 租约心跳超时（毫秒）；超时未续期的在跑任务视为崩溃，可被回收重领。
    pub lease_timeout_ms: i64,
    /// Outbox 事件最大派发尝试次数。
    pub max_outbox_attempts: u32,
    /// 单次任务轮询领取条数。
    pub job_poll_batch: u32,
    /// 单次 Outbox 轮询条数。
    pub outbox_poll_batch: u32,
}

impl Default for WorkerConfig {
    fn default() -> Self {
        Self {
            worker_id: "worker-0".to_owned(),
            lease_timeout_ms: 30_000,
            max_outbox_attempts: 5,
            job_poll_batch: 1,
            outbox_poll_batch: 20,
        }
    }
}

/// 后台任务处理器产出。
#[derive(Debug, Clone)]
pub struct JobOutcome {
    pub result_json: Option<String>,
    pub progress: i32,
}

/// 后台任务处理器（按 `job_code` 注册）。P0 处理器为同步纯函数；外部副作用
/// 须在处理器内自行保证幂等。
pub trait JobHandler: Send + Sync + 'static {
    fn handle(&self, job: &BackgroundJobRecord) -> Result<JobOutcome, AppError>;
}

/// Outbox 事件处理器（按 `event_type` 注册）。
pub trait OutboxHandler: Send + Sync + 'static {
    fn handle(&self, event: &OutboxEventRecord) -> Result<(), AppError>;
}

/// 后台任务 / Outbox Worker。
pub struct Worker<JobRepo, OutboxRepo> {
    config: WorkerConfig,
    jobs: JobRepo,
    outbox: OutboxRepo,
    job_handlers: HashMap<String, Arc<dyn JobHandler>>,
    outbox_handlers: HashMap<String, Arc<dyn OutboxHandler>>,
}

impl<JobRepo, OutboxRepo> Worker<JobRepo, OutboxRepo>
where
    JobRepo: BackgroundJobRepository,
    OutboxRepo: OutboxRepository,
{
    pub fn new(jobs: JobRepo, outbox: OutboxRepo, config: WorkerConfig) -> Self {
        Self {
            config,
            jobs,
            outbox,
            job_handlers: HashMap::new(),
            outbox_handlers: HashMap::new(),
        }
    }

    /// 注册后台任务处理器（同编码覆盖旧注册）。
    pub fn register_job_handler(
        &mut self,
        job_code: impl Into<String>,
        handler: Arc<dyn JobHandler>,
    ) {
        self.job_handlers.insert(job_code.into(), handler);
    }

    /// 注册 Outbox 事件处理器（同类型覆盖旧注册）。
    pub fn register_outbox_handler(
        &mut self,
        event_type: impl Into<String>,
        handler: Arc<dyn OutboxHandler>,
    ) {
        self.outbox_handlers.insert(event_type.into(), handler);
    }

    /// 启动时崩溃恢复：回收心跳超时的在跑任务并重新入队。
    pub async fn recover_stale_jobs(&self) -> Result<Vec<BackgroundJobRecord>, AppError> {
        let now = current_timestamp_iso();
        self.jobs
            .recover_expired(&self.config.worker_id, self.config.lease_timeout_ms, &now)
            .await
    }

    /// 领取并处理一批后台任务；返回实际处理数量。
    pub async fn poll_jobs(&self) -> Result<usize, AppError> {
        let mut processed = 0;
        for _ in 0..self.config.job_poll_batch {
            let now = current_timestamp_iso();
            let Some(job) = self
                .jobs
                .claim_next(None, &self.config.worker_id, &now)
                .await?
            else {
                break;
            };
            self.process_job(job).await?;
            processed += 1;
        }
        Ok(processed)
    }

    /// 派发一批待发布 Outbox 事件；返回实际处理数量。
    pub async fn poll_outbox(&self) -> Result<usize, AppError> {
        let events = self
            .outbox
            .claim_pending(self.config.outbox_poll_batch)
            .await?;
        let now = current_timestamp_iso();
        let mut processed = 0;
        for event in events {
            let outcome = match self.outbox_handlers.get(&event.event_type) {
                Some(handler) => handler.handle(&event),
                None => Err(AppError::new(
                    ErrorCode::JOB_NOT_RETRYABLE,
                    "未注册的 Outbox 事件处理器",
                    None,
                    TraceId::generate(),
                )),
            };
            match outcome {
                Ok(()) => self.outbox.mark_published(&event.id, &now).await?,
                Err(err) => {
                    let retryable = err.metadata().map(|m| m.is_retryable()).unwrap_or(false);
                    self.outbox
                        .mark_failed(
                            &event.id,
                            &err.message,
                            retryable,
                            &now,
                            self.config.max_outbox_attempts,
                        )
                        .await?;
                }
            }
            processed += 1;
        }
        Ok(processed)
    }

    async fn process_job(&self, job: BackgroundJobRecord) -> Result<(), AppError> {
        let now = current_timestamp_iso();

        // 取消请求在步骤边界生效：已被领取的任务进入终态 `cancelled`。
        if job.cancel_requested_at.is_some() {
            self.jobs.mark_cancelled(&job.id, &now).await?;
            return Ok(());
        }

        let Some(handler) = self.job_handlers.get(&job.job_code) else {
            self.jobs
                .mark_failed(
                    &job.id,
                    ErrorCode::JOB_NOT_RETRYABLE.code,
                    "未注册的任务处理器",
                    false,
                    None,
                    &now,
                )
                .await?;
            return Ok(());
        };

        match handler.handle(&job) {
            Ok(outcome) => {
                self.jobs
                    .heartbeat(&job.id, &self.config.worker_id, &now)
                    .await?;
                self.jobs
                    .mark_succeeded(
                        &job.id,
                        outcome.result_json.as_deref(),
                        outcome.progress,
                        &now,
                    )
                    .await?;
            }
            Err(err) => {
                let retryable = err.metadata().map(|m| m.is_retryable()).unwrap_or(false);
                let retry_after = retryable.then(|| backoff_ms(job.attempt_count));
                self.jobs
                    .mark_failed(
                        &job.id,
                        err.code.as_str(),
                        &err.message,
                        retryable,
                        retry_after,
                        &now,
                    )
                    .await?;
            }
        }
        Ok(())
    }
}

/// 指数退避：1s、2s、4s……上限 30s（docs/10 §6.2）。
fn backoff_ms(attempt_count: i32) -> i64 {
    let attempt = attempt_count.max(1) as u32;
    let factor = 2i64.pow(attempt.saturating_sub(1));
    (1_000i64 * factor).min(30_000)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backoff_grows_exponentially_with_cap() {
        assert_eq!(backoff_ms(1), 1_000);
        assert_eq!(backoff_ms(2), 2_000);
        assert_eq!(backoff_ms(3), 4_000);
        assert_eq!(backoff_ms(4), 8_000);
        assert_eq!(backoff_ms(10), 30_000);
    }
}
