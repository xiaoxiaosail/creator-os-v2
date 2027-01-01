import { type InspirationDto } from "../../ipc/bindings";
import { describeError, isRetryableError } from "../../shared/api";
import { useIpcQuery } from "../../shared/hooks";
import { Banner, Button, Drawer, ErrorState, Skeleton, TimeText } from "../../shared/ui";
import { fallbackText, fetchInspiration, TOPIC_KEYS } from "./topic-data";

interface InspirationDetailDrawerProps {
  inspirationId: string | null;
  onClose: () => void;
  onConvert: (item: InspirationDto) => void;
}

/**
 * 灵感详情抽屉（docs/19 §4.1、docs/02 CREA-001）。
 * 受限动作：后端 DTO 未返回 revision，编辑 / 归档缺少乐观锁版本号，前端不调用对应命令、不硬编码版本号，
 * 待 W2 补齐 InspirationDto.revision 后放开（见本卡偏离申报）。
 */
export function InspirationDetailDrawer({ inspirationId, onClose, onConvert }: InspirationDetailDrawerProps) {
  const query = useIpcQuery(
    inspirationId ? TOPIC_KEYS.inspirationDetail(inspirationId) : ["topics", "inspiration-detail", "disabled"],
    () => fetchInspiration(inspirationId ?? ""),
    { enabled: Boolean(inspirationId) },
  );

  if (!inspirationId) return null;

  const inspiration: InspirationDto | undefined = query.data;

  return (
    <Drawer
      open
      onClose={onClose}
      title={inspiration?.title ?? "灵感详情"}
      description={inspiration ? `记录于 ${inspiration.created_at}` : undefined}
      width={420}
      footer={
        inspiration ? (
          <>
            <Button type="button" variant="secondary" disabled title="版本号未返回，编辑暂不可用">
              编辑
            </Button>
            <Button type="button" variant="danger" disabled title="版本号未返回，归档暂不可用">
              归档
            </Button>
            <Button type="button" onClick={() => onConvert(inspiration)}>
              转为选题
            </Button>
          </>
        ) : null
      }
    >
      {query.isPending ? (
        <div className="flex flex-col gap-3">
          <Skeleton lines={3} />
        </div>
      ) : query.error ? (
        <ErrorState
          message={describeError(query.error)}
          code={query.error.code}
          retryable={isRetryableError(query.error)}
          onRetry={() => void query.refetch()}
          hint="灵感详情加载失败，可重试或返回列表后重新打开。"
        />
      ) : inspiration ? (
        <div className="flex flex-col gap-4">
          <Banner
            type="warning"
            title="编辑 / 归档暂不可用"
            description="后端灵感记录未返回版本号，编辑与归档缺少乐观锁校验；待后端补齐后放开，前端未绕过版本校验。"
          />

          <dl className="grid grid-cols-2 gap-3">
            <div className="flex flex-col gap-0.5">
              <dt className="text-xs text-muted-foreground">来源类型</dt>
              <dd className="text-sm text-foreground">{fallbackText(inspiration.source_type)}</dd>
            </div>
            <div className="flex flex-col gap-0.5">
              <dt className="text-xs text-muted-foreground">采集时间</dt>
              <dd className="text-sm text-foreground">
                <TimeText date={inspiration.captured_at} />
              </dd>
            </div>
          </dl>

          <div className="flex flex-col gap-0.5">
            <dt className="text-xs text-muted-foreground">来源链接</dt>
            <dd className="text-sm text-foreground break-all">{fallbackText(inspiration.source_url)}</dd>
          </div>

          <div className="flex flex-col gap-0.5">
            <dt className="text-xs text-muted-foreground">备注 / 内容</dt>
            <dd className="text-sm text-foreground whitespace-pre-wrap">{fallbackText(inspiration.content)}</dd>
          </div>

          <dl className="grid grid-cols-2 gap-3">
            <div className="flex flex-col gap-0.5">
              <dt className="text-xs text-muted-foreground">创建时间</dt>
              <dd className="text-sm text-foreground">
                <TimeText date={inspiration.created_at} />
              </dd>
            </div>
          </dl>
        </div>
      ) : null}
    </Drawer>
  );
}
