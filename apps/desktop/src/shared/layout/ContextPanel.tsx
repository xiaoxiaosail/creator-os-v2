import type { ReactNode } from "react";
import { PanelRight, X } from "lucide-react";
import { cn } from "../lib/cn";

interface ContextPanelProps {
  onClose: () => void;
  /** 追加到面板容器的类名；缺省使用固定 320px 令牌宽度（分栏场景由 ResizableSplit 控制宽度）。 */
  className?: string;
  /** 内容；缺省展示骨架占位说明。 */
  children?: ReactNode;
  /**
   * 浮层模式（docs/19 §9.2：1280–1365px 窄宽度下面板展开为右侧浮层）。
   * 浮层脱离主栏文档流，叠加在内容之上并带阴影，不挤占主栏宽度。
   */
  overlay?: boolean;
}

/**
 * 右侧上下文面板（docs/03 §2.1、docs/18 §2.1、docs/19 §3.2）：默认宽度 320px，
 * 可随时关闭；关联对象、操作记录、AI 建议等内容由各业务框架 / 阶段页面接入。
 */
export function ContextPanel({ onClose, className, children, overlay = false }: ContextPanelProps) {
  return (
    <aside
      aria-label="上下文面板"
      className={cn(
        "flex h-full flex-col border-border bg-surface",
        overlay
          ? "absolute right-0 top-0 z-30 w-panel border-l shadow-overlay"
          : "w-panel border-l",
        className,
      )}
    >
      <div className="flex h-[var(--layout-topbar-height)] items-center gap-2 border-b border-border px-4">
        <PanelRight className="h-4 w-4 text-muted-foreground" aria-hidden="true" />
        <span className="text-sm font-semibold text-foreground">上下文面板</span>
        <button
          type="button"
          onClick={onClose}
          aria-label="关闭上下文面板"
          className="ml-auto flex h-8 w-8 items-center justify-center rounded-md text-secondary hover:bg-surface-2"
        >
          <X className="h-4 w-4" aria-hidden="true" />
        </button>
      </div>
      <div className="flex flex-1 items-center justify-center p-6">
        {children ?? (
          <p className="text-center text-sm text-muted-foreground">
            关联对象、版本历史、AI 任务、操作记录与建议将在此面板展示；当前为骨架占位，不展示示例数据。
          </p>
        )}
      </div>
    </aside>
  );
}
