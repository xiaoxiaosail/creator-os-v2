//! W8-06 P0 性能基线测试（docs/22 §7.4、PRD 17.1、docs/04 §14）。
//!
//! 基线口径（docs/22 §7.4）：普通业务页面打开 ≤2s、常规数据库查询 ≤1s、本地关键词
//! 搜索 ≤2s；数据量基线至少 1,000 项目 / 10,000 素材 / 100,000 表现观测。
//!
//! 本包在临时 SQLite 库上用合成脱敏夹具测量后端列表 / 查询 / 关键词搜索耗时；前端
//! 页面打开、大文件导入后台执行、批量扫描进度与中断恢复属前端 / 后台任务链路，不在
//! 本后端性能用例测量范围，缺口与归口见 `team/W8-测试与质量工程师/feedback/W8-06.md`。
//! 100,000 表现观测对应的后端表 / 服务在当前 main 尚未落地，记为 BLOCKED 并随后端
//! 卡落地后补测，不伪造基线数据。

use std::future::Future;
use std::path::{Path, PathBuf};
use std::time::Instant;

use application::{AssetService, ProjectService};
use domain::asset::{AssetListQuery, StorageProbePort, StorageProbeResult, StorageRoot};
use domain::project::ProjectListQuery;
use infra_sqlite::asset::{
    SqliteAssetRepository, SqliteAssetTagRepository, SqliteStorageRootRepository,
};
use infra_sqlite::audit::SqliteAuditRepository;
use infra_sqlite::connection::connect;
use infra_sqlite::migrations::MigrationRunner;
use infra_sqlite::project::{
    SqliteProjectNoteRepository, SqliteProjectRepository, SqliteProjectTaskRepository,
};
use shared::id::new_uuid;
use shared::pagination::PageRequest;
use shared::time::current_timestamp_iso;
use shared::trace::TraceId;
use sqlx::SqlitePool;
use uuid::Uuid;

const PROJECT_BASELINE: usize = 1_000;
const ASSET_BASELINE: usize = 10_000;
const OBSERVATION_BASELINE: usize = 100_000;

const LIST_QUERY_THRESHOLD_MS: f64 = 1_000.0;
const KEYWORD_SEARCH_THRESHOLD_MS: f64 = 2_000.0;

#[derive(Debug, Clone, Copy)]
struct PerfStat {
    runs: u32,
    median_ms: f64,
    mean_ms: f64,
    max_ms: f64,
}

fn temp_path(label: &str) -> PathBuf {
    let mut path = std::env::temp_dir();
    path.push(format!("creator-os-w8-06-{label}-{}.db", Uuid::new_v4()));
    path
}

async fn apply_migrations(path: &Path) -> SqlitePool {
    let pool = connect(path).await.expect("open temporary sqlite database");
    MigrationRunner::new("0.0.0-test")
        .run(&pool)
        .await
        .expect("apply migrations on empty database");
    pool
}

async fn seed_platform_account(pool: &SqlitePool) {
    sqlx::query(
        "INSERT INTO platforms (id, platform_code, platform_name, platform_type, status)
         VALUES (?, ?, ?, 'video', 'active')",
    )
    .bind("plat-w806")
    .bind("douyin")
    .bind("抖音（合成夹具）")
    .execute(pool)
    .await
    .expect("seed platform");
    sqlx::query(
        "INSERT INTO creator_accounts (id, name, platform_id, status)
         VALUES (?, ?, ?, 'active')",
    )
    .bind("acc-w806")
    .bind("合成夹具账号")
    .bind("plat-w806")
    .execute(pool)
    .await
    .expect("seed account");
}

