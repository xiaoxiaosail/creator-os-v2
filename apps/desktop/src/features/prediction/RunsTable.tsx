import type { ReactNode } from "react";
import { Table, TimeText } from "../../shared/ui";
import type { PredictionRunDto } from "./prediction-data";
import { TagBadge, TargetTypeBadge } from "./PredictionBadges";
import { PredictionStatusBadge } from "./PredictionBadges";

interface RunsTableProps {
  runs: PredictionRunDto[];
  loading: boolean;
  onSelect: (run: PredictionRunDto) => void;
  empty: ReactNode;
}

/** 预测运行通用表格（预测中心与项目预测阶段共用；缺失字段显示 —，不填 0）。 */
export function RunsTable({ runs, loading, onSelect, empty }: RunsTableProps) {
  return (
    <Table<PredictionRunDto>
      columns={[
        {
          key: "prediction_time",
          title: "预测时间",
          render: (run) => <TimeText date={run.prediction_time} absolute />,
        },
        {
          key: "target",
          title: "预测对象",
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
            <span className="font-mono text-xs text-muted-foreground">{run.prediction_model_version_id}</span>
          ),
        },
        {
          key: "platform_id",
          title: "平台",
          render: (run) => <TagBadge label={run.platform_id} />,
        },
        {
          key: "prediction_horizon",
          title: "预测周期",
          render: (run) => <TagBadge label={run.prediction_horizon} />,
        },
        {
          key: "prediction_status",
          title: "状态",
          render: (run) => <PredictionStatusBadge status={run.prediction_status} />,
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
