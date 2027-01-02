//! Provider / 模型目录 / 凭据引用仓储的 SQLite 适配器（docs/08 §3、§4、§6、§10；
//! docs/04 V1.2.5 `ai_providers` / `ai_provider_models` / `ai_credentials_refs`）。
//!
//! SQL 只出现在本模块（docs/06 §5.3）；唯一约束 / 外键由数据库保证，适配器把底层
//! 约束错误映射为 shared 冻结错误码，对外信封不携带 SQL / 路径 / 凭据片段。

use std::future::Future;

use domain::provider::{
    CredentialRefRecord, CredentialRefStatus, HealthCheckResult, ModelStatus, ModelType,
    NewCredentialRef, NewModel, NewProvider, ProviderModelRecord, ProviderRecord,
    ProviderRepository, ProviderStatus, ProviderType, UpdateModel, UpdateProvider,
};
use shared::error::{AppError, ErrorCode};
use shared::id::new_uuid;
use shared::time::current_timestamp_iso;
use shared::trace::TraceId;
use sqlx::{Pool, Sqlite};

use crate::account::map_sqlx;

#[derive(Debug, sqlx::FromRow)]
struct ProviderRow {
    id: String,
    provider_code: String,
    provider_name: String,
    provider_type: String,
    api_base_url: String,
    protocol_type: String,
    status: String,
    default_credential_ref_id: Option<String>,
    created_at: String,
    updated_at: String,
}

impl TryFrom<ProviderRow> for ProviderRecord {
    type Error = AppError;

    fn try_from(row: ProviderRow) -> Result<Self, Self::Error> {
        let provider_type = ProviderType::from_code(&row.provider_type)
            .ok_or_else(|| invalid_state("unknown provider type", &row.id))?;
        let status = ProviderStatus::from_code(&row.status)
            .ok_or_else(|| invalid_state("unknown provider status", &row.id))?;
        Ok(Self {
            id: row.id,
            provider_code: row.provider_code,
            provider_name: row.provider_name,
            provider_type,
            api_base_url: row.api_base_url,
            protocol_type: row.protocol_type,
            status,
            default_credential_ref_id: row.default_credential_ref_id,
            created_at: row.created_at,
            updated_at: row.updated_at,
        })
    }
}

#[derive(Debug, sqlx::FromRow)]
struct ModelRow {
    id: String,
    provider_id: String,
    model_code: String,
    model_name: String,
    model_type: String,
    supported_capabilities_json: Option<String>,
    context_window: Option<i64>,
    max_output_tokens: Option<i64>,
    input_price_per_million: Option<f64>,
    output_price_per_million: Option<f64>,
    cached_input_price_per_million: Option<f64>,
    currency_code: Option<String>,
    pricing_unit: Option<String>,
    pricing_updated_at: Option<String>,
    model_metadata_json: Option<String>,
    status: String,
    created_at: String,
    updated_at: String,
}

impl TryFrom<ModelRow> for ProviderModelRecord {
    type Error = AppError;

    fn try_from(row: ModelRow) -> Result<Self, Self::Error> {
        let model_type = ModelType::from_code(&row.model_type)
            .ok_or_else(|| invalid_state("unknown model type", &row.id))?;
        let status = ModelStatus::from_code(&row.status)
            .ok_or_else(|| invalid_state("unknown model status", &row.id))?;
        Ok(Self {
            id: row.id,
            provider_id: row.provider_id,
            model_code: row.model_code,
            model_name: row.model_name,
            model_type,
            supported_capabilities_json: row.supported_capabilities_json,
            context_window: row.context_window,
            max_output_tokens: row.max_output_tokens,
            input_price_per_million: row.input_price_per_million,
            output_price_per_million: row.output_price_per_million,
            cached_input_price_per_million: row.cached_input_price_per_million,
            currency_code: row.currency_code,
            pricing_unit: row.pricing_unit,
            pricing_updated_at: row.pricing_updated_at,
            model_metadata_json: row.model_metadata_json,
            status,
            created_at: row.created_at,
            updated_at: row.updated_at,
        })
    }
}

#[derive(Debug, sqlx::FromRow)]
struct CredentialRow {
    id: String,
    provider_id: String,
    credential_name: String,
    secure_storage_type: String,
    secure_storage_ref: String,
    credential_status: String,
    last_verified_at: Option<String>,
    last_error_code: Option<String>,
    created_at: String,
    updated_at: String,
}