async fn seed_projects(pool: &SqlitePool, n: usize) {
    let now = current_timestamp_iso();
    let mut tx = pool.begin().await.expect("begin project seed transaction");
    for i in 0..n {
        sqlx::query(
            "INSERT INTO content_projects
                (id, project_code, project_name, creator_account_id, platform_id, description,
                 content_type, project_status, current_stage, revision, created_at, updated_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(new_uuid())
        .bind(format!("p-w806-{i}"))
        .bind(format!("合成夹具项目 {i}"))
        .bind("acc-w806")
        .bind("plat-w806")
        .bind(Some("test_fixture 合成夹具"))
        .bind(Some("video"))
        .bind("inspiration")
        .bind("overview")
        .bind(1_i64)
        .bind(&now)
        .bind(&now)
        .execute(&mut *tx)
        .await
        .expect("insert synthetic project");
    }
    tx.commit().await.expect("commit project seed");
}

async fn seed_assets(pool: &SqlitePool, n: usize) {
    let now = current_timestamp_iso();
    let mut tx = pool.begin().await.expect("begin asset seed transaction");
    for i in 0..n {
        // 偶数文件名命中关键词 `scene`，供关键词搜索基线用例回读匹配数量。
        let scene = if i % 2 == 0 { "scene" } else { "clip" };
        let name = format!("{scene}-{i}.mp4");
        sqlx::query(
            "INSERT INTO assets
                (id, file_name, original_file_name, file_extension, mime_type, file_size,
                 sha256, media_type, storage_status, created_at, updated_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(new_uuid())
        .bind(&name)
        .bind(&name)
        .bind(Some("mp4"))
        .bind(Some("video/mp4"))
        .bind(1_024_i64)
        .bind(Some("0".repeat(64)))
        .bind("video")
        .bind("online")
        .bind(&now)
        .bind(&now)
        .execute(&mut *tx)
        .await
        .expect("insert synthetic asset");
    }
    tx.commit().await.expect("commit asset seed");
}

/// 预热 `warmup` 轮后测量 `runs` 轮，返回 p50 / mean / max（毫秒）。
async fn measure<F, Fut>(
    label: &str,
    warmup: u32,
    runs: u32,
    threshold_ms: f64,
    mut f: F,
) -> PerfStat
where
    F: FnMut() -> Fut,
    Fut: Future<Output = ()>,
{
    for _ in 0..warmup {
        f().await;
    }
    let mut durations = Vec::with_capacity(runs as usize);
    for _ in 0..runs {
        let started = Instant::now();
        f().await;
        durations.push(started.elapsed().as_secs_f64() * 1_000.0);
    }
    durations.sort_by(|a, b| a.partial_cmp(b).expect("duration total order"));
    let median = durations[durations.len() / 2];
    let mean = durations.iter().sum::<f64>() / durations.len() as f64;
    let max = durations.last().copied().expect("non-empty durations");
    eprintln!(
        "[perf {label}] runs={runs} p50={median:.2}ms mean={mean:.2}ms max={max:.2}ms threshold={threshold_ms}ms"
    );
    PerfStat {
        runs,
        median_ms: median,
        mean_ms: mean,
        max_ms: max,
    }
}

/// 探测桩：性能基线不访问真实存储，始终返回未探测结果。
struct StubProbe;

impl StorageProbePort for StubProbe {
    async fn test_root(&self, _root: &StorageRoot) -> Result<(), shared::error::AppError> {
        Ok(())
    }

    async fn probe_location(
        &self,
        _root: &StorageRoot,
        _relative_path: &str,
    ) -> Result<StorageProbeResult, shared::error::AppError> {
        Ok(StorageProbeResult {
            exists: false,
            sha256: None,
            error: None,
        })
    }
}

#[tokio::test]
async fn perf_project_list_at_1000_projects() {
    let db = temp_path("proj");
    let pool = apply_migrations(&db).await;
    seed_platform_account(&pool).await;
    seed_projects(&pool, PROJECT_BASELINE).await;

    let project_service = ProjectService::new(
        SqliteProjectRepository::new(pool.clone()),
        SqliteProjectTaskRepository::new(pool.clone()),
        SqliteProjectNoteRepository::new(pool.clone()),
        SqliteAuditRepository::new(pool.clone()),
    );
    let trace = TraceId::generate();
    let page = PageRequest {
        page: Some(1),
        page_size: Some(50),
        sort_by: None,
        sort_order: None,
    }
    .validated(&trace)
    .expect("validated page");
    let query = ProjectListQuery::default();

    let stat = measure(
        "project_list@1000",
        3,
        20,
        LIST_QUERY_THRESHOLD_MS,
        || async {
            let result = project_service
                .list(&query, &page)
                .await
                .expect("list projects");
            assert_eq!(result.total, PROJECT_BASELINE as u32);
        },
    )
    .await;

    assert!(
        stat.median_ms <= LIST_QUERY_THRESHOLD_MS,
        "项目列表 p50 {:.2}ms 超常规查询阈值 {}ms",
        stat.median_ms,
        LIST_QUERY_THRESHOLD_MS
    );
}

#[tokio::test]
async fn perf_asset_list_and_keyword_search_at_10000_assets() {
    let db = temp_path("asset");
    let pool = apply_migrations(&db).await;
    seed_platform_account(&pool).await;
    seed_assets(&pool, ASSET_BASELINE).await;

    let asset_service = AssetService::new(
        SqliteAssetRepository::new(pool.clone()),
        SqliteStorageRootRepository::new(pool.clone()),
        SqliteAssetTagRepository::new(pool.clone()),
        StubProbe,
        SqliteAuditRepository::new(pool.clone()),
    );
    let trace = TraceId::generate();
    let page = PageRequest {
        page: Some(1),
        page_size: Some(50),
        sort_by: None,
        sort_order: None,
    }
    .validated(&trace)
    .expect("validated page");

    let list_query = AssetListQuery::default();
    let list_stat = measure(
        "asset_list@10000",
        3,
        20,
        LIST_QUERY_THRESHOLD_MS,
        || async {
            let result = asset_service
                .list_assets(&list_query, &page, &trace)
                .await
                .expect("list assets");
            assert_eq!(result.total, ASSET_BASELINE as u32);
        },
    )
    .await;

    let keyword_query = AssetListQuery {
        keyword: Some("scene".to_owned()),
        ..AssetListQuery::default()
    };
    let keyword_stat = measure(
        "asset_keyword@10000",
        3,
        20,
        KEYWORD_SEARCH_THRESHOLD_MS,
        || async {
            let result = asset_service
                .list_assets(&keyword_query, &page, &trace)
                .await
                .expect("search assets by keyword");
            assert_eq!(result.total, (ASSET_BASELINE / 2) as u32);
        },
    )
    .await;

    assert!(
        list_stat.median_ms <= LIST_QUERY_THRESHOLD_MS,
        "素材列表 p50 {:.2}ms 超常规查询阈值 {}ms",
        list_stat.median_ms,
        LIST_QUERY_THRESHOLD_MS
    );
    assert!(
        keyword_stat.median_ms <= KEYWORD_SEARCH_THRESHOLD_MS,
        "素材关键词搜索 p50 {:.2}ms 超搜索阈值 {}ms",
        keyword_stat.median_ms,
        KEYWORD_SEARCH_THRESHOLD_MS
    );
}

/// 100,000 表现观测基线：后端观测表 / 服务在当前 main 尚未落地，记 BLOCKED，
/// 待 W2 发布与运营域（performance_observations / performance_metrics）后端卡落地后补测。
#[tokio::test]
async fn perf_observations_100000_is_blocked_until_backend_lands() {
    let db = temp_path("obs");
    let pool = apply_migrations(&db).await;

    let row: Option<(i64,)> = sqlx::query_as(
        "SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'performance_observations'",
    )
    .fetch_optional(&pool)
    .await
    .expect("query sqlite_master");

    assert!(
        row.is_none(),
        "performance_observations 表已落地，应补 100,000 观测基线用例"
    );
    eprintln!(
        "[perf observations@{}] BLOCKED: 观测表 / 服务未落地，待后端卡落地后补测（本用例仅校验缺口仍存在）",
        OBSERVATION_BASELINE
    );
}
