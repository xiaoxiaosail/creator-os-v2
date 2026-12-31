//! Generic pagination DTOs (docs/17 §4.1, §3.4).
//!
//! Null/empty convention: optional request fields are omitted when absent; the frontend
//! converts `null`/`undefined` to missing and never submits empty strings in place of null.

use serde::{Deserialize, Serialize};
use specta::Type;

use crate::error::{AppError, ErrorCode};
use crate::trace::TraceId;

/// Default page size when the caller omits `page_size` (docs/17 §3.4).
pub const DEFAULT_PAGE_SIZE: u32 = 20;
/// Maximum allowed `page_size`.
pub const MAX_PAGE_SIZE: u32 = 100;

/// Sort direction for list queries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum SortOrder {
    Asc,
    Desc,
}

/// Pagination request as received from the frontend; all fields optional.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct PageRequest {
    /// 1-based page number; defaults to 1.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page: Option<u32>,
    /// Page size; defaults to 20, capped at 100.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page_size: Option<u32>,
    /// Whitelisted sort field name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sort_by: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sort_order: Option<SortOrder>,
}

/// Validated pagination parameters after applying defaults and bounds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedPage {
    pub page: u32,
    pub page_size: u32,
    pub sort_by: Option<String>,
    pub sort_order: Option<SortOrder>,
}

impl PageRequest {
    /// Applies defaults and validates bounds; invalid values return `VALIDATION_FAILED`.
    pub fn validated(&self, trace_id: &TraceId) -> Result<ValidatedPage, AppError> {
        let page = self.page.unwrap_or(1);
        if page < 1 {
            return Err(AppError::new(
                ErrorCode::VALIDATION_FAILED,
                "page 必须 ≥ 1",
                Some(serde_json::json!({ "field": "page", "page": page })),
                trace_id.clone(),
            ));
        }
        let page_size = self.page_size.unwrap_or(DEFAULT_PAGE_SIZE);
        if !(1..=MAX_PAGE_SIZE).contains(&page_size) {
            return Err(AppError::new(
                ErrorCode::VALIDATION_FAILED,
                format!("page_size 必须在 1–{MAX_PAGE_SIZE} 之间"),
                Some(serde_json::json!({ "field": "page_size", "page_size": page_size })),
                trace_id.clone(),
            ));
        }
        Ok(ValidatedPage {
            page,
            page_size,
            sort_by: self.sort_by.clone(),
            sort_order: self.sort_order,
        })
    }
}

/// Pagination response envelope.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct PageResult<T>
where
    T: Serialize,
{
    pub items: Vec<T>,
    pub total: u32,
    pub page: u32,
    pub page_size: u32,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn trace() -> TraceId {
        TraceId::generate()
    }

    #[test]
    fn defaults_are_applied_when_fields_absent() {
        let req = PageRequest {
            page: None,
            page_size: None,
            sort_by: None,
            sort_order: None,
        };
        let page = req.validated(&trace()).expect("valid");
        assert_eq!(page.page, 1);
        assert_eq!(page.page_size, DEFAULT_PAGE_SIZE);
        assert!(page.sort_by.is_none());
    }

    #[test]
    fn explicit_values_are_preserved() {
        let req = PageRequest {
            page: Some(3),
            page_size: Some(50),
            sort_by: Some("created_at".to_string()),
            sort_order: Some(SortOrder::Desc),
        };
        let page = req.validated(&trace()).expect("valid");
        assert_eq!(page.page, 3);
        assert_eq!(page.page_size, 50);
        assert_eq!(page.sort_by.as_deref(), Some("created_at"));
        assert_eq!(page.sort_order, Some(SortOrder::Desc));
    }

    #[test]
    fn rejects_page_below_one() {
        let req = PageRequest {
            page: Some(0),
            page_size: None,
            sort_by: None,
            sort_order: None,
        };
        let err = req.validated(&trace()).expect_err("must reject");
        assert_eq!(err.code, "VALIDATION_FAILED");
    }

    #[test]
    fn rejects_page_size_out_of_range() {
        for bad in [0, MAX_PAGE_SIZE + 1] {
            let req = PageRequest {
                page: Some(1),
                page_size: Some(bad),
                sort_by: None,
                sort_order: None,
            };
            let err = req.validated(&trace()).expect_err("must reject");
            assert_eq!(err.code, "VALIDATION_FAILED");
        }
    }

    #[test]
    fn omits_optional_fields_when_serialized() {
        let req = PageRequest {
            page: Some(1),
            page_size: None,
            sort_by: None,
            sort_order: None,
        };
        let value = serde_json::to_value(&req).expect("serialize");
        assert!(value.get("page_size").is_none());
        assert!(value.get("sort_by").is_none());
        assert!(value.get("sort_order").is_none());
    }
}
