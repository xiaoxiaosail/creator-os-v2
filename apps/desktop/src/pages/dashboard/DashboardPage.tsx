import { Link } from "react-router-dom";
import {
  BookOpen,
  Bot,
  FolderKanban,
  Images,
  Lightbulb,
  Settings,
} from "lucide-react";
import { CreationProgressSection } from "./sections/CreationProgressSection";
import { PerformanceSection } from "./sections/PerformanceSection";
import { ProjectOverviewSection } from "./sections/ProjectOverviewSection";
import { ResearchAiSection } from "./sections/ResearchAiSection";
import { SystemStatusSection } from "./sections/SystemStatusSection";
import { TodayWorkSection } from "./sections/TodayWorkSection";

/** 工作台快捷入口（docs/19 §2 线框底部入口条）；路由对齐 docs/18 §2.2。 */
const QUICK_LINKS = [
  { to: "/projects", label: "内容项目", icon: FolderKanban },
  { to: "/topics", label: "选题中心", icon: Lightbulb },
  { to: "/assets", label: "素材中心", icon: Images },
  { to: "/research", label: "研究中心", icon: BookOpen },
  { to: "/ai", label: "AI 工作台", icon: Bot },
  { to: "/settings/health", label: "系统健康", icon: Settings },
] as const;

/**
 * 工作台首页（docs/03 §3.2 六区、docs/02 CORE-001、docs/18 §2.2 `/`）。
 * 各分区经统一 IPC 客户端取数，自行处理加载 / 空 / 错误状态；本页不渲染假数据。
 */
export function DashboardPage() {
  const today = new Date().toLocaleDateString("zh-CN", {
    year: "numeric",
    month: "long",
    day: "numeric",
    weekday: "long",
  });

  return (
    <section className="flex h-full flex-col gap-4 p-6">
      <header className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h1 className="text-2xl font-semibold text-foreground">工作台</h1>
          <p className="mt-1 text-sm text-muted-foreground">{today}</p>
        </div>
        <nav aria-label="工作台快捷入口" className="flex flex-wrap gap-2">
          {QUICK_LINKS.map(({ to, label, icon: Icon }) => (
            <Link
              key={to}
              to={to}
              className="inline-flex items-center gap-1.5 rounded-md border border-border bg-surface px-3 py-1.5 text-sm text-secondary transition-colors hover:bg-surface-2 hover:text-foreground"
            >
              <Icon className="h-3.5 w-3.5" aria-hidden="true" />
              {label}
            </Link>
          ))}
        </nav>
      </header>

      <div className="grid grid-cols-1 gap-4 xl:grid-cols-2">
        <TodayWorkSection />
        <ProjectOverviewSection />
        <CreationProgressSection />
        <ResearchAiSection />
        <PerformanceSection />
        <SystemStatusSection />
      </div>
    </section>
  );
}
