import { useMemo, useState } from "react";
import { useParams } from "react-router-dom";
import { useQueryClient } from "@tanstack/react-query";
import { ArrowDown, ArrowUp, Trash2 } from "lucide-react";
import { describeError } from "../../../../shared/api";
import { useIpcMutation, useIpcQuery } from "../../../../shared/hooks";
import {
  Badge,
  Button,
  EmptyState,
  ErrorState,
  IconButton,
  Input,
  Select,
  Skeleton,
  Textarea,
  useToast,
} from "../../../../shared/ui";
import { AssetPicker } from "../../../../widgets/AssetPicker/AssetPicker";
import { fetchScriptByProject, type ScriptDto } from "../../../../features/scripts/script-data";
import { formatDurationMs } from "../../../../features/assets/asset-data";
import {
  CAMERA_MOVE_OPTIONS,
  SHOT_SIZE_OPTIONS,
  STORYBOARD_KEYS,
  addShotAsset,
  createShot,
  createStoryboard,
  createVersion,
  deleteShot,
  fetchVersion,
  fetchVersionsByProject,
  reorderShots,
  removeShotAsset,
  storyboardStatusLabel,
  totalDuration,
  updateShot,
  type StoryboardShotDto,
} from "../../../../features/storyboards/storyboard-data";
import { ShotAssetChip } from "./ShotAssetChip";

/** 镜头编辑草稿（时长在编辑区按秒录入，落库换算为毫秒）。 */
interface ShotDraft {
  durationSec: string;
  shotSize: string | null;
  cameraMovement: string | null;
  visualDescription: string;
  voiceover: string;
  subtitle: string;
  audioNotes: string;
  location: string;
  productionNotes: string;
}

function draftFromShot(shot: StoryboardShotDto): ShotDraft {
  return {
    durationSec: shot.duration_ms != null ? String(shot.duration_ms / 1000) : "",
    shotSize: shot.shot_size ?? null,
    cameraMovement: shot.camera_movement ?? null,
    visualDescription: shot.visual_description,
    voiceover: shot.voiceover ?? "",
    subtitle: shot.subtitle ?? "",
    audioNotes: shot.audio_notes ?? "",
    location: shot.location ?? "",
    productionNotes: shot.production_notes ?? "",
  };
}

interface ShotEditorPanelProps {
  shot: StoryboardShotDto;
  onSave: (draft: ShotDraft) => void;
  onDelete: () => void;
  onRemoveAsset: (assetLinkId: string) => void;
  onOpenPicker: () => void;
}

/**
 * 右侧镜头编辑面板：草稿随选中镜头在挂载时初始化（按 shot.id 作为 key 重置），
 * 不在父级用 effect 回填，避免级联渲染。
 */
