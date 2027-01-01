/**
 * 前端事件信封类型（M0-N-04、docs/17 §6.1、§7）。
 *
 * 形状与 Rust `crates/shared/src/event.rs` `EventEnvelope` 一一对应；
 * 事件只承载已发生事实的最小必要字段，不携带凭据 / 密钥等敏感数据。
 */

export interface CreatorEvent<T = unknown> {
  /** 事件唯一 ID（UUID v4），前端按此去重。 */
  event_id: string;
  /** 三段式事件类型：`module.entity.action`（如 `project.created`）。 */
  event_type: string;
  /** 载荷 schema 版本（docs/06 §4.4）。 */
  event_version: number;
  /** 发生时间（UTC RFC 3339 毫秒）。 */
  occurred_at: string;
  /** 聚合根类型。 */
  aggregate_type: string;
  /** 聚合根 ID。 */
  aggregate_id: string;
  /** 事件载荷；可选，缺省省略。 */
  payload?: T;
  /** 长耗时任务标识之一（可选，缺省省略）。 */
  job_id?: string;
  task_id?: string;
  run_id?: string;
}

/** 校验一个未知值是否符合事件信封（缺字段 / 类型不符则丢弃，不抛错）。 */
export function isCreatorEvent(value: unknown): value is CreatorEvent {
  if (value === null || typeof value !== "object" || Array.isArray(value)) return false;
  const e = value as Record<string, unknown>;
  return (
    typeof e.event_id === "string" &&
    typeof e.event_type === "string" &&
    typeof e.event_version === "number" &&
    typeof e.occurred_at === "string" &&
    typeof e.aggregate_type === "string" &&
    typeof e.aggregate_id === "string"
  );
}
