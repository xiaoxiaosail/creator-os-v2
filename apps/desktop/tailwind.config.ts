import type { Config } from "tailwindcss";
import tailwindcssAnimate from "tailwindcss-animate";

const config: Config = {
  content: ["./index.html", "./src/**/*.{ts,tsx}"],
  theme: {
    extend: {
      colors: {
        background: "hsl(var(--color-bg))",
        surface: "hsl(var(--color-surface))",
        foreground: "hsl(var(--color-text-primary))",
        secondary: "hsl(var(--color-text-secondary))",
        "muted-foreground": "hsl(var(--color-text-muted))",
        border: "hsl(var(--color-border))",
        primary: "hsl(var(--color-primary))",
        success: "hsl(var(--color-success))",
        warning: "hsl(var(--color-warning))",
        danger: "hsl(var(--color-danger))",
        info: "hsl(var(--color-info))",
      },
      borderRadius: {
        md: "var(--radius-md)",
      },
      boxShadow: {
        overlay: "var(--shadow-overlay)",
      },
    },
  },
  plugins: [tailwindcssAnimate],
};

export default config;