function ShotEditorPanel({ shot, onSave, onDelete, onRemoveAsset, onOpenPicker }: ShotEditorPanelProps) {
  const [draft, setDraft] = useState<ShotDraft>(() => draftFromShot(shot));

  return (
    <>
      <div className="flex items-center gap-2">
        <h2 className="text-sm font-medium text-foreground">镜 {shot.shot_number} 编辑</h2>
        <Button type="button" variant="danger" size="sm" onClick={onDelete}>
          <Trash2 className="mr-1 h-3.5 w-3.5" />
          删除镜头
        </Button>
      </div>

      <div className="grid grid-cols-2 gap-3">
        <label className="flex flex-col gap-1 text-xs text-muted-foreground">
          时长（秒）
          <Input
            type="number"
            min="0"
            step="0.1"
            value={draft.durationSec}
            onChange={(event) => setDraft({ ...draft, durationSec: event.target.value })}
            placeholder="缺失展示 —"
            aria-label="镜头时长（秒）"
          />
        </label>
        <label className="flex flex-col gap-1 text-xs text-muted-foreground">
          景别
          <Select
            options={SHOT_SIZE_OPTIONS}
            value={draft.shotSize}
            onChange={(value) => setDraft({ ...draft, shotSize: value })}
            clearable
            placeholder="景别"
            aria-label="镜头景别"
          />
        </label>
        <label className="flex flex-col gap-1 text-xs text-muted-foreground">
          运镜
          <Select
            options={CAMERA_MOVE_OPTIONS}
            value={draft.cameraMovement}
            onChange={(value) => setDraft({ ...draft, cameraMovement: value })}
            clearable
            placeholder="运镜"
            aria-label="镜头运镜"
          />
        </label>
        <label className="flex flex-col gap-1 text-xs text-muted-foreground">
          场景 / 地点
          <Input
            value={draft.location}
            onChange={(event) => setDraft({ ...draft, location: event.target.value })}
            placeholder="—"
            aria-label="场景或地点"
          />
        </label>
      </div>

      <label className="flex flex-col gap-1 text-xs text-muted-foreground">
        画面描述
        <Textarea
          rows={3}
          value={draft.visualDescription}
          onChange={(event) => setDraft({ ...draft, visualDescription: event.target.value })}
          aria-label="画面描述"
        />
      </label>
      <label className="flex flex-col gap-1 text-xs text-muted-foreground">
        口播（文案片段）
        <Textarea
          rows={2}
          value={draft.voiceover}
          onChange={(event) => setDraft({ ...draft, voiceover: event.target.value })}
          aria-label="口播文案片段"
        />
      </label>
      <label className="flex flex-col gap-1 text-xs text-muted-foreground">
        字幕
        <Input
          value={draft.subtitle}
          onChange={(event) => setDraft({ ...draft, subtitle: event.target.value })}
          placeholder="—"
          aria-label="字幕"
        />
      </label>
      <label className="flex flex-col gap-1 text-xs text-muted-foreground">
        音频备注
        <Textarea
          rows={2}
          value={draft.audioNotes}
          onChange={(event) => setDraft({ ...draft, audioNotes: event.target.value })}
          aria-label="音频备注"
        />
      </label>
      <label className="flex flex-col gap-1 text-xs text-muted-foreground">
        制作备注
        <Textarea
          rows={2}
          value={draft.productionNotes}
          onChange={(event) => setDraft({ ...draft, productionNotes: event.target.value })}
          aria-label="制作备注"
        />
      </label>

      <div className="flex flex-col gap-2">
        <div className="flex items-center justify-between">
          <span className="text-xs text-muted-foreground">参考素材</span>
          <Button type="button" variant="secondary" size="sm" onClick={onOpenPicker}>
            关联素材
          </Button>
        </div>
        {shot.assets.length === 0 ? (
          <p className="text-xs text-muted-foreground">暂无参考素材，可关联图片或视频。</p>
        ) : (
          <ul className="flex flex-col gap-2">
            {shot.assets.map((asset) => (
              <li key={asset.id} className="flex items-center gap-2">
                <ShotAssetChip assetId={asset.asset_id} usageType={asset.usage_type} />
                <IconButton
                  type="button"
                  aria-label="移除素材关联"
                  tooltip="移除"
                  variant="danger"
                  onClick={() => onRemoveAsset(asset.id)}
                >
                  <Trash2 className="h-3.5 w-3.5" />
                </IconButton>
              </li>
            ))}
          </ul>
        )}
      </div>

      <div className="mt-auto flex justify-end gap-2 pt-2">
        <Button type="button" onClick={() => onSave(draft)}>
          保存修改
        </Button>
      </div>
    </>
  );
}

/**
 * 项目工作台 · 分镜阶段（docs/03 §4.8、docs/05 §7.8、docs/19 §3.2.4）：
 * 版本切换 / 镜头网格（排序、新增、删除）/ 右侧编辑面板 / 镜头关联素材与文案片段；
 * 素材缺失或离线显式占位不报错；可基于历史版本恢复生成新版本。
 * 时间线视图、AI 生成分镜、分镜评分、版本对比属 P1 / 后续，本卡不实现。
 */
