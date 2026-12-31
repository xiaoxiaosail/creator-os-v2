import type { Config } from "tailwindcss";
import tailwindcssAnimate from "tailwindcss-animate";

/**
 * Tailwind 主题消费设计令牌（src/shared/ui/tokens/tokens.css）。
 * 令牌的单一事实源在 tokens.css，本文件只做命名映射，不另写色值。
 */
const config: Config = {
  content: ["./index.html", "./src/**/*.{ts,tsx}"],
  theme: {
    extend: {
      colors: {
        background: "hsl(var(--color-bg))",
        surface: "hsl(var(--color-surface))",
        "surface-2": "hsl(var(--color-surface-2))",
        foreground: "hsl(var(--color-foreground))",
        secondary: "hsl(var(--color-foreground-secondary))",
        "muted-foreground": "hsl(var(--color-foreground-muted))",
        border: "hsl(var(--color-border))",
        primary: "hsl(var(--color-primary))",
        "primary-foreground": "hsl(var(--color-primary-foreground))",
        "primary-soft": "hsl(var(--color-primary-soft))",
        success: "hsl(var(--color-success))",
        warning: "hsl(var(--color-warning))",
        danger: "hsl(var(--color-danger))",
        info: "hsl(var(--color-info))",
      },
      fontSize: {
        xs: ["var(--font-size-xs)", { lineHeight: "1.4" }],
        sm: ["var(--font-size-sm)", { lineHeight: "1.4" }],
        base: ["var(--font-size-base)", { lineHeight: "1.5" }],
        lg: ["var(--font-size-lg)", { lineHeight: "1.5" }],
        xl: ["var(--font-size-xl)", { lineHeight: "1.5" }],
        "2xl": ["var(--font-size-2xl)", { lineHeight: "1.4" }],
        "3xl": ["var(--font-size-3xl)", { lineHeight: "1.3" }],
      },
      spacing: {
        1: "var(--spacing-1)",
        2: "var(--spacing-2)",
        3: "var(--spacing-3)",
        4: "var(--spacing-4)",
        5: "var(--spacing-5)",
        6: "var(--spacing-6)",
        8: "var(--spacing-8)",
        10: "var(--spacing-10)",
      },
      borderRadius: {
        sm: "var(--radius-sm)",
        md: "var(--radius-md)",
        lg: "var(--radius-lg)",
      },
      boxShadow: {
        overlay: "var(--shadow-overlay)",
      },
      width: {
        sidebar: "var(--layout-sidebar-width)",
        "sidebar-collapsed": "var(--layout-sidebar-collapsed-width)",
        panel: "var(--layout-panel-width)",
      },
      minWidth: {
        sidebar: "var(--layout-sidebar-width)",
        "sidebar-collapsed": "var(--layout-sidebar-collapsed-width)",
      },
      maxWidth: {
        panel: "var(--layout-panel-width)",
      },
    },
  },
  plugins: [tailwindcssAnimate],
};

export default config;
