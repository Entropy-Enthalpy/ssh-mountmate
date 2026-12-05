use crate::i18n::Locale;
use mountmate_core::connection::{ConnectionDraft, ConnectionSource};
use mountmate_core::model::{AuthMethod, ConnectionMethod, ServerConfig};
use mountmate_core::paths::AppPaths;
use mountmate_core::runtime::RuntimeError;
use mountmate_core::sai_directory::SaiDirectory;
use mountmate_core::service::{MountService, ServiceError};
use mountmate_core::storage;
use mountmate_platform::DirectoryDispatch;
use mountmate_sai::{AuthorizedDirectory, Error, MountRole, Session};
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum OpenError {
    SignedOut,
    Cancelled,
    Denied,
    MissingKey,
    MissingConnection,
    ConnectionSettings,
    Remount,
    UnverifiedVolume,
    Mount,
    NotDirectory,
    Cleanup,
}

impl OpenError {
    pub(crate) fn message(self, locale: Locale) -> String {
        let (en, zh) = match self {
            Self::SignedOut => (
                "Sign in to SAI to open this directory.",
                "请登录 SAI 后打开目录。",
            ),
            Self::Cancelled => ("Directory open cancelled.", "已取消打开目录。"),
            Self::Denied => (
                "This directory is unavailable for the current SAI account.",
                "当前 SAI 账号无法访问该目录。",
            ),
            Self::MissingKey => (
                "Set up or reauthorize this device’s SSH key in the SAI connection.",
                "请在 SAI 连接中配置或重新授权本机 SSH 密钥。",
            ),
            Self::MissingConnection => (
                "Choose this directory in the matching SAI connection and save it.",
                "请在对应的 SAI 连接中选择此目录并保存。",
            ),
            Self::ConnectionSettings => (
                "Saved connections could not be read. Check the connection settings and try again.",
                "无法读取已保存连接，请检查连接配置后重试。",
            ),
            Self::Mount => (
                "The directory mount could not be verified. Check the connection and trusted host key.",
                "无法确认目录挂载，请检查连接和已信任的主机密钥。",
            ),
            Self::Remount => (
                "Finish any transfers, unmount the existing drive in MountMate, then open the directory link again.",
                "请先完成传输，在 MountMate 中卸载原挂载，再打开目录链接。",
            ),
            Self::UnverifiedVolume => (
                "MountMate could not identify the mounted volume. Check the drive in Connections.",
                "无法确认挂载卷的身份，请在连接列表检查该挂载。",
            ),
            Self::NotDirectory => (
                "The requested folder could not be opened inside this mount.",
                "无法在此挂载内打开请求的目录。",
            ),
            Self::Cleanup => (
                "The request ended before opening. Check the mount in Connections.",
                "打开目录前请求已结束，请在连接列表检查挂载。",
            ),
        };
        if locale == Locale::English { en } else { zh }.into()
    }
}

impl From<Error> for OpenError {
    fn from(value: Error) -> Self {
        match value {
            Error::Expired | Error::Authorization => Self::SignedOut,
            Error::KeyNotConfigured | Error::KeyExpired | Error::KeyRevoked => Self::MissingKey,
            _ => Self::Denied,
        }
    }
}

impl From<ServiceError> for OpenError {
    fn from(value: ServiceError) -> Self {
        match value {
            ServiceError::Runtime(RuntimeError::DirectoryRemountRequired) => Self::Remount,
            ServiceError::Runtime(RuntimeError::DirectoryRootUnverified) => Self::UnverifiedVolume,
            ServiceError::Runtime(RuntimeError::DirectoryStartupCleanup { .. }) => Self::Cleanup,
            _ => Self::Mount,
        }
    }
}

fn check_active(dispatch: &DirectoryDispatch) -> Result<(), OpenError> {
    if dispatch.is_cancelled() {
        Err(OpenError::Cancelled)
    } else {
        Ok(())
    }
}

#[cfg(test)]
fn select_mapping(
    servers: &[ServerConfig],
    grant: &AuthorizedDirectory,
    key: &Path,
) -> Result<ServerConfig, OpenError> {
    select_mapping_choice(servers, grant, key, None)
}

fn matching_connection(server: &ServerConfig, grant: &AuthorizedDirectory, key: &Path) -> bool {
    let endpoint = &grant.connection;
    server.source == ConnectionSource::SaiCluster.as_str()
        && server.connection_method == ConnectionMethod::Native
        && server.auth == AuthMethod::Key
        && server.host.eq_ignore_ascii_case(&endpoint.host)
        && server.port.parse::<u16>().ok() == Some(endpoint.port)
        && server.user == endpoint.username
        && Path::new(&server.key_file) == key
}

fn select_mapping_choice(
    servers: &[ServerConfig],
    grant: &AuthorizedDirectory,
    key: &Path,
    selected: Option<&str>,
) -> Result<ServerConfig, OpenError> {
    let mut matches = servers
        .iter()
        .filter(|server| matching_connection(server, grant, key))
        .flat_map(ServerConfig::mount_targets)
        .filter(|target| {
            target.remote_path == grant.root.path && selected.is_none_or(|id| target.id == id)
        });
    let target = matches.next().ok_or(OpenError::MissingConnection)?;
    if matches.next().is_some() {
        return Err(OpenError::MissingConnection);
    }
    Ok(target)
}

