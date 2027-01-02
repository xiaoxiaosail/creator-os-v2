import { useMemo, useState } from "react";
import { useParams } from "react-router-dom";
import { useQueryClient } from "@tanstack/react-query";
import { describeError } from "../../../../shared/api";
import { useIpcMutation, useIpcQuery } from "../../../../shared/hooks";
import {
  Badge,
  Button,
  Checkbox,
  EmptyState,
  ErrorState,
  Input,
  MoneyDisplay,
  Select,
  Skeleton,
  Textarea,
  useToast,
} from "../../../../shared/ui";
import { AssetPicker } from "../../../../widgets/AssetPicker/AssetPicker";
import { formatDurationMs } from "../../../../features/assets/asset-data";
import {
  CURRENCY_OPTIONS,
  PRODUCTION_STATUS_OPTIONS,
  PRODUCTION_TYPE_OPTIONS,
  PRODUCTION_KEYS,
  VERSION_TYPE_OPTIONS,
  createRecord,
  createVersion,
  fetchRecord,
  fetchRecords,
  parseCostMinor,
  productionStatusLabel,
  productionTypeLabel,
  updateRecord,
  currencySymbol,
  versionTypeLabel,
  type ProductionRecordDto,
  type ProductionVersionDto,
} from "../../../../features/production/production-data";
import { ProductionAssetChip } from "./ProductionAssetChip";

/** 记录编辑草稿（时长按秒录入、成本按元录入，落库换算为毫秒 / 最小货币单位）。 */
interface RecordDraft {
  status: string;
  shootingDate: string;
  location: string;
  needsRetake: boolean;
  durationSec: string;
  costText: string;
  currencyCode: string;
  notes: string;
}

function draftFromRecord(record: ProductionRecordDto): RecordDraft {
  return {
    status: record.production_status,
    shootingDate: record.shooting_date ?? "",
    location: record.location ?? "",
    needsRetake: record.needs_retake,
    durationSec: record.duration_ms != null ? String(record.duration_ms / 1000) : "",
    costText: record.cost_minor != null ? String(record.cost_minor / 100) : "",
    currencyCode: record.currency_code ?? "CNY",
    notes: record.notes ?? "",
  };
}

interface RecordEditorPanelProps {
  record: ProductionRecordDto;
  versions: ProductionVersionDto[];
  activeVersionId: string | null;
  onVersionChange: (versionId: string) => void;
  onSave: (draft: RecordDraft) => void;
  onAddVersion: (assetIds: string[], versionType: string, changeSummary: string) => void;
}

/**
 * 右侧记录编辑面板：草稿随选中记录在挂载时初始化（按 record.id 作为 key 重置），
 * 不在父级用 effect 回填，避免级联渲染。
 */
