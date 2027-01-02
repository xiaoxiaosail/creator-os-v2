import type { ReactNode } from "react";
import { Table, TimeText } from "../../shared/ui";
import type { PublishRecordDto } from "./analytics-data";
import { PublishStatusBadge } from "./AnalyticsBadges";

interface RecordsTableProps {
  records: PublishRecordDto[];
  loading: boolean;
  empty: ReactNode;
  onSelect?: (record: PublishRecordDto) => void;
}

/** 发布记录通用表格（内容表现 / 发布分析共用；缺失字段显示 —，不填 0）。 */
export function RecordsTable({ records, loading, empty, onSelect }: RecordsTableProps) {
  return (
    <Table<PublishRecordDto>
      columns={[
        {
          key: "title",
          title: "标题",
          render: (record) => (
            <span className="font-medium">
              {record.title || <span className="text-muted-foreground">—</span>}
            </span>
          ),
        },
        {
          key: "platform_id",
          title: "平台",
          render: (record) => record.platform_id || <span className="text-muted-foreground">—</span>,
        },
        {
          key: "creator_account_id",
          title: "账号",
          render: (record) =>
            record.creator_account_id || <span className="text-muted-foreground">—</span>,
        },
        {
          key: "publish_status",
          title: "状态",
          render: (record) => <PublishStatusBadge status={record.publish_status} />,
        },
        {
          key: "published_at",
          title: "发布时间",
          render: (record) => <TimeText date={record.published_at} absolute />,
        },
        {
          key: "caption",
          title: "文案",
          render: (record) =>
            record.caption ? (
              <span className="line-clamp-2 max-w-xs text-muted-foreground">{record.caption}</span>
            ) : (
              <span className="text-muted-foreground">—</span>
            ),
        },
      ]}
      data={records}
      rowKey={(record) => record.id}
      loading={loading}
      onRowClick={onSelect}
      empty={empty}
    />
  );
}
