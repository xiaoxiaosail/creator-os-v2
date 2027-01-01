import { describeError, isRetryableError } from "../../shared/api";
import { useIpcQuery } from "../../shared/hooks";
import { Card, EmptyState, ErrorState } from "../../shared/ui";
import {
  SYSTEM_KEYS,
  fetchBootstrap,
  fetchDatabaseStatus,
} from "../../features/system/system-data";
import { SystemPageHeader } from "./SystemPageHeader";

/** 关于页（docs/18 §4.3）：应用版本、数据库 Schema 版本与开源许可说明。 */
export function AboutPage() {
  const bootstrapQuery = useIpcQuery(SYSTEM_KEYS.bootstrap, fetchBootstrap);
  const statusQuery = useIpcQuery(SYSTEM_KEYS.database, fetchDatabaseStatus);

  const bootstrap = bootstrapQuery.data;
  const status = statusQuery.data;

  const error = bootstrapQuery.error ?? statusQuery.error;
  if (error) {
    return (
      <div className="flex flex-col gap-4">
        <SystemPageHeader title="关于" description="应用版本与环境摘要。" />
        <ErrorState
          message={describeError(error)}
          code={error.code}
          hint="版本信息加载失败，可重试。"
          retryable={isRetryableError(error)}
          onRetry={() => {
            void bootstrapQuery.refetch();
            void statusQuery.refetch();
          }}
        />
      </div>
    );
  }

  const stats = [
    { label: "应用版本", value: bootstrap?.app_version ?? "—" },
    { label: "数据库引擎", value: status?.engine ?? "—" },
    { label: "Schema 版本", value: status ? `v${status.schema_version}` : "—" },
    { label: "迁移记录", value: status ? String(status.migration_count) : "—" },
  ];

  return (
    <div className="flex flex-col gap-4">
      <SystemPageHeader title="关于" description="应用版本、数据库 Schema 版本与开源许可说明。" />

      <div className="grid grid-cols-2 gap-3 lg:grid-cols-4">
        {stats.map((item) => (
          <Card key={item.label} className="px-4 py-3">
            <p className="text-xs text-secondary">{item.label}</p>
            <p className="mt-1 text-base font-medium text-foreground">{item.value}</p>
          </Card>
        ))}
      </div>

      <Card header={<span className="text-sm font-medium text-foreground">开源许可</span>}>
        <EmptyState
          title="第三方开源许可清单随发布包提供"
          description="当前版本不通过本页展示完整许可证列表；发布包内附第三方开源许可声明。"
        />
      </Card>
    </div>
  );
}
