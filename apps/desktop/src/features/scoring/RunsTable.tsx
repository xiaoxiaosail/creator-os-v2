import type { ReactNode } from "react";
import { Table, TimeText } from "../../shared/ui";
import type { ScoringRunDto } from "./scoring-data";
import { formatCoverage } from "./scoring-data";
import { EvaluationStatusBadge, MethodBadge, TargetTypeBadge } from "./ScoringBadges";

interface RunsTableProps {
  runs: ScoringRunDto[];
  loading: boolean;
  onSelect: (run: ScoringRunDto) => void;
  empty: ReactNode;
}

/** 评分运行通用表格（评分中心与项目评分阶段共用；缺失总分 / 覆盖率显示 —，不填 0）。 */
export function RunsTable({ runs, loading, onSelect, empty }: RunsTableProps) {
  return (
    <Table<ScoringRunDto>
      columns={[
        {
          key: "created_at",
          title: "评分时间",
          render: (run) => <TimeText date={run.created_at} absolute />,
        },
        {
          key: "target",
          title: "评分对象",
          render: (run) => (
            <span className="flex items-center gap-2">
              <TargetTypeBadge type={run.target_type} />
              <span className="font-mono text-xs text-muted-foreground">{run.target_id}</span>
            </span>
          ),
        },
        {
          key: "model_version_id",
          title: "模型版本",
          render: (run) => (
            <span className="font-mono text-xs text-muted-foreground">{run.model_version_id}</span>
          ),
        },
        {
          key: "evaluation_status",
          title: "状态",
          render: (run) => <EvaluationStatusBadge status={run.evaluation_status} />,
        },
        {
          key: "total_score",
          title: "总分",
          render: (run) =>
            run.total_score == null ? (
              <span className="text-muted-foreground">—</span>
            ) : (
              <span className="font-medium text-foreground">{run.total_score}</span>
            ),
        },
        {
          key: "scoring_method",
          title: "方式",
          render: (run) => <MethodBadge method={run.scoring_method} />,
        },
        {
          key: "evidence_coverage",
          title: "证据覆盖率",
          render: (run) => (
            <span className="text-muted-foreground">{formatCoverage(run.evidence_coverage) ?? "—"}</span>
          ),
        },
      ]}
      data={runs}
      rowKey={(run) => run.id}
      loading={loading}
      onRowClick={onSelect}
      empty={empty}
    />
  );
}
