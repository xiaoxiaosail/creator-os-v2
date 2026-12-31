# tests/ 测试目录约定

> 本目录是 Creator OS 集成测试与跨层测试用例的统一落点；单元测试随被测代码放在各 crate / 前端模块内（如 `#[cfg(test)] mod tests`、`*.test.ts`），本目录只放跨模块、集成与层间契约用例。M0 阶段为目录约定与骨架，业务用例随 M1+ 模块落地分批接入。

## 1. 层级映射（对接 `team/W8-测试与质量工程师/reports/测试计划-v1.0.md` §2.2）

| 测试层级 | 放置位置 | 执行命令 | 说明 |
|-|-|-|-|
| 单元测试 | Rust：各 crate `src/**` 内联 `#[cfg(test)]`；前端：`apps/desktop/src/**/*.test.ts(x)` | `cargo test --workspace` / `pnpm test` | 随代码库就近维护 |
| 集成测试 | 本目录 `tests/`（Rust 侧）与 `apps/desktop` 前端测试目录（Vitest 配置内） | CI 既有 Rust test / Vitest 步骤 | 独立临时 SQLite 库 + 临时文件目录 + mock Provider，用例间隔离 |
| 契约测试 | 本目录契约用例；快照/报文样例放 `fixtures/` | 随对应阶段 CI step | IPC DTO、错误信封、事件信封、MCP 工具输入输出、Provider HTTP mock |
| E2E / 流程测试 | Playwright 配置见 `apps/desktop/playwright.config.ts`；Mock IPC 层在前端测试内 | `pnpm test:e2e`（占位） | 主链路流程在 M2 W8-03 落地 |

## 2. 命名规则

- Rust 集成测试文件：`{领域}_{场景}.rs`（如 `project_creation_happy_path.rs`）；前端测试：`{领域}.test.ts(x)`。
- 用例命名：`{被测对象}_{条件}_{预期结果}`，断言描述业务意图，不描述实现细节。
- 测试数据一律来自 `fixtures/data-factory/` 工厂或 `fixtures/` 样例，禁止在测试用例内硬编码真实隐私数据、真实密钥或真实客户信息。

## 3. 隔离与清理要求

1. 每个用例使用工厂生成的独立临时 SQLite 库 / 临时文件目录，用例结束自动清理；不依赖用例执行顺序。
2. 外部依赖（Provider、MCP、NAS、网络）一律用桩/mock 替代；不在 CI 中访问真实收费 API 或真实凭据。
3. 合成数据必须带 `test_fixture` 来源标记；测试产物（截图、临时库、日志）不提交入库。

## 4. M0 现状

- 基线 `85f0d6d` 为脚手架阶段，本目录暂无业务集成用例；CI 既有 Rust/前端单测保绿（见 CI 门禁：测试计划 §3.1）。
- 工厂骨架与接线说明见 `fixtures/data-factory/README.md`；M1 接入时由对应开发窗口按卡片约定落地，W8 审查。

## 5. 禁止事项

- 不删除/跳过失败用例、不改断言掩盖缺陷、不用 `#[ignore]` 或放宽 lint 规避红灯。
- 不在测试目录提交构建产物（`target/`、`node_modules/`、`dist/`、`*.db`、截图目录）。
- 不引用尚在规划、尚未落地的业务模块；测试只对已冻结契约与已合并代码编写。
