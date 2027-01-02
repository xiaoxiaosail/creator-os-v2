//! §12.1 第 5 项补充：导入任务只有经过 `verifying` 校验阶段才能进入 `completed`；
//! 哈希 / 校验失败不得被标记完成（docs/05 §9.1 状态链路；docs/17 §5.3）。

use domain::asset_import::ImportStatus;
use shared::error::ErrorCode;
use shared::trace::TraceId;

#[test]
fn completed_is_reached_only_through_verifying() {
    let trace = TraceId::generate();
    // 合法链路：pending → copying → verifying → completed。
    assert!(ImportStatus::Pending
        .transition(ImportStatus::Copying, &trace)
        .is_ok());
    assert!(ImportStatus::Copying
        .transition(ImportStatus::Verifying, &trace)
        .is_ok());
    assert!(ImportStatus::Verifying
        .transition(ImportStatus::Completed, &trace)
        .is_ok());

    // 跳段进入 completed 一律拒绝。
    for from in [
        ImportStatus::Pending,
        ImportStatus::Copying,
        ImportStatus::Failed,
        ImportStatus::Cancelled,
    ] {
        let err = from
            .transition(ImportStatus::Completed, &trace)
            .expect_err("非法跳段");
        assert_eq!(err.code, ErrorCode::WORKFLOW_STATE_INVALID.code);
    }
}

#[test]
fn completed_is_terminal_and_failed_can_retry_to_pending() {
    let trace = TraceId::generate();
    assert!(ImportStatus::Completed.is_terminal());
    assert!(ImportStatus::Cancelled.is_terminal());
    for next in ImportStatus::ALL {
        let _ = ImportStatus::Completed.transition(*next, &trace);
        assert!(!ImportStatus::Completed.can_transition(*next));
    }
    assert!(ImportStatus::Failed
        .transition(ImportStatus::Pending, &trace)
        .is_ok());
}
