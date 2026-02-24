use actix_multipart::form::tempfile::TempFile;
use flate2::read::GzDecoder;
use serde::Deserialize;
use std::io::Read;
use std::path::PathBuf;
use std::sync::Arc;
use tar::Archive;
use tokio::task;
use zip::ZipArchive;

use futures::StreamExt;

use crate::domain::security::AuthType;
use crate::domain::{
    DomainError, KeyScope, Plugin, PluginId, PluginMeta, PluginName, PluginOwner, PluginRepository, PluginStatus,
    PluginVersion, PluginVisibility, UserId, VersionMatcher,
};
use crate::infrastructure::storage::{PluginDownload, PluginStore};
use crate::services::PluginPackager;

const LIMIT_FREE_BYTES: usize = 1024 * 1024 * 10; // 10 MB
const MAX_FILES: usize = 200;
const MAX_SINGLE_FILE_SIZE: usize = 1024 * 1024 * 5; // 5 MB
const MAX_UNCOMPRESSED_TOTAL: usize = 1024 * 1024 * 100; // 100 MB

pub struct Extracted {
    manifest: String,
    readme: Option<String>,
    license: Option<String>,
}

#[derive(Debug, PartialEq, Deserialize)]
struct PluginMetadata {
    name: String,
    display_name: String,
    version: String,
    description: Option<String>,
    license: Option<String>,
    homepage: Option<String>,
    repository: Option<String>,
    access: Option<String>,
}

pub struct PublishContext {
    pub auth_type: AuthType,
    pub user_id: UserId,
    pub scope: Option<KeyScope>,
    pub access: String,
}

pub enum MutationsTypes {
    Create,
    Update,
}

pub struct PluginService {
    plugin_repository: Arc<dyn PluginRepository>,
    plugin_store: Arc<dyn PluginStore>,
}

impl PluginService {
    pub fn new(plugin_repository: Arc<dyn PluginRepository>, plugin_store: Arc<dyn PluginStore>) -> Self {
        Self { plugin_repository, plugin_store }
    }

