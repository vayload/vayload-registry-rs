use std::time::Duration;

use crate::config::AppState;
use crate::domain::{PluginName, PluginStatus, UserId};
use crate::errors::AppError;
use crate::services::plugin::PublishContext;
use crate::transports::http::dtos::plugin::*;
use crate::transports::http::middlewares::auth_guard::{AuthContext, AuthGuard};
use crate::transports::http::model::JsonResponse;
use actix_web::body::BodyStream;
use actix_web::Error as ActixError;
use actix_web::{web, HttpResponse, Result};
use futures::StreamExt;
use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct SearchMyPluginsParams {
    pub q: Option<String>,
    pub category: Option<String>,
    pub sort: Option<String>,
    pub page: Option<u32>,
    pub per_page: Option<u32>,
}

pub async fn search_my_plugins(
    auth: AuthGuard,
    state: web::Data<AppState>,
    params: web::Query<SearchMyPluginsParams>,
) -> Result<HttpResponse> {
    let plugin_service = state.plugin_service.clone();

    let plugins = plugin_service
        .list_plugins_by_owner(&auth.user_id)
        .await
        .map_err(|e| ActixError::from(AppError::Internal(format!("Search failed: {}", e))))?;

    let plugin_responses: Vec<PublicPluginListItem> = plugins
        .into_iter()
        .map(|p| PublicPluginListItem {
            id: p.id.into_inner(),
            name: p.name.as_str().to_string(),
            display_name: p.name.into_inner(),
            description: p.description,
            owner: OwnerSummary {
                id: p.owner.id,
                username: p.owner.username,
                avatar_url: None, // Need to enrich if available
            },
            pricing_type: "free".to_string(), // Placeholder
            total_downloads: 0,
            latest_stable_version: p.latest_stable_version,
            tags: p.tags.unwrap_or_default(),
            created_at: p.created_at,
        })
        .collect();

    let response = serde_json::json!({
        "data": plugin_responses,
        "page": params.page.unwrap_or(1),
        "limit": params.per_page.unwrap_or(20),
        "total": plugin_responses.len(),
        "totalPages": 1
    });

    Ok(HttpResponse::Ok().json(JsonResponse::success(response)))
}

use actix_multipart::form::{tempfile::TempFile, text::Text, MultipartForm};
use tokio::time::{sleep, Sleep};

#[derive(Debug, MultipartForm)]
pub struct PluginUploadForm {
    pub access: Text<String>,

    #[multipart(limit = "100MB")]
    pub file: TempFile,
}

pub async fn publish_plugin(
    auth: AuthContext,
    state: web::Data<AppState>,
    form: MultipartForm<PluginUploadForm>,
) -> Result<HttpResponse> {
    let plugin_service = state.plugin_service.clone();

    let access_level = form.access.clone();
    let uploaded_file = form.into_inner().file;

    let owner_id = UserId::new(auth.user_id.into());
    sleep(Duration::from_millis(4000)).await;

    let plugin = plugin_service
        .publish_plugin(
            PublishContext {
                auth_type: auth.auth_type,
                user_id: owner_id,
                scope: auth.scope,
                access: access_level,
            },
            uploaded_file,
        )
        .await
        .map_err(|e| ActixError::from(AppError::Internal(e.to_string())))?;

    Ok(HttpResponse::Created().json(JsonResponse::success(PluginResponse::from(plugin))))
}

pub async fn update_plugin_status(
    auth: AuthGuard,
    data: web::Data<AppState>,
    name_path: web::Path<(String, String)>,
    plugin_data: web::Json<UpdatePluginStatusRequest>,
) -> Result<HttpResponse> {
    let plugin_service = data.plugin_service.clone();

    let (name, version) = name_path.into_inner();
    let name = PluginName::new(name);
    let name = name.map_err(|e| ActixError::from(AppError::Validation(e.to_string())))?;

    let owner_id = UserId::new(auth.user_id.into());
    let status = PluginStatus::from_str(&plugin_data.status)
        .map_err(|e| ActixError::from(AppError::Validation(e.to_string())))?;

    plugin_service
        .update_plugin_status(name, version, owner_id, status)
        .await
        .map_err(|e| ActixError::from(AppError::Internal(e.to_string())))?;

    Ok(HttpResponse::NoContent().finish())
}

pub async fn delete_plugin(
    auth: AuthGuard,
    state: web::Data<AppState>,
    name_path: web::Path<String>,
) -> Result<HttpResponse> {
    let plugin_service = state.plugin_service.clone();

    let name = PluginName::new(name_path.into_inner());
    let name = name.map_err(|e| ActixError::from(AppError::Validation(e.to_string())))?;

    let plugin = plugin_service
        .get_plugin_by_name(name)
        .await
        .map_err(|e| ActixError::from(AppError::NotFound(e.to_string())))?;

    plugin_service
        .delete_plugin(plugin.id, UserId::new(auth.user_id))
        .await
        .map_err(|e| ActixError::from(AppError::Internal(format!("Failed to delete plugin: {}", e))))?;

    Ok(HttpResponse::NoContent().finish())
}

#[allow(unused)]
#[derive(Debug, Deserialize)]
pub struct SearchParams {
    pub q: Option<String>,
    pub category: Option<String>,
    pub sort: Option<String>,
    pub page: Option<u32>,
    pub per_page: Option<u32>,
}

