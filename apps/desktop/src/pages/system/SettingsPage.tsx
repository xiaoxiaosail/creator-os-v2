import { useMemo, useState } from "react";
import { useQueryClient } from "@tanstack/react-query";
import { describeError, isRetryableError } from "../../shared/api";
import { useIpcMutation, useIpcQuery } from "../../shared/hooks";
import {
  Button,
  Card,
  EmptyState,
  ErrorState,
  HelpText,
  Select,
  Skeleton,
  Switch,
  type SelectOption,
} from "../../shared/ui";
import { useToast } from "../../shared/ui";
import type { SettingEntry } from "../../ipc/bindings";
import { LOG_LEVEL_OPTIONS, SYSTEM_KEYS, fetchSettings, updateSettings } from "../../features/system/system-data";
import { SystemPageHeader } from "./SystemPageHeader";

const THEME_OPTIONS: SelectOption[] = [
  { value: "system", label: "跟随系统" },
  { value: "light", label: "浅色" },
  { value: "dark", label: "深色" },
];

/** 偏好项定义（键名对齐 system_settings 非敏感示例键；凭据类键不在此列）。 */
const PREFERENCE_KEYS = {
  theme: "ui.theme",
  autoSave: "editor.auto_save",
  polling: "notification.polling_enabled",
  logLevel: "log.level",
} as const;

interface PreferenceState {
  theme: string;
  autoSave: boolean;
  polling: boolean;
  logLevel: string;
}

const DEFAULTS: PreferenceState = {
  theme: "system",
  autoSave: true,
  polling: true,
  logLevel: "info",
};

function boolOf(value: unknown, fallback: boolean): boolean {
  return typeof value === "boolean" ? value : fallback;
}

function stringOf(value: unknown, fallback: string): string {
  return typeof value === "string" && value.length > 0 ? value : fallback;
}

function stateFromEntries(entries: SettingEntry[] | undefined): PreferenceState {
  const map = new Map((entries ?? []).map((entry) => [entry.key, entry.value]));
  return {
    theme: stringOf(map.get(PREFERENCE_KEYS.theme), DEFAULTS.theme),
    autoSave: boolOf(map.get(PREFERENCE_KEYS.autoSave), DEFAULTS.autoSave),
    polling: boolOf(map.get(PREFERENCE_KEYS.polling), DEFAULTS.polling),
    logLevel: stringOf(map.get(PREFERENCE_KEYS.logLevel), DEFAULTS.logLevel),
  };
}

