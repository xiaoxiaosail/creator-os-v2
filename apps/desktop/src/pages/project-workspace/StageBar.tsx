import { Link } from "react-router-dom";
import { Check } from "lucide-react";
import { PROJECT_STAGES } from "../../app/projectStages";
import { cn } from "../../shared/lib/cn";
import { stageNavState, type StageNavState } from "./workspace-data";

interface StageBarProps {
  projectId: string;
  currentStage: string;
}

const STATE_CLASS: Record<StageNavState, string> = {
  done: "text-muted-foreground hover:text-secondary",
  current: "border-primary text-primary",
  upcoming: "text-secondary hover:text-foreground",
};

/**
 * 项目阶段条（docs/18 §3.2、docs/19 §3.2/§9.1）：14 个阶段横向排布、当前阶段高亮、
 * 窄宽度可横向滚动；阶段点击切换子路由，不做阶段迁移（迁移由后端命令裁决）。
 */
export function StageBar({ projectId, currentStage }: StageBarProps) {
  return (
    <nav aria-label="项目阶段导航" className="border-b border-border">
      <div className="flex gap-1 overflow-x-auto px-4">
        {PROJECT_STAGES.map((stage, index) => {
          const state = stageNavState(currentStage, stage.slug);
          const active = state === "current";
          return (
            <Link
              key={stage.slug}
              to={`/projects/${projectId}/${stage.slug}`}
              aria-current={active ? "page" : undefined}
              className={cn(
                "-mb-px flex items-center gap-1.5 whitespace-nowrap border-b-2 px-3 py-2 text-sm transition-colors",
                STATE_CLASS[state],
                active ? "border-primary" : "border-transparent",
              )}
            >
              <span className="text-xs tabular-nums opacity-70">{index + 1}</span>
              {state === "done" ? (
                <Check className="h-3 w-3" aria-hidden="true" />
              ) : null}
              {stage.title}
            </Link>
          );
        })}
      </div>
    </nav>
  );
}
