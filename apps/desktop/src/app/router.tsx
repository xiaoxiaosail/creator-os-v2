import { lazy, Suspense } from "react";
import { Navigate, Route, Routes, useParams } from "react-router-dom";
import { AppShell } from "../shared/layout/AppShell";
import { PlaceholderPage } from "../pages/PlaceholderPage";
import { NotFoundPage } from "../pages/NotFoundPage";
import { ForbiddenPage } from "../pages/ForbiddenPage";
import { StartupPage } from "../pages/StartupPage";
import { DesignSystemPage } from "../pages/DesignSystemPage";
import { DashboardPage } from "../pages/dashboard/DashboardPage";
import { ProjectListPage } from "../pages/projects/ProjectListPage";
import { NewProjectWizardPage } from "../pages/projects/NewProjectWizardPage";
import { TopicCenterPage } from "../pages/topics/TopicCenterPage";
import { ResearchCenterPage } from "../pages/research/ResearchCenterPage";
import { ProjectWorkspacePage } from "../pages/project-workspace/ProjectWorkspacePage";
import { StagePlaceholderPage } from "../pages/project-workspace/StagePlaceholderPage";
import { NAV_ITEMS } from "./navigation";
import { PROJECT_STAGES } from "./projectStages";

/** 开发态组件展示页：懒加载，生产构建由 import.meta.env.DEV 守卫（docs/20 §6）。 */
const ComponentsShowcase = lazy(() =>
  import("../shared/ui/dev/ComponentsShowcase").then((module) => ({ default: module.ComponentsShowcase })),
);

interface PlaceholderRoute {
  path: string;
  title: string;
  description: string;
  priority?: "P0" | "P1";
}

/**
 * docs/18 第四章独立模块路由 + 第五章状态页（骨架占位，不含业务数据）。
 * 路由参数 ID 的 UUID 校验与对象不存在 / 归档状态页由对应业务页面任务接入。
 */
const EXTRA_PLACEHOLDERS: readonly PlaceholderRoute[] = [
  // 第四章：独立模块
  {
    path: "/assets/:assetId",
    title: "素材详情",
    description: "素材预览、元数据、标签、关联项目与位置校验（骨架占位）。",
    priority: "P0",
  },
  {
    path: "/scoring/models",
    title: "评分模型管理",
    description: "评分模型目录与版本（P1 阶段模块，骨架占位）。",
    priority: "P1",
  },
  {
    path: "/scoring/models/:modelId",
    title: "评分模型详情",
    description: "评分模型维度与配置（P1 阶段模块，骨架占位）。",
    priority: "P1",
  },
  {
    path: "/scoring/runs/:runId",
    title: "评分运行详情",
    description: "评分运行、维度详情、证据与版本对比（P1 阶段模块，骨架占位）。",
    priority: "P1",
  },
  {
    path: "/predictions/models",
    title: "预测模型管理",
    description: "预测模型目录与版本（P1 阶段模块，骨架占位）。",
    priority: "P1",
  },
  {
    path: "/predictions/models/:modelId",
    title: "预测模型详情",
    description: "预测模型特征与配置（P1 阶段模块，骨架占位）。",
    priority: "P1",
  },
  {
    path: "/predictions/runs/:runId",
    title: "预测运行详情",
    description: "预测运行、区间、可信度与模型版本（P1 阶段模块，骨架占位）。",
    priority: "P1",
  },
  {
    path: "/experiments/new",
    title: "新建创作实验",
    description: "实验与对照组创建（P1 阶段模块，骨架占位）。",
    priority: "P1",
  },
  {
    path: "/experiments/:experimentId",
    title: "实验详情",
    description: "实验假设、对照与结论（P1 阶段模块，骨架占位）。",
    priority: "P1",
  },
  {
    path: "/business/leads/:leadId",
    title: "线索详情",
    description: "线索活动、成交与归因（P1 阶段模块，骨架占位）。",
    priority: "P1",
  },
  {
    path: "/knowledge/:documentId",
    title: "知识文档详情",
    description: "知识文档内容、标签与关联项目（P1 阶段模块，骨架占位）。",
    priority: "P1",
  },
  {
    path: "/ai/tasks/:taskId",
    title: "AI 任务详情",
    description: "任务信息、步骤、产出物、审核面板、审批记录与用量（骨架占位）。",
    priority: "P0",
  },
  {
    path: "/ai/providers/:providerId",
    title: "Provider 详情",
    description: "服务商配置、模型列表与连接测试记录（骨架占位）。",
    priority: "P0",
  },
  // 第四章 4.3：系统管理子路由
  {
    path: "/settings/storage",
    title: "文件存储",
    description: "本地存储根、NAS 设置与连接测试（骨架占位）。",
    priority: "P0",
  },
  {
    path: "/settings/database",
    title: "数据库",
    description: "数据库状态、迁移版本、完整性检查（骨架占位）。",
    priority: "P0",
  },
  {
    path: "/settings/backups",
    title: "备份与恢复",
    description: "备份记录、创建备份、恢复预览与恢复（骨架占位；危险操作二次确认由后续任务实现）。",
    priority: "P0",
  },
  {
    path: "/settings/mcp",
    title: "MCP 服务",
    description: "MCP 服务开关、传输方式、工具启用 / 停用与客户端连接（骨架占位）。",
    priority: "P0",
  },
  {
    path: "/settings/ai",
    title: "AI 服务商与凭据",
    description: "服务商、模型、路由与凭据状态（仅显示状态与掩码；P1 阶段完善，骨架占位）。",
    priority: "P1",
  },
  {
    path: "/settings/logs",
    title: "系统日志",
    description: "系统日志查看（骨架占位）。",
    priority: "P0",
  },
  {
    path: "/settings/audit",
    title: "操作审计",
    description: "操作审计记录（骨架占位）。",
    priority: "P0",
  },
  {
    path: "/settings/health",
    title: "系统健康",
    description: "数据库、NAS、后台任务、MCP、Provider 与磁盘空间健康状态（骨架占位）。",
    priority: "P0",
  },
  {
    path: "/settings/about",
    title: "关于",
    description: "应用版本、开源许可与数据库 schema 版本（骨架占位）。",
    priority: "P0",
  },
];

