/**
 * 项目看板视图（docs/05 §6.7、docs/19 §3.1）：按当前阶段分列展示；单击卡片进入项目工作台。
 *
 * 看板拖拽改状态属后端阶段推进命令，本卡不实现拖拽；列分组仅为展示层聚合。
 */

import { Link } from "react-router-dom";
import type { ProjectDto } from "../../../features/projects/project-data";
import { STAGE_OPTIONS, projectStatusBadge, projectStatusLabel } from "../../../features/projects/project-data";
import { Badge, Card, TimeText } from "../../../shared/ui";

interface ProjectBoardViewProps {
  items: ProjectDto[];
  accountNames: ReadonlyMap<string, string>;
  platformNames: ReadonlyMap<string, string>;
}

export function ProjectBoardView({ items, accountNames, platformNames }: ProjectBoardViewProps) {
  const byStage = new Map<string, ProjectDto[]>();
  for (const project of items) {
    const list = byStage.get(project.current_stage) ?? [];
    list.push(project);
    byStage.set(project.current_stage, list);
  }

  return (
    <div className="flex gap-3 overflow-x-auto pb-2" role="list" aria-label="项目看板">
      {STAGE_OPTIONS.map((stage) => {
        const stageItems = byStage.get(stage.value) ?? [];
        return (
          <div
            key={stage.value}
            className="flex w-64 shrink-0 flex-col gap-2 rounded-md border border-border bg-surface-2/40 p-2"
          >
            <div className="flex items-center justify-between px-1">
              <span className="text-xs font-medium text-foreground">{stage.label}</span>
              <span className="text-xs text-muted-foreground">{stageItems.length}</span>
            </div>
            {stageItems.length === 0 ? (
              <p className="rounded-md border border-dashed border-border px-2 py-4 text-center text-xs text-muted-foreground">
                暂无项目
              </p>
            ) : (
              stageItems.map((project) => (
                <Card key={project.id} interactive className="bg-surface">
                  <Link
                    to={`/projects/${project.id}/overview`}
                    className="flex flex-col gap-1.5"
                    aria-label={`进入项目 ${project.project_name}`}
                  >
                    <span className="truncate text-sm font-medium text-foreground">{project.project_name}</span>
                    <div className="flex flex-wrap items-center gap-x-2 text-xs text-muted-foreground">
                      <span>{accountNames.get(project.creator_account_id) ?? "—"}</span>
                      <span>{platformNames.get(project.platform_id) ?? "—"}</span>
                    </div>
                    <div className="flex items-center justify-between">
                      <Badge variant={projectStatusBadge(project.project_status)}>
                        {projectStatusLabel(project.project_status)}
                      </Badge>
                      <TimeText date={project.updated_at} />
                    </div>
                  </Link>
                </Card>
              ))
            )}
          </div>
        );
      })}
    </div>
  );
}
