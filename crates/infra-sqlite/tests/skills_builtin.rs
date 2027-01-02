//! W3-07 内置 Skill 播种、读取与启停集成测试（临时 SQLite 库 + 全部迁移）。
//!
//! 覆盖任务卡 §5/§6：
//! - 8 个内置 Skill 以 `enabled` 播种，编码 / 版本 / content_hash 固定；
//! - 内容可读取、解析，结构包含 docs/11 §2.2 全部标准标题；
//! - 启停切换：enabled → disabled → enabled；停用后不被启用态查询返回；
//! - 播种幂等：重复加载不产生重复记录。

use std::path::PathBuf;

use application::SkillService;
use domain::skill::missing_headings;
use infra_sqlite::connection::connect;
use infra_sqlite::migrations::MigrationRunner;
use infra_sqlite::repository::SqliteSkillRepository;
use shared::error::ErrorCode;
use shared::trace::TraceId;
use sqlx::SqlitePool;
use uuid::Uuid;

const EXPECTED_CODES: &[&str] = &[
    "academic_check",
    "competitor_analysis",
    "content_prediction",
    "content_scoring",
    "copywriting",
    "storyboard_design",
    "topic_research",
    "video_review",
];

fn temp_db() -> PathBuf {
    let mut base = std::env::temp_dir();
    base.push(format!("creator-os-w3-07-{}.db", Uuid::new_v4()));
    base
}

async fn setup() -> (SqlitePool, SkillService<SqliteSkillRepository>) {
    let pool = connect(temp_db())
        .await
        .expect("open temporary sqlite database");
    MigrationRunner::new("0.0.0-test")
        .run(&pool)
        .await
        .expect("apply migrations");
    let service = SkillService::new(SqliteSkillRepository::new(pool.clone()));
    (pool, service)
}

fn sha256_hex(input: &str) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(input.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

#[tokio::test]
async fn seeds_eight_enabled_builtin_skills_with_valid_content() {
    let _trace = TraceId::generate();
    let (_pool, service) = setup().await;

    let records = service.list_skills(&_trace).await.expect("list skills");
    assert_eq!(records.len(), 8);

    let codes: Vec<&str> = records.iter().map(|s| s.skill_code.as_str()).collect();
    assert_eq!(codes, EXPECTED_CODES);

    for skill in &records {
        assert_eq!(skill.skill_version, "1.0.0");
        assert_eq!(skill.status.as_str(), "enabled");
        assert_eq!(skill.content_hash, sha256_hex(&skill.content));
        assert!(missing_headings(&skill.content).is_empty());

        let task_types: Vec<String> = serde_json::from_str(
            skill
                .applicable_task_types_json
                .as_deref()
                .unwrap_or_default(),
        )
        .expect("applicable_task_types_json 为合法 JSON 数组");
        assert!(!task_types.is_empty());

        let resources: Vec<String> =
            serde_json::from_str(skill.required_resources_json.as_deref().unwrap_or_default())
                .expect("required_resources_json 为合法 JSON 数组");
        assert!(!resources.is_empty());
    }
}

#[tokio::test]
async fn get_skill_reads_enabled_version_and_unknown_code_fails() {
    let trace = TraceId::generate();
    let (_pool, service) = setup().await;

    for code in EXPECTED_CODES {
        let skill = service
            .get_skill(code, None, &trace)
            .await
            .expect("built-in skill readable");
        assert_eq!(skill.skill_code, *code);
        assert_eq!(skill.status.as_str(), "enabled");
    }

    let err = service
        .get_skill("not_a_skill", None, &trace)
        .await
        .expect_err("unknown skill must fail");
    assert_eq!(err.code, ErrorCode::NOT_FOUND.code);
}

#[tokio::test]
async fn disable_then_enable_roundtrip_hides_disabled_from_enabled_lookup() {
    let trace = TraceId::generate();
    let (_pool, service) = setup().await;

    let disabled = service
        .disable("topic_research", &trace)
        .await
        .expect("disable built-in skill");
    assert_eq!(disabled.status.as_str(), "disabled");

    // 停用后启用态查询不再返回该 Skill。
    let err = service
        .get_skill("topic_research", None, &trace)
        .await
        .expect_err("disabled skill not enabled lookup");
    assert_eq!(err.code, ErrorCode::NOT_FOUND.code);

    let enabled = service
        .enable("topic_research", &trace)
        .await
        .expect("re-enable built-in skill");
    assert_eq!(enabled.status.as_str(), "enabled");

    let back = service
        .get_skill("topic_research", None, &trace)
        .await
        .expect("re-enabled skill readable");
    assert_eq!(back.skill_code, "topic_research");
}

#[tokio::test]
async fn seed_is_idempotent_across_repeated_loads() {
    let trace = TraceId::generate();
    let (pool, service) = setup().await;

    let _first = service.list_skills(&trace).await.expect("first list");
    let _second = service.list_skills(&trace).await.expect("second list");

    let count: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM skills")
        .fetch_one(&pool)
        .await
        .expect("count skills");
    assert_eq!(count.0, 8);
}