impl TryFrom<CredentialRow> for CredentialRefRecord {
    type Error = AppError;

    fn try_from(row: CredentialRow) -> Result<Self, Self::Error> {
        let credential_status = CredentialRefStatus::from_code(&row.credential_status)
            .ok_or_else(|| invalid_state("unknown credential status", &row.id))?;
        Ok(Self {
            id: row.id,
            provider_id: row.provider_id,
            credential_name: row.credential_name,
            secure_storage_type: row.secure_storage_type,
            secure_storage_ref: row.secure_storage_ref,
            credential_status,
            last_verified_at: row.last_verified_at,
            last_error_code: row.last_error_code,
            created_at: row.created_at,
            updated_at: row.updated_at,
        })
    }
}

fn invalid_state(message: &str, id: &str) -> AppError {
    AppError::new(
        ErrorCode::INVALID_STATE,
        format!("{message}: {id}"),
        None,
        TraceId::generate(),
    )
}

/// [`ProviderRepository`] 的 SQLite 实现。
#[derive(Clone)]
pub struct SqliteProviderRepository {
    pool: Pool<Sqlite>,
}

impl SqliteProviderRepository {
    pub fn new(pool: Pool<Sqlite>) -> Self {
        Self { pool }
    }
}

impl ProviderRepository for SqliteProviderRepository {
    fn list_providers(&self) -> impl Future<Output = Result<Vec<ProviderRecord>, AppError>> + Send {
        let pool = self.pool.clone();
        async move {
            let rows = sqlx::query_as::<_, ProviderRow>(
                r#"
                SELECT id, provider_code, provider_name, provider_type, api_base_url,
                       protocol_type, status, default_credential_ref_id, created_at, updated_at
                FROM ai_providers
                ORDER BY provider_code ASC
                "#,
            )
            .fetch_all(&pool)
            .await
            .map_err(map_sqlx)?;
            rows.into_iter().map(TryInto::try_into).collect()
        }
    }

    fn find_provider(
        &self,
        id: &str,
    ) -> impl Future<Output = Result<Option<ProviderRecord>, AppError>> + Send {
        let pool = self.pool.clone();
        let id = id.to_owned();
        async move {
            let row = sqlx::query_as::<_, ProviderRow>(
                r#"
                SELECT id, provider_code, provider_name, provider_type, api_base_url,
                       protocol_type, status, default_credential_ref_id, created_at, updated_at
                FROM ai_providers WHERE id = ?1
                "#,
            )
            .bind(&id)
            .fetch_optional(&pool)
            .await
            .map_err(map_sqlx)?;
            row.map(TryInto::try_into).transpose()
        }
    }

    fn find_provider_by_code(
        &self,
        code: &str,
    ) -> impl Future<Output = Result<Option<ProviderRecord>, AppError>> + Send {
        let pool = self.pool.clone();
        let code = code.to_owned();
        async move {
            let row = sqlx::query_as::<_, ProviderRow>(
                r#"
                SELECT id, provider_code, provider_name, provider_type, api_base_url,
                       protocol_type, status, default_credential_ref_id, created_at, updated_at
                FROM ai_providers WHERE provider_code = ?1
                "#,
            )
            .bind(&code)
            .fetch_optional(&pool)
            .await
            .map_err(map_sqlx)?;
            row.map(TryInto::try_into).transpose()
        }
    }

