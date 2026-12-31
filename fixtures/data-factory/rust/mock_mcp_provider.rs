//! 假 MCP Provider / HTTP mock 工厂（骨架，M0 不参与编译）。
//!
//! 用于契约测试与故障注入：桩接 MCP 工具协议与 Provider 适配器端口，
//! 编排成功 / 超时 / 错误响应；不访问真实 API，不使用真实凭据。
//! 接线点：M2 W8-03 落地 IPC/MCP 契约测试时接入对应端口 trait。

/// 桩响应编排结果。
pub enum StubResponse {
    /// 成功响应载荷（合成、脱敏的 JSON）。
    Success(serde_json::Value),
    /// 模拟外部依赖超时。
    Timeout,
    /// 模拟外部依赖错误（错误码 + 脱敏信息）。
    Error { code: String, message: String },
}

/// Provider 桩端口：实现类替换真实 Provider 适配器。
pub trait MockProvider {
    /// 编排下一次调用返回的桩响应。
    fn stub_response(&mut self, response: StubResponse);
}

// TODO(M1/M2): 实现桩结构，对接 domain/application 定义的 Provider 端口；
// 覆盖 docs/17 §9.1 第 8 条失败场景：校验失败、权限失败、版本冲突、
// 存储离线、Provider 超时。
