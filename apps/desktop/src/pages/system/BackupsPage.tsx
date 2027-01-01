import { useState } from "react";
import { useQueryClient } from "@tanstack/react-query";
import { describeError, isRetryableError } from "../../shared/api";
import { useIpcMutation, useIpcQuery } from "../../shared/hooks";
import {
  Badge,
  Banner,
  Button,
  Card,
  Checkbox,
  Dialog,
  EmptyState,
  ErrorState,
  Input,
  Pagination,
  Select,
  Table,
  TimeText,
  type TableColumn,
} from "../../shared/ui";
import { useToast } from "../../shared/ui";
import type {
  AppError,
  BackupCreateInput,
  BackupRecordEntry,
  RestoreObject,
} from "../../ipc/bindings";
import {
  BACKUP_SCOPE_OPTIONS,
  SYSTEM_KEYS,
  SYSTEM_PAGE_SIZE,
  backupScopeLabel,
  backupStatusMeta,
  createBackup,
  executeRestore,
  fetchBackups,
  fetchRestorePreview,
  formatSize,
} from "../../features/system/system-data";
import { SystemPageHeader } from "./SystemPageHeader";

/** 备份与恢复页（docs/03 §5.13、docs/16 §10、docs/05 §10.9、docs/18 §4.3）。 */
export function BackupsPage() {
  const queryClient = useQueryClient();
  const toast = useToast();
  const [page, setPage] = useState(1);
  const backupsQuery = useIpcQuery(SYSTEM_KEYS.backups(page), () => fetchBackups(page));

  const [createOpen, setCreateOpen] = useState(false);
  const [scope, setScope] = useState(BACKUP_SCOPE_OPTIONS[0].value);
  const [reason, setReason] = useState("");
  const [retentionDays, setRetentionDays] = useState("");

  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [step, setStep] = useState<"preview" | "confirm">("preview");
  const [acknowledged, setAcknowledged] = useState(false);
  const [restartRequired, setRestartRequired] = useState(false);

  const reportError = (error: AppError) =>
    toast.error(describeError(error), { description: error.trace_id ?? undefined });

  const createMutation = useIpcMutation((input: BackupCreateInput) => createBackup(input), {
    invalidate: { queryClient, prefixes: [SYSTEM_KEYS.backupsList] },
    onSuccess: () => {
      toast.success("备份任务已创建");
      closeCreate();
    },
  });

  const previewQuery = useIpcQuery(
    SYSTEM_KEYS.restorePreview(selectedId ?? "empty"),
    () => fetchRestorePreview(selectedId as string),
    { enabled: selectedId !== null, retry: false },
  );

  const restoreMutation = useIpcMutation((id: string) => executeRestore(id), {
    invalidate: { queryClient, prefixes: [SYSTEM_KEYS.backupsList] },
    onSuccess: (data) => {
      if (data.restart_required) setRestartRequired(true);
      toast.success("恢复完成");
      closeRestore();
    },
  });

  function closeCreate() {
    setCreateOpen(false);
    setReason("");
    setRetentionDays("");
    setScope(BACKUP_SCOPE_OPTIONS[0].value);
  }

  function openRestore(id: string) {
    setSelectedId(id);
    setStep("preview");
    setAcknowledged(false);
  }

  function closeRestore() {
    setSelectedId(null);
    setStep("preview");
    setAcknowledged(false);
  }

  function submitCreate() {
    const retentionParsed = retentionDays.trim() === "" ? null : Number(retentionDays);
    const retentionValid =
      retentionParsed !== null && Number.isFinite(retentionParsed) && retentionParsed > 0;
    createMutation.mutate(
      {
        scope,
        reason: reason.trim() === "" ? null : reason.trim(),
        retention_days: retentionValid ? retentionParsed : null,
      },
      { onError: reportError },
    );
  }

  const selectedBackup = (backupsQuery.data?.items ?? []).find((item) => item.id === selectedId);
  const preview = previewQuery.data;

  const columns: TableColumn<BackupRecordEntry>[] = [
    {
      key: "created_at",
      title: "创建时间",
      render: (row) => <TimeText date={row.created_at} absolute />,
    },
    {
      key: "scope",
      title: "范围",
      render: (row) => backupScopeLabel(row.backup_scope),
    },
    {
      key: "backup_size",
      title: "大小",
      render: (row) => formatSize("backup_size" in row ? row.backup_size : null),
    },
    {
      key: "backup_status",
      title: "状态",
      render: (row) => {
        const meta = backupStatusMeta(row.backup_status);
        return <Badge variant={meta.tone}>{meta.label}</Badge>;
      },
    },
    {
      key: "verified_at",
      title: "校验时间",
      render: (row) => <TimeText date={row.verified_at} absolute />,
    },
    {
      key: "schema_version",
      title: "Schema 版本",
      render: (row) => (row.database_schema_version != null ? `v${row.database_schema_version}` : "—"),
    },
  ];

  const objectColumns: TableColumn<RestoreObject>[] = [
    { key: "kind", title: "类型", render: (row) => (row.kind === "database" ? "数据库" : "素材") },
    { key: "relative_name", title: "对象", render: (row) => row.relative_name },
    {
      key: "size_bytes",
      title: "大小",
      render: (row) => formatSize("size_bytes" in row ? row.size_bytes : null),
    },
  ];

  const restoreDisabled = (row: BackupRecordEntry) => row.backup_status === "failed";

  return (
    <div className="flex flex-col gap-4">
      <SystemPageHeader
        title="备份与恢复"
        description="手动备份记录与恢复预演；恢复前系统会自动备份当前状态，可回滚到该自动备份。"
        action={
          <Button size="sm" onClick={() => setCreateOpen(true)}>
            立即备份
          </Button>
        }
      />

      {restartRequired ? (
        <Banner
          type="warning"
          title="恢复完成，需要重启应用"
          description="应用数据库连接已在恢复后失效；重启前请避免写入操作。"
        />
      ) : null}

      {backupsQuery.error ? (
        <ErrorState
          message={describeError(backupsQuery.error)}
          code={backupsQuery.error.code}
          hint="备份记录加载失败，可重试。"
          retryable={isRetryableError(backupsQuery.error)}
          onRetry={() => void backupsQuery.refetch()}
        />
      ) : (
        <Card>
          <Table
            columns={columns}
            data={backupsQuery.data?.items ?? []}
            rowKey={(row) => row.id}
            loading={backupsQuery.isPending}
            empty={
              <EmptyState
                title="暂无备份记录"
                description="当前尚未创建手动备份；可点击右上角「立即备份」生成数据库与素材快照。"
              />
            }
            rowActions={(row) => (
              <Button
                size="sm"
                variant="secondary"
                disabled={restoreDisabled(row)}
                onClick={() => openRestore(row.id)}
              >
                恢复
              </Button>
            )}
          />
          {(backupsQuery.data?.total ?? 0) > SYSTEM_PAGE_SIZE ? (
            <Pagination
              page={page}
              pageSize={SYSTEM_PAGE_SIZE}
              total={backupsQuery.data?.total ?? 0}
              onPageChange={setPage}
            />
          ) : null}
        </Card>
      )}

      {/* 创建备份对话框 */}
      <Dialog
        open={createOpen}
        onClose={closeCreate}
        title="创建备份"
        description="备份范围、保留期与原因；后台任务完成后记录会出现在上方列表。"
        footer={
          <>
            <Button variant="secondary" onClick={closeCreate}>
              取消
            </Button>
            <Button loading={createMutation.isPending} onClick={submitCreate}>
              创建备份
            </Button>
          </>
        }
      >
        <div className="flex flex-col gap-4">
          <div className="flex flex-col gap-1.5">
            <label className="text-sm text-foreground" htmlFor="backup-scope">
              备份范围
            </label>
            <Select
              aria-label="备份范围"
              options={[...BACKUP_SCOPE_OPTIONS]}
              value={scope}
              onChange={(value) => setScope(value ?? BACKUP_SCOPE_OPTIONS[0].value)}
            />
          </div>
          <div className="flex flex-col gap-1.5">
            <label className="text-sm text-foreground" htmlFor="backup-reason">
              备份原因
            </label>
            <Input
              id="backup-reason"
              placeholder="例如：迁移前 / 发布前备份"
              value={reason}
              onChange={(event) => setReason(event.target.value)}
            />
          </div>
          <div className="flex flex-col gap-1.5">
            <label className="text-sm text-foreground" htmlFor="backup-retention">
              保留天数（可选）
            </label>
            <Input
              id="backup-retention"
              type="number"
              min={1}
              placeholder="留空使用默认保留期"
              value={retentionDays}
              onChange={(event) => setRetentionDays(event.target.value)}
            />
          </div>
        </div>
      </Dialog>

      {/* 恢复预演 / 确认对话框 */}
      <Dialog
        open={selectedId !== null}
        onClose={closeRestore}
        title={step === "preview" ? "恢复预演" : "确认恢复"}
        description="恢复将覆盖当前数据库与素材；恢复前会自动备份当前状态。"
        size="lg"
        closeOnOverlay={!restoreMutation.isPending}
        footer={
          step === "preview" ? (
            <>
              <Button variant="secondary" onClick={closeRestore}>
                取消
              </Button>
              <Button
                variant="secondary"
                disabled={!acknowledged || previewQuery.isPending || previewQuery.error !== null}
                onClick={() => setStep("confirm")}
              >
                继续确认
              </Button>
            </>
          ) : (
            <>
              <Button onClick={closeRestore}>取消</Button>
              <Button
                variant="danger"
                loading={restoreMutation.isPending}
                disabled={restoreMutation.isPending}
                onClick={() =>
                  selectedId &&
                  restoreMutation.mutate(selectedId, { onError: reportError })
                }
              >
                确认恢复该备份
              </Button>
            </>
          )
        }
      >
        {previewQuery.isPending ? (
          <div className="flex flex-col gap-3" aria-label="恢复预演加载中">
            <div className="h-20 animate-pulse rounded-md bg-surface-2/50" />
          </div>
        ) : previewQuery.error ? (
          <ErrorState
            message={describeError(previewQuery.error)}
            code={previewQuery.error.code}
            hint="恢复预演失败，可重试后再继续。"
            retryable={isRetryableError(previewQuery.error)}
            onRetry={() => void previewQuery.refetch()}
          />
        ) : preview ? (
          <div className="flex flex-col gap-4">
            {selectedBackup ? (
              <div className="flex flex-wrap items-center gap-2 text-sm text-secondary">
                <span>备份时间：</span>
                <TimeText date={selectedBackup.created_at} absolute />
                <span>范围：{backupScopeLabel(selectedBackup.backup_scope)}</span>
                <Badge variant={preview.manifest_present ? "success" : "danger"}>
                  {preview.manifest_present ? "清单完整" : "清单缺失"}
                </Badge>
              </div>
            ) : null}

            <Table
              columns={objectColumns}
              data={preview.objects}
              rowKey={(row) => `${row.kind}-${row.relative_name}`}
              empty={<EmptyState title="无可替换对象" description="该备份不包含可恢复对象。" />}
            />

            {preview.risks.length > 0 ? (
              <div className="flex flex-col gap-1.5">
                <p className="text-sm font-medium text-foreground">风险提示</p>
                <ul className="list-inside list-disc text-xs text-secondary">
                  {preview.risks.map((risk) => (
                    <li key={risk}>{risk}</li>
                  ))}
                </ul>
              </div>
            ) : null}

            {step === "preview" ? (
              <Checkbox
                checked={acknowledged}
                label="我已知晓：恢复将覆盖当前数据库与素材，恢复前会自动备份当前状态，可回滚到该自动备份。"
                onChange={(event) => setAcknowledged(event.target.checked)}
              />
            ) : (
              <Banner
                type="danger"
                title="确认恢复为不可逆操作"
                description="当前数据库与素材将被该备份覆盖。恢复前系统自动生成的备份可用于回滚；请确认已备份当前需要保留的内容。"
              />
            )}
          </div>
        ) : null}
      </Dialog>
    </div>
  );
}
