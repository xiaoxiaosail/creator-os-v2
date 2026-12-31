import { PanelRight, X } from "lucide-react";

interface ContextPanelProps {
  onClose: () => void;
}

/**
 * 右侧上下文面板（docs/03 §2.1、docs/18 §2.1）：宽度 300–360px（取 320px），
 * 可随时关闭；关联对象、操作记录、AI 建议等内容由后续项目框架任务接入。
 */
export function ContextPanel({ onClose }: ContextPanelProps) {
  return (
    <aside className="flex w-panel flex-col border-l border-border bg-surface" aria-label="上下文面板">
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
        <p className="text-center text-sm text-muted-foreground">
          关联对象、版本历史、AI 任务、操作记录与建议将在此面板展示；当前为骨架占位，不展示示例数据。
        </p>
      </div>
    </aside>
  );
}
