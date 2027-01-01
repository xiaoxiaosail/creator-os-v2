import { Link } from "react-router-dom";
import { ArrowLeft, PanelRight, Plus, Sparkles } from "lucide-react";
import { Badge } from "../../shared/ui/badge/Badge";
import { Button, IconButton } from "../../shared/ui";
import {
  projectStatusBadge,
  projectStatusLabel,
} from "../../features/projects/project-data";
import { stageTitle, type ProjectDto } from "./workspace-data";

interface ProjectHeaderProps {
  project: ProjectDto;
  /** 解析后的账号名；未解析到传空串，不回退原始 id。 */
  accountName: string;
  /** 解析后的平台名；未解析到传空串，不回退原始 id。 */
  platformName: string;
  /** 阶段推进 mutation 进行中。 */
  advancing: boolean;
  /** 是否存在下一阶段（末阶段不展示可推进操作；迁移合法性仍由后端裁决）。 */
  canAdvance: boolean;
  onAdvance: () => void;
  panelOpen: boolean;
  onTogglePanel: () => void;
}

function MetaItem({ label, value }: { label: string; value: string }) {
  return (
    <span className="flex items-center gap-1 text-sm text-muted-foreground">
      <span>{label}</span>
      <span className="text-secondary">{value.trim().length > 0 ? value : "—"}</span>
    </span>
  );
}

/**
 * 项目工作台头部（docs/03 §4.2、docs/19 §3.2）：返回入口、项目名称、状态徽标、
 * 账号 / 平台 / 类型 / 当前阶段，以及阶段推进与上下文面板开关。
 * 编辑项目 / 新建任务 / AI 协作等业务动作由对应阶段页面任务接入，本层只保留骨架位。
 */
export function ProjectHeader({
  project,
  accountName,
  platformName,
  advancing,
  canAdvance,
  onAdvance,
  panelOpen,
  onTogglePanel,
}: ProjectHeaderProps) {
  return (
    <header className="flex flex-wrap items-center gap-x-4 gap-y-3 border-b border-border px-6 py-3">
      <Link
        to="/projects"
        aria-label="返回项目列表"
        className="flex h-8 w-8 items-center justify-center rounded-md text-secondary hover:bg-surface-2"
      >
        <ArrowLeft className="h-4 w-4" aria-hidden="true" />
      </Link>

      <div className="flex min-w-0 flex-wrap items-center gap-2">
        <h1 className="truncate text-lg font-semibold text-foreground">{project.project_name}</h1>
        <Badge variant={projectStatusBadge(project.project_status)}>
          {projectStatusLabel(project.project_status)}
        </Badge>
      </div>

      <div className="flex flex-wrap items-center gap-x-4 gap-y-1">
        <MetaItem label="账号" value={accountName} />
        <MetaItem label="平台" value={platformName} />
        <MetaItem label="类型" value={project.content_type ?? ""} />
        <MetaItem label="当前阶段" value={stageTitle(project.current_stage)} />
      </div>

      <div className="ml-auto flex items-center gap-1">
        <Button
          type="button"
          variant="secondary"
          size="sm"
          disabled
          title="新建任务（骨架占位，由对应阶段页面接入）"
          aria-label="新建任务（后续阶段接入）"
        >
          <Plus className="h-3.5 w-3.5" aria-hidden="true" />
          新建任务
        </Button>
        <Button
          type="button"
          variant="ghost"
          size="sm"
          disabled
          title="AI 协作（骨架占位，由 AI 任务面板接入）"
          aria-label="AI 协作（后续阶段接入）"
        >
          <Sparkles className="h-3.5 w-3.5" aria-hidden="true" />
          AI 协作
        </Button>
        <Button
          type="button"
          variant="primary"
          size="sm"
          loading={advancing}
          disabled={!canAdvance}
          onClick={onAdvance}
          title={canAdvance ? "推进到下一阶段" : "已是末阶段"}
        >
          推进到下一阶段
        </Button>
        <IconButton
          type="button"
          aria-label="切换上下文面板"
          aria-pressed={panelOpen}
          tooltip="上下文面板开关"
          onClick={onTogglePanel}
        >
          <PanelRight className="h-4 w-4" aria-hidden="true" />
        </IconButton>
      </div>
    </header>
  );
}
