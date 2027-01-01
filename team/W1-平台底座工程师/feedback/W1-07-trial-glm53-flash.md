# W1-07 交付反馈：迁移校验脚本与 PostgreSQL 映射文档（试用）

| 状态 | 版本 | 基线 commit | 审批 | 日期 |
|-|-|-|-|-|
| 已提交 PR（待审核） | v1.0 | main `a5115cb`（M1 放行令后最新） | 试用窗口交付，待 W10 审核 | 2027-01-01 |

```text
任务包：W1-07（GLM-5.3-Flash 试点）  窗口：W1 平台底座工程师
分支：w1/W1-07-trial-glm53-flash（worktree ~/projects/wt/W1-07-glm53-flash，独立于其他窗口）
固定 commit：见 PR 正文「固定 commit」（CI 全绿后回填，= PR head）
```

## 一、结论

**完成（待审核）**。在不重复造轮子、不破坏 W1-02 已有能力的前提下补齐两处缺口：

1. `scripts/check_migrations.sh` 新增 `--base <git-ref>` 模式：逐条比对已合并迁移内容的 SHA-256，改动/删除/改名已合并迁移即失败，并要求新增迁移编号大于基准最大编号；原有文件名/号段/严格递增/非空校验与逐文件 SHA-256 输出全部保留、行为不变。
2. CI `linux-check` 迁移校验 step 改为 `git fetch origin main` 后执行 `--base origin/main`，Checkout 加 `fetch-depth: 0`；PR 上改旧迁移必被 CI 拦截（windows-build 不重复该步，双绿口径不变）。
3. 新增 `docs/PostgreSQL-类型映射与兼容性检查清单.md`（V1.2.20 第 7 项交付物）：类型映射、自增/UUID、布尔、时间、JSON、FTS、迁移注意事项、12 项兼容性检查清单、当前实现盘点，与 V1.2.14–V1.2.19 及 docs/04 第 3 章一致；未改任何冻结规范。

## 二、改动文件清单与白名单核对

白名单：`scripts/` 迁移校验脚本、`docs/` 新增 PG 映射文档（不改冻结规范）、CI 校验任务、本卡反馈文件。**实际改动全部在白名单内：是。**

- `scripts/check_migrations.sh`（扩展，向下兼容：无参数时行为与 W1-02 版本一致）
- `.github/workflows/ci.yml`（仅 linux-check：Checkout 加 `fetch-depth: 0`，迁移校验 step 加 fetch + `--base origin/main`）
- `docs/PostgreSQL-类型映射与兼容性检查清单.md`（新增）
- `team/W1-平台底座工程师/feedback/W1-07-trial-glm53-flash.md`（本反馈）

未改动：`docs/01–22` 冻结规范与 `BASELINE-SHA256.txt`（`sha256sum -c` 全 OK 复核通过）、`crates/` 全部代码与迁移文件、`package.json`/`pnpm-lock.yaml`、其他窗口目录。未新增任何依赖；Node 基线 26.15.1 不变。

## 三、验收对照

| 验收标准 | 结论 | 证据 |
|-|-|-|
| CI 检测已合并迁移 checksum 变化即失败 | ✓ 本地演示 + CI step 已接入 | 见「四、拦截演示」；CI step `Migration checksum and range check` |
| 新增迁移编号在窗口号段内且递增 | ✓ | 号段/递增校验保留；新增迁移还需大于 base 最大编号（0300 越段演示被拦截） |
| PG 映射文档覆盖类型映射/自增UUID/布尔/时间/JSON/FTS/迁移注意事项，与 V1.2.14–V1.2.19 一致 | ✓ | 映射文档 §2–§8 逐节对应 |
| 故意改动旧迁移的演示被拦截并附输出 | ✓ | 见第四节，exit_code=1 |
| CI 校验通过记录 | ✓ | run （commit cc5f2f4）：Linux checks and unit tests ✓ 1m46s；Windows test, Tauri build and bundle ✓ 4m19s，两 job 全绿（https://github.com/xiaoxiaosail/creator-os-v2/actions/runs/53090587365）；本反馈回填提交后 PR head 变更，最终结论以 PR 正文固定 commit 对应的最新 run 为准 |

## 四、拦截演示（本地，worktree W1-07-glm53-flash，2027-01-01）

