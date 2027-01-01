import { Link } from "react-router-dom";
import { Bot, BookOpen } from "lucide-react";
import { EmptyState } from "../../../shared/ui";
import { SectionShell } from "./SectionShell";

/**
 * E. 研究与 AI 任务（docs/03 §3.2 E）。
 * 研究任务与 AI 任务列表命令随研究中心 / AI 工作台卡接入；本卡只给入口与空状态，
 * 不编造进行中 / 待验收 / 失败任务。
 */
export function ResearchAiSection() {
  return (
    <SectionShell title="研究与 AI 任务" description="进行中的研究、AI 执行任务与待验收结果">
      <EmptyState
        icon={<Bot className="h-8 w-8 text-muted-foreground" aria-hidden="true" />}
        title="暂无研究与 AI 任务"
        description="研究资料、结论验证与 AI 任务执行 / 验收结果将汇总在这里。"
        action={
          <div className="flex gap-3">
            <Link to="/research" className="inline-flex items-center gap-1 text-sm text-primary hover:underline">
              <BookOpen className="h-3.5 w-3.5" aria-hidden="true" />
              研究中心
            </Link>
            <Link to="/ai" className="inline-flex items-center gap-1 text-sm text-primary hover:underline">
              <Bot className="h-3.5 w-3.5" aria-hidden="true" />
              AI 工作台
            </Link>
          </div>
        }
      />
    </SectionShell>
  );
}
