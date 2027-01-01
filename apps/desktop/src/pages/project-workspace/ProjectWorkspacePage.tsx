import { useEffect, useState } from "react";
import { Link, Outlet, useParams } from "react-router-dom";
import { useQueryClient } from "@tanstack/react-query";
import { useIpcMutation, useIpcQuery } from "../../shared/hooks";
import { describeError, isRetryableError } from "../../shared/api/errors";
import { readStorage, writeStorage } from "../../shared/lib/storage";
import { ErrorState, ResizableSplit, Skeleton, useToast } from "../../shared/ui";
import { commands, type AppError } from "../../ipc/bindings";
import {
  WORKSPACE_KEYS,
  fetchAccount,
  fetchPlatforms,
  fetchProject,
  isValidProjectId,
  nextStageSlug,
  resolvePlatformName,
  type ProjectDto,
} from "./workspace-data";
import { ProjectHeader } from "./ProjectHeader";
import { StageBar } from "./StageBar";
import { WorkspaceContextPanel } from "./WorkspaceContextPanel";

/** 右侧面板开关状态持久化键（docs/05 §13.5：面板开关与宽度按页面记忆）。 */
const PANEL_OPEN_KEY = "workspace.context-panel.open";
/** 右侧面板宽度持久化键（与 ResizableSplit persistKey 约定一致）。 */
const PANEL_WIDTH_KEY = "workspace.context-panel.width";
/** 上下文面板宽度区间（docs/05 §4.5：280–480px，默认 320px）。 */
const PANEL_DEFAULT_WIDTH = 320;
const PANEL_MIN_WIDTH = 280;
const PANEL_MAX_WIDTH = 480;

function readPanelOpen(): boolean {
  const saved = readStorage(PANEL_OPEN_KEY);
  return saved === null ? true : saved === "1";
}

/**
 * 项目工作台框架（docs/18 §3.2 WorkbenchLayout、docs/19 §3.2）：
 * 上层加载项目详情并缓存，头部 / 阶段条 / 右侧面板在子路由切换时不重载；
 * 子阶段业务内容由 Outlet 交给对应阶段页面任务实现。
 */
export function ProjectWorkspacePage() {
  const { projectId } = useParams<{ projectId: string }>();
  const queryClient = useQueryClient();
  const toast = useToast();
  const [panelOpen, setPanelOpen] = useState(readPanelOpen);

  const idValid = isValidProjectId(projectId);
  const projectQuery = useIpcQuery<ProjectDto>(
    WORKSPACE_KEYS.detail(projectId ?? ""),
    () => fetchProject(projectId as string),
    { enabled: idValid },
  );

  const project = projectQuery.data ?? null;

  const accountQuery = useIpcQuery(
    WORKSPACE_KEYS.account(project?.id ?? ""),
    () => fetchAccount(project?.creator_account_id ?? ""),
    { enabled: !!project },
  );

  const platformsQuery = useIpcQuery(WORKSPACE_KEYS.platforms, fetchPlatforms, {
    enabled: !!project,
  });

  useEffect(() => {
    writeStorage(PANEL_OPEN_KEY, panelOpen ? "1" : "0");
  }, [panelOpen]);

  const advance = useIpcMutation<ProjectDto, { id: string; expected_revision: number; target_stage: string }>(
    (vars) => commands.projectStageAdvance(vars),
    {
      invalidate: {
        queryClient,
        prefixes: [WORKSPACE_KEYS.detail(projectId ?? ""), ["projects", "list"]],
      },
      onSuccess: () => toast.success("阶段已推进"),
    },
  );

  if (!idValid) {
    return (
      <div className="flex h-full items-center justify-center p-6">
        <ErrorState
          code="VALIDATION_FAILED"
          message="项目地址不合法"
          hint="路由参数不是有效的项目编号，请返回项目列表后重新进入。"
          retryable={false}
        >
          <Link to="/projects" className="text-sm text-primary underline-offset-4 hover:underline">
            返回项目列表
          </Link>
        </ErrorState>
      </div>
    );
  }

  if (projectQuery.isPending) {
    return (
      <div className="flex h-full flex-col gap-3 p-6" aria-label="项目工作台加载中">
        <Skeleton lines={2} className="max-w-md" />
        <Skeleton variant="block" className="w-full" />
      </div>
    );
  }

  if (projectQuery.isError) {
    const error = projectQuery.error as AppError;
    const notFound = error.code === "PROJECT_NOT_FOUND";
    return (
      <div className="flex h-full items-center justify-center p-6">
        <ErrorState
          code={error.code}
          message={describeError(error)}
          hint={notFound ? "它可能已被归档，或链接地址有误。" : undefined}
          retryable={!notFound && isRetryableError(error)}
          onRetry={() => projectQuery.refetch()}
        >
          <Link to="/projects" className="text-sm text-primary underline-offset-4 hover:underline">
            返回项目列表
          </Link>
        </ErrorState>
      </div>
    );
  }

  if (!project) {
    return null;
  }

  const accountName = accountQuery.data?.name ?? "";
  const platformName = resolvePlatformName(platformsQuery.data ?? [], project.platform_id);
  const targetStage = nextStageSlug(project.current_stage);

  const onAdvance = () => {
    if (!targetStage) return;
    advance.mutate(
      { id: project.id, expected_revision: project.revision, target_stage: targetStage },
      {
        onError: (error: AppError) =>
          toast.error(describeError(error), { description: error.trace_id || undefined }),
      },
    );
  };

  return (
    <div className="flex h-full flex-col">
      <ProjectHeader
        project={project}
        accountName={accountName}
        platformName={platformName}
        advancing={advance.isPending}
        canAdvance={targetStage !== null}
        onAdvance={onAdvance}
        panelOpen={panelOpen}
        onTogglePanel={() => setPanelOpen((open) => !open)}
      />
      <StageBar projectId={project.id} currentStage={project.current_stage} />
      {panelOpen ? (
        <ResizableSplit
          side="right"
          persistKey={PANEL_WIDTH_KEY}
          defaultLeft={PANEL_DEFAULT_WIDTH}
          minLeft={PANEL_MIN_WIDTH}
          maxLeft={PANEL_MAX_WIDTH}
          left={<Outlet />}
          right={<WorkspaceContextPanel onClose={() => setPanelOpen(false)} />}
        />
      ) : (
        <div className="flex-1 overflow-y-auto">
          <Outlet />
        </div>
      )}
    </div>
  );
}
