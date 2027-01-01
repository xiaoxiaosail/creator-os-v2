//! AI 任务上下文构建适配器（docs/05 §8.2、docs/07 §5.15、docs/08 §6.5）。
//!
//! 按对象类型白名单与引用完整性裁剪候选资源：未勾选、类型不在白名单、
//! 或引用不完整的条目一律不纳入上下文；被裁剪条目仍以 `included = false`
//! 记录在快照中，便于任务面板展示“已排除资料”，但不进入发给外部客户端的
//! 上下文清单。本适配器不接触数据库、网络与凭据。

use domain::ai_task::{
    ContextBuildPort, ContextResource, ContextResourceInput, TaskContextSnapshot,
    ALLOWED_CONTEXT_OBJECT_TYPES,
};
use shared::error::AppError;

/// 上下文构建适配器的默认实现（无状态，可直接构造）。
#[derive(Debug, Default, Clone)]
pub struct ContextBuilder;

impl ContextBuilder {
    pub fn new() -> Self {
        Self
    }
}

impl ContextBuildPort for ContextBuilder {
    fn build(&self, candidates: &[ContextResourceInput]) -> Result<TaskContextSnapshot, AppError> {
        let mut resources = Vec::with_capacity(candidates.len());
        for candidate in candidates {
            let object_type = candidate.object_type.trim().to_owned();
            let object_id = candidate.object_id.trim().to_owned();
            let uri = candidate.uri.trim().to_owned();

            let type_allowed = ALLOWED_CONTEXT_OBJECT_TYPES.contains(&object_type.as_str());
            let reference_complete =
                !object_type.is_empty() && !object_id.is_empty() && !uri.is_empty();
            let included = candidate.included && type_allowed && reference_complete;

            resources.push(ContextResource {
                uri,
                object_type,
                object_id,
                title: candidate.title.clone(),
                included,
            });
        }
        Ok(TaskContextSnapshot { resources })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use domain::ai_task::ContextResourceInput;

    fn candidate(
        uri: &str,
        object_type: &str,
        object_id: &str,
        included: bool,
    ) -> ContextResourceInput {
        ContextResourceInput {
            uri: uri.to_owned(),
            object_type: object_type.to_owned(),
            object_id: object_id.to_owned(),
            title: None,
            included,
        }
    }

    #[test]
    fn whitelisted_references_are_included() {
        let builder = ContextBuilder::new();
        let snapshot = builder
            .build(&[
                candidate("content_project", "content_project", "p1", true),
                candidate("topic", "topic", "t1", true),
                candidate("asset", "asset", "a1", true),
            ])
            .expect("build snapshot");
        assert_eq!(snapshot.resources.len(), 3);
        assert!(snapshot.resources.iter().all(|r| r.included));
    }

    #[test]
    fn disallowed_type_and_incomplete_reference_are_cut() {
        let builder = ContextBuilder::new();
        let snapshot = builder
            .build(&[
                candidate("cred", "credential", "secret-ref", true),
                candidate("script", "script", "s1", true),
                ContextResourceInput {
                    uri: "asset:".to_owned(),
                    object_type: "asset".to_owned(),
                    object_id: String::new(),
                    title: None,
                    included: true,
                },
                candidate("topic", "topic", "t2", false),
            ])
            .expect("build snapshot");

        let included: Vec<_> = snapshot.resources.iter().filter(|r| r.included).collect();
        assert_eq!(included.len(), 1);
        assert_eq!(included[0].object_type, "script");

        // 被裁剪条目保留为排除记录，便于面板展示，但不进入上下文清单。
        let cut: Vec<_> = snapshot.resources.iter().filter(|r| !r.included).collect();
        assert_eq!(cut.len(), 3);
    }
}
