import { Link } from "react-router-dom";
import { BarChart3 } from "lucide-react";
import { EmptyState } from "../../../shared/ui";
import { SectionShell } from "./SectionShell";

/**
 * D. 数据表现概览（docs/03 §3.2 D）。
 * 运营 / 评分 / 预测分析命令属 W7 与后续分析线，本卡不造指标、不用 0 填充；
 * 待分析模块接入后由对应业务卡补齐真实指标卡。
 */
export function PerformanceSection() {
  return (
    <SectionShell title="数据表现概览" description="发布数量、播放、互动、涨粉与线索">
      <EmptyState
        icon={<BarChart3 className="h-8 w-8 text-muted-foreground" aria-hidden="true" />}
        title="表现数据尚未接入"
        description="内容表现、账号互动与线索统计由运营分析模块提供；当前不展示预估或示例指标。"
        action={
          <div className="flex gap-3">
            <Link to="/operations" className="text-sm text-primary hover:underline">
              运营分析（P1）
            </Link>
            <Link to="/predictions" className="text-sm text-primary hover:underline">
              预测中心（P1）
            </Link>
          </div>
        }
      />
    </SectionShell>
  );
}
