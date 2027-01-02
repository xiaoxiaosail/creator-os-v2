# P0 页面截图回归基线

> 所属卡片：W4-11「截图回归基线与可访问性 / 响应式收尾（P0）」
> 依据：`docs/19-页面线框图规范-V1.1.md` §9.1 状态规范、§9.2 响应式；`docs/20-组件清单与状态规范-V1.1.md` §7.2 第 6 条；`docs/03-UIUX交互与界面设计规范-V1.0.md` 第十章页面状态、第十四章验收标准。

## 1. 基线矩阵

### 1.1 视口（对齐 Tauri 窗口 `1440×900`、最小 `1280×720`）

| 视口 | 用途 | 响应式行为（docs/19 §9.2） |
|-|-|-|
| 1440×900 | 基准视口 | 完整三栏：左侧导航 220px ｜ 主工作区 ｜ 右侧上下文面板 320px |
| 1280×720 | 最小窗口 | 1280–1365px 区间右侧面板默认收起、展开为浮层；<1280px 左侧导航折叠为图标（本应用最小宽度 1280，不出现 <1280 布局） |

### 1.2 P0 页面（对齐 docs/18 §2.2 导航 priority=P0）

| 路由 | 页面 | 基线文件名前缀 |
|-|-|-|
| `/` | 工作台 | `dashboard` |
| `/projects` | 内容项目列表 | `project-list` |
| `/topics` | 选题中心 | `topic-center` |
| `/assets` | 素材中心 | `asset-center` |
| `/research` | 研究中心 | `research-center` |
| `/studio` | 脚本与分镜中心 | `studio-center` |
| `/ai` | AI 工作台 | `ai-workbench` |
| `/settings` | 系统管理 | `settings` |
| `/projects/new` | 新建项目向导 | `new-project-wizard` |

### 1.3 关键状态（docs/19 §9.1、docs/03 §10）

每个页面需覆盖：**默认 / 空 / 加载 / 错误 / 数据不足**。状态由前端 Mock IPC 驱动（空列表、pending、 rejected、字段缺失），不渲染假数据；`null` 缺失值展示 `—`，不以 0 或占位填充。

## 2. 采集方式

前置：前端 dev / preview 服务已启动（默认 `http://localhost:1420`），IPC 层按验收需要接 Mock。

```bash
BASE_URL=http://localhost:1420 node apps/desktop/tests/visual-baseline/capture.mjs
```

输出到 `apps/desktop/tests/visual-baseline/baseline/<页面>-<视口>.png`。

## 3. 差异走查口径

- 页面切换不溢出、不遮挡：按钮、表格、卡片在两档视口内不出现横向溢出；表头吸顶，内容区滚动时顶部栏与阶段条保持可见（docs/19 §9.2）。
- 状态可见：空态说明原因 + 主要入口；加载态骨架 / 行内指示；错误卡展示原因与重试入口；数据不足明示缺什么，不输出伪精确结果。
- 视觉回归：改动页面样式后，与上一版基线逐张比对；布局 / 令牌 / 间距变更需在 PR 反馈中说明并更新基线。

## 4. 证据边界（不伪造截图）

- CI 的 Linux `checks and unit tests` 与 Windows `test, Tauri build and bundle` 两个 job **不启动浏览器**，本目录脚本不在 CI 门禁内执行。
- `baseline/` 目录被本目录 `.gitignore` 忽略，**截图产物不入库**；仓库内只保留基线定义（本文件）与采集脚本。
- 实际基线截图与差异比对在具备桌面浏览器的验收环境完成：W8-02 M1 独立验收 / Win11 实机走查（沿用 W0-2027-01-01-01 agent 自动化取证口径）。无浏览器环境下不生成、不提交任何占位 PNG。
