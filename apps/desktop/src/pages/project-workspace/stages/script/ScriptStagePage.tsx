import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useBlocker, useParams } from "react-router-dom";
import { useQueryClient } from "@tanstack/react-query";
import { describeError } from "../../../../shared/api";
import { useIpcMutation, useIpcQuery } from "../../../../shared/hooks";
import { readStorage, writeStorage } from "../../../../shared/lib/storage";
import { Banner, Button, Dialog, EmptyState, ErrorState, Skeleton, useToast } from "../../../../shared/ui";
import { commands, type AppError, type CompareScriptVersionDto } from "../../../../ipc/bindings";
import { docToPlainText, parseDoc, plainTextToDocJson } from "../../../../features/scripts/doc-json";
import {
  SCRIPT_KEYS,
  compareVersions,
  fetchScriptByProject,
  fetchVersions,
  restoreVersion,
  scriptStatusLabel,
  versionSourceLabel,
  type ScriptDto,
  type ScriptVersionDto,
} from "../../../../features/scripts/script-data";
import { ScriptEditorFields, EMPTY_DRAFT_FIELDS, type SaveStatus } from "./ScriptEditorFields";
import { VersionPanel } from "./VersionPanel";
import { ScriptCompareView } from "./ScriptCompareView";

/** 右侧辅助面板开关持久化键（docs/05 §13.5：面板开关按页面记忆）。 */
const PANEL_OPEN_KEY = "workspace.script.panel.open";

function readPanelOpen(): boolean {
  return readStorage(PANEL_OPEN_KEY) !== "0";
}

function fieldsFromVersion(version: ScriptVersionDto) {
  return {
    title: version.title,
    opening: docToPlainText(parseDoc(version.opening)),
    body: docToPlainText(parseDoc(version.body)),
    ending: docToPlainText(parseDoc(version.ending)),
    callToAction: docToPlainText(parseDoc(version.call_to_action)),
    publishCaption: docToPlainText(parseDoc(version.publish_caption)),
  };
}

/**
 * 项目工作台 · 文案阶段（docs/03 §4.7、docs/05 §7.4/§7.6/§7.7/§8.8、docs/18 §3.1、docs/19 §3.2.3）：
 * 左版本历史 / 中编辑区 / 右辅助面板；自动保存防抖与状态常驻；版本只读预览、对比、恢复生成新版本；
 * 离开未保存保护（应用内跳转 useBlocker + 关闭/刷新 beforeunload）；不静默覆盖原稿或历史版本。
 */
