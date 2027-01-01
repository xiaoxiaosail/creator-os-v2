/**
 * 项目表格视图（docs/03 §5.1、docs/05 §6.4）：列展示核心字段，单击行进入项目工作台。
 */

import { useNavigate } from "react-router-dom";
import type { ProjectDto } from "../../../features/projects/project-data";
import {
  projectStatusBadge,
  projectStatusLabel,
  stageTitle,
} from "../../../features/projects/project-data";
import { Badge, Table, TimeText, type TableColumn } from "../../../shared/ui";

interface ProjectTableViewProps {
  items: ProjectDto[];
  accountNames: ReadonlyMap<string, string>;
  platformNames: ReadonlyMap<string, string>;
}

export function ProjectTableView({ items, accountNames, platformNames }: ProjectTableViewProps) {
  const navigate = useNavigate();

  const columns: Array<TableColumn<ProjectDto>> = [
    {
      key: "project_name",
      title: "项目名称",
      render: (project) => (
        <span className="font-medium text-foreground">{project.project_name}</span>
      ),
    },
    {
      key: "account",
      title: "账号",
      render: (project) => accountNames.get(project.creator_account_id) ?? "—",
    },
    {
      key: "platform",
      title: "平台",
      render: (project) => platformNames.get(project.platform_id) ?? "—",
    },
    {
      key: "content_type",
      title: "类型",
      render: (project) => project.content_type ?? "—",
    },
    {
      key: "project_status",
      title: "状态",
      render: (project) => (
        <Badge variant={projectStatusBadge(project.project_status)}>
          {projectStatusLabel(project.project_status)}
        </Badge>
      ),
    },
    {
      key: "current_stage",
      title: "阶段",
      render: (project) => <Badge variant="primary">{stageTitle(project.current_stage)}</Badge>,
    },
    {
      key: "updated_at",
      title: "更新时间",
      render: (project) => <TimeText date={project.updated_at} />,
    },
  ];

  return (
    <Table
      columns={columns}
      data={items}
      rowKey={(project) => project.id}
      onRowClick={(project) => navigate(`/projects/${project.id}/overview`)}
      empty={<span>当前筛选条件下没有项目。</span>}
    />
  );
}
