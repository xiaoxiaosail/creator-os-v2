/** 快捷键注册表出口（M0-F-05）。 */

export { SHORTCUT_COMBOS, RESERVED_P1_COMBOS } from "./defaults";
export { useShortcutRegistry, type ShortcutAction, type ShortcutScope } from "./registry";
export {
  comboMatches,
  describeCombo,
  isEditableTarget,
  isInsideOverlay,
  readKeyEvent,
  type KeyCombo,
  type KeyEventState,
} from "./keys";
