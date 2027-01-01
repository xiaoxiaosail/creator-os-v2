import { ContextPanel } from "../../shared/layout/ContextPanel";

/**
 * 项目工作台右侧上下文面板壳（docs/19 §3.2、docs/05 §4.5）。
 * 面板开关与宽度记忆由 ProjectWorkspacePage 持有；本组件只承载面板骨架，
 * 关联对象 / 版本历史 / AI 任务 / 操作记录等内容由对应阶段页面接入。
 */
export function WorkspaceContextPanel({ onClose }: { onClose: () => void }) {
  return (
    <ContextPanel onClose={onClose}>
      <p className="text-center text-sm text-muted-foreground">
        当前项目的关联对象、版本历史、AI 任务、操作记录与建议将在此展示；当前为骨架占位，不展示示例数据。
      </p>
    </ContextPanel>
  );
}
