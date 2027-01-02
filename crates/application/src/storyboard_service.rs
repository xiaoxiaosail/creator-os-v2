//! 分镜版本与镜头用例服务（docs/04 §5.6 V1.2.5；docs/02 CREA-004；docs/05 §7.6/§7.8）。
//!
//! 编排顺序：输入校验 → 加载项目 / 文案版本并核对归属 → 领域规则（版本号、镜头编号
//! 唯一、时长正数、版本不可变）→ 仓储端口 → 审计追加（docs/06 §5.3）。本层不写
//! SQL、不接触运行时；错误口径：校验失败 `VALIDATION_FAILED`；项目缺失
//! `PROJECT_NOT_FOUND`；关联版本 / 镜头缺失 `NOT_FOUND`（均为 shared 冻结错误码）。

use domain::project::ProjectRepository;
use domain::script::ScriptRepository;
use domain::storyboard::{
    ShotAsset, StoryboardAuditPort, StoryboardRepository, StoryboardShot, StoryboardStatus,
    StoryboardVersion,
};
use serde_json::json;
use shared::audit::{ActorType, AuditEntry, OperationStatus};
use shared::error::{AppError, ErrorCode};
use shared::id::new_uuid;
use shared::pagination::{PageResult, ValidatedPage};
use shared::time::current_timestamp_iso;
use shared::trace::TraceId;

/// 名称类字段最大长度。
const NAME_MAX: usize = 100;
/// 可选文本字段最大长度。
const TEXT_MAX: usize = 500;

// ---------------------------------------------------------------------------
// 入参
// ---------------------------------------------------------------------------

/// 镜头-素材关联入参。
#[derive(Debug, Clone)]
pub struct ShotAssetInput {
    pub asset_id: String,
    pub usage_type: Option<String>,
}

/// 镜头草稿（创建版本 / 追加镜头共用）。
#[derive(Debug, Clone)]
pub struct ShotDraft {
    pub shot_number: i64,
    pub duration_ms: Option<i64>,
    pub shot_size: Option<String>,
    pub camera_movement: Option<String>,
    pub visual_description: String,
    pub voiceover: Option<String>,
    pub subtitle: Option<String>,
    pub audio_notes: Option<String>,
    pub location: Option<String>,
    pub production_notes: Option<String>,
    pub assets: Vec<ShotAssetInput>,
}

/// 创建分镜入参（项目 + 真实文案版本绑定，同时写入首个版本及其镜头）。
#[derive(Debug, Clone)]
pub struct CreateStoryboardInput {
    pub project_id: String,
    pub script_version_id: String,
    pub created_by: Option<String>,
    pub shots: Vec<ShotDraft>,
}

/// 追加分镜版本入参（可基于历史版本复制镜头；不覆盖历史版本，记录恢复来源）。
#[derive(Debug, Clone)]
pub struct NewStoryboardVersionInput {
    pub project_id: String,
    pub source_version_id: Option<String>,
    pub created_by: Option<String>,
    pub shots: Vec<ShotDraft>,
}

/// 追加镜头入参。
#[derive(Debug, Clone)]
pub struct AddShotInput {
    pub storyboard_version_id: String,
    pub shot_number: i64,
    pub duration_ms: Option<i64>,
    pub shot_size: Option<String>,
    pub camera_movement: Option<String>,
    pub visual_description: String,
    pub voiceover: Option<String>,
    pub subtitle: Option<String>,
    pub audio_notes: Option<String>,
    pub location: Option<String>,
    pub production_notes: Option<String>,
    pub assets: Vec<ShotAssetInput>,
}

/// 镜头更新入参；`Option<Option<T>>` 区分“未传”与“置空”。
#[derive(Debug, Clone)]
pub struct UpdateShotInput {
    pub id: String,
    /// 版本级乐观锁期望版本号（W0 裁决 W0-2027-01-02-04 §四，必填）。
    pub expected_revision: i64,
    pub duration_ms: Option<Option<i64>>,
    pub shot_size: Option<Option<String>>,
    pub camera_movement: Option<Option<String>>,
    pub visual_description: Option<String>,
    pub voiceover: Option<Option<String>>,
    pub subtitle: Option<Option<String>>,
    pub audio_notes: Option<Option<String>>,
    pub location: Option<Option<String>>,
    pub production_notes: Option<Option<String>>,
}