1) 向 `0001_bootstrap_system_settings.sql` 追加一行注释后执行 `bash scripts/check_migrations.sh --base origin/main`：

```text
::error::merged migration checksum changed: crates/infra-sqlite/migrations/0001_bootstrap_system_settings.sql
::error::  base=origin/main sha256=67621a73f4543bac5aeb02407fc72ca3cd85afee705d81324819265fb0184852
::error::  current   sha256=54b80a98a8130974eab05860e86ab041194d1a59e01c98b5b46fb93db2928fb4
::error::  已执行迁移不可修改，任何修正走新的前向迁移 (docs/04 V1.2.17)
migration immutability check FAILED against origin/main
exit_code=1
```

演示后已用 `git checkout -- <该文件>` 还原，工作区无残留。

2) 临时新增 `0300_out_of_segment.sql` 越出号段：

```text
::error::migration version 300 outside allocated segments 0001–0099 (W1) / 0100–0199 (W2) / 0200–0299 (W3): 0300_out_of_segment.sql
exit_code=1
```

演示后已删除该临时文件（仅本 worktree 临时文件清理）。

3) 正常基线输出：

```text
migration immutability check passed against origin/main: 15 merged migration(s) unchanged, 0 new migration(s)
migration checksum/numbering check passed: 15 file(s)
```

## 五、偏离申报与已知边界

1. 任务卡写分支 `w1/W1-07`、反馈文件 `feedback/W1-07.md`；本试点按派发指令使用 `w1/W1-07-trial-glm53-flash` 与 `feedback/W1-07-trial-glm53-flash.md`，PR 标题按试点格式。
2. 卡内点名「docs/22-开发实施计划shturl.c」系笔误，按实际文件 `docs/22-开发实施计划-V1.6.md` §4.1 与附录 D 执行，原文齐全，无缺件。
3. 号段校验沿用 W1-02 口径（W1/W2/W3 三段），未放开附录 D 预留的 W6 0300–0399：迁移运行器（runner.rs，白名单外）当前只接受 ≤299，先放开脚本会造成 CI 与运行时不一致；W6 卡开工时一并处理，映射文档 §10 已记录。
4. 本地仅运行 bash 校验脚本与 git 操作取证，未编译、未打包；CI 全绿后才视为验证完成。

## 六、完成后三问

1. **下一步做什么**：本卡交付已提交，等候 W10 后端审核本 PR；本窗口无进行中的下一张卡。
2. **下一步的提示词给谁**：→ W10 后端审核工程师（经用户转发）。短提示词：先重读 W10 的 `prompt.md`/`guide.md`，再读放行令 `2027-01-01-裁决-M0验收结论与M1放行令.md`、任务卡 `W1-07.md` 与 PR 固定 commit，核对 `docs/BASELINE-SHA256.txt` 后按卡验收：迁移不可变校验（--base 拦截）+ 号段递增 + PG 映射文档与 V1.2.14–V1.2.19 一致性；复核白名单仅 scripts/、CI linux-check、docs/ 新增文档与反馈文件。
3. **用户是否需要等待**：需要等待（等 W10 审核回执；PASS 后 W13 合并；本窗口不轮询，结果由主控唤醒告知）。

## 七、已读确认清单

- `team/W1-平台底座工程师/prompt.md`（全文）、`guide.md`（全文）、`tasks/README.md`、`tasks/W1-07.md`（全文）
- `docs/角色架构与业务流程.md`（§五硬规则、§七分支/PR/环境硬规则）
- `docs/04-数据库设计规范-DATABASE-V1.2.md`：第 3 章（§3.1–§3.8）、V1.2.14–V1.2.20
- `docs/22-开发实施计划-V1.6.md`：§4.1、附录 D
- `README.md`（分支/PR/CI/环境约定）
- W0 裁决：M0 阶段放行令、M0 验收结论与 M1 放行令、W5-01 评审终审与 F1–F10 冻结（F9 依赖红线）、子智能体按需唤醒调度、真机验证由 agent 自动化执行
- W1-02 交付反馈 `feedback/W1-02.md`（既有迁移校验能力盘点）

## 八、试用署名

试用模型：GLM 5.3 Flash（WorkBuddy）
