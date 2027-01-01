import { describeError, isRetryableError } from "../../shared/api";
import { useIpcQuery } from "../../shared/hooks";
import {
  Badge,
  Card,
  EmptyState,
  ErrorState,
  HelpText,
  Table,
  TimeText,
  type TableColumn,
} from "../../shared/ui";
import type { AuditLogEntry } from "../../ipc/bindings";
import {
  SYSTEM_KEYS,
  fetchAudit,
  fetchHealth,
  healthStatusMeta,
  operationStatusMeta,
} from "../../features/system/system-data";
import { SystemPageHeader } from "./SystemPageHeader";

/** MCP 页（docs/18 §4.3、docs/16 §12.1、docs/07）：健康状态、工具调用审计与接入边界说明。 */
export function McpPage() {
  const healthQuery = useIpcQuery(SYSTEM_KEYS.health, fetchHealth);
  const mcpAuditQuery = useIpcQuery(SYSTEM_KEYS.mcpAudit(1), () => fetchAudit(1, "mcp_tool", null));

  const mcpItem = healthQuery.data?.items.find((item) => item.name === "mcp");
  const auditItems = mcpAuditQuery.data?.items ?? [];

  const statusMeta = healthStatusMeta(mcpItem?.status);

  const auditColumns: TableColumn<AuditLogEntry>[] = [
    {
      key: "created_at",
      title: "时间",
      render: (row) => <TimeText date={row.created_at} absolute />,
    },
    { key: "action_type", title: "工具", render: (row) => row.action_type },
    {
      key: "resource_id",
      title: "对象",
      render: (row) => row.resource_id ?? "—",
    },
    {
      key: "operation_status",
      title: "结果",
      render: (row) => {
        const meta = operationStatusMeta(row.operation_status);
        return <Badge variant={meta.tone}>{meta.label}</Badge>;
      },
    },
    {
      key: "trace_id",
      title: "跟踪 ID",
      render: (row) => row.trace_id ?? "—",
    },
  ];

  return (
    <div className="flex flex-col gap-4">
      <SystemPageHeader
        title="MCP"
        description="MCP 服务健康状态与工具调用审计；服务配置与工具注册表由后续平台卡接入。"
      />

      {healthQuery.error ? (
        <ErrorState
          message={describeError(healthQuery.error)}
          code={healthQuery.error.code}
          hint="健康快照加载失败，可重试。"
          retryable={isRetryableError(healthQuery.error)}
          onRetry={() => void healthQuery.refetch()}
        />
      ) : (
        <Card
          header={<span className="text-sm font-medium text-foreground">服务状态</span>}
        >
          <div className="flex flex-wrap items-center gap-3 text-sm">
            <Badge variant={statusMeta.tone}>{statusMeta.label}</Badge>
            <span className="text-secondary">{mcpItem?.detail ?? "—"}</span>
            {mcpItem?.latency_ms != null ? (
              <span className="text-secondary">{mcpItem.latency_ms} ms</span>
            ) : null}
          </div>
        </Card>
      )}

      <Card header={<span className="text-sm font-medium text-foreground">接入配置</span>}>
        <div className="flex flex-col gap-3">
          <div className="flex items-center justify-between gap-4">
            <span className="text-sm text-secondary">传输方式</span>
            <Badge variant="neutral">未接入</Badge>
          </div>
          <div className="flex items-center justify-between gap-4">
            <span className="text-sm text-secondary">监听地址</span>
            <Badge variant="neutral">未接入</Badge>
          </div>
          <div className="flex items-center justify-between gap-4">
            <span className="text-sm text-secondary">访问令牌</span>
            <Badge variant="neutral">未配置（不回显）</Badge>
          </div>
          <div className="flex items-center justify-between gap-4">
            <span className="text-sm text-secondary">局域网访问</span>
            <Badge variant="neutral">未接入</Badge>
          </div>
          <HelpText text="MCP 服务配置命令将在后续平台卡接入；当前 MCP HTTP 默认仅监听本机回环地址。令牌凭据由安全存储管理，界面不回显明文（docs/16 §3.2、§4.1）。" />
        </div>
      </Card>

      <Card header={<span className="text-sm font-medium text-foreground">工具注册表</span>}>
        <EmptyState
          title="冻结工具注册表未接入本视图"
          description="17 个冻结工具及其权限矩阵由 MCP 适配器提供，待平台命令接入后在此展示。"
        />
      </Card>

      <Card header={<span className="text-sm font-medium text-foreground">工具调用记录</span>}>
        <Table
          columns={auditColumns}
          data={auditItems}
          rowKey={(row) => row.id}
          loading={mcpAuditQuery.isPending}
          empty={
            <EmptyState
              title="暂无 MCP 工具调用记录"
              description="经 MCP 适配器发起的工具调用审计会记录在这里。"
            />
          }
        />
      </Card>
    </div>
  );
}
