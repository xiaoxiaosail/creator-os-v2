import { Link } from "react-router-dom";
import { FolderKanban } from "lucide-react";
import { describeError, isRetryableError } from "../../../shared/api";
import { PROJECT_STAGES } from "../../../app/projectStages";
import { useIpcQuery } from "../../../shared/hooks";
import { Badge, Card, EmptyState, ErrorState, Skeleton, TimeText } from "../../../shared/ui";
import {
  DASHBOARD_KEYS,
  accountNameMap,
  fetchAccounts,
  fetchProjects,
  projectStatusLabel,
  type AccountDto,
  type ProjectDto,
} from "../dashboard-data";
import { SectionShell } from "./SectionShell";

const STAGE_TITLE: ReadonlyMap<string, string> = new Map(
  PROJECT_STAGES.map((stage) => [stage.slug, stage.title]),
);

/**
 * B. 内容项目概览（docs/03 §3.2 B）：进行中的项目卡片，点击进入项目工作台。
 * 账号名经账号列表只读映射；解析不到时回退空值，不渲染原始账号 id。
 */
export function ProjectOverviewSection() {
  const projectsQuery = useIpcQuery(DASHBOARD_KEYS.projects, fetchProjects);
  const accountsQuery = useIpcQuery(DASHBOARD_KEYS.accounts, fetchAccounts);

  const accountNames = accountNamesOf(accountsQuery.data?.items ?? []);

  return (
    <SectionShell
      title="内容项目概览"
      description="最近更新的内容项目"
      action={
        <Link to="/projects" className="text-xs text-primary hover:underline">
          全部项目
        </Link>
      }
    >
      {projectsQuery.isPending ? (
        <div className="grid grid-cols-1 gap-3" aria-label="项目概览加载中">
          <Skeleton variant="block" />
          <Skeleton variant="block" />
        </div>
      ) : projectsQuery.isError ? (
        <ErrorState
          message={projectsQuery.error ? describeError(projectsQuery.error) : "项目列表加载失败"}
          hint="项目列表加载失败，其他分区不受影响。"
          retryable={projectsQuery.error ? isRetryableError(projectsQuery.error) : false}
          onRetry={() => void projectsQuery.refetch()}
        />
      ) : !projectsQuery.data || projectsQuery.data.items.length === 0 ? (
        <EmptyState
          icon={<FolderKanban className="h-8 w-8 text-muted-foreground" aria-hidden="true" />}
          title="还没有内容项目"
          description="创建第一个内容项目后，这里会展示项目卡片、当前阶段与最近更新。"
          action={
            <Link to="/projects/new" className="text-sm text-primary hover:underline">
              新建内容项目
            </Link>
          }
        />
      ) : (
        <div className="grid grid-cols-1 gap-3 xl:grid-cols-2">
          {projectsQuery.data.items.map((project) => (
            <ProjectCard key={project.id} project={project} accountName={accountNames.get(project.creator_account_id)} />
          ))}
        </div>
      )}
    </SectionShell>
  );
}

function accountNamesOf(accounts: AccountDto[]) {
  return accountNameMap(accounts);
}

function ProjectCard({ project, accountName }: { project: ProjectDto; accountName?: string }) {
  const stageTitle = STAGE_TITLE.get(project.current_stage) ?? project.current_stage;
  return (
    <Card interactive>
      <Link
        to={`/projects/${project.id}/overview`}
        className="flex flex-col gap-2"
        aria-label={`进入项目 ${project.project_name}`}
      >
        <div className="flex items-center justify-between gap-3">
          <span className="truncate text-sm font-medium text-foreground">{project.project_name}</span>
          <Badge variant="primary">{stageTitle}</Badge>
        </div>
        <div className="flex flex-wrap items-center gap-x-3 gap-y-1 text-xs text-muted-foreground">
          <span>{accountName ?? "—"}</span>
          {project.content_type ? <span>类型：{project.content_type}</span> : null}
          <span>状态：{projectStatusLabel(project.project_status)}</span>
        </div>
        <div className="flex items-center justify-between text-xs text-muted-foreground">
          <TimeText date={project.updated_at} />
        </div>
      </Link>
    </Card>
  );
}
