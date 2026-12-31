import { useParams } from "react-router-dom";
import { PlaceholderPage } from "../PlaceholderPage";

interface ProjectStagePageProps {
  stageTitle: string;
}

/**
 * 内容项目阶段占位页（docs/18 §3.1 14 个阶段路由）。
 * 项目头部、阶段条与真实数据由后续项目框架任务接入；本页只回显路由参数与阶段标题。
 */
export function ProjectStagePage({ stageTitle }: ProjectStagePageProps) {
  const { projectId } = useParams<{ projectId: string }>();

  return (
    <PlaceholderPage
      title={stageTitle}
      description={`项目 ${projectId ?? "（未提供）"} · ${stageTitle} 阶段（骨架占位）。项目工作台框架与阶段数据由后续任务接入。`}
      emptyNote="当前为路由骨架占位页：不展示示例数据；未到阶段进入时的空状态提示由后续任务实现。"
    />
  );
}