/** docs/18 §3.1：`/scripts` 为 `/script` 文案阶段的别名，按 projectId 重定向到此。 */
function ScriptStageAliasRedirect() {
  const { projectId } = useParams<{ projectId: string }>();
  return <Navigate to={`/projects/${projectId ?? ""}/script`} replace />;
}

/**
 * 集中式路由表（docs/18 §1.2：HashRouter + 集中式路由表 + TanStack Query 数据加载）。
 * 本卡交付骨架：一级导航、项目 14 阶段、独立模块与系统管理子路由占位 + 404 / 启动状态页。
 */
export function AppRoutes() {
  return (
    <Routes>
      <Route element={<AppShell />}>
        {NAV_ITEMS.map((item) => (
          <Route
            key={item.id}
            path={item.path}
            element={
              item.path === "/" ? (
                <DashboardPage />
              ) : item.path === "/projects" ? (
                <ProjectListPage />
              ) : item.path === "/topics" ? (
                <TopicCenterPage />
              ) : item.path === "/research" ? (
                <ResearchCenterPage />
              ) : (
                <PlaceholderPage title={item.title} description={item.description} priority={item.priority} />
              )
            }
          />
        ))}

        {EXTRA_PLACEHOLDERS.map((route) => (
          <Route
            key={route.path}
            path={route.path}
            element={
              <PlaceholderPage
                title={route.title}
                description={route.description}
                priority={route.priority}
              />
            }
          />
        ))}

        <Route path="/projects/new" element={<NewProjectWizardPage />} />
        <Route path="/topics/new" element={<TopicCenterPage />} />
        <Route path="/topics/:topicId" element={<TopicCenterPage />} />
        <Route path="/research/tasks/:taskId" element={<ResearchCenterPage />} />
        <Route path="/research/reports/:reportId" element={<ResearchCenterPage />} />
        <Route path="/projects/:projectId" element={<ProjectWorkspacePage />}>
          <Route index element={<Navigate to="overview" replace />} />
          {PROJECT_STAGES.map((stage) => (
            <Route
              key={stage.slug}
              path={stage.slug}
              element={<StagePlaceholderPage stage={stage.slug} />}
            />
          ))}
          {/* docs/18 §3.1：`/scripts` 为 `/script` 文案阶段的别名，重定向到此。 */}
          <Route path="scripts" element={<ScriptStageAliasRedirect />} />
          <Route path="*" element={<NotFoundPage />} />
        </Route>

        <Route path="/design-system" element={<DesignSystemPage />} />
        <Route
          path="/dev/components"
          element={
            import.meta.env.DEV ? (
              <Suspense fallback={null}>
                <ComponentsShowcase />
              </Suspense>
            ) : (
              <NotFoundPage />
            )
          }
        />
        <Route path="/startup" element={<StartupPage />} />
        <Route path="/403" element={<ForbiddenPage />} />
        <Route path="/404" element={<NotFoundPage />} />
        <Route path="*" element={<NotFoundPage />} />
      </Route>
    </Routes>
  );
}
