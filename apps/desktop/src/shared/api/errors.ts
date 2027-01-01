/**
 * 前端错误目录与 AppError 归一化（docs/17 §3.2–§3.4、docs/06 §13.1、M0-N-03）。
 *
 * 错误码全集与可重试标记与 Rust 侧 `crates/shared/src/error.rs` `ErrorCode::ALL`
 * 保持一一对应；前端只做归类与安全文案映射，不在前端展示 SQL、路径、堆栈或凭据。
 */

import type { AppError } from "../../ipc/bindings";

/** 错误码分层（对齐 Rust ErrorCode::layer）。 */
export type ErrorLayer = "domain" | "application" | "adapter";

interface ErrorMeta {
  layer: ErrorLayer;
  retryable: boolean;
  /** 信封缺省 message 时的前端兜底安全文案（UPPER_SNAKE 码对应的中文简述）。 */
  fallbackMessage: string;
}

/** 可重试错误码（对齐 Rust `retryable = Yes`）：DB_BUSY / PROVIDER_TIMEOUT / PROVIDER_RATE_LIMITED。 */
export const RETRYABLE_ERROR_CODES: ReadonlySet<string> = new Set([
  "DB_BUSY",
  "PROVIDER_TIMEOUT",
  "PROVIDER_RATE_LIMITED",
]);

/** 错误码目录（35 个，与 ErrorCode::ALL 不重不漏）。 */
export const ERROR_CATALOG: Readonly<Record<string, ErrorMeta>> = {
  // DomainError
  PROJECT_NOT_FOUND: { layer: "domain", retryable: false, fallbackMessage: "项目不存在或已归档" },
  VERSION_CONFLICT: { layer: "domain", retryable: false, fallbackMessage: "版本已被修改，请刷新后重试" },
  INVALID_STATE: { layer: "domain", retryable: false, fallbackMessage: "当前状态不允许该操作" },
  APPROVAL_REQUIRED: { layer: "domain", retryable: false, fallbackMessage: "该操作需要审批" },
  APPROVAL_EXPIRED: { layer: "domain", retryable: false, fallbackMessage: "审批已过期，请重新提交" },
  WORKFLOW_STATE_INVALID: { layer: "domain", retryable: false, fallbackMessage: "工作流状态不合法" },
  // AppError
  VALIDATION_FAILED: { layer: "application", retryable: false, fallbackMessage: "输入校验未通过" },
  PERMISSION_DENIED: { layer: "application", retryable: false, fallbackMessage: "无权限执行该操作" },
  NOT_FOUND: { layer: "application", retryable: false, fallbackMessage: "请求的对象不存在" },
  CONFLICT: { layer: "application", retryable: false, fallbackMessage: "存在冲突，请刷新后重试" },
  STORAGE_OFFLINE: { layer: "application", retryable: false, fallbackMessage: "存储未连接" },
  AI_PROVIDER_ERROR: { layer: "application", retryable: false, fallbackMessage: "AI 服务商返回错误" },
  PRECONDITION_FAILED: { layer: "application", retryable: false, fallbackMessage: "前置条件不满足" },
  INTERNAL_ERROR: { layer: "application", retryable: false, fallbackMessage: "内部错误，请稍后重试" },
  UNAUTHORIZED: { layer: "application", retryable: false, fallbackMessage: "未授权访问" },
  TOOL_DISABLED: { layer: "application", retryable: false, fallbackMessage: "工具已停用" },
  ROUTE_NOT_CONFIGURED: { layer: "application", retryable: false, fallbackMessage: "路由未配置" },
  MODEL_CAPABILITY_MISMATCH: { layer: "application", retryable: false, fallbackMessage: "模型能力不匹配" },
  DATA_INSUFFICIENT: { layer: "application", retryable: false, fallbackMessage: "数据不足，无法完成该操作" },
  PATH_NOT_ALLOWED: { layer: "application", retryable: false, fallbackMessage: "路径不允许访问" },
  PAYLOAD_TOO_LARGE: { layer: "application", retryable: false, fallbackMessage: "载荷过大" },
  TASK_CANCELLED: { layer: "application", retryable: false, fallbackMessage: "任务已取消" },
  JOB_NOT_RETRYABLE: { layer: "application", retryable: false, fallbackMessage: "该任务不可重试" },
  SETTING_INVALID: { layer: "application", retryable: false, fallbackMessage: "设置项不合法" },
  // AdapterError
  DB_BUSY: { layer: "adapter", retryable: true, fallbackMessage: "数据库繁忙，请稍后重试" },
  DB_CORRUPT: { layer: "adapter", retryable: false, fallbackMessage: "数据库损坏，请联系管理员" },
  PROVIDER_TIMEOUT: { layer: "adapter", retryable: true, fallbackMessage: "服务商超时，请稍后重试" },
  PROVIDER_RATE_LIMITED: { layer: "adapter", retryable: true, fallbackMessage: "请求过于频繁，请稍后重试" },
  CREDENTIAL_NOT_CONFIGURED: { layer: "adapter", retryable: false, fallbackMessage: "凭据未配置" },
  OPTIMISTIC_LOCK_FAILED: { layer: "adapter", retryable: false, fallbackMessage: "数据已被他人修改，请刷新后重试" },
  FILE_NOT_FOUND: { layer: "adapter", retryable: false, fallbackMessage: "文件不存在" },
  HASH_MISMATCH: { layer: "adapter", retryable: false, fallbackMessage: "文件校验不一致" },
  BACKUP_FAILED: { layer: "adapter", retryable: false, fallbackMessage: "备份失败" },
  RESTORE_FAILED: { layer: "adapter", retryable: false, fallbackMessage: "恢复失败" },
  MIGRATION_FAILED: { layer: "adapter", retryable: false, fallbackMessage: "数据迁移失败" },
};