function RecordEditorPanel({
  record,
  versions,
  activeVersionId,
  onVersionChange,
  onSave,
  onAddVersion,
}: RecordEditorPanelProps) {
  const [draft, setDraft] = useState<RecordDraft>(() => draftFromRecord(record));
  const [pickerOpen, setPickerOpen] = useState(false);
  const [newVersionType, setNewVersionType] = useState<string>("edit");
  const [changeSummary, setChangeSummary] = useState("");

  const activeVersion = useMemo(
    () => versions.find((version) => version.id === activeVersionId) ?? versions[versions.length - 1] ?? null,
    [versions, activeVersionId],
  );

  const versionOptions = versions.map((version) => ({
    value: version.id,
    label: `v${version.version_number} · ${versionTypeLabel(version.version_type)}`,
  }));

  return (
    <>
      <div className="flex flex-wrap items-center gap-2">
        <h2 className="text-sm font-medium text-foreground">
          {productionTypeLabel(record.production_type)} · 记录 {record.shooting_date ?? ""}
        </h2>
        <Badge variant="neutral">{productionStatusLabel(record.production_status)}</Badge>
        {record.needs_retake ? <Badge variant="danger">待补拍</Badge> : null}
      </div>

      <div className="grid grid-cols-2 gap-3">
        <label className="flex flex-col gap-1 text-xs text-muted-foreground">
          记录状态
          <Select
            options={PRODUCTION_STATUS_OPTIONS}
            value={draft.status}
            onChange={(value) => setDraft({ ...draft, status: value ?? "planned" })}
            aria-label="记录状态"
          />
        </label>
        <label className="flex flex-col gap-1 text-xs text-muted-foreground">
          拍摄日期
          <Input
            type="date"
            value={draft.shootingDate}
            onChange={(event) => setDraft({ ...draft, shootingDate: event.target.value })}
            aria-label="拍摄日期"
          />
        </label>
        <label className="flex flex-col gap-1 text-xs text-muted-foreground">
          拍摄场景
          <Input
            value={draft.location}
            onChange={(event) => setDraft({ ...draft, location: event.target.value })}
            placeholder="—"
            aria-label="拍摄场景"
          />
        </label>
        <label className="flex flex-col gap-1 text-xs text-muted-foreground">
          制作耗时（秒）
          <Input
            type="number"
            min="0"
            step="1"
            value={draft.durationSec}
            onChange={(event) => setDraft({ ...draft, durationSec: event.target.value })}
            placeholder="缺失展示 —"
            aria-label="制作耗时（秒）"
          />
        </label>
        <label className="flex flex-col gap-1 text-xs text-muted-foreground">
          成本（元）
          <Input
            type="number"
            min="0"
            step="0.01"
            value={draft.costText}
            onChange={(event) => setDraft({ ...draft, costText: event.target.value })}
            placeholder="缺失展示 —"
            aria-label="成本金额（元）"
          />
        </label>
        <label className="flex flex-col gap-1 text-xs text-muted-foreground">
          币种
          <Select
            options={CURRENCY_OPTIONS}
            value={draft.currencyCode}
            onChange={(value) => setDraft({ ...draft, currencyCode: value ?? "CNY" })}
            aria-label="币种"
          />
        </label>
      </div>

      <label className="flex items-center gap-2 text-xs text-muted-foreground">
        <Checkbox
          checked={draft.needsRetake}
          onChange={(event) => setDraft({ ...draft, needsRetake: event.target.checked })}
          label="标记为补拍任务"
        />
      </label>

      <label className="flex flex-col gap-1 text-xs text-muted-foreground">
        制作备注
        <Textarea
          rows={3}
          value={draft.notes}
          onChange={(event) => setDraft({ ...draft, notes: event.target.value })}
          aria-label="制作备注"
        />
      </label>

      <div className="flex items-center gap-3 text-xs text-muted-foreground">
        <span>
          成本：
          <MoneyDisplay
            amount={record.cost_minor}
            currency={currencySymbol(record.currency_code)}
            minorUnit={100}
          />
        </span>
        <span>耗时：{formatDurationMs(record.duration_ms)}</span>
      </div>

      <div className="flex flex-col gap-2 border-t border-border pt-3">
        <div className="flex items-center justify-between">
          <span className="text-xs text-muted-foreground">剪辑 / 成片版本</span>
          <Button type="button" variant="secondary" size="sm" onClick={() => setPickerOpen(true)}>
            追加版本
          </Button>
        </div>
        <label className="flex flex-col gap-1 text-xs text-muted-foreground">
          版本类型
          <Select
            options={VERSION_TYPE_OPTIONS}
            value={newVersionType}
            onChange={(value) => setNewVersionType(value ?? "edit")}
            aria-label="版本类型"
          />
        </label>
        <label className="flex flex-col gap-1 text-xs text-muted-foreground">
          变更说明
          <Textarea
            rows={2}
            value={changeSummary}
            onChange={(event) => setChangeSummary(event.target.value)}
            aria-label="变更说明"
          />
        </label>
        {versions.length === 0 ? (
          <p className="text-xs text-muted-foreground">暂无版本，可关联剪辑工程或成片文件。</p>
        ) : (
          <>
            <Select
              options={versionOptions}
              value={activeVersion?.id ?? null}
              onChange={(value) => value && onVersionChange(value)}
              aria-label="切换制作版本"
            />
            {activeVersion ? (
              <div className="flex flex-col gap-2 rounded-md border border-border p-3">
                <div className="flex items-center gap-2">
                  <Badge variant="neutral">{versionTypeLabel(activeVersion.version_type)}</Badge>
                  <span className="text-xs text-muted-foreground">v{activeVersion.version_number}</span>
                  {activeVersion.restored_from_version_id ? <Badge variant="warning">由历史版本恢复</Badge> : null}
                </div>
                <ProductionAssetChip assetId={activeVersion.asset_id} />
                {activeVersion.change_summary ? (
                  <p className="text-xs text-muted-foreground">{activeVersion.change_summary}</p>
                ) : null}
              </div>
            ) : null}
          </>
        )}
      </div>

      <div className="mt-auto flex justify-end gap-2 pt-2">
        <Button type="button" onClick={() => onSave(draft)}>
          保存修改
        </Button>
      </div>

      <AssetPicker
        open={pickerOpen}
        onClose={() => setPickerOpen(false)}
        onConfirm={(assetIds) => {
          setPickerOpen(false);
          onAddVersion(assetIds, newVersionType, changeSummary);
        }}
        initialSelected={activeVersion ? [activeVersion.asset_id] : []}
        title="关联剪辑 / 成片文件"
      />
    </>
  );
}

