import { Inbox } from "lucide-react";
import { colors, fontSizes, radii, spacing } from "../shared/ui/tokens";

/**
 * 设计令牌 / 组件总览入口（docs/03 第十三章 P0「应用主框架」；本卡先展示令牌，
 * 通用组件展示由 W4-03 补入本页）。
 */
export function DesignSystemPage() {
  const colorEntries = Object.entries(colors);
  const fontSizeEntries = Object.entries(fontSizes);
  const spacingEntries = Object.entries(spacing);
  const radiusEntries = Object.entries(radii);

  return (
    <section className="flex h-full flex-col gap-6 overflow-y-auto p-6">
      <header className="flex flex-wrap items-center gap-3">
        <h1 className="text-2xl font-semibold text-foreground">设计令牌</h1>
        <span className="rounded-sm bg-primary-soft px-2 py-0.5 text-xs text-primary">
          组件总览入口
        </span>
      </header>
      <p className="max-w-3xl text-sm text-muted-foreground">
        本页集中展示当前已冻结的色彩、字号、间距与圆角令牌；通用组件示例由后续组件任务补入。
      </p>

      <section aria-label="色彩令牌" className="flex flex-col gap-3">
        <h2 className="text-lg font-semibold text-foreground">色彩</h2>
        <ul className="grid grid-cols-2 gap-3 sm:grid-cols-3 lg:grid-cols-4">
          {colorEntries.map(([name, value]) => (
            <li key={name} className="flex items-center gap-3 rounded-md border border-border p-2">
              <span
                className="h-10 w-10 shrink-0 rounded-md border border-border"
                style={{ backgroundColor: value }}
                aria-hidden="true"
              />
              <div className="min-w-0">
                <p className="truncate text-sm text-foreground">{name}</p>
                <p className="truncate text-xs text-muted-foreground">{value}</p>
              </div>
            </li>
          ))}
        </ul>
      </section>

      <section aria-label="字号令牌" className="flex flex-col gap-3">
        <h2 className="text-lg font-semibold text-foreground">字号</h2>
        <ul className="flex flex-col gap-2 rounded-md border border-border p-3">
          {fontSizeEntries.map(([name, value]) => (
            <li key={name} className="flex items-center gap-4">
              <span className="w-16 text-xs text-muted-foreground">
                {name} · {value}
              </span>
              <span style={{ fontSize: value }} className="text-foreground">
                示例文字 Creator OS
              </span>
            </li>
          ))}
        </ul>
      </section>

      <section aria-label="间距令牌" className="flex flex-col gap-3">
        <h2 className="text-lg font-semibold text-foreground">间距</h2>
        <ul className="flex flex-wrap items-center gap-4 rounded-md border border-border p-3">
          {spacingEntries.map(([name, value]) => (
            <li key={name} className="flex items-center gap-2">
              <span className="text-xs text-muted-foreground">{name}</span>
              <span className="h-4 bg-primary-soft" style={{ width: value }} aria-hidden="true" />
              <span className="text-xs text-muted-foreground">{value}</span>
            </li>
          ))}
        </ul>
      </section>

      <section aria-label="圆角令牌" className="flex flex-col gap-3">
        <h2 className="text-lg font-semibold text-foreground">圆角</h2>
        <ul className="flex flex-wrap items-center gap-4 rounded-md border border-border p-3">
          {radiusEntries.map(([name, value]) => (
            <li key={name} className="flex items-center gap-2">
              <span
                className="h-10 w-10 border border-border bg-surface-2"
                style={{ borderRadius: value }}
                aria-hidden="true"
              />
              <span className="text-xs text-muted-foreground">
                {name} · {value}
              </span>
            </li>
          ))}
        </ul>
      </section>

      <section
        aria-label="组件占位"
        className="flex flex-col items-center gap-2 rounded-lg border border-dashed border-border bg-surface p-6 text-center"
      >
        <Inbox className="h-8 w-8 text-muted-foreground" aria-hidden="true" />
        <p className="text-sm text-muted-foreground">
          基础组件库（按钮、输入框、弹层等）与示例预览由后续组件任务补入本页；当前为骨架占位。
        </p>
      </section>
    </section>
  );
}
