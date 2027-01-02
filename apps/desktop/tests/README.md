# apps/desktop/tests/ 前端测试目录

> 前端测试分层：单元 / 组件就近放在 `src/**/*.test.ts(x)`；本目录放跨页面的可访问性守卫与截图回归基线资产。

## 目录

| 路径 | 类型 | 执行方式 | 说明 |
|-|-|-|-|
| `a11y/a11y-source.test.ts` | 源码静态守卫（Vitest / jsdom） | `pnpm test` | 调用方代码按钮可访问名称、表单控件标签关联、`type="button"`、IconButton aria-label 约束 |
| `a11y/controls-a11y.test.tsx` | 组件渲染用例（Vitest / jsdom） | `pnpm test` | P0 基础控件的角色、可访问名称、选中 / 校验 / 开关状态语义与焦点圈选样式 |
| `visual-baseline/capture.mjs` | Playwright Chromium 采集脚本 | 验收环境手动执行（见下） | P0 页面 × 两档视口截图基线采集 |
| `visual-baseline/README.md` | 基线定义与走查口径 | — | 页面 / 视口 / 状态矩阵、差异口径、证据边界 |

## 命令

- 单测 / 组件 / 可访问性守卫：`pnpm --filter @creator-os/desktop test`（CI 双 job 均执行）。
- 截图基线采集：见 `visual-baseline/README.md` §2；CI 不启动浏览器，截图产物不入库。

## 边界

- 不在本目录提交构建产物、`node_modules/`、`dist/`、数据库与截图 PNG（根 `.gitignore` 已覆盖）。
- 不引用尚未落地的业务模块；测试只对已合并代码与冻结契约编写。
- 可访问性细则遵循 `docs/20` §1.3 / §5 / §6、`docs/03` §14、`docs/19` §9。
