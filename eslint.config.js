// Creator OS 前端 ESLint 扁平配置（N-04 前端 lint 门禁）。
// 扫描范围：apps/desktop/src；生成文件 src/ipc/bindings.ts 忽略。
// M0 阶段错误级规则必须清零，警告不阻断构建；M1 代码稳定后收紧至 --max-warnings 0。

import js from "@eslint/js";
import tseslint from "typescript-eslint";
import reactHooks from "eslint-plugin-react-hooks";
import reactRefresh from "eslint-plugin-react-refresh";

export default tseslint.config(
  {
    ignores: [
      "**/node_modules/**",
      "apps/desktop/dist/**",
      "apps/desktop/src/ipc/bindings.ts",
    ],
  },
  js.configs.recommended,
  ...tseslint.configs.recommended,
  reactHooks.configs.flat.recommended,
  {
    files: ["apps/desktop/src/**/*.{ts,tsx}"],
    plugins: {
      "react-refresh": reactRefresh,
    },
    rules: {
      "react-refresh/only-export-components": [
        "warn",
        { allowConstantExport: true },
      ],
    },
  },
);
