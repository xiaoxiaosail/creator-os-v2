import { useQueryClient } from "@tanstack/react-query";
import { useSearchParams } from "react-router-dom";
import { useEventInvalidation, useIpcQuery } from "../../shared/hooks";
import { Tabs } from "../../shared/ui";
import { ActivityLogPanel } from "../../features/ai/ActivityLogPanel";
import { AI_KEYS, fetchAiHealth } from "../../features/ai/ai-data";
import { ApprovalsPanel } from "../../features/ai/ApprovalsPanel";
import { ClientsPanel } from "../../features/ai/ClientsPanel";
import { ProvidersPanel } from "../../features/ai/ProvidersPanel";
import { TasksPanel } from "../../features/ai/TasksPanel";

type TabId = "clients" | "providers" | "tasks" | "approvals" | "log";

const TAB_ITEMS: Array<{ id: TabId; label: string }> = [
  { id: "clients", label: "外部 AI 客户端" },
  { id: "providers", label: "AI 服务商与模型" },
  { id: "tasks", label: "任务与调用记录" },
  { id: "approvals", label: "操作审批" },
  { id: "log", label: "AI 操作记录" },
];

/** 审批域事件到达后失效 AI 工作台全部查询缓存（docs/09 §7.1）；事件只作失效信号。 */
const APPROVAL_EVENT_TYPES: ReadonlyArray<string> = [
  "ai.approval.created",
  "ai.approval.decided",
  "ai.approval.expired",
  "ai.approval.day_changed",
  "ai.approval.destroyed",
  "ai.approval.cancelled",
  "ai.approval.executed",
];

function normalizeTab(value: string | null): TabId {
  if (value === "providers" || value === "tasks" || value === "approvals" || value === "log") {
    return value;
  }
  return "clients";
}

/**
 * AI 工作台框架（W4-09、docs/18 §4.2 `/ai`、docs/03 §5.12、docs/19 §7.1）：
 * 五页签框架 + 任务 / 审批列表 + 审批卡与今日 / 历史分组；
 * 服务商目录、客户端连接清单、工具注册表与任务创建 / 重试操作按后续卡接入，本页签不渲染假数据。
 */
export function AiWorkbenchPage() {
  const queryClient = useQueryClient();
  const [searchParams, setSearchParams] = useSearchParams();
  const tab = normalizeTab(searchParams.get("tab"));

  const healthQuery = useIpcQuery(AI_KEYS.health, fetchAiHealth, {
    refetchOnWindowFocus: false,
  });

  useEventInvalidation(
    queryClient,
    Object.fromEntries(APPROVAL_EVENT_TYPES.map((eventType) => [eventType, [["ai"]]])),
  );

  const switchTab = (next: string) => {
    setSearchParams((prev) => {
      const nextParams = new URLSearchParams(prev);
      nextParams.set("tab", next);
      return nextParams;
    });
  };

  return (
    <section className="flex h-full flex-col gap-4 p-6">
      <header className="flex flex-col gap-1">
        <h1 className="text-2xl font-semibold text-foreground">AI 工作台</h1>
        <p className="max-w-3xl text-sm text-muted-foreground">
          集中查看外部 AI 客户端、任务与调用记录、执行前审批与操作记录；审批通过后再执行不可逆或高影响操作。
        </p>
      </header>

      <Tabs items={TAB_ITEMS} value={tab} onChange={switchTab} aria-label="AI 工作台页签" />

      <div className="flex-1 overflow-y-auto">
        {tab === "clients" ? (
          <ClientsPanel healthItems={healthQuery.data?.items ?? []} />
        ) : null}
        {tab === "providers" ? <ProvidersPanel /> : null}
        {tab === "tasks" ? <TasksPanel /> : null}
        {tab === "approvals" ? <ApprovalsPanel /> : null}
        {tab === "log" ? <ActivityLogPanel /> : null}
      </div>
    </section>
  );
}
