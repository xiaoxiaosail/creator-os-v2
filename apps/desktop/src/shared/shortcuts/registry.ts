/**
 * 快捷键注册表（docs/05 §11.2–§11.4、docs/03 第十二章、M0-F-05）。
 *
 * 作用域：
 * - `global`：全局命令；输入框聚焦时仅带 Ctrl/Meta 的组合可触发，避免打断输入；
 * - `editor`：编辑器域（撤销 / 重做）；输入框内交还原生 undo/redo，不拦截；
 * - `list`：列表域（重命名 / 预览 / 删除 / 移动）；输入框与浮层内不触发。
 *
 * 匹配顺序：按注册顺序首个命中者优先，触发后 `preventDefault` 并执行，不再下传；
 * 浮层（对话框 / 菜单 / 命令面板）自带 Esc 与方向键处理，不冒泡到本注册表。
 */

import { useEffect, useRef } from "react";
import { comboMatches, isEditableTarget, isInsideOverlay, readKeyEvent, type KeyCombo } from "./keys";

export type ShortcutScope = "global" | "editor" | "list";

export interface ShortcutAction {
  id: string;
  combo: KeyCombo;
  scope: ShortcutScope;
  handler: () => void;
  /** 关闭后该组合键不拦截、不下传行为；默认启用。 */
  enabled?: boolean;
  label?: string;
}

/** 注册一组全局快捷键；actions 存 ref，渲染变更不重复挂载监听。 */
export function useShortcutRegistry(actions: readonly ShortcutAction[]): void {
  const actionsRef = useRef(actions);

  useEffect(() => {
    actionsRef.current = actions;
  });

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      const state = readKeyEvent(event);
      if (state.isComposing) return;

      const editable = isEditableTarget(event.target);
      const overlay = isInsideOverlay(event.target);

      for (const action of actionsRef.current) {
        if (action.enabled === false) continue;
        if (!comboMatches(state, action.combo)) continue;

        if (action.scope === "list") {
          if (editable || overlay) continue;
        } else if (action.scope === "editor") {
          if (editable) continue;
        } else if (editable && !state.ctrlKey && !state.metaKey) {
          continue;
        }

        event.preventDefault();
        action.handler();
        return;
      }
    };

    document.addEventListener("keydown", onKeyDown);
    return () => document.removeEventListener("keydown", onKeyDown);
  }, []);
}