/** 基础设置页（docs/03 §5.13、docs/17 §5.1、docs/06 §4.4 偏好持久化）。 */
export function SettingsPage() {
  const queryClient = useQueryClient();
  const toast = useToast();
  const query = useIpcQuery(SYSTEM_KEYS.settings, fetchSettings);
  const [state, setState] = useState<PreferenceState>(DEFAULTS);
  const [baseline, setBaseline] = useState<PreferenceState>(DEFAULTS);

  const entries = Array.isArray(query.data) ? query.data : [];
  const [loadedSignature, setLoadedSignature] = useState<string>("");
  const signature = entries.map((entry) => `${entry.key}=${JSON.stringify(entry.value)}`).join("|");
  // 数据到达后用后端快照回填本地表单与基线；签名未变不重复重置（React 渲染期按 props 调整状态）。
  if (signature !== loadedSignature) {
    const next = stateFromEntries(entries);
    setLoadedSignature(signature);
    setState(next);
    setBaseline(next);
  }

  const dirty = useMemo(() => JSON.stringify(state) !== JSON.stringify(baseline), [state, baseline]);

  const save = useIpcMutation(
    () =>
      updateSettings([
        { key: PREFERENCE_KEYS.theme, value: state.theme },
        { key: PREFERENCE_KEYS.autoSave, value: state.autoSave },
        { key: PREFERENCE_KEYS.polling, value: state.polling },
        { key: PREFERENCE_KEYS.logLevel, value: state.logLevel },
      ]),
    {
      invalidate: { queryClient, prefixes: [SYSTEM_KEYS.settings] },
      onSuccess: () => {
        setBaseline(state);
        toast.success("偏好设置已保存");
      },
    },
  );

  const preferenceKeys = Object.values(PREFERENCE_KEYS) as string[];
  const remainingEntries = entries.filter((entry) => !preferenceKeys.includes(entry.key));

  return (
    <div className="flex flex-col gap-4">
      <SystemPageHeader
        title="基础设置"
        description="界面与运行偏好；凭据与服务商配置在对应专用页面维护，界面不回显明文。"
      />

      {query.isPending ? (
        <div className="flex flex-col gap-3" aria-label="基础设置加载中">
          <Skeleton variant="block" className="h-24" />
          <Skeleton variant="block" className="h-24" />
        </div>
      ) : query.error ? (
        <ErrorState
          message={describeError(query.error)}
          code={query.error.code}
          hint="系统设置加载失败，其他页面不受影响。"
          retryable={isRetryableError(query.error)}
          onRetry={() => void query.refetch()}
        />
      ) : (
        <>
          <Card
            header={
              <div className="flex items-center justify-between gap-3">
                <span className="text-sm font-medium text-foreground">界面与偏好</span>
                <Button
                  type="button"
                  variant="secondary"
                  size="sm"
                  disabled={!dirty || save.isPending}
                  loading={save.isPending}
                  onClick={() =>
                    save.mutate(undefined, {
                      onError: (error) =>
                        toast.error(describeError(error), { description: error.trace_id ?? undefined }),
                    })
                  }
                >
                  保存偏好
                </Button>
              </div>
            }
          >
            <div className="flex flex-col gap-4">
              <div className="flex items-center justify-between gap-4">
                <div>
                  <p className="text-sm text-foreground">界面主题</p>
                  <HelpText text="主题偏好保存后随后续版本生效；当前展示按系统默认渲染。" />
                </div>
                <Select
                  aria-label="界面主题"
                  className="w-36"
                  options={THEME_OPTIONS}
                  value={state.theme}
                  onChange={(value) => setState((prev) => ({ ...prev, theme: value ?? DEFAULTS.theme }))}
                />
              </div>

              <div className="flex items-center justify-between gap-4">
                <div>
                  <p className="text-sm text-foreground">编辑器自动保存</p>
                  <HelpText text="文案、分镜、研究报告等编辑内容停止输入后自动保存。" />
                </div>
                <Switch
                  label="编辑器自动保存"
                  checked={state.autoSave}
                  onCheckedChange={(checked) => setState((prev) => ({ ...prev, autoSave: checked }))}
                />
              </div>

              <div className="flex items-center justify-between gap-4">
                <div>
                  <p className="text-sm text-foreground">通知轮询</p>
                  <HelpText text="后台任务、审批与存储异常通知的轮询开关。" />
                </div>
                <Switch
                  label="通知轮询"
                  checked={state.polling}
                  onCheckedChange={(checked) => setState((prev) => ({ ...prev, polling: checked }))}
                />
              </div>

              <div className="flex items-center justify-between gap-4">
                <div>
                  <p className="text-sm text-foreground">日志级别</p>
                  <HelpText text="系统日志记录级别；详细调试日志需显式开启并设保留期。" />
                </div>
                <Select
                  aria-label="日志级别"
                  className="w-36"
                  options={[...LOG_LEVEL_OPTIONS]}
                  value={state.logLevel}
                  onChange={(value) => setState((prev) => ({ ...prev, logLevel: value ?? DEFAULTS.logLevel }))}
                />
              </div>
            </div>
          </Card>

          <Card header={<span className="text-sm font-medium text-foreground">其他系统设置</span>}>
            {remainingEntries.length === 0 ? (
              <EmptyState
                title="暂无其他系统设置"
                description="已保存的非敏感设置项会列在这里；凭据与令牌不进入此列表。"
              />
            ) : (
              <table className="w-full text-sm">
                <thead>
                  <tr className="border-b border-border text-left text-xs text-secondary">
                    <th className="px-3 py-2">设置键</th>
                    <th className="px-3 py-2">值</th>
                    <th className="px-3 py-2">更新时间</th>
                  </tr>
                </thead>
                <tbody>
                  {remainingEntries.map((entry) => (
                    <tr key={entry.key} className="border-b border-border last:border-b-0">
                      <td className="px-3 py-2 font-mono text-xs text-foreground">{entry.key}</td>
                      <td className="px-3 py-2 text-foreground">{JSON.stringify(entry.value)}</td>
                      <td className="px-3 py-2 text-xs text-muted-foreground">{entry.updated_at}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            )}
          </Card>
        </>
      )}
    </div>
  );
}