/// 镜头删除入参（携带版本级乐观锁期望版本号）。
#[derive(Debug, Clone)]
pub struct DeleteShotInput {
    pub id: String,
    pub expected_revision: i64,
}

/// 镜头重排入参（`shot_ids` 为目标顺序，携带版本级乐观锁期望版本号）。
#[derive(Debug, Clone)]
pub struct ReorderShotsInput {
    pub storyboard_version_id: String,
    pub expected_revision: i64,
    pub shot_ids: Vec<String>,
}

/// 镜头-素材关联写入入参。
#[derive(Debug, Clone)]
pub struct LinkAssetInput {
    pub shot_id: String,
    pub asset_id: String,
    pub usage_type: Option<String>,
}

// ---------------------------------------------------------------------------
// 服务
// ---------------------------------------------------------------------------

/// 分镜版本 + 镜头 + 镜头素材关联用例服务。
pub struct StoryboardService<Repo, Projects, Scripts, Audit> {
    repo: Repo,
    projects: Projects,
    scripts: Scripts,
    audit: Audit,
}

impl<Repo, Projects, Scripts, Audit> StoryboardService<Repo, Projects, Scripts, Audit>
where
    Repo: StoryboardRepository,
    Projects: ProjectRepository,
    Scripts: ScriptRepository,
    Audit: StoryboardAuditPort,
{
    /// 以仓储端口与审计端口构造服务。
    pub fn new(repo: Repo, projects: Projects, scripts: Scripts, audit: Audit) -> Self {
        Self {
            repo,
            projects,
            scripts,
            audit,
        }
    }

    /// 创建分镜（项目必须存在；必须绑定真实文案版本且归属同一项目）。
    pub async fn create(
        &self,
        input: CreateStoryboardInput,
        trace: &TraceId,
    ) -> Result<StoryboardVersion, AppError> {
        let project_id = require_text("project_id", &input.project_id, NAME_MAX, trace)?;
        let script_version_id = require_text(
            "script_version_id",
            &input.script_version_id,
            NAME_MAX,
            trace,
        )?;
        self.projects
            .find_by_id(&project_id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::PROJECT_NOT_FOUND, trace.clone()))?;
        self.ensure_script_version_belongs(&project_id, &script_version_id, trace)
            .await?;

        let shots = normalize_shots(&input.shots, trace)?;
        let total_duration_ms = sum_duration(&shots);
        let version_number = self.repo.next_version_number(&project_id).await?;
        let now = current_timestamp_iso();

        let version = StoryboardVersion {
            id: new_uuid(),
            project_id: project_id.clone(),
            script_version_id: script_version_id.clone(),
            version_number,
            revision: 0,
            total_duration_ms,
            storyboard_status: StoryboardStatus::Draft,
            restored_from_version_id: None,
            created_by: optional_text("created_by", input.created_by, trace)?,
            created_at: now.clone(),
        };
        self.repo.create_version(&version).await?;

        for shot in shots {
            self.insert_shot(&version.id, shot, &now, trace).await?;
        }

        self.record(
            "storyboard.create",
            &version.id,
            None,
            Some(version_snapshot(&version)),
            trace,
        )
        .await?;
        Ok(version)
    }

    /// 追加分镜版本；提供 `source_version_id` 时复制源版本镜头与素材（恢复口径），
    /// 版本号递增并记录恢复来源；历史版本不被覆盖。
    pub async fn create_version(
        &self,
        input: NewStoryboardVersionInput,
        trace: &TraceId,
    ) -> Result<StoryboardVersion, AppError> {
        let project_id = require_text("project_id", &input.project_id, NAME_MAX, trace)?;
        self.projects
            .find_by_id(&project_id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::PROJECT_NOT_FOUND, trace.clone()))?;

        let (source, inherited_shots, inherited_assets) = match &input.source_version_id {
            Some(source_id) => {
                let source_id = require_text("source_version_id", source_id, NAME_MAX, trace)?;
                let source = self
                    .repo
                    .find_version(&source_id)
                    .await?
                    .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;
                if source.project_id != project_id {
                    return Err(AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()));
                }
                let shots = self.repo.list_shots(&source.id).await?;
                let mut assets_by_shot: std::collections::HashMap<String, Vec<ShotAsset>> =
                    std::collections::HashMap::new();
                for shot in &shots {
                    let assets = self.repo.list_shot_assets(&shot.id).await?;
                    assets_by_shot.insert(shot.id.clone(), assets);
                }
                (Some(source), shots, assets_by_shot)
            }
            None => (None, Vec::new(), std::collections::HashMap::new()),
        };

        let shots = if input.shots.is_empty() {
            // 复制源版本：保持原镜头顺序与字段，镜头 id / 素材关联重新生成。
            inherited_shots
                .iter()
                .map(|shot| ShotDraft {
                    shot_number: shot.shot_number,
                    duration_ms: shot.duration_ms,
                    shot_size: shot.shot_size.clone(),
                    camera_movement: shot.camera_movement.clone(),
                    visual_description: shot.visual_description.clone(),
                    voiceover: shot.voiceover.clone(),
                    subtitle: shot.subtitle.clone(),
                    audio_notes: shot.audio_notes.clone(),
                    location: shot.location.clone(),
                    production_notes: shot.production_notes.clone(),
                    assets: Vec::new(),
                })
                .collect::<Vec<_>>()
        } else {
            normalize_shots(&input.shots, trace)?
        };

        let total_duration_ms = sum_duration(&shots);
        let version_number = self.repo.next_version_number(&project_id).await?;
        let now = current_timestamp_iso();
        let restored_from_version_id = source.as_ref().map(|s| s.id.clone());

        let script_version_id = match &source {
            Some(source) => source.script_version_id.clone(),
            None => String::new(),
        };
        // 无来源且未提供文案版本绑定时不允许落库（docs/04：必须绑定真实文案版本）。
        if script_version_id.is_empty() {
            return Err(AppError::from_code(
                ErrorCode::VALIDATION_FAILED,
                trace.clone(),
            ));
        }

        let version = StoryboardVersion {
            id: new_uuid(),
            project_id: project_id.clone(),
            script_version_id,
            version_number,
            revision: 0,
            total_duration_ms,
            storyboard_status: StoryboardStatus::Draft,
            restored_from_version_id,
            created_by: optional_text("created_by", input.created_by, trace)?,
            created_at: now.clone(),
        };

        self.repo.create_version(&version).await?;

        let copy_assets = input.shots.is_empty();
        for shot in shots {
            let source_shot_id = if copy_assets {
                inherited_shots_match(&inherited_shots, shot.shot_number)
            } else {
                None
            };
            let new_shot = self.insert_shot(&version.id, shot, &now, trace).await?;
            if let Some(source_shot_id) = source_shot_id {
                if let Some(assets) = inherited_assets.get(&source_shot_id) {
                    for asset in assets {
                        let link = ShotAsset {
                            id: new_uuid(),
                            shot_id: new_shot.id.clone(),
                            asset_id: asset.asset_id.clone(),
                            usage_type: asset.usage_type.clone(),
                            created_at: now.clone(),
                        };
                        self.repo.add_asset(&link).await?;
                    }
                }
            }
        }

        self.record(
            "storyboard.version_create",
            &version.id,
            None,
            Some(version_snapshot(&version)),
            trace,
        )
        .await?;
        Ok(version)
    }

    /// 读取版本详情（含镜头，镜头编号升序）。
    pub async fn get_detail(
        &self,
        version_id: &str,
        trace: &TraceId,
    ) -> Result<(StoryboardVersion, Vec<StoryboardShot>), AppError> {
        let version_id = require_text("version_id", version_id, NAME_MAX, trace)?;
        let version = self
            .repo
            .find_version(&version_id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;
        let shots = self.repo.list_shots(&version.id).await?;
        Ok((version, shots))
    }

    /// 分页列出版本（可按项目过滤，版本号倒序）。
    pub async fn list(
        &self,
        query: &domain::storyboard::StoryboardVersionListQuery,
        page: &ValidatedPage,
    ) -> Result<PageResult<StoryboardVersion>, AppError> {
        let all = self.repo.list_versions(query).await?;
        let total = u32::try_from(all.len()).unwrap_or(u32::MAX);
        let offset = ((page.page - 1) * page.page_size) as usize;
        let start = offset.min(all.len());
        let end = (start + page.page_size as usize).min(all.len());
        Ok(PageResult {
            items: all[start..end].to_vec(),
            total,
            page: page.page,
            page_size: page.page_size,
        })
    }

    /// 列出某版本镜头（编号升序）。
    pub async fn list_shots(
        &self,
        version_id: &str,
        trace: &TraceId,
    ) -> Result<Vec<StoryboardShot>, AppError> {
        let version_id = require_text("version_id", version_id, NAME_MAX, trace)?;
        self.repo
            .find_version(&version_id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;
        self.repo.list_shots(&version_id).await
    }

    /// 追加一条镜头（含其素材关联）。
    pub async fn add_shot(
        &self,
        input: AddShotInput,
        trace: &TraceId,
    ) -> Result<StoryboardShot, AppError> {
        let version_id = require_text(
            "storyboard_version_id",
            &input.storyboard_version_id,
            NAME_MAX,
            trace,
        )?;
        self.repo
            .find_version(&version_id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;

        let existing = self.repo.list_shots(&version_id).await?;
        if existing.iter().any(|s| s.shot_number == input.shot_number) {
            return Err(AppError::from_code(ErrorCode::CONFLICT, trace.clone()));
        }
        let draft = ShotDraft {
            shot_number: input.shot_number,
            duration_ms: input.duration_ms,
            shot_size: input.shot_size,
            camera_movement: input.camera_movement,
            visual_description: input.visual_description,
            voiceover: input.voiceover,
            subtitle: input.subtitle,
            audio_notes: input.audio_notes,
            location: input.location,
            production_notes: input.production_notes,
            assets: input.assets,
        };
        let now = current_timestamp_iso();
        let shot = self.insert_shot(&version_id, draft, &now, trace).await?;
        self.record(
            "storyboard.shot_create",
            &shot.id,
            None,
            Some(shot_snapshot(&shot)),
            trace,
        )
        .await?;
        Ok(shot)
    }

    /// 更新镜头可变字段；版本级乐观锁不匹配返回 `OPTIMISTIC_LOCK_FAILED`。
    pub async fn update_shot(
        &self,
        input: UpdateShotInput,
        trace: &TraceId,
    ) -> Result<StoryboardShot, AppError> {
        let id = require_text("id", &input.id, NAME_MAX, trace)?;
        let mut shot = self
            .repo
            .find_shot(&id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;
        let version = self
            .repo
            .find_version(&shot.storyboard_version_id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;
        ensure_revision(&version, input.expected_revision, trace)?;

        if let Some(duration) = input.duration_ms {
            if let Some(value) = duration {
                if value < 1 {
                    return Err(validation_failed(
                        "duration_ms",
                        "镜头时长必须为正数",
                        trace,
                    ));
                }
            }
            shot.duration_ms = duration;
        }
        if let Some(shot_size) = input.shot_size {
            shot.shot_size = optional_text("shot_size", shot_size, trace)?;
        }
        if let Some(camera) = input.camera_movement {
            shot.camera_movement = optional_text("camera_movement", camera, trace)?;
        }
        if let Some(visual) = input.visual_description {
            shot.visual_description = require_text("visual_description", &visual, TEXT_MAX, trace)?;
        }
        if let Some(voiceover) = input.voiceover {
            shot.voiceover = optional_text("voiceover", voiceover, trace)?;
        }
        if let Some(subtitle) = input.subtitle {
            shot.subtitle = optional_text("subtitle", subtitle, trace)?;
        }
        if let Some(audio) = input.audio_notes {
            shot.audio_notes = optional_text("audio_notes", audio, trace)?;
        }
        if let Some(location) = input.location {
            shot.location = optional_text("location", location, trace)?;
        }
        if let Some(production) = input.production_notes {
            shot.production_notes = optional_text("production_notes", production, trace)?;
        }

        let updated = self.repo.update_shot(&shot).await?;
        if updated == 0 {
            return Err(AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()));
        }
        bump_version(&self.repo, &version, input.expected_revision, trace).await?;
        self.record(
            "storyboard.shot_update",
            &shot.id,
            None,
            Some(shot_snapshot(&shot)),
            trace,
        )
        .await?;
        Ok(shot)
    }

    /// 删除镜头；版本级乐观锁不匹配返回 `OPTIMISTIC_LOCK_FAILED`。
    pub async fn delete_shot(
        &self,
        input: DeleteShotInput,
        trace: &TraceId,
    ) -> Result<u64, AppError> {
        let id = require_text("id", &input.id, NAME_MAX, trace)?;
        let shot = self
            .repo
            .find_shot(&id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;
        let version = self
            .repo
            .find_version(&shot.storyboard_version_id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;
        ensure_revision(&version, input.expected_revision, trace)?;
        let affected = self.repo.delete_shot(&id).await?;
        bump_version(&self.repo, &version, input.expected_revision, trace).await?;
        self.record(
            "storyboard.shot_delete",
            &shot.id,
            Some(shot_snapshot(&shot)),
            None,
            trace,
        )
        .await?;
        Ok(affected)
    }

    /// 按给定顺序重排镜头编号；版本级乐观锁不匹配返回 `OPTIMISTIC_LOCK_FAILED`。
    pub async fn reorder_shots(
        &self,
        input: ReorderShotsInput,
        trace: &TraceId,
    ) -> Result<u64, AppError> {
        let version_id = require_text(
            "storyboard_version_id",
            &input.storyboard_version_id,
            NAME_MAX,
            trace,
        )?;
        let version = self
            .repo
            .find_version(&version_id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;
        ensure_revision(&version, input.expected_revision, trace)?;
        let existing = self.repo.list_shots(&version_id).await?;
        let existing_ids: std::collections::HashSet<&str> =
            existing.iter().map(|s| s.id.as_str()).collect();
        if input.shot_ids.len() != existing.len()
            || input
                .shot_ids
                .iter()
                .any(|id| !existing_ids.contains(id.as_str()))
        {
            return Err(validation_failed(
                "shot_ids",
                "重排列表必须与版本内镜头集合一致",
                trace,
            ));
        }
        let affected = self
            .repo
            .reorder_shots(&version_id, &input.shot_ids)
            .await?;
        bump_version(&self.repo, &version, input.expected_revision, trace).await?;
        self.record("storyboard.shot_reorder", &version_id, None, None, trace)
            .await?;
        Ok(affected)
    }

    /// 建立镜头-素材关联。
    pub async fn add_asset(
        &self,
        input: LinkAssetInput,
        trace: &TraceId,
    ) -> Result<ShotAsset, AppError> {
        let shot_id = require_text("shot_id", &input.shot_id, NAME_MAX, trace)?;
        let asset_id = require_text("asset_id", &input.asset_id, NAME_MAX, trace)?;
        let shot = self
            .repo
            .find_shot(&shot_id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;
        let usage_type = optional_text("usage_type", input.usage_type, trace)?
            .unwrap_or_else(|| "reference".to_owned());
        let link = ShotAsset {
            id: new_uuid(),
            shot_id: shot.id,
            asset_id,
            usage_type,
            created_at: current_timestamp_iso(),
        };
        self.repo.add_asset(&link).await?;
        Ok(link)
    }

    /// 列出镜头关联素材。
    pub async fn list_assets(
        &self,
        shot_id: &str,
        trace: &TraceId,
    ) -> Result<Vec<ShotAsset>, AppError> {
        let shot_id = require_text("shot_id", shot_id, NAME_MAX, trace)?;
        self.repo
            .find_shot(&shot_id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;
        self.repo.list_shot_assets(&shot_id).await
    }

    /// 删除镜头-素材关联；返回受影响行数。
    pub async fn remove_asset(&self, id: &str, trace: &TraceId) -> Result<u64, AppError> {
        let id = require_text("id", id, NAME_MAX, trace)?;
        let affected = self.repo.remove_asset(&id).await?;
        if affected == 0 {
            return Err(AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()));
        }
        self.record("storyboard.asset_remove", &id, None, None, trace)
            .await?;
        Ok(affected)
    }

    // ------------------------------------------------------------------
    // 内部辅助
    // ------------------------------------------------------------------

    /// 校验并插入镜头及其素材关联。
    async fn insert_shot(
        &self,
        version_id: &str,
        draft: ShotDraft,
        now: &str,
        trace: &TraceId,
    ) -> Result<StoryboardShot, AppError> {
        let shot = StoryboardShot {
            id: new_uuid(),
            storyboard_version_id: version_id.to_owned(),
            shot_number: draft.shot_number,
            duration_ms: draft.duration_ms,
            shot_size: draft.shot_size,
            camera_movement: draft.camera_movement,
            visual_description: draft.visual_description,
            voiceover: draft.voiceover,
            subtitle: draft.subtitle,
            audio_notes: draft.audio_notes,
            location: draft.location,
            production_notes: draft.production_notes,
        };
        self.repo.add_shot(&shot).await?;
        for asset in draft.assets {
            let asset_id = require_text("asset_id", &asset.asset_id, NAME_MAX, trace)?;
            let link = ShotAsset {
                id: new_uuid(),
                shot_id: shot.id.clone(),
                asset_id,
                usage_type: optional_text("usage_type", asset.usage_type, trace)?
                    .unwrap_or_else(|| "reference".to_owned()),
                created_at: now.to_owned(),
            };
            self.repo.add_asset(&link).await?;
        }
        Ok(shot)
    }

    /// 核对文案版本存在且归属指定项目。
    async fn ensure_script_version_belongs(
        &self,
        project_id: &str,
        script_version_id: &str,
        trace: &TraceId,
    ) -> Result<(), AppError> {
        let version = self
            .scripts
            .find_version(script_version_id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;
        let script = self
            .scripts
            .find_by_id(&version.script_id)
            .await?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()))?;
        if script.project_id != project_id {
            return Err(AppError::from_code(ErrorCode::NOT_FOUND, trace.clone()));
        }
        Ok(())
    }

    async fn record(
        &self,
        action: &str,
        resource_id: &str,
        before: Option<serde_json::Value>,
        after: Option<serde_json::Value>,
        trace: &TraceId,
    ) -> Result<(), AppError> {
        self.audit
            .record(
                AuditEntry::new(
                    ActorType::User,
                    action,
                    "storyboard",
                    OperationStatus::Success,
                    before,
                    after,
                )
                .with_resource_id(resource_id)
                .with_trace_id(trace.as_str()),
            )
            .await
    }
}

// ---------------------------------------------------------------------------
// 校验与快照辅助
// ---------------------------------------------------------------------------

/// 规范化一组镜头草稿：编号 >=1、时长正数、编号不重复、文本裁剪。
fn normalize_shots(shots: &[ShotDraft], trace: &TraceId) -> Result<Vec<ShotDraft>, AppError> {
    let mut seen = std::collections::HashSet::new();
    let mut normalized = Vec::with_capacity(shots.len());
    for draft in shots {
        if draft.shot_number < 1 {
            return Err(validation_failed("shot_number", "镜头编号必须 >= 1", trace));
        }
        if !seen.insert(draft.shot_number) {
            return Err(validation_failed(
                "shot_number",
                "同一版本内镜头编号不能重复",
                trace,
            ));
        }
        if let Some(duration) = draft.duration_ms {
            if duration < 1 {
                return Err(validation_failed(
                    "duration_ms",
                    "镜头时长必须为正数",
                    trace,
                ));
            }
        }
        let visual = require_text(
            "visual_description",
            &draft.visual_description,
            TEXT_MAX,
            trace,
        )?;
        normalized.push(ShotDraft {
            shot_number: draft.shot_number,
            duration_ms: draft.duration_ms,
            shot_size: optional_text("shot_size", draft.shot_size.clone(), trace)?,
            camera_movement: optional_text(
                "camera_movement",
                draft.camera_movement.clone(),
                trace,
            )?,
            visual_description: visual,
            voiceover: optional_text("voiceover", draft.voiceover.clone(), trace)?,
            subtitle: optional_text("subtitle", draft.subtitle.clone(), trace)?,
            audio_notes: optional_text("audio_notes", draft.audio_notes.clone(), trace)?,
            location: optional_text("location", draft.location.clone(), trace)?,
            production_notes: optional_text(
                "production_notes",
                draft.production_notes.clone(),
                trace,
            )?,
            assets: draft.assets.clone(),
        });
    }
    Ok(normalized)
}

/// 汇总镜头时长（空时长按 0）。
fn sum_duration(shots: &[ShotDraft]) -> Option<i64> {
    let total: i64 = shots.iter().filter_map(|s| s.duration_ms).sum();
    if total == 0 {
        None
    } else {
        Some(total)
    }
}

/// 复制源版本时按镜头编号匹配源镜头。
fn inherited_shots_match(inherited: &[StoryboardShot], shot_number: i64) -> Option<String> {
    inherited
        .iter()
        .find(|s| s.shot_number == shot_number)
        .map(|s| s.id.clone())
}

fn version_snapshot(version: &StoryboardVersion) -> serde_json::Value {
    json!({
        "id": version.id,
        "project_id": version.project_id,
        "script_version_id": version.script_version_id,
        "version_number": version.version_number,
        "total_duration_ms": version.total_duration_ms,
        "storyboard_status": version.storyboard_status.as_str(),
        "restored_from_version_id": version.restored_from_version_id,
    })
}

fn shot_snapshot(shot: &StoryboardShot) -> serde_json::Value {
    json!({
        "id": shot.id,
        "storyboard_version_id": shot.storyboard_version_id,
        "shot_number": shot.shot_number,
        "duration_ms": shot.duration_ms,
        "shot_size": shot.shot_size,
        "camera_movement": shot.camera_movement,
        "visual_description": shot.visual_description,
    })
}

fn require_text(field: &str, value: &str, max: usize, trace: &TraceId) -> Result<String, AppError> {
    let trimmed = value.trim().to_owned();
    if trimmed.is_empty() {
        return Err(validation_failed(field, "不能为空", trace));
    }
    if trimmed.chars().count() > max {
        return Err(validation_failed(
            field,
            &format!("长度不能超过 {max} 字符"),
            trace,
        ));
    }
    Ok(trimmed)
}

fn optional_text(
    field: &str,
    value: Option<String>,
    trace: &TraceId,
) -> Result<Option<String>, AppError> {
    match value {
        Some(raw) => {
            let trimmed = raw.trim().to_owned();
            if trimmed.is_empty() {
                Ok(None)
            } else {
                require_text(field, &trimmed, TEXT_MAX, trace).map(Some)
            }
        }
        None => Ok(None),
    }
}

fn validation_failed(field: &str, reason: &str, trace: &TraceId) -> AppError {
    AppError::new(
        ErrorCode::VALIDATION_FAILED,
        reason,
        Some(json!({ "field": field })),
        trace.clone(),
    )
}

/// 校验版本级乐观锁期望版本号；不匹配返回冻结码 `OPTIMISTIC_LOCK_FAILED`。
fn ensure_revision(
    version: &StoryboardVersion,
    expected_revision: i64,
    trace: &TraceId,
) -> Result<(), AppError> {
    if version.revision != expected_revision {
        return Err(AppError::new(
            ErrorCode::OPTIMISTIC_LOCK_FAILED,
            "分镜版本已被并发修改，请刷新后重试",
            Some(json!({
                "version_id": version.id,
                "expected_revision": expected_revision,
                "current_revision": version.revision,
            })),
            trace.clone(),
        ));
    }
    Ok(())
}

/// 写操作成功后在事务一致性口径下递增版本 `revision`；并发导致计数归零即报锁冲突。
async fn bump_version<R: StoryboardRepository>(
    repo: &R,
    version: &StoryboardVersion,
    expected_revision: i64,
    trace: &TraceId,
) -> Result<(), AppError> {
    let bumped = repo.bump_revision(&version.id, expected_revision).await?;
    if bumped == 0 {
        return Err(AppError::new(
            ErrorCode::OPTIMISTIC_LOCK_FAILED,
            "分镜版本已被并发修改，请刷新后重试",
            Some(json!({ "version_id": version.id })),
            trace.clone(),
        ));
    }
    Ok(())
}
