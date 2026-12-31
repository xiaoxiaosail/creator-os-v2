import {
  Award,
  BarChart3,
  BookOpen,
  Bot,
  Briefcase,
  Clapperboard,
  FlaskConical,
  FolderKanban,
  Images,
  LayoutDashboard,
  Library,
  Lightbulb,
  Settings,
  TrendingUp,
  type LucideIcon,
} from "lucide-react";

/**
 * 一级导航与路由表（唯一依据：docs/18-页面清单与路由规范-V1.1.md §2.2）。
 * 14 个一级导航项与文档一一对应；priority 对齐 docs/18 第八章阶段启用。
 */
export interface NavItem {
  id: string;
  label: string;
  path: string;
  icon: LucideIcon;
  priority: "P0" | "P1";
  title: string;
  description: string;
}

export const NAV_ITEMS: readonly NavItem[] = [
  {
    id: "dashboard",
    label: "工作台",
    path: "/",
    icon: LayoutDashboard,
    priority: "P0",
    title: "工作台",
    description: "今日工作、内容项目进度、研究与 AI 任务、系统状态概览（骨架占位，数据由后续任务接入）。",
  },
  {
    id: "projects",
    label: "内容项目",
    path: "/projects",
    icon: FolderKanban,
    priority: "P0",
    title: "内容项目",
    description: "内容项目列表、筛选与新建入口（骨架占位，列表数据由后续任务接入）。",
  },
  {
    id: "topics",
    label: "选题中心",
    path: "/topics",
    icon: Lightbulb,
    priority: "P0",
    title: "选题中心",
    description: "选题列表、灵感与选题日历（骨架占位，数据由后续任务接入）。",
  },
  {
    id: "assets",
    label: "素材中心",
    path: "/assets",
    icon: Images,
    priority: "P0",
    title: "素材中心",
    description: "全部素材与图片 / 视频 / 音频 / 文档分类视图（骨架占位，数据由后续任务接入）。",
  },
  {
    id: "research",
    label: "研究中心",
    path: "/research",
    icon: BookOpen,
    priority: "P0",
    title: "研究中心",
    description: "研究任务、资料库、报告与证据（骨架占位，数据由后续任务接入）。",
  },
  {
    id: "studio",
    label: "脚本与分镜",
    path: "/studio",
    icon: Clapperboard,
    priority: "P0",
    title: "脚本与分镜",
    description: "全部文案、分镜与待审核条目（骨架占位，数据由后续任务接入）。",
  },
  {
    id: "scoring",
    label: "评分中心",
    path: "/scoring",
    icon: Award,
    priority: "P1",
    title: "评分中心",
    description: "评分列表、模型与运行记录（P1 阶段模块，骨架占位，暂不展示业务数据）。",
  },
  {
    id: "predictions",
    label: "预测中心",
    path: "/predictions",
    icon: TrendingUp,
    priority: "P1",
    title: "预测中心",
    description: "预测记录、模型与运行区间（P1 阶段模块，骨架占位，暂不展示业务数据）。",
  },
  {
    id: "operations",
    label: "运营分析",
    path: "/operations",
    icon: BarChart3,
    priority: "P1",
    title: "运营分析",
    description: "内容、账号、互动与线索分析（P1 阶段模块，骨架占位，暂不展示业务数据）。",
  },
  {
    id: "experiments",
    label: "创作实验",
    path: "/experiments",
    icon: FlaskConical,
    priority: "P1",
    title: "创作实验",
    description: "实验列表与对照结论（P1 阶段模块，骨架占位，暂不展示业务数据）。",
  },
  {
    id: "business",
    label: "商业分析",
    path: "/business",
    icon: Briefcase,
    priority: "P1",
    title: "商业分析",
    description: "线索、客户、归因与收入概览（P1 阶段模块，骨架占位，暂不展示业务数据）。",
  },
  {
    id: "knowledge",
    label: "知识库",
    path: "/knowledge",
    icon: Library,
    priority: "P1",
    title: "知识库",
    description: "知识文档列表与分类（P1 阶段模块，骨架占位，暂不展示业务数据）。",
  },
  {
    id: "ai",
    label: "AI 工作台",
    path: "/ai",
    icon: Bot,
    priority: "P0",
    title: "AI 工作台",
    description: "外部 AI 客户端连接状态、服务商、任务、审批与操作记录（骨架占位，数据由后续任务接入）。",
  },
  {
    id: "settings",
    label: "系统管理",
    path: "/settings",
    icon: Settings,
    priority: "P0",
    title: "系统管理",
    description: "基础设置、存储、数据库、备份、MCP、日志、审计、健康与关于（骨架占位）。",
  },
];
