/**
 * 导入素材对话框（W5-03、docs/05 §9.1 文件导入、docs/19 §4.2 导入入口）。
 *
 * 提交经 `asset_import_start` 命令（预检 → 复制 → 校验 → 完成）；表单校验在本层完成，
 * 后端命令错误在对话框内展示。原生文件选择器 / 目录导入 / 拖拽落盘命令暂未暴露（见反馈偏离项），
 * 当前以路径输入 + 存储根选择提交，不伪造选择器交互。
 */

import { useState } from "react";
import { useQueryClient } from "@tanstack/react-query";
import { describeError } from "../../shared/api";
import { useIpcMutation, useIpcQuery } from "../../shared/hooks";
import { Button, Dialog, HelpText, Input, Select } from "../../shared/ui";
import { commands } from "../../ipc/bindings";
import { ASSET_INVALIDATION_PREFIXES, ASSET_KEYS, fetchStorageRoots, MEDIA_TYPE_OPTIONS } from "./asset-data";

interface ImportAssetDialogProps {
  open: boolean;
  onClose: () => void;
}

interface ImportFormValues {
  sourcePath: string;
  rootId: string | null;
  mediaType: string | null;
}

const EMPTY_FORM: ImportFormValues = { sourcePath: "", rootId: null, mediaType: null };

export function ImportAssetDialog({ open, onClose }: ImportAssetDialogProps) {
  const queryClient = useQueryClient();
  const [values, setValues] = useState<ImportFormValues>(EMPTY_FORM);
  const [errors, setErrors] = useState<Partial<Record<keyof ImportFormValues, string>>>({});
  const [prevOpen, setPrevOpen] = useState(open);

  // 每次打开时重置表单（React 官方「prop 变化时重置状态」写法，不在 effect 内 setState）。
  if (open !== prevOpen) {
    setPrevOpen(open);
    if (open) setValues(EMPTY_FORM);
  }

  const rootsQuery = useIpcQuery(ASSET_KEYS.storageRoots, fetchStorageRoots, { enabled: open });
  const roots = rootsQuery.data?.items ?? [];
  const defaultRoot = roots.find((root) => root.is_default) ?? roots[0];
  const effectiveRootId = values.rootId ?? defaultRoot?.id ?? null;

  const startMutation = useIpcMutation(
    (payload: { target_storage_id: string; source_path: string; media_type: string | null }) =>
      commands.assetImportStart(payload),
    {
      invalidate: { queryClient, prefixes: ASSET_INVALIDATION_PREFIXES },
      onSuccess: () => {
        setValues(EMPTY_FORM);
        onClose();
      },
    },
  );

  const validate = (): boolean => {
    const next: Partial<Record<keyof ImportFormValues, string>> = {};
    if (!values.sourcePath.trim()) next.sourcePath = "请填写源文件路径";
    if (!effectiveRootId) next.rootId = "请选择存储根";
    setErrors(next);
    return Object.keys(next).length === 0;
  };

  const submit = () => {
    if (!validate() || !effectiveRootId) return;
    startMutation.mutate({
      target_storage_id: effectiveRootId,
      source_path: values.sourcePath.trim(),
      media_type: values.mediaType,
    });
  };

  return (
    <Dialog
      open={open}
      onClose={() => {
        if (!startMutation.isPending) onClose();
      }}
      title="导入素材"
      description="将本地文件导入到所选存储根；导入过程在后台任务中执行，可在导入任务面板查看进度。"
      size="sm"
      footer={
        <>
          <Button type="button" variant="secondary" onClick={onClose} disabled={startMutation.isPending}>
            取消
          </Button>
          <Button type="button" loading={startMutation.isPending} onClick={submit}>
            开始导入
          </Button>
        </>
      }
    >
      <div className="flex flex-col gap-3">
        <div className="flex flex-col gap-1">
          <span className="text-xs text-muted-foreground">源文件路径</span>
          <Input
            value={values.sourcePath}
            onChange={(event) => setValues((prev) => ({ ...prev, sourcePath: event.target.value }))}
            placeholder="例如：D:/footage/clip-001.mp4"
            aria-label="源文件路径"
            error={Boolean(errors.sourcePath)}
          />
          <HelpText text={errors.sourcePath} error />
        </div>

        <div className="flex flex-col gap-1">
          <span className="text-xs text-muted-foreground">存储根</span>
          <Select
            options={roots.map((root) => ({ value: root.id, label: root.storage_name }))}
            value={effectiveRootId}
            onChange={(next) => setValues((prev) => ({ ...prev, rootId: next }))}
            placeholder="选择存储根"
            aria-label="选择存储根"
            error={Boolean(errors.rootId)}
          />
          <HelpText text={errors.rootId} error />
        </div>

        <div className="flex flex-col gap-1">
          <span className="text-xs text-muted-foreground">媒体类型（可选，默认按扩展名识别）</span>
          <Select
            options={MEDIA_TYPE_OPTIONS}
            value={values.mediaType}
            onChange={(next) => setValues((prev) => ({ ...prev, mediaType: next }))}
            clearable
            placeholder="自动识别"
            aria-label="选择媒体类型"
          />
        </div>

        {startMutation.error ? <p className="text-sm text-danger">{describeError(startMutation.error)}</p> : null}
      </div>
    </Dialog>
  );
}
