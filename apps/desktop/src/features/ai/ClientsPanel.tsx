import { Badge, Card, EmptyState, HelpText } from "../../shared/ui";
import type { HealthPayload } from "../../ipc/bindings";

type HealthTone = "success" | "warning" | "danger" | "neutral" | "primary";

/** 健康项状态映射（与系统管理健康快照口径一致；未登记状态回退中性并保留原文案）。 */
const HEALTH_META: Readonly<Record<string, { tone: HealthTone; label: string }>> = {
  healthy: { tone: "success", label: "健康" },
  degraded: { tone: "warning", label: "降级" },
  unreachable: { tone: "danger", label: "不可达" },
  disabled: { tone: "neutral", label: "未启用" },
};

const HEALTH_ITEM_LABELS: Readonly<Record<string, string>> = {
  mcp: "MCP 服务",
  ai_provider: "AI 服务商",
};

function healthMeta(status: string | null | undefined): { tone: HealthTone; label: string } {
  return HEALTH_META[status ?? ""] ?? { tone: "neutral", label: status ?? "—" };
}

interface ClientsPanelProps {
  /** 健康快照 items（由页面层传入，便于聚合刷新）。 */
  healthItems: HealthPayload["items"];
}

/**
 * 外部 AI 客户端页签（docs/03 §5.12、docs/18 §4.2 `/ai`、docs/19 §7.1）：
 * 通道健康状态 + 已连接客户端 + 可用 Tools / Skills / Resources。
 * 客户端连接清单与工具注册表命令后端未交付，对应区块按数据不足显式呈现，不填充假数据。
 */
export function ClientsPanel({ healthItems }: ClientsPanelProps) {
  const itemsOf = (name: string) => healthItems.find((item) => item.name === name);

  const renderHealthRow = (name: string) => {
    const item = itemsOf(name);
    const meta = healthMeta(item?.status);
    return (
      <div className="flex items-center justify-between gap-4">
        <span className="text-sm text-secondary">{HEALTH_ITEM_LABELS[name] ?? name}</span>
        <div className="flex items-center gap-2 text-sm">
          <Badge variant={meta.tone}>{meta.label}</Badge>
          <span className="text-secondary">{item?.detail ?? "—"}</span>
          {item?.latency_ms != null ? (
            <span className="text-muted-foreground">{item.latency_ms} ms</span>
          ) : null}
        </div>
      </div>
    );
  };

  return (
    <div className="flex flex-col gap-4">
      <Card header={<span className="text-sm font-medium text-foreground">通道状态</span>}>
        <div className="flex flex-col gap-3">
          {renderHealthRow("mcp")}
          {renderHealthRow("ai_provider")}
          <HelpText text="通道健康状态来自启动健康快照；未实现的检查项返回「未启用」并注明原因，不报告为健康。" />
        </div>
      </Card>

      <Card header={<span className="text-sm font-medium text-foreground">已连接客户端</span>}>
        <EmptyState
          title="暂无已连接的外部 AI 客户端"
          description="客户端名称、版本、接入方式、最近连接时间与已用工具数，随 MCP 客户端连接清单命令接入后展示；当前不渲染占位条目。"
        />
      </Card>

      <Card header={<span className="text-sm font-medium text-foreground">可用 Tools / Skills / Resources</span>}>
        <EmptyState
          title="工具 / 技能 / 资源清单未接入本视图"
          description="冻结工具注册表、Skills 与 Resources 清单及其权限标签，待后端注册表查询命令接入后在此只读展示。"
        />
      </Card>
    </div>
  );
}
