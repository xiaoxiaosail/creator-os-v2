//! 有界重试策略（docs/08 §5.7）：仅对瞬时错误自动重试，指数退避有上限。
//!
//! 默认最多 3 次尝试，退避 2s / 4s / 8s 并封顶 8s。随机抖动需要 RNG 依赖，当前未引入；
//! 确定性退避先落地，抖动随已批准 RNG / HTTP 客户端依赖一并补充（见 feedback 遗留项）。

/// 重试与退避配置。
#[derive(Debug, Clone, Copy)]
pub struct RetryPolicy {
    /// 总尝试次数（含首次），至少为 1。
    pub max_attempts: u32,
    /// 首次退避基数（毫秒）。
    pub base_backoff_ms: u64,
    /// 退避倍率。
    pub factor: f64,
    /// 单次退避上限（毫秒）。
    pub max_backoff_ms: u64,
}

impl Default for RetryPolicy {
    fn default() -> Self {
        Self {
            max_attempts: 3,
            base_backoff_ms: 2_000,
            factor: 2.0,
            max_backoff_ms: 8_000,
        }
    }
}

impl RetryPolicy {
    /// 计算第 `attempt` 次失败后的退避时长（`attempt` 从 0 起）。
    pub fn backoff_ms(&self, attempt: u32) -> u64 {
        let exponent = attempt.min(10) as f64;
        let raw = self.base_backoff_ms as f64 * self.factor.powf(exponent);
        (raw as u64).min(self.max_backoff_ms)
    }

    /// 是否还有后续尝试。
    pub fn has_next_attempt(&self, attempt: u32) -> bool {
        attempt + 1 < self.max_attempts
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backoff_grows_then_caps() {
        let policy = RetryPolicy::default();
        assert_eq!(policy.backoff_ms(0), 2_000);
        assert_eq!(policy.backoff_ms(1), 4_000);
        assert_eq!(policy.backoff_ms(2), 8_000);
        assert_eq!(policy.backoff_ms(3), 8_000);
    }

    #[test]
    fn attempt_budget() {
        let policy = RetryPolicy::default();
        assert!(policy.has_next_attempt(0));
        assert!(policy.has_next_attempt(1));
        assert!(!policy.has_next_attempt(2));
    }
}
