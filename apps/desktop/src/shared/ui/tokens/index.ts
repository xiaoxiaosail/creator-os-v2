/**
 * 设计令牌 TS 镜像，与 ./tokens.css 保持一一对应。
 * 依据 docs/03 §9.2/§9.3、第二章与 docs/18 §2.1。
 * 仅存放纯展示令牌，不放业务规则、不放接口调用。
 */

export const colors = {
  background: "hsl(var(--color-bg))",
  surface: "hsl(var(--color-surface))",
  surface2: "hsl(var(--color-surface-2))",
  foreground: "hsl(var(--color-foreground))",
  secondary: "hsl(var(--color-foreground-secondary))",
  mutedForeground: "hsl(var(--color-foreground-muted))",
  border: "hsl(var(--color-border))",
  borderStrong: "hsl(var(--color-border-strong))",
  primary: "hsl(var(--color-primary))",
  primaryForeground: "hsl(var(--color-primary-foreground))",
  primarySoft: "hsl(var(--color-primary-soft))",
  success: "hsl(var(--color-success))",
  warning: "hsl(var(--color-warning))",
  danger: "hsl(var(--color-danger))",
  info: "hsl(var(--color-info))",
} as const;

export type ColorToken = keyof typeof colors;

/** 字号刻度（03 §9.3：页面标题 20–24 / 区块标题 16–18 / 正文 14 / 辅助 12–13 / 表格 13–14） */
export const fontSizes = {
  xs: "12px",
  sm: "13px",
  base: "14px",
  lg: "16px",
  xl: "18px",
  "2xl": "20px",
  "3xl": "24px",
} as const;

export type FontSizeToken = keyof typeof fontSizes;

/** 间距刻度（4px 基准） */
export const spacing = {
  1: "4px",
  2: "8px",
  3: "12px",
  4: "16px",
  5: "20px",
  6: "24px",
  8: "32px",
  10: "40px",
} as const;

export type SpacingToken = keyof typeof spacing;

export const radii = {
  sm: "6px",
  md: "8px",
  lg: "12px",
} as const;

export type RadiusToken = keyof typeof radii;

/** 布局度量（03 §2.1 / 18 §2.1） */
export const layout = {
  topbarHeight: "56px",
  statusbarHeight: "28px",
  sidebarWidth: "220px",
  sidebarCollapsedWidth: "64px",
  panelWidth: "320px",
} as const;

export type LayoutToken = keyof typeof layout;
