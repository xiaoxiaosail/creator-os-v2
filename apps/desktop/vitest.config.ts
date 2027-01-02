import { defineConfig } from "vitest/config";
import react from "@vitejs/plugin-react";

export default defineConfig({
  plugins: [react()],
  test: {
    environment: "./src/test/environment-jsdom-signal.ts",
    globals: true,
    css: true,
  },
});
