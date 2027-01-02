//! 产出物写回端口（docs/05 §8.8 写回冲突；docs/12 §5.1 验收后写回；docs/09 §1.3）。
//!
//! W3 编排层只负责审核结论落库、写回前版本/内容哈希冲突校验与端口调用；
//! 不解析内容域业务规则。新版本生成由 W2 内容域应用服务适配器实现，
//! 历史版本不可覆盖（docs/04 V1.2.5 版本不可变）。

use serde::Serialize;
use shared::error::AppError;

/// 写回目标对象定位。
///
/// `baseline_revision` 为任务创建时固定的目标对象版本号；写回前若当前版本
/// 已变化，必须显式返回冲突，不得静默覆盖（docs/05 §8.8）。
#[derive(Debug, Clone)]
pub struct WritebackTarget {
    pub object_type: String,
    pub object_id: String,
    pub baseline_revision: Option<i64>,
}

/// 待写回的产出物载荷。
#[derive(Debug, Clone)]
pub struct WritebackPayload {
    /// 产出物引用（大型内容不内联，引用可解析到对应业务版本 / 受控文件）。
    pub artifact_reference: String,
    /// 部分接受时纳入写回的条目范围；全量接受为空。
    pub accepted_items: Vec<String>,
    /// 产出物内容哈希（写回前完整性校验用）。
    pub content_hash: String,
}

/// 写回结果（生成的不可变新版本定位）。
#[derive(Debug, Clone, Serialize)]
pub struct WritebackOutcome {
    pub target_object_type: String,
    pub target_object_id: String,
    pub new_version_id: String,
    pub new_version_number: i64,
}

/// 产出物写回端口：由 W2 内容域应用服务适配器实现。
#[allow(async_fn_in_trait)]
pub trait ArtifactWritebackPort: Send + Sync {
    /// 读取目标对象当前乐观锁版本号；不存在返回 `Ok(None)`。
    async fn read_current_revision(
        &self,
        object_type: &str,
        object_id: &str,
    ) -> Result<Option<i64>, AppError>;

    /// 经 W2 公开服务为目标对象生成一个不可变新版本（不覆盖历史版本）。
    async fn create_version(
        &self,
        target: &WritebackTarget,
        payload: &WritebackPayload,
    ) -> Result<WritebackOutcome, AppError>;
}
