import { useEffect, useState } from "react";

/**
 * 响应式媒体查询 Hook（docs/19 §9.2 响应式断点）。
 *
 * - 浏览器环境按 `window.matchMedia` 订阅断点变化；
 * - jsdom / 无 `matchMedia` 环境（单测、SSR 预检）返回 `false`，按宽屏桌面基线处理，
 *   避免单测因缺少浏览器 API 报错。
 *
 * 断点常量统一在此导出，布局组件不得散落硬编码宽度。
 */
export function useMediaQuery(query: string): boolean {
  const [matches, setMatches] = useState<boolean>(() => {
    if (typeof window === "undefined" || typeof window.matchMedia !== "function") return false;
    return window.matchMedia(query).matches;
  });

  useEffect(() => {
    if (typeof window === "undefined" || typeof window.matchMedia !== "function") return;
    const mql = window.matchMedia(query);
    const onChange = () => setMatches(mql.matches);
    onChange();
    mql.addEventListener("change", onChange);
    return () => mql.removeEventListener("change", onChange);
  }, [query]);

  return matches;
}

/** 宽度 1280–1365px：右侧上下文面板默认收起，展开时以浮层呈现（docs/19 §9.2）。 */
export const BREAKPOINT_NARROW = "(min-width: 1280px) and (max-width: 1365px)";

/** 宽度 <1280px：左侧导航自动折叠为图标模式（docs/19 §9.2）。 */
export const BREAKPOINT_BELOW_SIDEBAR = "(max-width: 1279px)";