    /// Publish a plugin
    /// If plugin exists, append new version if is changed
    /// Only work if plugin is mine
    pub async fn publish_plugin(&self, ctx: PublishContext, file: TempFile) -> Result<Plugin, DomainError> {
        // Initial check if we can process it (just for size now, conversion happens later)
        if file.size > LIMIT_FREE_BYTES {
            return Err(DomainError::Validation("Upload too large".to_string()));
        }
        let extracted = self.extract_metadata(file.file.path().to_path_buf()).await?;

        let metadata = serde_json5::from_str::<PluginMetadata>(&extracted.manifest);
        let metadata = metadata.map_err(|e| DomainError::Validation(e.to_string()))?;

        let name = PluginName::new(metadata.name.clone())?;
        let visibility = PluginVisibility::from_str(&ctx.access)?;

        let (plugin, mutation_type) = match self.plugin_repository.get_by_name(&name).await? {
            Some(plugin) => {
                // Check if the user is the owner
                if plugin.owner.id != ctx.user_id.as_str() {
                    return Err(DomainError::Unauthorized(
                        "You are not the owner of this plugin".to_string(),
                    ));
                }

                // Check version before is uploaded
                let version_exists = self.plugin_repository.has_version_uploaded(&name, &metadata.version).await?;

                if version_exists {
                    return Err(DomainError::AlreadyExists(format!(
                        "Plugin with name '{}' and version '{}' already exists. Upload a new version",
                        name.as_str(),
                        metadata.version
                    )));
                }

                (plugin, MutationsTypes::Update)
            },
            None => {
                let mut new_plugin = Plugin::new(
                    PluginId::new(ulid::Ulid::new().to_string().to_lowercase()),
                    name,
                    PluginOwner {
                        id: ctx.user_id.as_str().to_string(),
                        username: "".to_string(),
                    },
                    metadata.description,
                    metadata.homepage,
                    metadata.repository,
                    None,
                    extracted.readme.clone(),
                    extracted.license.clone(),
                    visibility,
                    Some(vec![]),
                );
                new_plugin.update_latest_versions(Some(metadata.version.clone()), None);

                // self.plugin_repository.create(new_plugin.clone()).await?;
                (new_plugin, MutationsTypes::Create)
            },
        };

        let plugin_name_str = plugin.name.as_str().to_string();
        let version_str = metadata.version.clone();
        let version_for_pack = version_str.clone();
        let temp_path = file.file.path().to_path_buf();

        let (processed_path, total_files) = task::spawn_blocking(move || -> Result<(PathBuf, i32), std::io::Error> {
            let packager = PluginPackager::new();
            let is_zip = temp_path.extension().map_or(false, |ext| ext == "zip");

            let total_files: i32;
            let final_path: PathBuf;

            if is_zip {
                let zip_file = std::fs::File::open(&temp_path)?;
                let tmp_path = std::env::temp_dir().join(format!("{}-{}.tar.gz", plugin_name_str, version_for_pack));
                let tar_gz_file = std::fs::File::create(&tmp_path)?;
                total_files = packager
                    .convert_zip_to_tar_gz(zip_file, tar_gz_file)
                    .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;
                final_path = tmp_path;
            } else {
                // Ya es TAR.GZ — solo contamos archivos
                let file = std::fs::File::open(&temp_path)?;
                let tar = GzDecoder::new(file);
                let mut archive = Archive::new(tar);
                total_files = archive.entries()?.count() as i32;
                final_path = temp_path;
            }

            Ok((final_path, total_files))
        })
        .await
        .map_err(|e| DomainError::Internal(format!("Blocking error: {}", e)))?
        .map_err(|e| DomainError::Internal(format!("File processing error: {}", e)))?;

        let file_to_upload = tokio::fs::File::open(&processed_path)
            .await
            .map_err(|e| DomainError::Internal(format!("Cannot open processed file: {}", e)))?;

        let stream = tokio_util::io::ReaderStream::new(file_to_upload)
            .map(|res| res.map_err(|e| DomainError::Internal(e.to_string())))
            .boxed();

        let version = version_str.clone();
        let (filename, filesize, sha256) = self.plugin_store.save(&plugin.name.as_str(), &version, stream).await?;

        let _ = tokio::fs::remove_file(processed_path).await;

        let version_id = ulid::Ulid::new().to_string().to_lowercase();
        let plugin_version = PluginVersion::new(
            version_id,
            plugin.id.clone(),
            metadata.version.clone(),
            extracted.manifest,
            format!("sha256-{}", sha256),
            filename,
            filesize,
            total_files,
            None,
            None,
            None,
        );

        self.plugin_repository.create_version(plugin_version).await?;
        self.plugin_repository.update_latest_versions(&plugin.id, metadata.version.clone()).await?;

        Ok(plugin)
    }

    pub async fn download_plugin(
        &self,
        name: PluginName,
        version: Option<String>,
    ) -> Result<(PluginDownload, PluginMeta), DomainError> {
        let finded_plugin = self
            .plugin_repository
            .get_by_name(&name)
            .await?
            .ok_or_else(|| DomainError::NotFound("Plugin not found".to_string()))?;

        let (plugin, meta) = match VersionMatcher::from_option(version.as_deref()) {
            VersionMatcher::Beta => {
                let latest_version = finded_plugin
                    .latest_stable_version
                    .ok_or(DomainError::NotFound("No stable version available".into()))?;

                let plugin = self
                    .plugin_repository
                    .get_version(&finded_plugin.id, &latest_version)
                    .await?
                    .ok_or(DomainError::NotFound("Version not found".into()))?;
                let meta = PluginMeta {
                    id: finded_plugin.id.clone(),
                    version: latest_version,
                    sha256: plugin.sha256.clone(),
                    size_bytes: plugin.size_bytes,
                };

                (plugin, meta)
            },
            VersionMatcher::Stable => {
                let latest_version = finded_plugin
                    .latest_stable_version
                    .ok_or(DomainError::NotFound("No stable version available".into()))?;

                let plugin = self
                    .plugin_repository
                    .get_version(&finded_plugin.id, &latest_version)
                    .await?
                    .ok_or(DomainError::NotFound("Version not found".into()))?;
                let meta = PluginMeta {
                    id: finded_plugin.id.clone(),
                    version: latest_version,
                    sha256: plugin.sha256.clone(),
                    size_bytes: plugin.size_bytes,
                };

                (plugin, meta)
            },
            VersionMatcher::ExactVersion(version) => {
                let plugin = self
                    .plugin_repository
                    .get_version(&finded_plugin.id, &version)
                    .await?
                    .ok_or(DomainError::NotFound("Version not found".into()))?;
                let meta = PluginMeta {
                    id: finded_plugin.id.clone(),
                    version: version,
                    sha256: plugin.sha256.clone(),
                    size_bytes: plugin.size_bytes,
                };

                (plugin, meta)
            },
        };

        let plugin_id = PluginId::new(plugin.id);

        let download = self.plugin_store.fetch(name.as_str(), meta.version.as_str()).await?;

        self.plugin_repository.update_downloads(&plugin_id, meta.version.as_str(), 1).await?;

        Ok((download, meta))
    }