export function StoryboardStagePage() {
  const { projectId } = useParams<{ projectId: string }>();
  const queryClient = useQueryClient();
  const toast = useToast();

  // 文案聚合根：仅用于首个分镜创建时定位当前文案版本（分镜必须挂在文案版本下）。
  const scriptQuery = useIpcQuery<ScriptDto | null>(
    ["scripts", "by-project", projectId ?? ""],
    () => fetchScriptByProject(projectId as string),
    { enabled: !!projectId },
  );
  const script = scriptQuery.data ?? null;

  const versionsQuery = useIpcQuery(
    STORYBOARD_KEYS.versions(projectId ?? ""),
    () => fetchVersionsByProject(projectId as string),
    { enabled: !!projectId },
  );
  const versions = versionsQuery.data?.items ?? [];

  const [activeVersionId, setActiveVersionId] = useState<string | null>(null);
  const [selectedShotId, setSelectedShotId] = useState<string | null>(null);
  const [pickerOpen, setPickerOpen] = useState(false);

  const activeVersion = useMemo(
    () => versions.find((v) => v.id === activeVersionId) ?? versions[0] ?? null,
    [versions, activeVersionId],
  );

  const versionQuery = useIpcQuery(
    STORYBOARD_KEYS.version(activeVersion?.id ?? ""),
    () => fetchVersion(activeVersion!.id),
    { enabled: !!activeVersion },
  );
  const shots = useMemo(() => versionQuery.data?.shots ?? [], [versionQuery.data]);

  const selectedShot = useMemo(
    () => shots.find((shot) => shot.id === selectedShotId) ?? null,
    [shots, selectedShotId],
  );

  const invalidateStoryboards = () => {
    queryClient.invalidateQueries({ queryKey: ["storyboards"] });
  };

  // -------------------------------------------------------------------------
  // 变更命令（统一经 useIpcMutation；失败归一化 AppError，toast 展示）。
  // -------------------------------------------------------------------------

  const createStoryboardMutation = useIpcMutation((vars: { projectId: string; scriptVersionId: string }) =>
    createStoryboard({ project_id: vars.projectId, script_version_id: vars.scriptVersionId }),
  );
  const createVersionMutation = useIpcMutation((vars: { projectId: string; sourceVersionId: string }) =>
    createVersion({ project_id: vars.projectId, source_version_id: vars.sourceVersionId }),
  );
  const createShotMutation = useIpcMutation((vars: Parameters<typeof createShot>[0]) => createShot(vars));
  const updateShotMutation = useIpcMutation((vars: Parameters<typeof updateShot>[0]) => updateShot(vars));
  const deleteShotMutation = useIpcMutation((vars: Parameters<typeof deleteShot>[0]) => deleteShot(vars));
  const reorderMutation = useIpcMutation((vars: Parameters<typeof reorderShots>[0]) => reorderShots(vars));
  const addAssetMutation = useIpcMutation((vars: Parameters<typeof addShotAsset>[0]) => addShotAsset(vars));
  const removeAssetMutation = useIpcMutation((id: string) => removeShotAsset(id));

  const handleCreateStoryboard = () => {
    if (!projectId) return;
    if (!script) {
      toast.error("请先在文案阶段完成文案，再创建分镜");
      return;
    }
    createStoryboardMutation.mutate(
      { projectId, scriptVersionId: script.current_version_id ?? "" },
      {
        onSuccess: () => {
          toast.success("已创建分镜");
          invalidateStoryboards();
          void versionsQuery.refetch();
        },
        onError: (error) => toast.error(describeError(error), { description: error.trace_id || undefined }),
      },
    );
  };

  const handleCreateVersion = () => {
    if (!projectId || !activeVersion) return;
    createVersionMutation.mutate(
      { projectId, sourceVersionId: activeVersion.id },
      {
        onSuccess: () => {
          toast.success("已基于当前版本生成新版本");
          invalidateStoryboards();
          void versionsQuery.refetch();
        },
        onError: (error) => toast.error(describeError(error), { description: error.trace_id || undefined }),
      },
    );
  };

  const handleAddShot = () => {
    if (!activeVersion) return;
    const nextNumber = shots.reduce((max, shot) => Math.max(max, shot.shot_number), 0) + 1;
    createShotMutation.mutate(
      {
        storyboard_version_id: activeVersion.id,
        shot_number: nextNumber,
        visual_description: "新镜头",
        duration_ms: null,
        shot_size: null,
        camera_movement: null,
        voiceover: null,
        subtitle: null,
        audio_notes: null,
        location: null,
        production_notes: null,
      },
      {
        onSuccess: (created) => {
          toast.success("已新增镜头");
          invalidateStoryboards();
          setSelectedShotId(created.id);
          void versionQuery.refetch();
        },
        onError: (error) => toast.error(describeError(error), { description: error.trace_id || undefined }),
      },
    );
  };

  const handleMoveShot = (index: number, direction: -1 | 1) => {
    if (!activeVersion) return;
    const target = index + direction;
    if (target < 0 || target >= shots.length) return;
    const shotIds = shots.map((shot) => shot.id);
    [shotIds[index], shotIds[target]] = [shotIds[target], shotIds[index]];
    reorderMutation.mutate(
      {
        storyboard_version_id: activeVersion.id,
        expected_revision: activeVersion.revision,
        shot_ids: shotIds,
      },
      {
        onSuccess: () => {
          invalidateStoryboards();
          void versionQuery.refetch();
        },
        onError: (error) => toast.error(describeError(error), { description: error.trace_id || undefined }),
      },
    );
  };

  const handleSaveShot = (draft: ShotDraft) => {
    if (!selectedShot || !activeVersion) return;
    const durationText = draft.durationSec.trim();
    let durationMs: number | null = null;
    if (durationText) {
      const seconds = Number(durationText);
      if (!Number.isFinite(seconds) || seconds <= 0) {
        toast.error("镜头时长必须为正数");
        return;
      }
      durationMs = Math.round(seconds * 1000);
    }
    const trimOrNull = (value: string) => value.trim() || null;
    updateShotMutation.mutate(
      {
        id: selectedShot.id,
        expected_revision: activeVersion.revision,
        duration_ms: durationMs,
        shot_size: draft.shotSize,
        camera_movement: draft.cameraMovement,
        visual_description: draft.visualDescription.trim() || "未命名镜头",
        voiceover: trimOrNull(draft.voiceover),
        subtitle: trimOrNull(draft.subtitle),
        audio_notes: trimOrNull(draft.audioNotes),
        location: trimOrNull(draft.location),
        production_notes: trimOrNull(draft.productionNotes),
      },
      {
        onSuccess: () => {
          toast.success("镜头已保存");
          invalidateStoryboards();
          void versionQuery.refetch();
        },
        onError: (error) => toast.error(describeError(error), { description: error.trace_id || undefined }),
      },
    );
  };

  const handleDeleteShot = () => {
    if (!selectedShot || !activeVersion) return;
    const index = shots.findIndex((shot) => shot.id === selectedShot.id);
    deleteShotMutation.mutate(
      { id: selectedShot.id, expected_revision: activeVersion.revision },
      {
        onSuccess: () => {
          toast.success("镜头已删除");
          const next = shots[index + 1] ?? shots[index - 1] ?? null;
          setSelectedShotId(next?.id ?? null);
          invalidateStoryboards();
          void versionQuery.refetch();
        },
        onError: (error) => toast.error(describeError(error), { description: error.trace_id || undefined }),
      },
    );
  };

  const handleConfirmAssets = (assetIds: string[]) => {
    if (!selectedShot) return;
    const existing = selectedShot.assets.map((asset) => asset.asset_id);
    const fresh = assetIds.filter((assetId) => !existing.includes(assetId));
    setPickerOpen(false);
    if (fresh.length === 0) return;
    Promise.all(
      fresh.map((assetId) =>
        addAssetMutation.mutateAsync({ shot_id: selectedShot.id, asset_id: assetId }),
      ),
    )
      .then(() => {
        toast.success("素材已关联");
        invalidateStoryboards();
        void versionQuery.refetch();
      })
      .catch((error) => toast.error(describeError(error), { description: error.trace_id || undefined }));
  };

  const handleRemoveAsset = (assetLinkId: string) => {
    removeAssetMutation.mutate(assetLinkId, {
      onSuccess: () => {
        toast.success("已移除素材关联");
        invalidateStoryboards();
        void versionQuery.refetch();
      },
      onError: (error) => toast.error(describeError(error), { description: error.trace_id || undefined }),
    });
  };

  // -------------------------------------------------------------------------
  // 渲染分支
  // -------------------------------------------------------------------------

  if (versionsQuery.isPending) {
    return (
      <div className="flex h-full flex-col gap-3 p-6" aria-label="分镜阶段加载中">
        <Skeleton lines={2} className="max-w-md" />
        <Skeleton variant="block" className="w-full" />
      </div>
    );
  }

  if (versionsQuery.isError) {
    const error = versionsQuery.error;
    return (
      <div className="flex h-full items-center justify-center p-6">
        <ErrorState
          code={error.code}
          message={describeError(error)}
          hint="分镜加载失败，可重试；若对象已归档请返回项目列表。"
          retryable
          onRetry={() => void versionsQuery.refetch()}
        />
      </div>
    );
  }

  if (versions.length === 0) {
    return (
      <div className="flex h-full items-center justify-center p-6">
        <EmptyState
          title="本项目还没有分镜"
          description={
            script
              ? "基于当前文案拆分镜头，编排景别、运镜、画面描述、口播字幕与参考素材。"
              : "请先在文案阶段完成文案；分镜需要挂在当前文案版本下。"
          }
          action={
            <Button type="button" onClick={handleCreateStoryboard} disabled={!script}>
              创建分镜
            </Button>
          }
        />
      </div>
    );
  }

  const versionOptions = versions.map((version) => ({
    value: version.id,
    label: `v${version.version_number} · ${storyboardStatusLabel(version.storyboard_status)}`,
  }));
  const total = totalDuration(shots);

  return (
    <section className="flex h-full flex-col gap-4 p-6">
      <header className="flex flex-wrap items-center gap-3">
        <div className="flex flex-col gap-1">
          <h1 className="text-xl font-semibold text-foreground">分镜阶段</h1>
          <p className="max-w-3xl text-sm text-muted-foreground">
            按镜头编排景别、运镜、画面描述、口播字幕与参考素材；总时长按各镜头时长自动汇总。
          </p>
        </div>
        <div className="ml-auto flex flex-wrap items-center gap-2">
          <Select
            options={versionOptions}
            value={activeVersion?.id ?? null}
            onChange={(value) => value && setActiveVersionId(value)}
            aria-label="切换分镜版本"
            className="w-44"
          />
          <Button type="button" variant="secondary" onClick={handleCreateVersion}>
            基于当前版本新建版本
          </Button>
          <Button type="button" onClick={handleAddShot}>
            新增镜头
          </Button>
        </div>
      </header>

      <div className="flex items-center gap-3 text-xs text-muted-foreground">
        <span>镜头数：{shots.length}</span>
        <span>总时长：{formatDurationMs(total)}</span>
        {activeVersion?.restored_from_version_id ? <span>由历史版本恢复生成</span> : null}
      </div>

      {versionQuery.isError ? (
        <ErrorState
          code={versionQuery.error.code}
          message={describeError(versionQuery.error)}
          hint="分镜版本加载失败，可重试。"
          retryable
          onRetry={() => void versionQuery.refetch()}
        />
      ) : versionQuery.isPending ? (
        <Skeleton lines={3} className="max-w-md" />
      ) : shots.length === 0 ? (
        <EmptyState
          title="暂无镜头"
          description="新增第一个镜头，编排画面描述、口播字幕与参考素材。"
          action={
            <Button type="button" onClick={handleAddShot}>
              新增镜头
            </Button>
          }
        />
      ) : (
        <div className="flex min-h-0 flex-1 gap-4">
          <ul className="flex w-1/2 flex-col gap-2 overflow-y-auto">
            {shots.map((shot, index) => (
              <li key={shot.id}>
                <button
                  type="button"
                  onClick={() => setSelectedShotId(shot.id)}
                  className={`flex w-full flex-col gap-1 rounded-md border p-3 text-left ${
                    selectedShotId === shot.id
                      ? "border-primary bg-primary/5"
                      : "border-border hover:bg-muted/40"
                  }`}
                >
                  <div className="flex items-center gap-2 text-sm">
                    <span className="font-medium text-foreground">镜 {shot.shot_number}</span>
                    <Badge variant="neutral">{formatDurationMs(shot.duration_ms)}</Badge>
                    <span className="text-xs text-muted-foreground">{shot.shot_size ?? "—"}</span>
                    <span className="text-xs text-muted-foreground">{shot.camera_movement ?? "—"}</span>
                    <span className="ml-auto flex items-center gap-1">
                      <IconButton
                        type="button"
                        aria-label={`上移镜头 ${shot.shot_number}`}
                        tooltip="上移"
                        disabled={index === 0}
                        onClick={(event) => {
                          event.stopPropagation();
                          handleMoveShot(index, -1);
                        }}
                      >
                        <ArrowUp className="h-3.5 w-3.5" />
                      </IconButton>
                      <IconButton
                        type="button"
                        aria-label={`下移镜头 ${shot.shot_number}`}
                        tooltip="下移"
                        disabled={index === shots.length - 1}
                        onClick={(event) => {
                          event.stopPropagation();
                          handleMoveShot(index, 1);
                        }}
                      >
                        <ArrowDown className="h-3.5 w-3.5" />
                      </IconButton>
                    </span>
                  </div>
                  <p className="text-sm text-foreground">{shot.visual_description}</p>
                  {shot.voiceover ? <p className="text-xs text-muted-foreground">口播：{shot.voiceover}</p> : null}
                  {shot.assets.length > 0 ? (
                    <div className="flex flex-wrap gap-2">
                      {shot.assets.map((asset) => (
                        <ShotAssetChip key={asset.id} assetId={asset.asset_id} usageType={asset.usage_type} />
                      ))}
                    </div>
                  ) : null}
                </button>
              </li>
            ))}
          </ul>

          <aside className="flex w-1/2 flex-col gap-3 overflow-y-auto rounded-md border border-border p-4">
            {!selectedShot ? (
              <EmptyState title="选择镜头" description="在左侧选择一个镜头查看或编辑。" />
            ) : (
              <ShotEditorPanel
                key={selectedShot.id}
                shot={selectedShot}
                onSave={handleSaveShot}
                onDelete={handleDeleteShot}
                onRemoveAsset={handleRemoveAsset}
                onOpenPicker={() => setPickerOpen(true)}
              />
            )}
          </aside>
        </div>
      )}

      <AssetPicker
        open={pickerOpen}
        onClose={() => setPickerOpen(false)}
        onConfirm={handleConfirmAssets}
        initialSelected={selectedShot?.assets.map((asset) => asset.asset_id) ?? []}
        title="关联镜头素材"
      />
    </section>
  );
}
