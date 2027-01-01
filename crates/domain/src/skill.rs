//! Skills 领域模型与内容结构校验（docs/11 §2.1–2.2、§4.1）。
//!
//! Skill 是版本化规范而非硬编码提示词：内容可审计、可升级、可回查历史版本；
//! 内置 Skill 由 application 层目录播种，持久化端口见 [`crate::repository`]。

/// Skill content 标准结构二级标题（docs/11 §2.2，顺序固定，启用前结构校验依据）。
pub const SKILL_REQUIRED_HEADINGS: &[&str] = &[
    "角色与目标",
    "适用范围",
    "输入与必读资料",
    "工作步骤",
    "输出格式",
    "质量标准与验收要点",
    "禁止事项",
    "版本变更说明",
];

/// 返回 content 中缺失的标准二级标题；空切片表示结构完整。
pub fn missing_headings(content: &str) -> Vec<&'static str> {
    SKILL_REQUIRED_HEADINGS
        .iter()
        .copied()
        .filter(|heading| !content.contains(&format!("## {}", heading)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_missing_and_present_headings() {
        let ok = SKILL_REQUIRED_HEADINGS
            .iter()
            .map(|h| format!("## {}", h))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(missing_headings(&ok).is_empty());

        let partial = "## 角色与目标\n## 适用范围";
        let missing = missing_headings(partial);
        assert_eq!(missing.len(), SKILL_REQUIRED_HEADINGS.len() - 2);
        assert!(missing.contains(&"输出格式"));
    }
}
