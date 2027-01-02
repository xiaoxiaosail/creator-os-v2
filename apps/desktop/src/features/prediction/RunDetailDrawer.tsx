import type { ReactNode } from "react";
import { describeError, isRetryableError } from "../../shared/api";
import { useIpcQuery } from "../../shared/hooks";
import {
  Drawer,
  EmptyState,
  ErrorState,
  Skeleton,
  TimeText,
} from "../../shared/ui";
import type { PredictionErrorDto, PredictionResultDto, PredictionRunDetailDto } from "./prediction-data";
import {
  fetchErrors,
  fetchRunDetail,
  formatConfidence,
  formatInterval,
  formatNumber,
  intervalCoveredLabel,
  PREDICTION_KEYS,
  snapshotSummary,
} from "./prediction-data";
import { PredictionStatusBadge, ScenarioBadge, TagBadge, TargetTypeBadge } from "./PredictionBadges";

interface RunDetailDrawerProps {
  runId: string | null;
  onClose: () => void;
}

function MetaRow({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="flex items-start justify-between gap-4 text-xs">
      <span className="shrink-0 text-muted-foreground">{label}</span>
      <span className="text-right text-foreground">{children}</span>
    </div>
  );
}

/** 置信度 / 概率：无校准依据时标注“未校准”，不显示虚假概率（docs/14 §4.2/§4.4）。 */
function ConfidenceCell({ result }: { result: PredictionResultDto }) {
  const confidence = formatConfidence(result.confidence_level);
  const probability = formatConfidence(result.probability);
  const shown = confidence ?? probability;
  if (!shown) return <span className="text-muted-foreground">未校准</span>;
  return <span className="text-foreground">{shown}</span>;
}

function ResultRow({ result }: { result: PredictionResultDto }) {
  const predicted = formatNumber(result.predicted_value);
  const interval = formatInterval(result.lower_bound, result.upper_bound);
  return (
    <tr className="border-t border-border">
      <td className="py-2 font-mono text-xs text-muted-foreground">{result.metric_code}</td>
      <td className="py-2">
        <ScenarioBadge scenario={result.scenario_type} />
      </td>
      <td className="py-2 text-right">
        {predicted ?? <span className="text-muted-foreground">—</span>}
      </td>
      <td className="py-2 text-right text-muted-foreground">
        {interval ?? <span className="text-muted-foreground">—</span>}
      </td>
      <td className="py-2 text-right">
        <ConfidenceCell result={result} />
      </td>
      <td className="py-2 text-right text-muted-foreground">
        <TagBadge label={result.unit} />
      </td>
    </tr>
  );
}

function ErrorRow({ error }: { error: PredictionErrorDto }) {
  const absolute = formatNumber(error.absolute_error);
  const relative = formatNumber(error.relative_error);
  const covered = intervalCoveredLabel(error.interval_covered);
  return (
    <tr className="border-t border-border">
      <td className="py-2 font-mono text-xs text-muted-foreground">{error.metric_code}</td>
      <td className="py-2 text-right">{absolute ?? <span className="text-muted-foreground">—</span>}</td>
      <td className="py-2 text-right">{relative ?? <span className="text-muted-foreground">—</span>}</td>
      <td className="py-2 text-right">{covered ?? <span className="text-muted-foreground">—</span>}</td>
      <td className="py-2 text-right text-muted-foreground">
        <TimeText date={error.calculated_at} absolute />
      </td>
    </tr>
  );
}

/**
 * 预测运行详情抽屉（docs/03 §4.10、docs/14 §4/§7、docs/20）：
 * 运行元信息、特征快照、三情景预测结果与区间、误差记录；缺失值显示 —，不填 0；
 * 无校准不显示概率 / 置信度；因素与风险提示字段未暴露，不编造文案。
 */