    pub async fn get_plugin(&self, id: PluginId) -> Result<Plugin, DomainError> {
        self.plugin_repository
            .get_by_id(&id)
            .await?
            .ok_or_else(|| DomainError::NotFound("Plugin not found".to_string()))
    }

    pub async fn get_plugin_by_name(&self, name: PluginName) -> Result<Plugin, DomainError> {
        self.plugin_repository
            .get_by_name(&name)
            .await?
            .ok_or_else(|| DomainError::NotFound("Plugin not found".to_string()))
    }

    pub async fn update_plugin_status(
        &self,
        name: PluginName,
        version: String,
        owner_id: UserId,
        status: PluginStatus,
    ) -> Result<(), DomainError> {
        let plugin = self
            .plugin_repository
            .get_by_name_and_version(&name, &version)
            .await?
            .ok_or_else(|| DomainError::NotFound("Plugin not found".to_string()))?;

        if plugin.owner.id.ne(owner_id.as_str()) {
            return Err(DomainError::Validation(
                "Only the owner can update the plugin status".to_string(),
            ));
        }

        if !plugin.status.can_transition_to(status) {
            return Err(DomainError::Validation(format!(
                "Cannot transition status from {} to {}",
                plugin.status.as_str(),
                status.as_str()
            )));
        }

        self.plugin_repository.update_status(&plugin.id, status).await
    }

    pub async fn delete_plugin(&self, id: PluginId, owner_id: UserId) -> Result<(), DomainError> {
        let plugin = self.get_plugin(id.clone()).await?;

        if plugin.owner.id != owner_id.as_str() {
            return Err(DomainError::Validation(
                "Only the owner can delete the plugin".to_string(),
            ));
        }

        self.plugin_repository.delete(&id).await
    }

    pub async fn list_plugins_by_owner(&self, owner_id: &str) -> Result<Vec<Plugin>, DomainError> {
        self.plugin_repository.list_by_owner(owner_id).await
    }

    #[allow(unused)]
    pub async fn search_plugins(&self, query: &str) -> Result<Vec<Plugin>, DomainError> {
        self.plugin_repository.search(query).await
    }

    #[allow(unused)]
    pub async fn search_plugins_with_filters(
        &self,
        filter: crate::domain::repositories::plugin::PluginFilter,
    ) -> Result<Vec<Plugin>, DomainError> {
        self.plugin_repository.search_with_filters(filter).await
    }

