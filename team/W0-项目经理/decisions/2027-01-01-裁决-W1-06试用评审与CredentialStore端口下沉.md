# W0 裁决：W1-06 试用 PR #27 首审复核与 CredentialStore 端口归属（W0-2027-01-01-11）

- 对象：`xiaoxiaosail/creator-os-v2` PR #27（分支 `w1/W1-06-trial-glm53-flash`，外部 WorkBuddy GLM 5.3 Flash，固定 commit `fc34a62a3cfd0da96205b6f32c0303dc857df932`，CI run `53100906257` 双绿）
- 依据：W10 首审 FAIL（W10-PR27-01~04）与补充核对（review 见 PR #27；本地稿 `C:\Users\Administrator\creator-os-work\reviews\W10-PR27\`）

## 裁决

1. **W10-PR27-01（固定 commit 未回填）/ 02（CI run 绑定旧 run）已闭环**：PR 正文已更新为固定 commit `fc34a62a` 与对应 run `53100906257`（= head），双 job SUCCESS。
2. **W10-PR27-03 不豁免**：`CredentialStore` trait 与凭据值对象须按 M0-N-08 / docs/08 §6.1 下沉到 `crates/domain/src/port.rs`（domain 不依赖 infra-security），infra-security 仅保留适配器实现（memory mock / keyring）。本卡白名单临时增补 `crates/domain/src/port.rs` 及必要的 domain 导出。
3. **W10-PR27-04 须整改**：内存 mock 生产 impl 锁中毒不得 `expect`/panic，映射为凭据域错误返回；生产代码禁止 unwrap/expect/panic。
4. 跟踪项（T-1~T-8）不阻断本卡，沿用 W10 台账。

## 后续门禁

- GLM 推送新 commit、CI 双绿、回填新固定 commit 与 run 后，重派 W10 复审（核对 03/04 闭环与不可用分支错误码映射）；通过后另派 W11 复核 bindings 新契约 `HealthPayload` / `HealthItem` / `HealthItemStatus` 与命令契约一致性。
- W13 合并门禁当前不满足。