/**
 * 项目工作台 · 制作阶段（docs/03 §4.11、docs/05 §7、docs/02 CREA-005、docs/19 §3.2.2）：
 * 拍摄计划 / 记录、剪辑版本与成片文件关联 / 预览、成本金额录入（最小货币单位换算）与版本切换。
 * 时间线 / AI 生成 / 评分预测属 P1 / 后续，本卡不实现。
 */
export function ProductionStagePage() {
  const { projectId } = useParams<{ projectId: string }>();
  const queryClient = useQueryClient();
  const toast = useToast();

  const recordsQuery = useIpcQuery(
    PRODUCTION_KEYS.records(projectId ?? ""),
    () => fetchRecords(projectId as string),
    { enabled: !!projectId },
  );
  const records = recordsQuery.data?.items ?? [];

  const [selectedRecordId, setSelectedRecordId] = useState<string | null>(null);
  const [activeVersionId, setActiveVersionId] = useState<string | null>(null);
  const [newRecordType, setNewRecordType] = useState<string>("shooting");

  const detailQuery = useIpcQuery(
    PRODUCTION_KEYS.record(selectedRecordId ?? ""),
    () => fetchRecord(selectedRecordId as string),
    { enabled: !!selectedRecordId },
  );

  const selectedRecord = detailQuery.data?.record ?? null;
  const versions = useMemo(() => detailQuery.data?.versions ?? [], [detailQuery.data]);

  const invalidateProduction = () => {
    queryClient.invalidateQueries({ queryKey: ["production"] });
  };

  const createRecordMutation = useIpcMutation((vars: Parameters<typeof createRecord>[0]) => createRecord(vars));
  const updateRecordMutation = useIpcMutation((vars: Parameters<typeof updateRecord>[0]) => updateRecord(vars));
  const createVersionMutation = useIpcMutation((vars: Parameters<typeof createVersion>[0]) => createVersion(vars));

  const handleCreateRecord = () => {
    if (!projectId) return;
    createRecordMutation.mutate(
      {
        project_id: projectId,
        production_type: newRecordType,
        production_status: "planned",
        shooting_date: null,
        location: null,
        needs_retake: false,
        duration_ms: null,
        cost_minor: null,
        currency_code: null,
        notes: null,
      },
      {
        onSuccess: (created) => {
          toast.success("已创建制作记录");
          invalidateProduction();
          setSelectedRecordId(created.record.id);
        },
        onError: (error) => toast.error(describeError(error), { description: error.trace_id || undefined }),
      },
    );
  };

  const handleSave = (draft: RecordDraft) => {
    if (!selectedRecord) return;
    const durationSec = draft.durationSec.trim();
    let durationMs: number | null = null;
    if (durationSec) {
      const seconds = Number(durationSec);
      if (!Number.isFinite(seconds) || seconds < 0) {
        toast.error("制作耗时必须为非负数");
        return;
      }
      durationMs = Math.round(seconds * 1000);
    }
    const costMinor = parseCostMinor(draft.costText);
    if (draft.costText.trim() && costMinor == null) {
      toast.error("成本金额必须为非负数");
      return;
    }
    updateRecordMutation.mutate(
      {
        id: selectedRecord.id,
        production_status: draft.status,
        shooting_date: draft.shootingDate.trim() || null,
        location: draft.location.trim() || null,
        needs_retake: draft.needsRetake,
        duration_ms: durationMs,
        cost_minor: costMinor,
        currency_code: costMinor != null ? draft.currencyCode : null,
        notes: draft.notes.trim() || null,
      },
      {
        onSuccess: () => {
          toast.success("记录已保存");
          invalidateProduction();
          void detailQuery.refetch();
        },
        onError: (error) => toast.error(describeError(error), { description: error.trace_id || undefined }),
      },
    );
  };

  const handleAddVersion = (assetIds: string[], versionType: string, changeSummary: string) => {
    if (!selectedRecord || assetIds.length === 0) return;
    const assetId = assetIds[0];
    createVersionMutation.mutate(
      {
        production_record_id: selectedRecord.id,
        asset_id: assetId,
        version_type: versionType,
        change_summary: changeSummary.trim() || null,
        restored_from_version_id: activeVersionId,
      },
      {
        onSuccess: () => {
          toast.success("已追加版本");
          invalidateProduction();
          void detailQuery.refetch();
        },
        onError: (error) => toast.error(describeError(error), { description: error.trace_id || undefined }),
      },
    );
  };

  if (recordsQuery.isPending) {
    return (
      <div className="flex h-full flex-col gap-3 p-6" aria-label="制作阶段加载中">
        <Skeleton lines={2} className="max-w-md" />
        <Skeleton variant="block" className="w-full" />
      </div>
    );
  }

  if (recordsQuery.isError) {
    const error = recordsQuery.error;
    return (
      <div className="flex h-full items-center justify-center p-6">
        <ErrorState
          code={error.code}
          message={describeError(error)}
          hint="制作记录加载失败，可重试；若对象已归档请返回项目列表。"
          retryable
          onRetry={() => void recordsQuery.refetch()}
        />
      </div>
    );
  }

  const shootingRecords = records.filter((record) => record.production_type === "shooting");
  const editingRecords = records.filter((record) => record.production_type === "editing");

  return (
    <section className="flex h-full flex-col gap-4 p-6">
      <header className="flex flex-wrap items-center gap-3">
        <div className="flex flex-col gap-1">
          <h1 className="text-xl font-semibold text-foreground">制作阶段</h1>
          <p className="max-w-3xl text-sm text-muted-foreground">
            拍摄计划与记录、剪辑版本与成片文件关联、制作耗时与成本；缺失金额 / 耗时展示 —，不填 0。
          </p>
        </div>
        <div className="ml-auto flex flex-wrap items-center gap-2">
          <Select
            options={PRODUCTION_TYPE_OPTIONS}
            value={newRecordType}
            onChange={(value) => setNewRecordType(value ?? "shooting")}
            aria-label="新建记录类型"
            className="w-36"
          />
          <Button type="button" onClick={handleCreateRecord}>
            新建记录
          </Button>
        </div>
      </header>

      {records.length === 0 ? (
        <div className="flex h-full items-center justify-center p-6">
          <EmptyState
            title="本项目还没有制作记录"
            description="先建立拍摄计划 / 记录，再追加剪辑版本与成片文件，登记制作耗时与成本。"
            action={
              <Button type="button" onClick={handleCreateRecord}>
                新建记录
              </Button>
            }
          />
        </div>
      ) : (
        <div className="flex min-h-0 flex-1 gap-4">
          <ul className="flex w-1/2 flex-col gap-2 overflow-y-auto">
            {shootingRecords.map((record) => (
              <li key={record.id}>
                <button
                  type="button"
                  onClick={() => {
                    setSelectedRecordId(record.id);
                    setActiveVersionId(null);
                  }}
                  className={`flex w-full flex-col gap-1 rounded-md border p-3 text-left ${
                    selectedRecordId === record.id
                      ? "border-primary bg-primary/5"
                      : "border-border hover:bg-muted/40"
                  }`}
                >
                  <div className="flex items-center gap-2 text-sm">
                    <span className="font-medium text-foreground">{productionTypeLabel(record.production_type)}</span>
                    <Badge variant="neutral">{productionStatusLabel(record.production_status)}</Badge>
                    {record.needs_retake ? <Badge variant="danger">待补拍</Badge> : null}
                  </div>
                  <p className="text-xs text-muted-foreground">
                    {record.location ?? "—"} · {record.shooting_date ?? "—"}
                  </p>
                  <div className="flex items-center gap-3 text-xs text-muted-foreground">
                    <span>耗时：{formatDurationMs(record.duration_ms)}</span>
                    <span>
                      成本：
                      <MoneyDisplay
                        amount={record.cost_minor}
                        currency={currencySymbol(record.currency_code)}
                        minorUnit={100}
                      />
                    </span>
                  </div>
                </button>
              </li>
            ))}
            {editingRecords.map((record) => (
              <li key={record.id}>
                <button
                  type="button"
                  onClick={() => {
                    setSelectedRecordId(record.id);
                    setActiveVersionId(null);
                  }}
                  className={`flex w-full flex-col gap-1 rounded-md border p-3 text-left ${
                    selectedRecordId === record.id
                      ? "border-primary bg-primary/5"
                      : "border-border hover:bg-muted/40"
                  }`}
                >
                  <div className="flex items-center gap-2 text-sm">
                    <span className="font-medium text-foreground">{productionTypeLabel(record.production_type)}</span>
                    <Badge variant="neutral">{productionStatusLabel(record.production_status)}</Badge>
                  </div>
                  <p className="text-xs text-muted-foreground">{record.notes ?? "—"}</p>
                  <div className="flex items-center gap-3 text-xs text-muted-foreground">
                    <span>耗时：{formatDurationMs(record.duration_ms)}</span>
                    <span>
                      成本：
                      <MoneyDisplay
                        amount={record.cost_minor}
                        currency={currencySymbol(record.currency_code)}
                        minorUnit={100}
                      />
                    </span>
                  </div>
                </button>
              </li>
            ))}
          </ul>

          <aside className="flex w-1/2 flex-col gap-3 overflow-y-auto rounded-md border border-border p-4">
            {!selectedRecord ? (
              <EmptyState title="选择记录" description="在左侧选择一条制作记录查看或编辑。" />
            ) : detailQuery.isError ? (
              <ErrorState
                code={detailQuery.error.code}
                message={describeError(detailQuery.error)}
                hint="记录详情加载失败，可重试。"
                retryable
                onRetry={() => void detailQuery.refetch()}
              />
            ) : detailQuery.isPending ? (
              <Skeleton lines={3} className="max-w-md" />
            ) : (
              <RecordEditorPanel
                key={selectedRecord.id}
                record={selectedRecord}
                versions={versions}
                activeVersionId={activeVersionId}
                onVersionChange={setActiveVersionId}
                onSave={handleSave}
                onAddVersion={handleAddVersion}
              />
            )}
          </aside>
        </div>
      )}
    </section>
  );
}