    async fn extract_metadata(&self, temp_file_path: PathBuf) -> Result<Extracted, DomainError> {
        task::spawn_blocking(move || {
            let is_zip = temp_file_path.extension().map_or(false, |ext| ext == "zip");

            if is_zip {
                let file = std::fs::File::open(&temp_file_path)
                    .map_err(|_| DomainError::Internal("Could not open temp file".to_string()))?;
                let mut zip =
                    ZipArchive::new(file).map_err(|_| DomainError::Validation("Invalid ZIP file".to_string()))?;

                if zip.len() > MAX_FILES {
                    return Err(DomainError::Validation("Too many files in ZIP".to_string()));
                }

                let mut manifest = None;
                let mut readme = None;
                let mut license = None;
                let mut total_uncompressed = 0usize;

                let is_allowed_path = |path: &str| -> bool {
                    matches!(path, "plugin.json5" | "README.md" | "LICENSE.md" | "init.lua") || path.starts_with("src/")
                };

                for i in 0..zip.len() {
                    let mut file =
                        zip.by_index(i).map_err(|_| DomainError::Validation("ZIP read error".to_string()))?;
                    let name = file.name().to_string();

                    if name.contains("..") || name.starts_with('/') {
                        return Err(DomainError::Validation("Invalid path in ZIP".to_string()));
                    }

                    if !is_allowed_path(&name) {
                        continue;
                    }

                    let size = file.size() as usize;
                    if size > MAX_SINGLE_FILE_SIZE {
                        return Err(DomainError::Validation(format!("File {} too large", name)));
                    }

                    if matches!(name.as_str(), "plugin.json5" | "README.md" | "LICENSE.md") {
                        let mut buf = String::with_capacity(size);
                        file.read_to_string(&mut buf)
                            .map_err(|_| DomainError::Validation(format!("Error reading {}", name)))?;

                        total_uncompressed += buf.len();

                        match name.as_str() {
                            "plugin.json5" => manifest = Some(buf),
                            "README.md" => readme = Some(buf),
                            "LICENSE.md" => license = Some(buf),
                            _ => unreachable!(),
                        }
                    } else {
                        total_uncompressed += size;
                    }

                    if total_uncompressed > MAX_UNCOMPRESSED_TOTAL {
                        return Err(DomainError::Validation("ZIP bomb detected".to_string()));
                    }
                }

                let manifest = manifest.ok_or_else(|| DomainError::Validation("Missing plugin.json5".to_string()))?;
                Ok(Extracted { manifest, readme, license })
            } else {
                // Assume TAR.GZ
                let file = std::fs::File::open(&temp_file_path)
                    .map_err(|_| DomainError::Internal("Could not open temp file".to_string()))?;
                let tar = GzDecoder::new(file);
                let mut archive = Archive::new(tar);

                let mut manifest = None;
                let mut readme = None;
                let mut license = None;
                let mut total_uncompressed = 0usize;
                let mut file_count = 0;

                let is_allowed_path = |path: &str| -> bool {
                    matches!(path, "plugin.json5" | "README.md" | "LICENSE.md" | "init.lua") || path.starts_with("src/")
                };

                for entry in
                    archive.entries().map_err(|_| DomainError::Validation("Invalid TAR.GZ file".to_string()))?
                {
                    let mut entry = entry.map_err(|_| DomainError::Validation("TAR.GZ read error".to_string()))?;
                    let name = {
                        let path =
                            entry.path().map_err(|_| DomainError::Validation("Invalid path in TAR.GZ".to_string()))?;

                        path.to_string_lossy().into_owned()
                    };

                    file_count += 1;
                    if file_count > MAX_FILES {
                        return Err(DomainError::Validation("Too many files in TAR.GZ".to_string()));
                    }

                    if !is_allowed_path(&name) {
                        continue;
                    }

                    let size = entry.header().size().unwrap_or(0) as usize;
                    if size > MAX_SINGLE_FILE_SIZE {
                        return Err(DomainError::Validation(format!("File {} too large", name.as_str())));
                    }

                    if matches!(name.as_str(), "plugin.json5" | "README.md" | "LICENSE.md") {
                        let mut buf = String::with_capacity(size);
                        entry
                            .read_to_string(&mut buf)
                            .map_err(|_| DomainError::Validation(format!("Error reading {}", name)))?;

                        total_uncompressed += buf.len();

                        match name.as_str() {
                            "plugin.json5" => manifest = Some(buf),
                            "README.md" => readme = Some(buf),
                            "LICENSE.md" => license = Some(buf),
                            _ => unreachable!(),
                        }
                    } else {
                        total_uncompressed += size;
                    }

                    if total_uncompressed > MAX_UNCOMPRESSED_TOTAL {
                        return Err(DomainError::Validation("TAR.GZ bomb detected".to_string()));
                    }
                }

                let manifest = manifest.ok_or_else(|| DomainError::Validation("Missing plugin.json5".to_string()))?;
                Ok(Extracted { manifest, readme, license })
            }
        })
        .await
        .map_err(|_| DomainError::Internal("Threading error".to_string()))?
    }
}
