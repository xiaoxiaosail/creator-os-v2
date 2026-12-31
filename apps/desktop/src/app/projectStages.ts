/**
 * 内容项目工作台 14 个阶段（docs/18 §3.1、§3.2）。
 * 顺序即阶段条展示顺序；本卡只建占位路由，项目框架由后续任务实现。
 */
export const PROJECT_STAGES = [
  { slug: "overview", title: "概览" },
  { slug: "topics", title: "选题" },
  { slug: "research", title: "研究" },
  { slug: "assets", title: "素材" },
  { slug: "script", title: "文案" },
  { slug: "storyboard", title: "分镜" },
  { slug: "scoring", title: "评分" },
  { slug: "prediction", title: "预测" },
  { slug: "production", title: "制作" },
  { slug: "publish", title: "发布" },
  { slug: "data", title: "数据" },
  { slug: "review", title: "复盘" },
  { slug: "business", title: "商业" },
  { slug: "history", title: "历史" },
] as const;

export type ProjectStageSlug = (typeof PROJECT_STAGES)[number]["slug"];
