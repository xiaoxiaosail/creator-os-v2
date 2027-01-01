/**
 * P0 快捷键组合表（docs/05 §11.2、docs/03 第十二章）。
 *
 * M0-F-05 口径：仅注册 P0 全集；`Ctrl+Shift+N`（新建灵感）属 P1，本卡不注册。
 * 列表域组合（F2 / Space / Delete / 方向键 / X / Shift+方向键 / Alt+方向键）
 * 由对应列表页在挂载时按本注册表扩展注册；本卡提供组合定义与避让规则。
 */

import type { KeyCombo } from "./keys";

export const SHORTCUT_COMBOS = {
  /** 命令面板（全局，Ctrl+K 接通）。 */
  commandPalette: { key: "k", ctrl: true } satisfies KeyCombo,
  /** 新建内容项目（全局，Ctrl+N）。 */
  newProject: { key: "n", ctrl: true } satisfies KeyCombo,
  /** 手动保存（全局，Ctrl+S）。 */
  save: { key: "s", ctrl: true } satisfies KeyCombo,
  /** 撤销（编辑器域，Ctrl+Z）。 */
  undo: { key: "z", ctrl: true } satisfies KeyCombo,
  /** 重做（编辑器域，Ctrl+Shift+Z）。 */
  redo: { key: "z", ctrl: true, shift: true } satisfies KeyCombo,
  /** 提交当前任务 / 表单（全局，Ctrl+Enter）。 */
  submit: { key: "enter", ctrl: true } satisfies KeyCombo,
  /** 打开选中对象 / 执行主操作（当前上下文，由列表 / 表单页接入）。 */
  primaryAction: { key: "enter" } satisfies KeyCombo,
  /** 取消 / 关闭最上层（docs/05 §3.5）；最上层浮层由组件层优先关闭，注册表保留组合定义供页面接入。 */
  dismiss: { key: "escape" } satisfies KeyCombo,
  // —— 列表域（docs/05 §11.2，由列表页接入） ——
  rename: { key: "f2" } satisfies KeyCombo,
  quickPreview: { key: " " } satisfies KeyCombo,
  remove: { key: "delete" } satisfies KeyCombo,
  moveUp: { key: "arrowup" } satisfies KeyCombo,
  moveDown: { key: "arrowdown" } satisfies KeyCombo,
  moveLeft: { key: "arrowleft" } satisfies KeyCombo,
  moveRight: { key: "arrowright" } satisfies KeyCombo,
  move: { key: "x" } satisfies KeyCombo,
  moveUpMulti: { key: "arrowup", shift: true } satisfies KeyCombo,
  moveDownMulti: { key: "arrowdown", shift: true } satisfies KeyCombo,
  moveUpAlt: { key: "arrowup", alt: true } satisfies KeyCombo,
  moveDownAlt: { key: "arrowdown", alt: true } satisfies KeyCombo,
} as const;

/**
 * P1 预留：Ctrl+Shift+N 新建灵感。明确不在 M0 注册，避免与全局注册表冲突。
 */
export const RESERVED_P1_COMBOS = {
  newInspiration: { key: "n", ctrl: true, shift: true } satisfies KeyCombo,
} as const;