fn configured_mapping(
    paths: &AppPaths,
    grant: &AuthorizedDirectory,
    key: &Path,
    selected: Option<&str>,
) -> Result<ServerConfig, OpenError> {
    let servers = storage::load_servers(paths).map_err(|_| OpenError::ConnectionSettings)?;
    select_mapping_choice(&servers, grant, key, selected)
}

#[derive(Clone)]
pub(crate) struct MappingRecovery {
    pub(crate) grant: AuthorizedDirectory,
    key: PathBuf,
    pub(crate) connections: Vec<(String, String)>,
    pub(crate) targets: Vec<(String, String)>,
}

impl std::fmt::Debug for MappingRecovery {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("MappingRecovery")
    }
}

impl MappingRecovery {
    fn new(servers: &[ServerConfig], grant: AuthorizedDirectory, key: PathBuf) -> Self {
        let matched: Vec<_> = servers
            .iter()
            .filter(|server| matching_connection(server, &grant, &key))
            .collect();
        Self {
            connections: matched
                .iter()
                .map(|server| (server.id.clone(), server.display_name().into()))
                .collect(),
            targets: matched
                .iter()
                .flat_map(|server| server.mount_targets())
                .filter(|target| target.remote_path == grant.root.path)
                .map(|target| {
                    (
                        target.id.clone(),
                        format!("{} · {}", target.display_name(), target.mountpoint),
                    )
                })
                .collect(),
            grant,
            key,
        }
    }

    pub(crate) fn draft(
        &self,
        servers: &[ServerConfig],
        id: Option<&str>,
    ) -> Option<ConnectionDraft> {
        let mut draft = if let Some(id) = id {
            let server = servers.iter().find(|server| {
                server.id == id && matching_connection(server, &self.grant, &self.key)
            })?;
            ConnectionDraft::from_server(server)
        } else {
            let mut draft = ConnectionDraft::default();
            draft.source = ConnectionSource::SaiCluster;
            draft.name = format!(
                "SAI-{}-{}",
                self.grant.connection.site_id, self.grant.root.display_name
            );
            draft.host = self.grant.connection.host.clone();
            draft.port = self.grant.connection.port.to_string();
            draft.user = self.grant.connection.username.clone();
            draft.key_file = self.key.to_string_lossy().into_owned();
            draft
        };
        mountmate_sai::apply_selected_roots(&mut draft, std::slice::from_ref(&self.grant.root));
        Some(draft)
    }
}

#[derive(Debug, Clone)]
pub(crate) enum OpenResult {
    Opened(Box<crate::sai_directory_reuse::Binding>),
    NeedsMapping(Box<MappingRecovery>),
}

async fn current_access(
    session: &Session,
    request: &SaiDirectory,
    paths: &AppPaths,
) -> Result<(AuthorizedDirectory, PathBuf), OpenError> {
    let grant = session
        .authorize_directory(request.site_id(), request.root())
        .await?;
    let key = session.directory_key(&grant, &paths.data_dir).await?;
    Ok((grant, key))
}

