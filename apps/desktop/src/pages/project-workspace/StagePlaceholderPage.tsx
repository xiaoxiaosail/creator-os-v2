import { useParams } from "react-router-dom";
import { PlaceholderPage } from "../PlaceholderPage";
import { stageTitle } from "./workspace-data";

interface StagePlaceholderPageProps {
  /** 静态子路由对应的阶段 slug；未传时回退路由参数（兼容参数化路由）。 */
  stage?: string;
}

/**
 * 项目阶段占位页（docs/18 §3.1 14 个阶段路由）。
 * 工作台框架（头部 / 阶段条 / 上下文面板）由 ProjectWorkspacePage 承载；
 * 本页只回显路由阶段标题，阶段业务内容与数据由对应阶段页面任务接入。
 */
export function StagePlaceholderPage({ stage: stageProp }: StagePlaceholderPageProps = {}) {
  const { projectId, stage: stageParam } = useParams<{ projectId: string; stage?: string }>();
  const stage = stageProp ?? stageParam;
  const title = stage ? stageTitle(stage) : "概览";

  return (
    <PlaceholderPage
      title={title}
      description={`项目 ${projectId ?? "（未提供）"} · ${title} 阶段（骨架占位）。阶段业务内容与数据由后续阶段页面任务接入。`}
      emptyNote="当前为路由骨架占位页：不展示示例数据；未到阶段进入时的空状态提示由后续任务实现。"
    />
  );
}