/** 判断错误码是否可重试（对齐 Rust `retryable` 元数据）。 */
export function isRetryableCode(code: string): boolean {
  return RETRYABLE_ERROR_CODES.has(code);
}

/** 判断错误信封是否可重试。 */
export function isRetryableError(error: AppError): boolean {
  return isRetryableCode(error.code);
}

/** 取错误码目录元数据；未登记码按内部错误处理。 */
export function metaOf(code: string): ErrorMeta {
  return ERROR_CATALOG[code] ?? { layer: "application", retryable: false, fallbackMessage: "操作失败，请稍后重试" };
}

/** 兜底安全文案：优先信封 message，其次目录兜底文案，最后通用文案。 */
export function describeError(error: Pick<AppError, "code" | "message">): string {
  if (error.message && error.message.trim().length > 0) return error.message;
  return metaOf(error.code).fallbackMessage;
}

function looksLikeEnvelope(value: unknown): value is Record<string, unknown> {
  return (
    value !== null &&
    typeof value === "object" &&
    !Array.isArray(value) &&
    typeof (value as Record<string, unknown>).code === "string"
  );
}

/**
 * 把 IPC 调用抛出的任意值归一化为 AppError 信封（docs/17 §3.2）。
 *
 * - 已是信封：补齐字段，未知 code 归为 INTERNAL_ERROR；
 * - 非信封（Tauri 内部错误、普通 Error、字符串等）：只返回安全的内部错误信封，
 *   不透传原始消息、堆栈或路径（docs/17 §3.4、docs/06 §13.1）。
 */
export function normalizeAppError(error: unknown): AppError {
  if (looksLikeEnvelope(error)) {
    const code = typeof error.code === "string" && error.code.length > 0 ? error.code : "INTERNAL_ERROR";
    const message = typeof error.message === "string" && error.message.length > 0
      ? error.message
      : metaOf(code).fallbackMessage;
    const traceId = typeof error.trace_id === "string" && error.trace_id.length > 0 ? error.trace_id : "";
    return {
      code,
      message,
      trace_id: traceId,
      ...(error.details === undefined ? {} : { details: error.details }),
    };
  }
  return {
    code: "INTERNAL_ERROR",
    message: metaOf("INTERNAL_ERROR").fallbackMessage,
    trace_id: "",
  };
}