export function RunDetailDrawer({ runId, onClose }: RunDetailDrawerProps) {
  const detailQuery = useIpcQuery(
    PREDICTION_KEYS.runDetail(runId ?? ""),
    () => fetchRunDetail(runId as string),
    { enabled: !!runId },
  );

  const errorsQuery = useIpcQuery(
    PREDICTION_KEYS.errors(runId ?? ""),
    () => fetchErrors({ run_id: runId as string }),
    { enabled: !!runId },
  );

  const detail: PredictionRunDetailDto | null = detailQuery.data ?? null;
  const errors = errorsQuery.data ?? [];

  return (
    <Drawer open={!!runId} onClose={onClose} title="预测运行详情" width={520}>
      {detailQuery.isPending ? (
        <div className="flex flex-col gap-3" aria-label="预测详情加载中">
          <Skeleton lines={2} className="max-w-md" />
          <Skeleton variant="block" className="w-full" />
          <Skeleton variant="block" className="w-full" />
        </div>
      ) : detailQuery.isError ? (
        <ErrorState
          code={detailQuery.error.code}
          message={describeError(detailQuery.error)}
          hint="预测详情加载失败，可重试；若记录已被清理请返回列表刷新。"
          retryable={isRetryableError(detailQuery.error)}
          onRetry={() => void detailQuery.refetch()}
        />
      ) : !detail ? (
        <EmptyState title="未找到预测运行" description="该预测记录不存在或已被清理。" />
      ) : (
        <div className="flex flex-col gap-4">
          <div className="flex flex-col gap-2 rounded-md border border-border p-3">
            <MetaRow label="预测状态">
              <PredictionStatusBadge status={detail.run.prediction_status} />
            </MetaRow>
            <MetaRow label="预测对象">
              <TargetTypeBadge type={detail.run.target_type} />
              <span className="ml-2 font-mono text-muted-foreground">{detail.run.target_id}</span>
            </MetaRow>
            <MetaRow label="对象版本">
              <TagBadge label={detail.run.target_version_id} />
            </MetaRow>
            <MetaRow label="模型版本">
              <span className="font-mono text-muted-foreground">
                {detail.run.prediction_model_version_id}
              </span>
            </MetaRow>
            <MetaRow label="平台">
              <TagBadge label={detail.run.platform_id} />
            </MetaRow>
            <MetaRow label="预测时间">
              <TimeText date={detail.run.prediction_time} absolute />
            </MetaRow>
            <MetaRow label="数据截止时间">
              <TimeText date={detail.run.data_cutoff_at} absolute />
            </MetaRow>
            <MetaRow label="预测周期">
              <TagBadge label={detail.run.prediction_horizon} />
            </MetaRow>
            <MetaRow label="创建时间">
              <TimeText date={detail.run.created_at} absolute />
            </MetaRow>
          </div>

          <div className="flex flex-col gap-2 rounded-md border border-border p-3">
            <div className="text-xs font-medium text-muted-foreground">特征快照</div>
            <MetaRow label="特征 schema 版本">
              <TagBadge label={detail.snapshot?.feature_schema_version} />
            </MetaRow>
            <div className="text-xs text-muted-foreground">
              数据来源汇总：{snapshotSummary(detail.snapshot) ?? "—"}
            </div>
          </div>

          {detail.run.prediction_status === "insufficient_data" ? (
            <p className="rounded-md border border-warning/40 bg-warning/10 p-3 text-xs text-warning">
              数据不足：仅输出可预测指标，缺失指标未填 0；可补充关键特征后重新发起预测。
            </p>
          ) : null}

          <div className="flex flex-col gap-2">
            <h2 className="text-sm font-medium text-foreground">
              预测结果（{detail.results.length}）
            </h2>
            {detail.results.length === 0 ? (
              <EmptyState title="暂无预测结果" description="该预测运行尚未产生指标结果。" />
            ) : (
              <table className="w-full text-xs">
                <thead>
                  <tr className="text-muted-foreground">
                    <th className="text-left font-medium">指标</th>
                    <th className="text-left font-medium">情景</th>
                    <th className="text-right font-medium">预测值</th>
                    <th className="text-right font-medium">区间</th>
                    <th className="text-right font-medium">置信度 / 概率</th>
                    <th className="text-right font-medium">单位</th>
                  </tr>
                </thead>
                <tbody>
                  {detail.results.map((result) => (
                    <ResultRow key={result.id} result={result} />
                  ))}
                </tbody>
              </table>
            )}
          </div>

          <div className="flex flex-col gap-2">
            <h2 className="text-sm font-medium text-foreground">预测误差</h2>
            {errorsQuery.isError ? (
              <ErrorState
                code={errorsQuery.error.code}
                message={describeError(errorsQuery.error)}
                hint="误差记录加载失败，可重试。"
                retryable={isRetryableError(errorsQuery.error)}
                onRetry={() => void errorsQuery.refetch()}
              />
            ) : errors.length === 0 ? (
              <EmptyState title="暂无误差记录" description="发布后的实际表现观测接入后，在此展示预测与实际偏差。" />
            ) : (
              <table className="w-full text-xs">
                <thead>
                  <tr className="text-muted-foreground">
                    <th className="text-left font-medium">指标</th>
                    <th className="text-right font-medium">绝对误差</th>
                    <th className="text-right font-medium">相对误差</th>
                    <th className="text-right font-medium">区间覆盖</th>
                    <th className="text-right font-medium">计算时间</th>
                  </tr>
                </thead>
                <tbody>
                  {errors.map((error) => (
                    <ErrorRow key={error.id} error={error} />
                  ))}
                </tbody>
              </table>
            )}
          </div>

          <p className="text-xs text-muted-foreground">
            预测基于历史数据与模型假设，实际结果可能不同；预测记录为快照，不事后修改成更准确的结果。
          </p>
        </div>
      )}
    </Drawer>
  );
}
