import { lazy, Suspense } from "react";
import {
  createHashRouter,
  createMemoryRouter,
  createRoutesFromChildren,
  Navigate,
  Route,
  useParams,
} from "react-router-dom";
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
import { StudioCenterPage } from "../pages/studio/StudioCenterPage";
import { AssetCenterPage } from "../pages/assets/AssetCenterPage";
import { AiWorkbenchPage } from "../pages/ai-workspace/AiWorkbenchPage";
import { ProjectWorkspacePage } from "../pages/project-workspace/ProjectWorkspacePage";
import { StagePlaceholderPage } from "../pages/project-workspace/StagePlaceholderPage";
import { TopicsStagePage } from "../pages/project-workspace/stages/topics/TopicsStagePage";
import { ResearchStagePage } from "../pages/project-workspace/stages/research/ResearchStagePage";
import { AssetsStagePage } from "../pages/project-workspace/stages/assets/AssetsStagePage";
import { ScriptStagePage } from "../pages/project-workspace/stages/script/ScriptStagePage";
import { StoryboardStagePage } from "../pages/project-workspace/stages/storyboard/StoryboardStagePage";
import { ProductionStagePage } from "../pages/project-workspace/stages/production/ProductionStagePage";
import { PublishStagePage } from "../pages/project-workspace/stages/publish/PublishStagePage";
import { ScoringStagePage } from "../pages/project-workspace/stages/scoring/ScoringStagePage";
import { ScoringCenterPage } from "../pages/scoring/ScoringCenterPage";
import { PredictionStagePage } from "../pages/project-workspace/stages/prediction/PredictionStagePage";
import { PredictionCenterPage } from "../pages/prediction/PredictionCenterPage";
import { AnalyticsCenterPage } from "../pages/analytics/AnalyticsCenterPage";
import { SettingsLayout } from "../pages/system/SettingsLayout";
import { SettingsPage } from "../pages/system/SettingsPage";
import { StoragePage } from "../pages/system/StoragePage";
import { DatabasePage } from "../pages/system/DatabasePage";
import { BackupsPage } from "../pages/system/BackupsPage";
import { McpPage } from "../pages/system/McpPage";
import { LogsPage } from "../pages/system/LogsPage";
import { AuditPage } from "../pages/system/AuditPage";
import { HealthPage } from "../pages/system/HealthPage";
import { AboutPage } from "../pages/system/AboutPage";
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
];

/** docs/18 §3.1：`/scripts` 为 `/script` 文案阶段的别名，按 projectId 重定向到此。 */
function ScriptStageAliasRedirect() {
  const { projectId } = useParams<{ projectId: string }>();
  return <Navigate to={`/projects/${projectId ?? ""}/script`} replace />;
}

/**
 * 集中式路由表（docs/18 §1.2：Hash 数据路由 + 集中式路由表 + TanStack Query 数据加载）。
 * 裸 `<Route>` 树经 `createRoutesFromChildren` 交给数据路由；404 / 全局错误边界 /
 * 启动加载 / 通知面板均由 AppShell 与 Provider 层保留，路由 slug 与 14 导航不变。
 */
const routeTree = (
  <Route element={<AppShell />}>
    <Route path="/settings" element={<SettingsLayout />}>
      <Route index element={<SettingsPage />} />
      <Route path="storage" element={<StoragePage />} />
      <Route path="database" element={<DatabasePage />} />
      <Route path="backups" element={<BackupsPage />} />
      <Route path="mcp" element={<McpPage />} />
      <Route path="logs" element={<LogsPage />} />
      <Route path="audit" element={<AuditPage />} />
      <Route path="health" element={<HealthPage />} />
      <Route path="about" element={<AboutPage />} />
      <Route
        path="ai"
        element={
          <PlaceholderPage
            title="AI 服务商与凭据"
            description="服务商、模型、路由与凭据状态（仅显示状态与掩码；P1 阶段完善，骨架占位）。"
            priority="P1"
          />
        }
      />
    </Route>

    {NAV_ITEMS.filter((item) => item.id !== "settings").map((item) => (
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
          ) : item.path === "/studio" ? (
            <StudioCenterPage />
          ) : item.path === "/assets" ? (
            <AssetCenterPage />
          ) : item.path === "/scoring" ? (
            <ScoringCenterPage />
          ) : item.path === "/predictions" ? (
            <PredictionCenterPage />
          ) : item.path === "/operations" ? (
            <AnalyticsCenterPage />
          ) : item.path === "/ai" ? (
            <AiWorkbenchPage />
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
    <Route path="/assets/:assetId" element={<AssetCenterPage />} />
    <Route path="/projects/:projectId" element={<ProjectWorkspacePage />}>
      <Route index element={<Navigate to="overview" replace />} />
      {PROJECT_STAGES.map((stage) => (
        <Route
          key={stage.slug}
          path={stage.slug}
          element={
            stage.slug === "script" ? (
              <ScriptStagePage />
            ) : stage.slug === "topics" ? (
              <TopicsStagePage />
            ) : stage.slug === "research" ? (
              <ResearchStagePage />
            ) : stage.slug === "assets" ? (
              <AssetsStagePage />
            ) : stage.slug === "storyboard" ? (
              <StoryboardStagePage />
            ) : stage.slug === "scoring" ? (
              <ScoringStagePage />
            ) : stage.slug === "prediction" ? (
              <PredictionStagePage />
            ) : stage.slug === "production" ? (
              <ProductionStagePage />
            ) : stage.slug === "publish" || stage.slug === "data" ? (
              <PublishStagePage />
            ) : (
              <StagePlaceholderPage stage={stage.slug} />
            )
          }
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
);

/** 生产 Hash 数据路由（createHashRouter；hash URL 形态与 14 导航保持不变）。 */
export function createAppRouter() {
  return createHashRouter(createRoutesFromChildren(routeTree));
}

/** 测试用内存路由（可指定初始条目；保持别名 / 深链行为断言）。 */
export function createTestRouter(initialEntries: string[]) {
  return createMemoryRouter(createRoutesFromChildren(routeTree), { initialEntries });
}
