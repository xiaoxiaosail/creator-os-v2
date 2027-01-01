/** 统一 IPC 客户端与错误目录出口（M0-N-03）。 */

export { invokeCommand, type Ok, type Err, type IpcResult, type InvokeOptions } from "./ipc-client";
export {
  ERROR_CATALOG,
  RETRYABLE_ERROR_CODES,
  describeError,
  isRetryableCode,
  isRetryableError,
  metaOf,
  normalizeAppError,
  type ErrorLayer,
} from "./errors";