pub async fn search_plugins(state: web::Data<AppState>, params: web::Query<SearchParams>) -> Result<HttpResponse> {
    let plugin_service = state.plugin_service.clone();

    let query = params.q.clone().unwrap_or_default();
    let plugins = plugin_service
        .search_plugins(&query)
        .await
        .map_err(|e| ActixError::from(AppError::Internal(format!("Search failed: {}", e))))?;

    let plugin_responses: Vec<PublicPluginListItem> = plugins
        .into_iter()
        .map(|p| PublicPluginListItem {
            id: p.id.into_inner(),
            name: p.name.as_str().to_string(),
            display_name: p.name.into_inner(),
            description: p.description,
            owner: OwnerSummary {
                id: p.owner.id,
                username: p.owner.username,
                avatar_url: None, // Need to enrich if available
            },
            pricing_type: "free".to_string(), // Placeholder
            total_downloads: 0,
            latest_stable_version: p.latest_stable_version,
            tags: p.tags.unwrap_or_default(),
            created_at: p.created_at,
        })
        .collect();

    let response = serde_json::json!({
        "data": plugin_responses,
        "page": params.page.unwrap_or(1),
        "limit": params.per_page.unwrap_or(20),
        "total": plugin_responses.len(),
        "totalPages": 1
    });

    Ok(HttpResponse::Ok().json(JsonResponse::success(response)))
}

pub async fn get_plugin_detail(state: web::Data<AppState>, name_path: web::Path<String>) -> Result<HttpResponse> {
    let plugin_service = state.plugin_service.clone();

    let name = PluginName::new(name_path.into_inner());
    let name = name.map_err(|e| ActixError::from(AppError::Validation(e.to_string())))?;

    let plugin = plugin_service
        .get_plugin_by_name(name)
        .await
        .map_err(|e| ActixError::from(AppError::NotFound(e.to_string())))?;

    let detail_response = PublicPluginDetail {
        id: plugin.id.into_inner(),
        name: plugin.name.as_str().to_string(),
        display_name: plugin.name.into_inner(),
        description: plugin.description,
        readme: plugin.readme,
        license: plugin.license,
        license_type: None,
        homepage_url: plugin.homepage_url,
        repo_url: plugin.repo_url,
        documentation_url: plugin.documentation_url,
        pricing_type: "free".to_string(),
        total_downloads: 0,
        owner: OwnerSummary {
            id: plugin.owner.id,
            username: plugin.owner.username,
            avatar_url: None,
        },
        versions_count: 0,
        average_rating: None,
        reviews_count: 0,
        tags: plugin.tags.unwrap_or_default(),
        created_at: plugin.created_at,
        updated_at: plugin.updated_at,
    };

    Ok(HttpResponse::Ok().json(JsonResponse::success(detail_response)))
}

#[derive(Deserialize)]
pub struct DownloadFilter {
    version: Option<String>,
}

pub async fn download_plugin(
    state: web::Data<AppState>,
    name_path: web::Path<String>,
    params: web::Query<DownloadFilter>,
) -> Result<HttpResponse, ActixError> {
    let plugin_service = state.plugin_service.clone();

    let name = PluginName::new(name_path.into_inner());
    let name = name.map_err(|e| ActixError::from(AppError::Validation(e.to_string())))?;

    let (download, metadata) = plugin_service
        .download_plugin(name.clone(), params.version.clone())
        .await
        .map_err(|e| ActixError::from(AppError::from_domain_error(e)))?;

    // Si hay una URL, redirigir
    if let Some(url) = download.url {
        return Ok(HttpResponse::TemporaryRedirect()
            .append_header(("Location", url))
            .append_header(("X-Plugin-Version", metadata.version))
            .append_header(("X-Checksum", metadata.sha256))
            .finish());
    }

    // Si hay un stream, devolverlo
    if let Some(stream) = download.stream {
        let mut response = HttpResponse::Ok();
        response.content_type(download.content_type);
        response.append_header((
            "Content-Disposition",
            format!("attachment; filename=\"{}-{}.tar.gz\"", name.as_str(), metadata.version),
        ));
        response.append_header(("X-Plugin-Version", metadata.version));
        response.append_header(("X-Checksum", metadata.sha256));

        if metadata.size_bytes > 0 {
            response.no_chunking(metadata.size_bytes as u64);
        }

        let stream = stream.map(|res| res.map_err(|e| ActixError::from(AppError::from_domain_error(e))));
        return Ok(response.body(BodyStream::new(stream)));
    }

    Err(ActixError::from(AppError::Internal(
        "No download source available".to_string(),
    )))
}

impl From<crate::domain::entities::plugin::Plugin> for PluginResponse {
    fn from(plugin: crate::domain::entities::plugin::Plugin) -> Self {
        Self {
            id: plugin.id.into_inner(),
            owner_id: plugin.owner.id,
            owner_username: plugin.owner.username,
            name: plugin.name.into_inner(),
            description: plugin.description,
            homepage_url: plugin.homepage_url,
            repo_url: plugin.repo_url,
            license: plugin.license,
            tags: plugin.tags,
            created_at: plugin.created_at,
            updated_at: plugin.updated_at,
        }
    }
}
