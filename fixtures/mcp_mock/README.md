# fixtures/mcp_mock — MCP mock 契约样例（W8-03）

本目录存放 MCP 通道 mock 客户端使用的合成报文样例，供契约测试校验信封形状
（docs/07 §3.4 成功 / 失败封装）。所有记录均为合成/脱敏夹具，来源标记 `test_fixture`，
不含真实凭据、真实客户数据或外部网络调用。

| 文件 | 用途 |
|-|-|
| `envelope_success.json` | 成功响应信封：`schema_version="1.1"`、`ok=true`、`data`、`meta.request_id/correlation_id` |
| `envelope_error.json` | 失败响应信封：`ok=false`、`error.{code,message,details,trace_id}` |

校验用例：`tests/contract/tests/mcp_envelope_fixture.rs`。
