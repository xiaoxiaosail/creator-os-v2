/**
 * Query key 约定（M0-F-07、docs/06 §4.4、docs/20 §6）。
 *
 * 约定：`[模块, 资源, 动作?, 参数序列化?]`；参数对象按键名排序后稳定序列化，
 * 同一组参数无论传入顺序如何都生成相同 key。key 中只放可序列化的标识与筛选条件，
 * 不放敏感数据 / 凭据 / 整段载荷。
 */

import type { QueryKey } from "@tanstack/react-query";

/** 参数稳定序列化：剔除 undefined，按键名排序，输出紧凑 JSON。 */
export function stableParams(params?: Record<string, unknown>): string {
  if (!params) return "";
  const entries = Object.entries(params).filter(([, value]) => value !== undefined);
  if (entries.length === 0) return "";
  entries.sort(([a], [b]) => a.localeCompare(b));
  return JSON.stringify(Object.fromEntries(entries));
}

/** 构造列表 / 查询类 key。 */
export function queryListKey(
  module: string,
  resource: string,
  params?: Record<string, unknown>,
): QueryKey {
  const base: unknown[] = [module, resource];
  if (params && Object.keys(params).length > 0) base.push(stableParams(params));
  return base;
}

/** 构造单实体 key：`[模块, 资源, "detail", id]`。 */
export function queryDetailKey(module: string, resource: string, id: string): QueryKey {
  return [module, resource, "detail", id];
}

/** 构造单实体子资源 key：`[模块, 资源, "detail", id, 子资源]`。 */
export function querySubResourceKey(
  module: string,
  resource: string,
  id: string,
  subresource: string,
): QueryKey {
  return [module, resource, "detail", id, subresource];
}
