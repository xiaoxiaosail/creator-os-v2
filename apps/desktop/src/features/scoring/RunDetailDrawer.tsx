import { useMemo, type ReactNode } from "react";
import { describeError, isRetryableError } from "../../shared/api";
import { useIpcQuery } from "../../shared/hooks";
import {
  Button,
  Drawer,
  EmptyState,
  ErrorState,
  ScoreDisplay,
  Skeleton,
  TimeText,
} from "../../shared/ui";
import type { ScoringItemDto, ScoringRunDetailDto } from "../../ipc/bindings";
import {
  fetchRunDetail,
  formatCoverage,
  SCORING_KEYS,
} from "./scoring-data";
import {
  ConfidenceBadge,
  EvaluationStatusBadge,
  MethodBadge,
  TargetTypeBadge,
  TagBadge,
} from "./ScoringBadges";

interface RunDetailDrawerProps {
  runId: string | null;
  onClose: () => void;
  /** 发起人工复评（生成新的评分运行，不覆盖原记录）。 */
  onAdjust: (detail: ScoringRunDetailDto) => void;
}

function MetaRow({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="flex items-start justify-between gap-4 text-xs">
      <span className="shrink-0 text-muted-foreground">{label}</span>
      <span className="text-right text-foreground">{children}</span>
    </div>
  );
}

function ItemEvidence({ item, links }: { item: ScoringItemDto; links: ScoringRunDetailDto["links"] }) {
  const itemLinks = links.filter((link) => link.scoring_item_id === item.id);
  if (itemLinks.length === 0) {
    return <p className="text-xs text-muted-foreground">暂无关联证据</p>;
  }
  return (
    <ul className="flex flex-col gap-1">
      {itemLinks.map((link) => (
        <li key={link.id} className="flex flex-col gap-0.5 text-xs">
          <span className="font-mono text-muted-foreground">证据 {link.evidence_id}</span>
          {link.relevance_note ? (
            <span className="text-muted-foreground">{link.relevance_note}</span>
          ) : null}
        </li>
      ))}
    </ul>
  );
}

/**
 * 评分运行详情抽屉（docs/03 §4.9、docs/13 §5.1–§5.3、docs/20 §3.1 ScoreDisplay）：
 * 运行元信息、总分（缺失显示 —，不填 0）、维度明细、证据关联；原记录不可覆盖。
 */
export function RunDetailDrawer({ runId, onClose, onAdjust }: RunDetailDrawerProps) {
  const detailQuery = useIpcQuery(
    SCORING_KEYS.runDetail(runId ?? ""),
    () => fetchRunDetail(runId as string),
    { enabled: !!runId },
  );

  const detail = detailQuery.data ?? null;

  const dimensions = useMemo(
    () =>
      (detail?.items ?? []).map((item) => ({
        label: item.dimension_id,
        value: item.score,
      })),
    [detail?.items],
  );

  return (
    <Drawer open={!!runId} onClose={onClose} title="评分运行详情" width={480}>
      {detailQuery.isPending ? (
        <div className="flex flex-col gap-3" aria-label="评分详情加载中">
          <Skeleton lines={2} className="max-w-md" />
          <Skeleton variant="block" className="w-full" />
          <Skeleton variant="block" className="w-full" />
        </div>
      ) : detailQuery.isError ? (
        <ErrorState
          code={detailQuery.error.code}
          message={describeError(detailQuery.error)}
          hint="评分详情加载失败，可重试；若记录已被清理请返回列表刷新。"
          retryable={isRetryableError(detailQuery.error)}
          onRetry={() => void detailQuery.refetch()}
        />
      ) : !detail ? (
        <EmptyState title="未找到评分运行" description="该评分记录不存在或已被清理。" />
      ) : (
        <div className="flex flex-col gap-4">
          <div className="flex flex-col gap-2 rounded-md border border-border p-3">
            <MetaRow label="评分状态">
              <EvaluationStatusBadge status={detail.run.evaluation_status} />
            </MetaRow>
            <MetaRow label="评分方式">
              <MethodBadge method={detail.run.scoring_method} />
            </MetaRow>
            <MetaRow label="评分人">
              <TagBadge label={detail.run.scored_by} />
            </MetaRow>
            <MetaRow label="评分对象">
              <TargetTypeBadge type={detail.run.target_type} />
              <span className="ml-2 font-mono text-muted-foreground">{detail.run.target_id}</span>
            </MetaRow>
            <MetaRow label="对象版本">
              <TagBadge label={detail.run.target_version_id} />
            </MetaRow>
            <MetaRow label="模型版本">
              <span className="font-mono text-muted-foreground">{detail.run.model_version_id}</span>
            </MetaRow>
            <MetaRow label="评分时间">
              <TimeText date={detail.run.created_at} absolute />
            </MetaRow>
            {detail.run.source_run_id ? (
              <MetaRow label="来源运行">
                <span className="font-mono text-muted-foreground">{detail.run.source_run_id}</span>
              </MetaRow>
            ) : null}
          </div>

          <div className="rounded-md border border-border p-3">
            <div className="mb-2 text-xs font-medium text-muted-foreground">总分</div>
            <ScoreDisplay score={detail.run.total_score} dimensions={dimensions} />
            <div className="mt-2 text-xs text-muted-foreground">
              证据覆盖率：{formatCoverage(detail.run.evidence_coverage) ?? "—"}
            </div>
          </div>

          <div className="flex flex-col gap-2">
            <h2 className="text-sm font-medium text-foreground">
              维度明细（{detail.items.length}）
            </h2>
            {detail.items.length === 0 ? (
              <EmptyState title="暂无维度明细" description="该评分运行尚未产生维度得分。" />
            ) : (
              <ul className="flex flex-col gap-3">
                {detail.items.map((item) => (
                  <li key={item.id} className="flex flex-col gap-1.5 rounded-md border border-border p-3">
                    <div className="flex items-center gap-2">
                      <span className="font-mono text-xs text-muted-foreground">{item.dimension_id}</span>
                      <ConfidenceBadge level={item.confidence_level} />
                      <span className="ml-auto text-sm font-medium text-foreground">
                        {item.score ?? "—"}
                      </span>
                    </div>
                    <div className="flex gap-4 text-xs text-muted-foreground">
                      <span>权重：{item.weight == null ? "—" : `${Math.round(item.weight * 100)}%`}</span>
                      <span>加权分：{item.weighted_score ?? "—"}</span>
                    </div>
                    {item.explanation ? (
                      <p className="text-xs text-foreground">理由：{item.explanation}</p>
                    ) : null}
                    {item.improvement_suggestion ? (
                      <p className="text-xs text-muted-foreground">
                        改进建议：{item.improvement_suggestion}
                      </p>
                    ) : null}
                    <ItemEvidence item={item} links={detail.links} />
                  </li>
                ))}
              </ul>
            )}
          </div>

          {detail.run.source_run_id ? (
            <p className="text-xs text-muted-foreground">
              本记录由历史评分调整生成；原评分运行保留，未被覆盖。
            </p>
          ) : null}

          <div className="flex justify-end gap-2">
            <Button type="button" variant="secondary" onClick={() => onAdjust(detail)}>
              人工复评
            </Button>
          </div>
        </div>
      )}
    </Drawer>
  );
}
