import { History, GitCompare, RotateCcw } from "lucide-react";
import { cn } from "../../../../shared/lib/cn";
import { TimeText, Button } from "../../../../shared/ui";
import { versionSourceLabel, type ScriptVersionDto } from "../../../../features/scripts/script-data";

interface VersionPanelProps {
  versions: ScriptVersionDto[];
  currentVersionId: string | null;
  activeVersionId: string | null;
  onSelect: (versionId: string) => void;
  onRestore: (versionId: string) => void;
  onCompare: (versionId: string) => void;
}

/**
 * 文案版本历史面板（docs/03 §4.7 左列、docs/05 §7.6、docs/20 §3.2 ScriptVersionPanel）：
 * 历史版本只读预览；恢复只生成新版本，不覆盖历史。
 */
export function VersionPanel({
  versions,
  currentVersionId,
  activeVersionId,
  onSelect,
  onRestore,
  onCompare,
}: VersionPanelProps) {
  const sorted = [...versions].sort((a, b) => b.version_number - a.version_number);

  return (
    <aside className="flex w-64 flex-col gap-2 border-r border-border p-3">
      <div className="flex items-center gap-2 text-sm font-medium text-foreground">
        <History className="h-4 w-4 text-muted-foreground" aria-hidden="true" />
        版本历史
      </div>
      {sorted.length === 0 ? (
        <p className="text-xs text-muted-foreground">暂无历史版本</p>
      ) : (
        <ul className="flex flex-col gap-2 overflow-y-auto">
          {sorted.map((version) => {
            const isCurrent = version.id === currentVersionId;
            const isActive = version.id === activeVersionId;
            return (
              <li
                key={version.id}
                className={cn(
                  "rounded-md border p-2",
                  isActive ? "border-primary bg-surface-2" : "border-border bg-surface",
                )}
              >
                <button
                  type="button"
                  className="flex w-full flex-col gap-0.5 text-left"
                  onClick={() => onSelect(version.id)}
                >
                  <span className="flex items-center gap-2 text-sm text-foreground">
                    v{version.version_number}
                    {isCurrent ? (
                      <span className="rounded-sm bg-primary/10 px-1.5 text-xs text-primary">当前</span>
                    ) : null}
                  </span>
                  <span className="text-xs text-muted-foreground">
                    {versionSourceLabel(version.version_source)}
                    <TimeText date={version.created_at} absolute />
                  </span>
                  {version.change_summary ? (
                    <span className="line-clamp-2 text-xs text-secondary">{version.change_summary}</span>
                  ) : null}
                </button>
                {!isCurrent ? (
                  <div className="mt-2 flex gap-1">
                    <Button type="button" variant="ghost" size="sm" onClick={() => onCompare(version.id)}>
                      <GitCompare className="h-3.5 w-3.5" aria-hidden="true" />
                      对比
                    </Button>
                    <Button type="button" variant="ghost" size="sm" onClick={() => onRestore(version.id)}>
                      <RotateCcw className="h-3.5 w-3.5" aria-hidden="true" />
                      恢复
                    </Button>
                  </div>
                ) : null}
              </li>
            );
          })}
        </ul>
      )}
    </aside>
  );
}
