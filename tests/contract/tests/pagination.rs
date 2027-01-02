//! 分页 DTO 契约（docs/17 §4.1）。
//!
//! 校验 `PageRequest` 默认值与边界（page 从 1 起、page_size 默认 20、上限 100），
//! 以及 `PageResult<T>` 响应信封字段 `items / total / page / page_size`。

use shared::error::ErrorCode;
use shared::pagination::{PageRequest, PageResult, DEFAULT_PAGE_SIZE, MAX_PAGE_SIZE};
use shared::trace::TraceId;

#[test]
fn page_request_applies_defaults() {
    let trace = TraceId::generate();
    let req = PageRequest {
        page: None,
        page_size: None,
        sort_by: None,
        sort_order: None,
    };

    let validated = req.validated(&trace).expect("default page valid");
    assert_eq!(validated.page, 1);
    assert_eq!(validated.page_size, DEFAULT_PAGE_SIZE);
}

#[test]
fn page_size_capped_at_max() {
    let trace = TraceId::generate();
    let req = PageRequest {
        page: Some(1),
        page_size: Some(MAX_PAGE_SIZE),
        sort_by: None,
        sort_order: None,
    };
    let validated = req.validated(&trace).expect("max page_size valid");
    assert_eq!(validated.page_size, MAX_PAGE_SIZE);
}

#[test]
fn invalid_page_rejected_validation_failed() {
    let trace = TraceId::generate();
    let req = PageRequest {
        page: Some(0),
        page_size: None,
        sort_by: None,
        sort_order: None,
    };
    let err = req.validated(&trace).expect_err("page 0 rejected");
    assert_eq!(err.code, ErrorCode::VALIDATION_FAILED.code);
}

#[test]
fn page_size_out_of_range_rejected() {
    let trace = TraceId::generate();
    let req = PageRequest {
        page: Some(1),
        page_size: Some(MAX_PAGE_SIZE + 1),
        sort_by: None,
        sort_order: None,
    };
    let err = req
        .validated(&trace)
        .expect_err("page_size over cap rejected");
    assert_eq!(err.code, ErrorCode::VALIDATION_FAILED.code);
}

#[test]
fn page_result_serializes_contract_fields() {
    let result: PageResult<u32> = PageResult {
        items: vec![1, 2, 3],
        total: 3,
        page: 1,
        page_size: 20,
    };

    let value = serde_json::to_value(&result).expect("serialize PageResult");
    let obj = value.as_object().expect("page result is object");
    assert!(obj.contains_key("items"));
    assert_eq!(obj["total"], 3);
    assert_eq!(obj["page"], 1);
    assert_eq!(obj["page_size"], 20);
}
