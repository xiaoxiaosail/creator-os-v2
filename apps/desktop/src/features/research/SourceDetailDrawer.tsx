import type { ReactNode } from "react";
import { type ResearchSourceDto } from "../../ipc/bindings";
import { describeError, isRetryableError } from "../../shared/api";
import { useIpcQuery } from "../../shared/hooks";
import { Button, Drawer, ErrorState, Skeleton, TimeText } from "../../shared/ui";
import {
  EMPTY_EVIDENCE_FILTERS,
  fallbackText,
  fetchEvidence,
  fetchSource,
  RESEARCH_KEYS,
} from "./research-data";
import { GradeBadge, TagBadge, VerificationBadge } from "./ResearchBadges";

interface SourceDetailDrawerProps {
  sourceId: string | null;
  onClose: () => void;
  onEdit: (source: ResearchSourceDto) => void;
}

function DefinitionItem({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="flex flex-col gap-0.5">
      <dt className="text-xs text-muted-foreground">{label}</dt>
      <dd className="text-sm text-foreground">{children}</dd>
    </div>
  );
}

/** 研究资料详情抽屉（docs/19 §5.1：资料元数据 + 关联证据）。 */
export function SourceDetailDrawer({ sourceId, onClose, onEdit }: SourceDetailDrawerProps) {
  const sourceQuery = useIpcQuery(
    sourceId ? RESEARCH_KEYS.sourceDetail(sourceId) : ["research", "source-detail", "disabled"],
    () => fetchSource(sourceId ?? ""),
    { enabled: Boolean(sourceId) },
  );

  const evidenceQuery = useIpcQuery(
    sourceId
      ? RESEARCH_KEYS.evidence({ ...EMPTY_EVIDENCE_FILTERS, sourceId })
      : ["research", "evidence", "disabled"],
    () => fetchEvidence({ ...EMPTY_EVIDENCE_FILTERS, sourceId }, 1),
    { enabled: Boolean(sourceId) },
  );

  if (!sourceId) return null;

  const source: ResearchSourceDto | undefined = sourceQuery.data;
  const evidence = evidenceQuery.data?.items ?? [];

  return (
    <Drawer
      open
      onClose={onClose}
      title={source?.title ?? "研究资料详情"}
      description={source ? `更新于 ${source.updated_at}` : undefined}
      width={480}
      footer={
        source ? (
          <Button type="button" variant="secondary" onClick={() => onEdit(source)}>
            编辑资料
          </Button>
        ) : null
      }
    >
      {sourceQuery.isPending ? (
        <Skeleton lines={4} />
      ) : sourceQuery.error ? (
        <ErrorState
          message={describeError(sourceQuery.error)}
          code={sourceQuery.error.code}
          retryable={isRetryableError(sourceQuery.error)}
          onRetry={() => void sourceQuery.refetch()}
          hint="研究资料加载失败，可重试或返回列表后重新打开。"
        />
      ) : source ? (
        <div className="flex flex-col gap-4">
          <dl className="grid grid-cols-2 gap-3">
            <DefinitionItem label="资料类型">
              <TagBadge label={source.source_type} />
            </DefinitionItem>
            <DefinitionItem label="发表时间">
              {fallbackText(source.publication_date)}
            </DefinitionItem>
            <DefinitionItem label="作者">{fallbackText(source.author)}</DefinitionItem>
            <DefinitionItem label="发表机构">{fallbackText(source.publisher)}</DefinitionItem>
          </dl>

          <DefinitionItem label="来源链接">
            {source.source_url?.trim() ? (
              <a
                href={source.source_url.trim()}
                target="_blank"
                rel="noopener noreferrer"
                className="text-primary underline underline-offset-2"
              >
                {source.source_url.trim()}
              </a>
            ) : (
              <span className="text-muted-foreground">—</span>
            )}
          </DefinitionItem>

          <dl className="grid grid-cols-2 gap-3">
            <DefinitionItem label="DOI">{fallbackText(source.doi)}</DefinitionItem>
            <DefinitionItem label="ISBN">{fallbackText(source.isbn)}</DefinitionItem>
            <DefinitionItem label="创建时间">
              <TimeText date={source.created_at} />
            </DefinitionItem>
          </dl>

          <section className="flex flex-col gap-2">
            <h3 className="text-sm font-medium text-foreground">关联证据（{evidence.length}）</h3>
            {evidenceQuery.isPending ? (
              <Skeleton lines={2} />
            ) : evidence.length === 0 ? (
              <p className="text-xs text-muted-foreground">暂无基于本资料登记的证据。</p>
            ) : (
              <ul className="flex flex-col gap-2">
                {evidence.map((item) => (
                  <li key={item.id} className="rounded-md border border-border px-3 py-2">
                    <div className="flex items-center justify-between gap-2">
                      <GradeBadge grade={item.evidence_grade} />
                      <VerificationBadge status={item.verification_status} />
                    </div>
                    {item.methodology?.trim() ? (
                      <p className="mt-1.5 text-xs text-secondary">{item.methodology.trim()}</p>
                    ) : null}
                    {item.limitations?.trim() ? (
                      <p className="mt-1 text-xs text-muted-foreground">
                        局限：{item.limitations.trim()}
                      </p>
                    ) : null}
                  </li>
                ))}
              </ul>
            )}
          </section>
        </div>
      ) : null}
    </Drawer>
  );
}