pub(crate) async fn open(
    session: Arc<Session>,
    request: SaiDirectory,
    paths: AppPaths,
    app_root: PathBuf,
    active: Arc<DirectoryDispatch>,
    selected: Option<String>,
) -> Result<OpenResult, OpenError> {
    check_active(&active)?;
    let (grant, key) = current_access(&session, &request, &paths).await?;
    let servers = storage::load_servers(&paths).map_err(|_| OpenError::ConnectionSettings)?;
    let target = match select_mapping_choice(&servers, &grant, &key, selected.as_deref()) {
        Ok(target) => target,
        Err(OpenError::MissingConnection) => {
            return Ok(OpenResult::NeedsMapping(Box::new(MappingRecovery::new(
                &servers, grant, key,
            ))));
        }
        Err(error) => return Err(error),
    };
    let service = MountService::new(paths.clone(), app_root);
    let read_only = grant.root.role == MountRole::Read;
    let prepare_service = service.clone();
    let prepare_target = target.clone();
    let prepare_active = active.clone();
    let settings = storage::load_settings(&paths).map_err(|_| OpenError::Mount)?;
    let (mount, created) = tokio::task::spawn_blocking(move || -> Result<_, OpenError> {
        check_active(&prepare_active)?;
        if let Some(existing) = prepare_service.observed_directory(&prepare_target, read_only)? {
            return Ok((existing, false));
        }
        check_active(&prepare_active)?;
        let mount = prepare_service.mount_directory(&prepare_target, &settings, read_only)?;
        Ok((mount, true))
    })
    .await
    .map_err(|_| OpenError::Mount)??;

    let binding_target = target.clone();
    let binding_request = request.clone();
    let result = async {
        check_active(&active)?;
        if mount.mount_identity.is_none() {
            return Err(OpenError::UnverifiedVolume);
        }
        let (current, current_key) = current_access(&session, &request, &paths).await?;
        if current != grant
            || current_key != key
            || configured_mapping(&paths, &current, &current_key, Some(&target.id))? != target
        {
            return Err(OpenError::Denied);
        }
        let service = service.clone();
        let expected = mount.clone();
        tokio::task::spawn_blocking(move || {
            service.with_directory_mount(&target, read_only, &expected, |root| {
                check_active(&active)?;
                mountmate_platform::open_mounted_directory(root, &request, &active).map_err(
                    |error| match error.kind() {
                        std::io::ErrorKind::Interrupted => OpenError::Cancelled,
                        _ => OpenError::NotDirectory,
                    },
                )
            })?
        })
        .await
        .map_err(|_| OpenError::NotDirectory)?
    }
    .await
    .and_then(|()| {
        crate::sai_directory_reuse::Binding::new(
            &binding_request,
            binding_target,
            read_only,
            mount.clone(),
        )
        .ok_or(OpenError::UnverifiedVolume)
    });
    if created && result.is_err() {
        tokio::task::spawn_blocking(move || service.unmount_directory_if_current(&mount))
            .await
            .map_err(|_| OpenError::Cleanup)?
            .map_err(|_| OpenError::Cleanup)?;
    }
    result.map(|binding| OpenResult::Opened(Box::new(binding)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use mountmate_core::model::MountMapping;
    use mountmate_sai::{Connection, MountRoot, MountRootKind};

    #[test]
    fn selects_only_the_unique_saved_mapping_for_the_enrolled_key_and_exact_root() {
        let key = Path::new("device.key");
        let grant = AuthorizedDirectory {
            account_id: "example-account".into(),
            connection: Connection {
                site_id: "example".into(),
                name: "Example".into(),
                host: "ssh.example.org".into(),
                port: 2222,
                username: "researcher".into(),
            },
            root: MountRoot {
                id: "a".repeat(64),
                display_name: "Results".into(),
                kind: MountRootKind::ProjectRoot,
                path: "/shared/results".into(),
                role: MountRole::Read,
            },
        };
        let mut saved = ServerConfig {
            source: ConnectionSource::SaiCluster.as_str().into(),
            connection_method: ConnectionMethod::Native,
            auth: AuthMethod::Key,
            id: "sample".into(),
            host: grant.connection.host.clone(),
            port: grant.connection.port.to_string(),
            user: grant.connection.username.clone(),
            key_file: key.to_str().unwrap().into(),
            remote_path: "/shared".into(),
            ..Default::default()
        };
        let select =
            |saved: &ServerConfig| select_mapping(std::slice::from_ref(saved), &grant, key);
        assert_eq!(select(&saved), Err(OpenError::MissingConnection));
        let recovery =
            MappingRecovery::new(std::slice::from_ref(&saved), grant.clone(), key.into());
        let draft = recovery
            .draft(std::slice::from_ref(&saved), Some(&saved.id))
            .unwrap();
        assert_eq!(draft.remote_path, saved.remote_path);
        assert_eq!(draft.mounts.len(), 1);
        assert_eq!(draft.mounts[0].remote_path, grant.root.path);
        assert!(saved.mounts.is_empty());
        assert!(
            recovery
                .draft(std::slice::from_ref(&saved), Some("other"))
                .is_none()
        );
        let new = recovery.draft(&[], None).unwrap();
        assert_eq!(new.remote_path, grant.root.path);
        assert_eq!(new.key_file, saved.key_file);
        assert!(!new.auto_mount_at_login);
        let mapping = MountMapping {
            id: "results".into(),
            remote_path: grant.root.path.clone(),
            mountpoint: "chosen-folder".into(),
        };
        saved.mounts.push(mapping.clone());
        let target = select(&saved).unwrap();
        assert_eq!(target.remote_path, mapping.remote_path);
        assert_eq!(target.mountpoint, mapping.mountpoint);
        assert_eq!(target.id, saved.mapping_id(&mapping));
        for different in [
            ServerConfig {
                user: "another".into(),
                ..saved.clone()
            },
            ServerConfig {
                key_file: "other.key".into(),
                ..saved.clone()
            },
            ServerConfig {
                host: "other.example.org".into(),
                ..saved.clone()
            },
        ] {
            assert_eq!(select(&different), Err(OpenError::MissingConnection));
        }
        saved.mounts.push(MountMapping {
            id: "duplicate".into(),
            ..mapping
        });
        assert_eq!(select(&saved), Err(OpenError::MissingConnection));
        let chosen =
            select_mapping_choice(std::slice::from_ref(&saved), &grant, key, Some(&target.id))
                .unwrap();
        assert_eq!(chosen, target);
        assert!(
            select_mapping_choice(
                std::slice::from_ref(&saved),
                &grant,
                key,
                Some("stale-target")
            )
            .is_err()
        );
    }
}
