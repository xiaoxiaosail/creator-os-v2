# W8-05 独立安全验收测试套件（docs/16 §12.1）

本目录是 W8 测试与质量工程师针对安全规范 §12.1 清单的独立验收用例（任务卡 `W8-05`）。
用例只调用既有 crate 的公开 API，不修改生产实现；所有密钥、令牌、引用均为合成/脱敏样例
（前缀 `forged`），不接入真实凭据、真实数据库或外部网络。

## 运行

```bash
# 全工作空间（CI 默认口径）
cargo test --workspace

# 仅本安全套件
cargo test -p creator-os-security-tests
```

> 本目录是一个测试专用 Cargo 包；注册进根工作空间 `members` 仅为让 `cargo test --workspace`
> 发现本套件，不随桌面应用打包发布，不引入生产依赖。用例以 Cargo 集成测试目标置于本包 `tests/` 下。

## 用例与 §12.1 清单对照

| §12.1 项 | 用例文件 | 覆盖要点 |
|-|-|-|
| 1 凭据/Authorization/secure_storage_ref 不落库、不进日志、不出现在导出/诊断 | `tests/redaction.rs` | Bearer、命名密钥、裸令牌、连接串密码、PEM、JSON 递归脱敏；明文不出现在输出 |
| 2 界面只显示配置状态与掩码，无“查看完整密钥” | `tests/credential_mask.rs` | `SecretValue`/`CredentialReference` Debug/Display 掩码；状态枚举不含密钥；非法引用拒绝 |
| 3 MCP HTTP 默认关闭、仅回环；局域网开启需令牌+白名单；无/错令牌拒绝 | `tests/mcp_access.rs` | 默认配置、令牌非空校验、白名单校验、常量时间比较、503/401/405/413 |
| 4 MCP 工具无任意 SQL/路径/命令；停用与越权拒绝 | `tests/mcp_access.rs` | 冻结目录 17 工具；名称/入参无危险类别；权限矩阵；写工具幂等键 |
| 5 路径穿越/符号链接越界/非法文件名拒绝；哈希失败不标完成 | `tests/path_safety.rs`、`tests/import_gate.rs` | 词法穿越拒绝、root real-path 收口、符号链接逃逸拒绝；导入状态机仅 `verifying → completed` |
| 8 模型输出脚本/HTML 不执行；安全链接白名单 | `tests/rich_text_xss.rs` | 脚本/iframe/危险 scheme/事件属性/未知节点拒绝；安全 scheme 放行 |
| 打包侧 CSP、生产 devtools 关闭、capabilities 最小化（docs/16 §6；W8 SEC-01/SEC-02，W1-09） | `tests/desktop_config.rs` | `devtools=false`；CSP 非空且 `script-src` 不含 `unsafe-eval`/`unsafe-inline`；capabilities 仅事件 listen/unlisten 且限 `main` 窗口 |

## 未在本套件执行的清单项

§12.1 第 6（NAS 离线可用）、7（Prompt 注入）、9（高风险审批端到端）、10（备份恢复演练/文件权限）、
11（迁移 checksum）、12（依赖漏洞/产物校验和）以及前端 F12 密钥检查、打包产物内运行时行为实测，
其验收结论、证据与跟踪项见 `team/W8-测试与质量工程师/reviews/P0-安全测试报告.md`。
其中依赖现有链路或打包阶段的项目，不在本纯逻辑套件内重复构造端到端用例。

> `tests/desktop_config.rs` 为打包配置读取断言，覆盖 CSP/devtools/capabilities 的静态口径；
> 生产安装包内的运行时 F12 与 WebView 实测仍属打包/真机验收环节。
