/**
 * 项目卡片视图（docs/03 §5.1、docs/19 §3.1）：网格卡片，单击进入项目工作台。
 */

import { Link } from "react-router-dom";
import type { ProjectDto } from "../../../features/projects/project-data";
import {
  projectStatusBadge,
  projectStatusLabel,
  stageTitle,
} from "../../../features/projects/project-data";
import { Badge, Card, TimeText } from "../../../shared/ui";

interface ProjectCardGridProps {
  items: ProjectDto[];
  accountNames: ReadonlyMap<string, string>;
  platformNames: ReadonlyMap<string, string>;
}

export function ProjectCardGrid({ items, accountNames, platformNames }: ProjectCardGridProps) {
  return (
    <div className="grid grid-cols-1 gap-3 md:grid-cols-2 xl:grid-cols-3">
      {items.map((project) => (
        <Card key={project.id} interactive>
          <Link
            to={`/projects/${project.id}/overview`}
            className="flex flex-col gap-2"
            aria-label={`进入项目 ${project.project_name}`}
          >
            <div className="flex items-center justify-between gap-3">
              <span className="truncate text-sm font-medium text-foreground">{project.project_name}</span>
              <Badge variant={projectStatusBadge(project.project_status)}>
                {projectStatusLabel(project.project_status)}
              </Badge>
            </div>
            <div className="flex flex-wrap items-center gap-x-3 gap-y-1 text-xs text-muted-foreground">
              <span>{accountNames.get(project.creator_account_id) ?? "—"}</span>
              <span>{platformNames.get(project.platform_id) ?? "—"}</span>
              {project.content_type ? <span>类型：{project.content_type}</span> : null}
            </div>
            <div className="flex items-center justify-between text-xs text-muted-foreground">
              <Badge variant="primary">{stageTitle(project.current_stage)}</Badge>
              <TimeText date={project.updated_at} />
            </div>
          </Link>
        </Card>
      ))}
    </div>
  );
}