    fn create_provider(
        &self,
        cmd: NewProvider,
    ) -> impl Future<Output = Result<ProviderRecord, AppError>> + Send {
        let pool = self.pool.clone();
        async move {
            let id = new_uuid();
            let now = current_timestamp_iso();
            sqlx::query(
                r#"
                INSERT INTO ai_providers (
                    id, provider_code, provider_name, provider_type, api_base_url,
                    protocol_type, status, default_credential_ref_id, created_at, updated_at
                ) VALUES (?, ?, ?, ?, ?, ?, 'enabled', ?, ?, ?)
                "#,
            )
            .bind(&id)
            .bind(&cmd.provider_code)
            .bind(&cmd.provider_name)
            .bind(cmd.provider_type.as_str())
            .bind(&cmd.api_base_url)
            .bind(&cmd.protocol_type)
            .bind(&cmd.default_credential_ref_id)
            .bind(&now)
            .bind(&now)
            .execute(&pool)
            .await
            .map_err(map_sqlx)?;

            sqlx::query_as::<_, ProviderRow>(
                r#"
                SELECT id, provider_code, provider_name, provider_type, api_base_url,
                       protocol_type, status, default_credential_ref_id, created_at, updated_at
                FROM ai_providers WHERE id = ?1
                "#,
            )
            .bind(&id)
            .fetch_optional(&pool)
            .await
            .map_err(map_sqlx)?
            .map(TryInto::try_into)
            .transpose()?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, TraceId::generate()))
        }
    }

    fn update_provider(
        &self,
        id: &str,
        cmd: UpdateProvider,
    ) -> impl Future<Output = Result<ProviderRecord, AppError>> + Send {
        let pool = self.pool.clone();
        let id = id.to_owned();
        async move {
            let now = current_timestamp_iso();
            let bind_default = cmd.default_credential_ref_id.is_some();
            let default_ref_id = cmd.default_credential_ref_id.and_then(|v| v);
            sqlx::query(
                r#"
                UPDATE ai_providers SET
                    provider_name = COALESCE(?2, provider_name),
                    api_base_url = COALESCE(?3, api_base_url),
                    protocol_type = COALESCE(?4, protocol_type),
                    status = COALESCE(?5, status),
                    default_credential_ref_id = CASE WHEN ?7 = 1 THEN ?6 ELSE default_credential_ref_id END,
                    updated_at = ?8
                WHERE id = ?1
                "#,
            )
            .bind(&id)
            .bind(cmd.provider_name)
            .bind(cmd.api_base_url)
            .bind(cmd.protocol_type)
            .bind(cmd.status.map(|s| s.as_str().to_owned()))
            .bind(default_ref_id)
            .bind(i64::from(bind_default))
            .bind(&now)
            .execute(&pool)
            .await
            .map_err(map_sqlx)?;

            sqlx::query_as::<_, ProviderRow>(
                r#"
                SELECT id, provider_code, provider_name, provider_type, api_base_url,
                       protocol_type, status, default_credential_ref_id, created_at, updated_at
                FROM ai_providers WHERE id = ?1
                "#,
            )
            .bind(&id)
            .fetch_optional(&pool)
            .await
            .map_err(map_sqlx)?
            .map(TryInto::try_into)
            .transpose()?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, TraceId::generate()))
        }
    }

    fn list_models(
        &self,
        provider_id: &str,
    ) -> impl Future<Output = Result<Vec<ProviderModelRecord>, AppError>> + Send {
        let pool = self.pool.clone();
        let provider_id = provider_id.to_owned();
        async move {
            let rows = sqlx::query_as::<_, ModelRow>(
                r#"
                SELECT id, provider_id, model_code, model_name, model_type,
                       supported_capabilities_json, context_window, max_output_tokens,
                       input_price_per_million, output_price_per_million, cached_input_price_per_million,
                       currency_code, pricing_unit, pricing_updated_at, model_metadata_json,
                       status, created_at, updated_at
                FROM ai_provider_models WHERE provider_id = ?1
                ORDER BY model_code ASC
                "#,
            )
            .bind(&provider_id)
            .fetch_all(&pool)
            .await
            .map_err(map_sqlx)?;
            rows.into_iter().map(TryInto::try_into).collect()
        }
    }

    fn find_model(
        &self,
        id: &str,
    ) -> impl Future<Output = Result<Option<ProviderModelRecord>, AppError>> + Send {
        let pool = self.pool.clone();
        let id = id.to_owned();
        async move {
            let row = sqlx::query_as::<_, ModelRow>(
                r#"
                SELECT id, provider_id, model_code, model_name, model_type,
                       supported_capabilities_json, context_window, max_output_tokens,
                       input_price_per_million, output_price_per_million, cached_input_price_per_million,
                       currency_code, pricing_unit, pricing_updated_at, model_metadata_json,
                       status, created_at, updated_at
                FROM ai_provider_models WHERE id = ?1
                "#,
            )
            .bind(&id)
            .fetch_optional(&pool)
            .await
            .map_err(map_sqlx)?;
            row.map(TryInto::try_into).transpose()
        }
    }

    fn create_model(
        &self,
        cmd: NewModel,
    ) -> impl Future<Output = Result<ProviderModelRecord, AppError>> + Send {
        let pool = self.pool.clone();
        async move {
            let id = new_uuid();
            let now = current_timestamp_iso();
            let pricing_updated_at = if cmd.input_price_per_million.is_some()
                || cmd.output_price_per_million.is_some()
                || cmd.cached_input_price_per_million.is_some()
            {
                Some(now.clone())
            } else {
                None
            };
            sqlx::query(
                r#"
                INSERT INTO ai_provider_models (
                    id, provider_id, model_code, model_name, model_type,
                    supported_capabilities_json, context_window, max_output_tokens,
                    input_price_per_million, output_price_per_million, cached_input_price_per_million,
                    currency_code, pricing_unit, pricing_updated_at, model_metadata_json,
                    status, created_at, updated_at
                ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
                "#,
            )
            .bind(&id)
            .bind(&cmd.provider_id)
            .bind(&cmd.model_code)
            .bind(&cmd.model_name)
            .bind(cmd.model_type.as_str())
            .bind(&cmd.supported_capabilities_json)
            .bind(cmd.context_window)
            .bind(cmd.max_output_tokens)
            .bind(cmd.input_price_per_million)
            .bind(cmd.output_price_per_million)
            .bind(cmd.cached_input_price_per_million)
            .bind(&cmd.currency_code)
            .bind(&cmd.pricing_unit)
            .bind(&pricing_updated_at)
            .bind(&cmd.model_metadata_json)
            .bind(cmd.status.as_str())
            .bind(&now)
            .bind(&now)
            .execute(&pool)
            .await
            .map_err(map_sqlx)?;

            sqlx::query_as::<_, ModelRow>(
                r#"
                SELECT id, provider_id, model_code, model_name, model_type,
                       supported_capabilities_json, context_window, max_output_tokens,
                       input_price_per_million, output_price_per_million, cached_input_price_per_million,
                       currency_code, pricing_unit, pricing_updated_at, model_metadata_json,
                       status, created_at, updated_at
                FROM ai_provider_models WHERE id = ?1
                "#,
            )
            .bind(&id)
            .fetch_optional(&pool)
            .await
            .map_err(map_sqlx)?
            .map(TryInto::try_into)
            .transpose()?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, TraceId::generate()))
        }
    }

    fn update_model(
        &self,
        id: &str,
        cmd: UpdateModel,
    ) -> impl Future<Output = Result<ProviderModelRecord, AppError>> + Send {
        let pool = self.pool.clone();
        let id = id.to_owned();
        async move {
            let now = current_timestamp_iso();
            let has_price = cmd.input_price_per_million.is_some()
                || cmd.output_price_per_million.is_some()
                || cmd.cached_input_price_per_million.is_some();
            sqlx::query(
                r#"
                UPDATE ai_provider_models SET
                    model_name = COALESCE(?2, model_name),
                    model_type = COALESCE(?3, model_type),
                    supported_capabilities_json = COALESCE(?4, supported_capabilities_json),
                    context_window = COALESCE(?5, context_window),
                    max_output_tokens = COALESCE(?6, max_output_tokens),
                    input_price_per_million = COALESCE(?7, input_price_per_million),
                    output_price_per_million = COALESCE(?8, output_price_per_million),
                    cached_input_price_per_million = COALESCE(?9, cached_input_price_per_million),
                    currency_code = COALESCE(?10, currency_code),
                    pricing_unit = COALESCE(?11, pricing_unit),
                    model_metadata_json = COALESCE(?12, model_metadata_json),
                    status = COALESCE(?13, status),
                    pricing_updated_at = CASE WHEN ?14 = 1 THEN ?15 ELSE pricing_updated_at END,
                    updated_at = ?15
                WHERE id = ?1
                "#,
            )
            .bind(&id)
            .bind(cmd.model_name)
            .bind(cmd.model_type.map(|t| t.as_str().to_owned()))
            .bind(cmd.supported_capabilities_json)
            .bind(cmd.context_window)
            .bind(cmd.max_output_tokens)
            .bind(cmd.input_price_per_million)
            .bind(cmd.output_price_per_million)
            .bind(cmd.cached_input_price_per_million)
            .bind(cmd.currency_code)
            .bind(cmd.pricing_unit)
            .bind(cmd.model_metadata_json)
            .bind(cmd.status.map(|s| s.as_str().to_owned()))
            .bind(if has_price { 1 } else { 0 })
            .bind(&now)
            .execute(&pool)
            .await
            .map_err(map_sqlx)?;

            sqlx::query_as::<_, ModelRow>(
                r#"
                SELECT id, provider_id, model_code, model_name, model_type,
                       supported_capabilities_json, context_window, max_output_tokens,
                       input_price_per_million, output_price_per_million, cached_input_price_per_million,
                       currency_code, pricing_unit, pricing_updated_at, model_metadata_json,
                       status, created_at, updated_at
                FROM ai_provider_models WHERE id = ?1
                "#,
            )
            .bind(&id)
            .fetch_optional(&pool)
            .await
            .map_err(map_sqlx)?
            .map(TryInto::try_into)
            .transpose()?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, TraceId::generate()))
        }
    }

    fn list_credentials(
        &self,
        provider_id: &str,
    ) -> impl Future<Output = Result<Vec<CredentialRefRecord>, AppError>> + Send {
        let pool = self.pool.clone();
        let provider_id = provider_id.to_owned();
        async move {
            let rows = sqlx::query_as::<_, CredentialRow>(
                r#"
                SELECT id, provider_id, credential_name, secure_storage_type, secure_storage_ref,
                       credential_status, last_verified_at, last_error_code, created_at, updated_at
                FROM ai_credentials_refs WHERE provider_id = ?1
                ORDER BY created_at ASC
                "#,
            )
            .bind(&provider_id)
            .fetch_all(&pool)
            .await
            .map_err(map_sqlx)?;
            rows.into_iter().map(TryInto::try_into).collect()
        }
    }

    fn find_credential(
        &self,
        id: &str,
    ) -> impl Future<Output = Result<Option<CredentialRefRecord>, AppError>> + Send {
        let pool = self.pool.clone();
        let id = id.to_owned();
        async move {
            let row = sqlx::query_as::<_, CredentialRow>(
                r#"
                SELECT id, provider_id, credential_name, secure_storage_type, secure_storage_ref,
                       credential_status, last_verified_at, last_error_code, created_at, updated_at
                FROM ai_credentials_refs WHERE id = ?1
                "#,
            )
            .bind(&id)
            .fetch_optional(&pool)
            .await
            .map_err(map_sqlx)?;
            row.map(TryInto::try_into).transpose()
        }
    }

    fn upsert_credential(
        &self,
        cmd: NewCredentialRef,
    ) -> impl Future<Output = Result<CredentialRefRecord, AppError>> + Send {
        let pool = self.pool.clone();
        async move {
            let existing = sqlx::query_as::<_, CredentialRow>(
                r#"
                SELECT id, provider_id, credential_name, secure_storage_type, secure_storage_ref,
                       credential_status, last_verified_at, last_error_code, created_at, updated_at
                FROM ai_credentials_refs
                WHERE provider_id = ?1 AND credential_name = ?2
                "#,
            )
            .bind(&cmd.provider_id)
            .bind(&cmd.credential_name)
            .fetch_optional(&pool)
            .await
            .map_err(map_sqlx)?;

            let now = current_timestamp_iso();
            let id = match existing {
                Some(row) => {
                    sqlx::query(
                        r#"
                        UPDATE ai_credentials_refs SET
                            secure_storage_type = ?2,
                            secure_storage_ref = ?3,
                            credential_status = ?4,
                            last_error_code = ?5,
                            updated_at = ?6
                        WHERE id = ?1
                        "#,
                    )
                    .bind(&row.id)
                    .bind(&cmd.secure_storage_type)
                    .bind(&cmd.secure_storage_ref)
                    .bind(cmd.credential_status.as_str())
                    .bind(&cmd.last_error_code)
                    .bind(&now)
                    .execute(&pool)
                    .await
                    .map_err(map_sqlx)?;
                    row.id
                }
                None => {
                    let id = new_uuid();
                    sqlx::query(
                        r#"
                        INSERT INTO ai_credentials_refs (
                            id, provider_id, credential_name, secure_storage_type, secure_storage_ref,
                            credential_status, last_verified_at, last_error_code, created_at, updated_at
                        ) VALUES (?, ?, ?, ?, ?, ?, NULL, ?, ?, ?)
                        "#,
                    )
                    .bind(&id)
                    .bind(&cmd.provider_id)
                    .bind(&cmd.credential_name)
                    .bind(&cmd.secure_storage_type)
                    .bind(&cmd.secure_storage_ref)
                    .bind(cmd.credential_status.as_str())
                    .bind(&cmd.last_error_code)
                    .bind(&now)
                    .bind(&now)
                    .execute(&pool)
                    .await
                    .map_err(map_sqlx)?;
                    id
                }
            };

            sqlx::query_as::<_, CredentialRow>(
                r#"
                SELECT id, provider_id, credential_name, secure_storage_type, secure_storage_ref,
                       credential_status, last_verified_at, last_error_code, created_at, updated_at
                FROM ai_credentials_refs WHERE id = ?1
                "#,
            )
            .bind(&id)
            .fetch_optional(&pool)
            .await
            .map_err(map_sqlx)?
            .map(TryInto::try_into)
            .transpose()?
            .ok_or_else(|| AppError::from_code(ErrorCode::NOT_FOUND, TraceId::generate()))
        }
    }

    fn delete_credential(&self, id: &str) -> impl Future<Output = Result<(), AppError>> + Send {
        let pool = self.pool.clone();
        let id = id.to_owned();
        async move {
            sqlx::query("DELETE FROM ai_credentials_refs WHERE id = ?1")
                .bind(&id)
                .execute(&pool)
                .await
                .map_err(map_sqlx)?;
            Ok(())
        }
    }

    fn bind_default_credential(
        &self,
        provider_id: &str,
        credential_ref_id: &str,
    ) -> impl Future<Output = Result<(), AppError>> + Send {
        let pool = self.pool.clone();
        let provider_id = provider_id.to_owned();
        let credential_ref_id = credential_ref_id.to_owned();
        async move {
            // 外键保证凭据归属于该 Provider；引用不存在时外键约束报错并经 map_sqlx 映射。
            sqlx::query(
                r#"
                UPDATE ai_providers SET default_credential_ref_id = ?2, updated_at = ?3
                WHERE id = ?1
                "#,
            )
            .bind(&provider_id)
            .bind(&credential_ref_id)
            .bind(current_timestamp_iso())
            .execute(&pool)
            .await
            .map_err(map_sqlx)?;
            Ok(())
        }
    }

    fn record_health_check(
        &self,
        provider_id: &str,
        credential_ref_id: Option<&str>,
        result: &HealthCheckResult,
    ) -> impl Future<Output = Result<(), AppError>> + Send {
        let pool = self.pool.clone();
        let provider_id = provider_id.to_owned();
        let credential_ref_id = credential_ref_id.map(|v| v.to_owned());
        let latency_ms = result.latency_ms;
        let error_code = result.error_code.clone();
        let safe_detail = result.safe_detail.clone();
        let check_status = if result.success { "success" } else { "failure" };
        async move {
            sqlx::query(
                r#"
                INSERT INTO ai_provider_health_checks (
                    id, provider_id, credential_ref_id, check_status, latency_ms,
                    error_code, safe_detail, checked_at
                ) VALUES (?, ?, ?, ?, ?, ?, ?, CURRENT_TIMESTAMP)
                "#,
            )
            .bind(new_uuid())
            .bind(&provider_id)
            .bind(credential_ref_id)
            .bind(check_status)
            .bind(latency_ms)
            .bind(&error_code)
            .bind(&safe_detail)
            .execute(&pool)
            .await
            .map_err(map_sqlx)?;
            Ok(())
        }
    }

    fn update_credential_status(
        &self,
        id: &str,
        status: CredentialRefStatus,
        last_verified_at: Option<&str>,
        last_error_code: Option<&str>,
    ) -> impl Future<Output = Result<(), AppError>> + Send {
        let pool = self.pool.clone();
        let id = id.to_owned();
        let last_verified_at = last_verified_at.map(|v| v.to_owned());
        let last_error_code = last_error_code.map(|v| v.to_owned());
        async move {
            sqlx::query(
                r#"
                UPDATE ai_credentials_refs SET
                    credential_status = ?2,
                    last_verified_at = ?3,
                    last_error_code = ?4,
                    updated_at = CURRENT_TIMESTAMP
                WHERE id = ?1
                "#,
            )
            .bind(&id)
            .bind(status.as_str())
            .bind(&last_verified_at)
            .bind(&last_error_code)
            .execute(&pool)
            .await
            .map_err(map_sqlx)?;
            Ok(())
        }
    }
}
