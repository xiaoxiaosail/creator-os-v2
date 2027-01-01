import { cn } from "../../lib/cn";

export type DiffLineType = "added" | "removed" | "unchanged";

export interface DiffLine {
  type: DiffLineType;
  text: string;
}

/** 文本逐行 diff（LCS）；仅用于版本 / 字段对比展示，不做语义级合并。 */
export function computeLineDiff(oldText: string, newText: string): DiffLine[] {
  const aLines = oldText.split("\n");
  const bLines = newText.split("\n");
  const n = aLines.length;
  const m = bLines.length;

  const dp: number[][] = Array.from({ length: n + 1 }, () => Array<number>(m + 1).fill(0));
  for (let i = 1; i <= n; i += 1) {
    for (let j = 1; j <= m; j += 1) {
      dp[i][j] =
        aLines[i - 1] === bLines[j - 1] ? dp[i - 1][j - 1] + 1 : Math.max(dp[i - 1][j], dp[i][j - 1]);
    }
  }

  const result: DiffLine[] = [];
  let i = n;
  let j = m;
  while (i > 0 || j > 0) {
    if (i > 0 && j > 0 && aLines[i - 1] === bLines[j - 1]) {
      result.unshift({ type: "unchanged", text: aLines[i - 1] });
      i -= 1;
      j -= 1;
    } else if (j > 0 && (i === 0 || dp[i][j - 1] >= dp[i - 1][j])) {
      result.unshift({ type: "added", text: bLines[j - 1] });
      j -= 1;
    } else {
      result.unshift({ type: "removed", text: aLines[i - 1] });
      i -= 1;
    }
  }
  return result;
}

/** 折叠超过 threshold 行的相同片段，保留首尾各 keep 行（docs/20 §3.1 DiffViewer：折叠相同段）。 */
export function collapseUnchanged(lines: DiffLine[], threshold = 5, keep = 2): DiffLine[] {
  const out: DiffLine[] = [];
  let index = 0;
  while (index < lines.length) {
    if (lines[index].type !== "unchanged") {
      out.push(lines[index]);
      index += 1;
      continue;
    }
    let end = index;
    while (end < lines.length && lines[end].type === "unchanged") end += 1;
    const run = lines.slice(index, end);
    if (run.length > threshold) {
      out.push(...run.slice(0, keep));
      out.push({ type: "unchanged", text: `__collapsed_${run.length - keep * 2}__` });
      out.push(...run.slice(-keep));
    } else {
      out.push(...run);
    }
    index = end;
  }
  return out;
}

export interface DiffViewerProps {
  oldText: string;
  newText: string;
  /** 是否折叠相同片段，默认 true。 */
  collapse?: boolean;
  className?: string;
}

/** 文本 diff 视图（docs/20 §3.1 DiffViewer）：变更高亮 + 折叠相同段。 */
export function DiffViewer({ oldText, newText, collapse = true, className }: DiffViewerProps) {
  const raw = computeLineDiff(oldText, newText);
  const lines = collapse ? collapseUnchanged(raw) : raw;

  return (
    <div className={cn("overflow-x-auto rounded-md border border-border bg-surface p-2 font-mono text-xs", className)}>
      {lines.map((line, index) => {
        if (line.text.startsWith("__collapsed_")) {
          const count = Number(line.text.match(/\d+/)?.[0] ?? 0);
          return (
            <div key={index} className="px-2 py-1 text-muted-foreground">
              … 省略 {count} 行相同内容 …
            </div>
          );
        }
        const prefix = line.type === "added" ? "+" : line.type === "removed" ? "−" : " ";
        return (
          <div
            key={index}
            className={cn(
              "flex gap-2 px-2 py-0.5",
              line.type === "added" && "bg-success/10 text-success",
              line.type === "removed" && "bg-danger/10 text-danger",
              line.type === "unchanged" && "text-secondary",
            )}
          >
            <span aria-hidden="true" className="w-3 shrink-0">
              {prefix}
            </span>
            <span className="whitespace-pre-wrap break-all">{line.text}</span>
          </div>
        );
      })}
    </div>
  );
}