export function ScriptStagePage() {
  const { projectId } = useParams<{ projectId: string }>();
  const queryClient = useQueryClient();
  const toast = useToast();

  const scriptQuery = useIpcQuery<ScriptDto | null>(
    SCRIPT_KEYS.detail(projectId ?? ""),
    () => fetchScriptByProject(projectId as string),
    { enabled: !!projectId },
  );

  const script = scriptQuery.data ?? null;
  const versionsQuery = useIpcQuery<ScriptVersionDto[]>(
    SCRIPT_KEYS.versions(script?.id ?? ""),
    () => fetchVersions(script!.id),
    { enabled: !!script?.id },
  );
  const versions = useMemo(() => versionsQuery.data ?? [], [versionsQuery.data]);
  const currentVersionId = script?.current_version_id ?? null;
  const scriptId = script?.id ?? projectId ?? "new";

  const [activeVersionId, setActiveVersionId] = useState<string | null>(null);
  const [fields, setFields] = useState(EMPTY_DRAFT_FIELDS);
  const [hashtags, setHashtags] = useState<string[]>([]);
  const [status, setStatus] = useState<SaveStatus>("idle");
  const [lastSavedAt, setLastSavedAt] = useState<Date | null>(null);
  const [baseline, setBaseline] = useState<{ fields: typeof EMPTY_DRAFT_FIELDS; hashtags: string[] } | null>(null);
  const [compareTargetId, setCompareTargetId] = useState<string | null>(null);
  const [rightPanelOpen, setRightPanelOpen] = useState(readPanelOpen);
  const timerRef = useRef<ReturnType<typeof setTimeout> | null>(null);

  const currentVersion = useMemo(() => {
    if (versions.length === 0) return null;
    return versions.find((v) => v.id === currentVersionId) ?? versions[0];
  }, [versions, currentVersionId]);

  // 首次加载：以当前版本初始化编辑区与基线快照（查询结果异步到达，种子态只能在挂载后回填）。
  /* eslint-disable react-hooks/set-state-in-effect */
  useEffect(() => {
    if (!currentVersion || baseline) return;
    const next = fieldsFromVersion(currentVersion);
    setFields(next);
    setHashtags(currentVersion.hashtags);
    setBaseline({ fields: next, hashtags: currentVersion.hashtags });
  }, [currentVersion, baseline]);
  /* eslint-enable react-hooks/set-state-in-effect */

  const isDirty = useMemo(() => {
    if (!baseline) return false;
    return (
      JSON.stringify(fields) !== JSON.stringify(baseline.fields) ||
      JSON.stringify(hashtags) !== JSON.stringify(baseline.hashtags)
    );
  }, [fields, hashtags, baseline]);

  const activeVersion = useMemo(() => {
    if (!activeVersionId) return currentVersion;
    return versions.find((v) => v.id === activeVersionId) ?? currentVersion;
  }, [activeVersionId, versions, currentVersion]);

  const readOnly = activeVersionId !== null && activeVersionId !== currentVersionId;

  const invalidateScript = useCallback(() => {
    queryClient.invalidateQueries({ queryKey: ["scripts"] });
  }, [queryClient]);

  // -------------------------------------------------------------------------
  // 持久化：提交为新版本（显式保存 / Ctrl+S）；草稿副本走本地恢复副本。
  // -------------------------------------------------------------------------

  const createMutation = useIpcMutation((payload: Parameters<typeof commands.scriptCreate>[0]) =>
    commands.scriptCreate(payload),
  );
  const versionMutation = useIpcMutation(
    (payload: Parameters<typeof commands.scriptVersionCreate>[0]) => commands.scriptVersionCreate(payload),
  );
  const restoreMutation = useIpcMutation((vars: { id: string; sourceVersionId: string }) =>
    restoreVersion(vars.id, vars.sourceVersionId),
  );

  const persist = useCallback(async (): Promise<boolean> => {
    setStatus("saving");
    const rich = {
      opening: plainTextToDocJson(fields.opening),
      body: plainTextToDocJson(fields.body),
      ending: plainTextToDocJson(fields.ending),
      call_to_action: plainTextToDocJson(fields.callToAction),
      publish_caption: plainTextToDocJson(fields.publishCaption),
    };
    try {
      if (script) {
        await versionMutation.mutateAsync({
          script_id: script.id,
          expected_revision: script.revision,
          title: fields.title.trim(),
          ...rich,
          hashtags,
          version_source: "manual",
        });
      } else {
        await createMutation.mutateAsync({
          project_id: projectId as string,
          title: fields.title.trim() || "未命名文案",
          ...rich,
          hashtags,
          version_source: "manual",
        });
      }
      setStatus("idle");
      setLastSavedAt(new Date());
      setBaseline({ fields, hashtags });
      invalidateScript();
      await Promise.all([scriptQuery.refetch(), versionsQuery.refetch()]);
      return true;
    } catch (error) {
      const appError = error as AppError;
      setStatus(appError.code === "OPTIMISTIC_LOCK_FAILED" ? "conflict" : "save_failed");
      toast.error(describeError(appError), { description: appError.trace_id || undefined });
      return false;
    }
  }, [script, fields, hashtags, projectId, versionMutation, createMutation, invalidateScript, scriptQuery, versionsQuery, toast]);

  // 自动保存防抖：停止输入 800ms 写本地恢复副本；失焦立即落本地副本。
  const flushLocalCopy = useCallback(() => {
    writeStorage(`script.draft.${scriptId}`, JSON.stringify({ fields, hashtags }));
    setLastSavedAt(new Date());
  }, [fields, hashtags, scriptId]);

  useEffect(() => {
    if (readOnly || status === "saving") return;
    if (timerRef.current) clearTimeout(timerRef.current);
    timerRef.current = setTimeout(() => flushLocalCopy(), 800);
    return () => {
      if (timerRef.current) clearTimeout(timerRef.current);
    };
  }, [fields, hashtags, readOnly, status, flushLocalCopy]);

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === "s") {
        event.preventDefault();
        if (!readOnly) void persist();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [persist, readOnly]);

  // -------------------------------------------------------------------------
  // 版本切换 / 对比 / 恢复
  // -------------------------------------------------------------------------

  const handleSelectVersion = (versionId: string) => {
    setActiveVersionId(versionId);
    const version = versions.find((v) => v.id === versionId);
    if (version) {
      const next = fieldsFromVersion(version);
      setFields(next);
      setHashtags(version.hashtags);
      setBaseline({ fields: next, hashtags: version.hashtags });
    }
    setCompareTargetId(null);
  };

  const handleCompare = (versionId: string) => {
    setActiveVersionId(currentVersion?.id ?? null);
    setCompareTargetId(versionId);
  };

  const compareQuery = useIpcQuery<CompareScriptVersionDto>(
    SCRIPT_KEYS.compare(script?.id ?? "", currentVersion?.id ?? "", compareTargetId ?? ""),
    () => compareVersions(script!.id, currentVersion!.id, compareTargetId!),
    { enabled: !!script?.id && !!currentVersion?.id && !!compareTargetId },
  );

  const handleRestore = (versionId: string) => {
    if (!script) return;
    restoreMutation.mutate(
      { id: script.id, sourceVersionId: versionId },
      {
        onSuccess: () => {
          toast.success("已从历史版本生成新版本");
          invalidateScript();
          void Promise.all([scriptQuery.refetch(), versionsQuery.refetch()]);
        },
        onError: (error: AppError) => toast.error(describeError(error)),
      },
    );
  };

  // -------------------------------------------------------------------------
  // 离开保护：应用内跳转阻断（数据路由 useBlocker）+ 关闭 / 刷新 beforeunload。
  // -------------------------------------------------------------------------

  // 离开阻断：dirty 未保存，或保存进行中 / 保存失败 / 冲突（保存过程态不允许跳转，docs/05 §7.4）。
  const shouldBlock = isDirty || status === "saving" || status === "save_failed" || status === "conflict";
  const blocker = useBlocker(shouldBlock);
  const navBlocked = blocker.state === "blocked";

  // blocker 仅在 blocked 态提供 reset / proceed（联合类型收窄），闭包内先判态再调用。
  const resetBlocker = useCallback(() => {
    if (blocker.state === "blocked") blocker.reset();
  }, [blocker]);
  const proceedBlocker = useCallback(() => {
    if (blocker.state === "blocked") blocker.proceed();
  }, [blocker]);

  // 不再需要阻断（保存成功基线已更新、回到 idle）后：若阻断弹窗处于打开态，自动回到可离开状态。
  useEffect(() => {
    if (!shouldBlock && blocker.state === "blocked") blocker.reset();
  }, [shouldBlock, blocker]);

  useEffect(() => {
    const onUnload = (event: BeforeUnloadEvent) => {
      if (isDirty) {
        event.preventDefault();
        event.returnValue = "";
      }
    };
    window.addEventListener("beforeunload", onUnload);
    return () => window.removeEventListener("beforeunload", onUnload);
  }, [isDirty]);

  // -------------------------------------------------------------------------
  // 渲染分支
  // -------------------------------------------------------------------------

  if (scriptQuery.isPending) {
    return (
      <div className="flex h-full flex-col gap-3 p-6" aria-label="文案阶段加载中">
        <Skeleton lines={2} className="max-w-md" />
        <Skeleton variant="block" className="w-full" />
      </div>
    );
  }

  if (scriptQuery.isError) {
    const error = scriptQuery.error as AppError;
    return (
      <div className="flex h-full items-center justify-center p-6">
        <ErrorState
          code={error.code}
          message={describeError(error)}
          hint="文案加载失败，可重试；若对象已归档请返回项目列表。"
          retryable
          onRetry={() => scriptQuery.refetch()}
        />
      </div>
    );
  }

  if (!script) {
    return (
      <div className="flex h-full items-center justify-center p-6">
        <EmptyState
          title="本项目还没有文案"
          description="创建文案后可分段编辑、保存版本、对比历史版本并按需恢复。"
          action={
            <Button
              type="button"
              onClick={() =>
                createMutation.mutate(
                  {
                    project_id: projectId as string,
                    title: "未命名文案",
                    opening: "",
                    body: "",
                    ending: "",
                    call_to_action: "",
                    publish_caption: "",
                    version_source: "manual",
                  },
                  {
                    onSuccess: () => {
                      toast.success("已创建文案");
                      invalidateScript();
                      void scriptQuery.refetch();
                    },
                    onError: (error: AppError) => toast.error(describeError(error)),
                  },
                )
              }
            >
              创建文案
            </Button>
          }
        />
      </div>
    );
  }

  const compareTarget = versions.find((v) => v.id === compareTargetId) ?? null;
  const showCompare = !!compareTarget && !!currentVersion && !compareQuery.isPending;

  const blockerDialog = (
    <Dialog
      open={navBlocked}
      onClose={resetBlocker}
      closeOnOverlay={false}
      title={status === "saving" ? "正在保存" : "放弃未保存的修改？"}
      description={
        status === "saving"
          ? "文案正在保存中，请稍候再离开。"
          : status === "save_failed" || status === "conflict"
            ? "保存失败，当前仍有未保存内容；可重试保存，或放弃更改并离开。"
            : "有未保存的修改，离开后当前编辑内容将不保留。"
      }
      footer={
        status === "saving" ? (
          <Button type="button" autoFocus onClick={resetBlocker}>
            继续编辑
          </Button>
        ) : (
          <>
            {status === "save_failed" || status === "conflict" ? (
              <Button type="button" variant="secondary" onClick={() => void persist()}>
                重试保存
              </Button>
            ) : null}
            <Button type="button" autoFocus onClick={resetBlocker}>
              继续编辑
            </Button>
            <Button type="button" variant="danger" onClick={proceedBlocker}>
              放弃并离开
            </Button>
          </>
        )
      }
    >
      {null}
    </Dialog>
  );

  return (
    <div className="flex h-full">
      <VersionPanel
        versions={versions}
        currentVersionId={currentVersionId}
        activeVersionId={activeVersionId}
        onSelect={handleSelectVersion}
        onRestore={handleRestore}
        onCompare={handleCompare}
      />

      <div className="flex min-w-0 flex-1 flex-col">
        {status === "conflict" ? (
          <Banner
            type="danger"
            title="存在未合并的修改"
            description="当前版本与他人 / AI 修改存在冲突，已保留双方内容，可查看差异后选择保留当前或采用对方结果生成新版本。"
            actionLabel="查看差异"
            onAction={() => compareTargetId && setCompareTargetId(compareTargetId)}
          />
        ) : null}

        {showCompare && compareQuery.data ? (
          <ScriptCompareView source={compareQuery.data.source} target={compareQuery.data.target} />
        ) : (
          <ScriptEditorFields
            fields={fields}
            hashtags={hashtags}
            readOnly={readOnly}
            status={status}
            lastSavedAt={lastSavedAt}
            dirty={isDirty}
            onChange={(field, value) => setFields((prev) => ({ ...prev, [field]: value }))}
            onHashtagsChange={setHashtags}
            onBlurField={flushLocalCopy}
            onSubmit={() => void persist()}
          />
        )}

        <div className="flex items-center gap-4 border-t border-border px-4 py-2 text-xs text-muted-foreground">
          <span>字数：{activeVersion?.plain_text ? [...activeVersion.plain_text].length : "—"}</span>
          <span>状态：{scriptStatusLabel(script.script_status)}</span>
          {activeVersion ? <span>基于版本 v{activeVersion.version_number}</span> : null}
          <button
            type="button"
            className="ml-auto text-secondary hover:text-foreground"
            onClick={() => {
              setRightPanelOpen((open) => {
                writeStorage(PANEL_OPEN_KEY, open ? "0" : "1");
                return !open;
              });
            }}
          >
            {rightPanelOpen ? "隐藏辅助面板" : "显示辅助面板"}
          </button>
        </div>
      </div>

      {rightPanelOpen ? (
        <aside className="flex w-72 flex-col gap-3 border-l border-border p-4">
          <h2 className="text-sm font-medium text-foreground">版本信息</h2>
          {activeVersion ? (
            <dl className="flex flex-col gap-2 text-xs">
              <div className="flex justify-between">
                <dt className="text-muted-foreground">版本号</dt>
                <dd>v{activeVersion.version_number}</dd>
              </div>
              <div className="flex justify-between">
                <dt className="text-muted-foreground">来源</dt>
                <dd>{versionSourceLabel(activeVersion.version_source)}</dd>
              </div>
              <div className="flex justify-between">
                <dt className="text-muted-foreground">创建时间</dt>
                <dd>{activeVersion.created_at}</dd>
              </div>
              <div className="flex justify-between gap-2">
                <dt className="text-muted-foreground">修改说明</dt>
                <dd className="text-right">{activeVersion.change_summary ?? "—"}</dd>
              </div>
            </dl>
          ) : null}
          <p className="mt-auto text-xs text-muted-foreground">
            AI 辅助创作与文案评分随后续阶段接入；本阶段不展示预测 / 评分结果。
          </p>
        </aside>
      ) : null}

      {blockerDialog}
    </div>
  );
}
