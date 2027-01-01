/**
 * 快捷键键位解析与输入避让（docs/05 §11.2–§11.4、docs/03 第十二章）。
 *
 * - 组合键统一归一化为 `{ key, ctrl, shift, alt, meta }`，按键小写比较；
 * - 输入框 / 输入法组合状态避让：IME 组词期间不触发；单键 / 列表域快捷键不进输入框；
 * - 带 Ctrl/Meta 的全局快捷键在输入框内仍可触发（docs/05 §11.3）。
 */

import type { KeyboardEvent as ReactKeyboardEvent } from "react";

export interface KeyCombo {
  /** 按键（小写，如 "k"、"enter"、"f2"、" "）。 */
  key: string;
  ctrl?: boolean;
  shift?: boolean;
  alt?: boolean;
  meta?: boolean;
}

export interface KeyEventState {
  key: string;
  ctrlKey: boolean;
  shiftKey: boolean;
  altKey: boolean;
  metaKey: boolean;
  isComposing: boolean;
}

/** 从原生 / React 键盘事件读取归一化状态。 */
export function readKeyEvent(event: KeyboardEvent | ReactKeyboardEvent): KeyEventState {
  const native = "nativeEvent" in event ? event.nativeEvent : event;
  return {
    key: event.key.toLowerCase(),
    ctrlKey: event.ctrlKey,
    shiftKey: event.shiftKey,
    altKey: event.altKey,
    metaKey: event.metaKey,
    isComposing: native.isComposing === true,
  };
}

/** 组合键匹配：修饰键必须全等（含未按下侧），避免 Ctrl+K 误匹配 Ctrl+Shift+K。 */
export function comboMatches(state: KeyEventState, combo: KeyCombo): boolean {
  return (
    state.key === combo.key &&
    state.ctrlKey === Boolean(combo.ctrl) &&
    state.shiftKey === Boolean(combo.shift) &&
    state.altKey === Boolean(combo.alt) &&
    state.metaKey === Boolean(combo.meta)
  );
}

/** 判断目标是否为可输入元素（输入框 / 文本域 / 下拉 / 内容可编辑）。 */
export function isEditableTarget(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) return false;
  if (target.isContentEditable) return true;
  return target.tagName === "INPUT" || target.tagName === "TEXTAREA" || target.tagName === "SELECT";
}

/** 判断目标是否位于浮层内（对话框 / 菜单 / 列表框）。 */
export function isInsideOverlay(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) return false;
  return target.closest('[role="dialog"], [role="menu"], [role="listbox"], [data-overlay]') !== null;
}

/** 组合键可读描述（用于按钮 hint / 待办）。 */
export function describeCombo(combo: KeyCombo): string {
  const parts: string[] = [];
  if (combo.ctrl) parts.push("Ctrl");
  if (combo.meta) parts.push("Meta");
  if (combo.alt) parts.push("Alt");
  if (combo.shift) parts.push("Shift");
  parts.push(combo.key === " " ? "Space" : combo.key.toUpperCase());
  return parts.join("+");
}
