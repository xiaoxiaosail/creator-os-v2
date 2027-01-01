import { useEffect, useRef } from "react";

const FOCUSABLE_SELECTOR = [
  "a[href]",
  "button:not([disabled])",
  "input:not([disabled])",
  "select:not([disabled])",
  "textarea:not([disabled])",
  "[tabindex]:not([tabindex='-1'])",
  "[role='menuitem']",
  "[role='option']",
].join(",");

interface FocusTrapOptions {
  /** 浮层是否打开；打开时接管焦点，关闭后把焦点还给触发元素。 */
  active: boolean;
  /** Esc 回调（按 docs/05 §3.5：Esc 只关闭最上层浮层）。 */
  onEscape?: () => void;
  /** 打开时是否自动聚焦容器内第一个可聚焦元素，默认 true。 */
  initialFocus?: boolean;
}

function getFocusables(container: HTMLElement): HTMLElement[] {
  return Array.from(container.querySelectorAll<HTMLElement>(FOCUSABLE_SELECTOR)).filter(
    (el) => el.offsetParent !== null || el === document.activeElement,
  );
}

/**
 * 浮层焦点管理（docs/20 §6、docs/05 §11.5）：打开时焦点进入浮层，
 * Tab / Shift+Tab 在浮层内循环，Esc 关闭，关闭后焦点回收至触发元素。
 */
export function useFocusTrap<T extends HTMLElement>(options: FocusTrapOptions) {
  const { active, onEscape, initialFocus = true } = options;
  const ref = useRef<T | null>(null);
  const previousFocusRef = useRef<HTMLElement | null>(null);

  useEffect(() => {
    if (!active) return;
    const container = ref.current;
    if (!container) return;

    previousFocusRef.current = document.activeElement as HTMLElement | null;

    if (initialFocus) {
      const first = getFocusables(container)[0];
      (first ?? container).focus();
    }

    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.stopPropagation();
        onEscape?.();
        return;
      }
      if (event.key !== "Tab") return;
      const items = getFocusables(container);
      if (items.length === 0) {
        event.preventDefault();
        return;
      }
      const first = items[0];
      const last = items[items.length - 1];
      if (event.shiftKey && document.activeElement === first) {
        event.preventDefault();
        last.focus();
      } else if (!event.shiftKey && document.activeElement === last) {
        event.preventDefault();
        first.focus();
      }
    };

    container.addEventListener("keydown", handleKeyDown);
    return () => {
      container.removeEventListener("keydown", handleKeyDown);
      previousFocusRef.current?.focus?.();
    };
  }, [active, onEscape, initialFocus]);

  return ref;
}

/** 浮层打开时锁定背景滚动，关闭后恢复（docs/05 §10.3：加载不遮挡导航）。 */
export function useScrollLock(active: boolean) {
  useEffect(() => {
    if (!active) return;
    const previous = document.body.style.overflow;
    document.body.style.overflow = "hidden";
    return () => {
      document.body.style.overflow = previous;
    };
  }, [active]);
}
