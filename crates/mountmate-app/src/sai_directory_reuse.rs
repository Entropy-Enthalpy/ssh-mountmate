//! Reopen only the same live mount that a successful directory request verified.
//! This is an in-memory local-navigation binding, never a grant to mount or reconnect.
use crate::sai_directory_open::OpenError;
use mountmate_core::model::{MountPhase, MountState, ServerConfig};
use mountmate_core::paths::AppPaths;
use mountmate_core::sai_directory::SaiDirectory;
use mountmate_core::service::MountService;
use mountmate_core::storage;
use mountmate_platform::DirectoryDispatch;
use std::path::PathBuf;
use std::sync::Arc;

#[derive(Clone)]
pub(crate) struct Binding {
    site_id: String,
    root_id: String,
    target: ServerConfig,
    read_only: bool,
    mount: MountState,
}

impl std::fmt::Debug for Binding {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("DirectoryBinding")
    }
}

impl Binding {
    /// Call only after current Portal authorization and a successful native open.
    pub(crate) fn new(
        request: &SaiDirectory,
        target: ServerConfig,
        read_only: bool,
        mount: MountState,
    ) -> Option<Self> {
        if mount.mount_identity.is_none()
            || mount.process_started_at.is_none()
            || mount.phase != MountPhase::Mounted
            || mount.server_id != target.id
            || mount.remote != target.remote_spec()
        {
            return None;
        }
        Some(Self {
            site_id: request.site_id().into(),
            root_id: request.root().into(),
            target,
            read_only,
            mount,
        })
    }

    pub(crate) fn matches(&self, request: &SaiDirectory, selected: Option<&str>) -> bool {
        self.site_id == request.site_id()
            && self.root_id == request.root()
            && selected.is_none_or(|id| self.target.id == id)
    }

    fn unchanged(&self, paths: &AppPaths) -> Result<bool, OpenError> {
        let servers = storage::load_servers(paths).map_err(|_| OpenError::ConnectionSettings)?;
        let mut matching = servers
            .iter()
            .flat_map(ServerConfig::mount_targets)
            .filter(|target| target.id == self.target.id);
        Ok(matching.next().as_ref() == Some(&self.target) && matching.next().is_none())
    }
}

/// `false` asks the caller to discard this binding and use normal authorization.
/// This function has no mount, reconnect, enrollment or token-refresh path.
pub(crate) async fn open(
    binding: Binding,
    request: SaiDirectory,
    paths: AppPaths,
    app_root: PathBuf,
    active: Arc<DirectoryDispatch>,
) -> Result<bool, OpenError> {
    if active.is_cancelled() {
        return Err(OpenError::Cancelled);
    }
    if !binding.matches(&request, None) {
        return Ok(false);
    }
    tokio::task::spawn_blocking(move || {
        if active.is_cancelled() {
            return Err(OpenError::Cancelled);
        }
        if !binding.unchanged(&paths)? {
            return Ok(false);
        }
        let service = MountService::new(paths.clone(), app_root);
        // The existing runtime checks process incarnation, scoped config, access
        // mode, key/host binding and the kernel volume identity under its mount lock.
        match service.with_directory_mount(
            &binding.target,
            binding.read_only,
            &binding.mount,
            |root| {
                if active.is_cancelled() {
                    return Err(OpenError::Cancelled);
                }
                if !binding.unchanged(&paths)? {
                    return Ok(false);
                }
                mountmate_platform::open_mounted_directory(root, &request, &active)
                    .map(|()| true)
                    .map_err(|error| match error.kind() {
                        std::io::ErrorKind::Interrupted => OpenError::Cancelled,
                        _ => OpenError::NotDirectory,
                    })
            },
        ) {
            Ok(result) => result,
            Err(_) => Ok(false),
        }
    })
    .await
    .map_err(|_| OpenError::Mount)?
}

#[cfg(test)]
mod tests {
    use super::*;
    use mountmate_core::connection::ConnectionSource;
    use mountmate_core::model::{AuthMethod, ConnectionMethod, MountBackend};

    fn request(site: &str, root: char) -> SaiDirectory {
        SaiDirectory::from_uri(&format!(
            "ssh-mountmate://open?site={site}&root={}&subpath=results",
            root.to_string().repeat(64),
        ))
        .unwrap()
    }

    fn fixture(paths: &AppPaths) -> Binding {
        let server = ServerConfig {
            id: "example".into(),
            name: "Example".into(),
            source: ConnectionSource::SaiCluster.as_str().into(),
            host: "ssh.example.org".into(),
            port: "22".into(),
            user: "researcher".into(),
            key_file: "example-key".into(),
            auth: AuthMethod::Key,
            connection_method: ConnectionMethod::Native,
            remote_path: "/shared/results".into(),
            mountpoint: paths.data_dir.join("mount").to_string_lossy().into_owned(),
            ..ServerConfig::default()
        };
        storage::save_servers(paths, &[server]).unwrap();
        let target = storage::load_servers(paths).unwrap()[0].mount_targets()[0].clone();
        Binding {
            site_id: "example".into(),
            root_id: "a".repeat(64),
            read_only: true,
            mount: MountState {
                pid: u32::MAX,
                server_id: target.id.clone(),
                remote: target.remote_spec(),
                mountpoint: PathBuf::from(&target.mountpoint),
                log: PathBuf::new(),
                rc_addr: String::new(),
                rc_user: String::new(),
                rc_pass: String::new(),
                phase: MountPhase::Mounted,
                process_started_at: Some(1),
                rclone: PathBuf::new(),
                mount_backend: MountBackend::default(),
                mount_identity: None,
            },
            target,
        }
    }

    fn paths(root: &std::path::Path) -> AppPaths {
        AppPaths {
            config_dir: root.join("config"),
            cache_dir: root.join("cache"),
            state_dir: root.join("state"),
            data_dir: root.join("data"),
        }
    }

    #[test]
    fn changed_mapping_and_missing_mount_fall_back_without_creating_a_mount() {
        let root = tempfile::tempdir().unwrap();
        let paths = paths(root.path());
        let binding = fixture(&paths);
        assert!(
            Binding::new(
                &request("example", 'a'),
                binding.target.clone(),
                true,
                binding.mount.clone(),
            )
            .is_none()
        );
        let runtime = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        let attempt = |candidate: Binding| {
            runtime
                .block_on(open(
                    candidate,
                    request("example", 'a'),
                    paths.clone(),
                    root.path().into(),
                    Arc::new(DirectoryDispatch::default()),
                ))
                .unwrap()
        };
        assert!(binding.unchanged(&paths).unwrap());
        // No valid live runtime exists. Reuse must not create a replacement.
        assert!(!attempt(binding.clone()));
        assert!(!paths.state_dir.exists());

        for field in 0..5 {
            let mut changed = binding.target.clone();
            match field {
                0 => changed.host = "other.example.org".into(),
                1 => changed.user = "other-user".into(),
                2 => changed.key_file = "other-key".into(),
                3 => changed.remote_path = "/other".into(),
                _ => changed.mountpoint = "other-mount".into(),
            }
            storage::save_servers(&paths, &[changed]).unwrap();
            assert!(!attempt(binding.clone()));
        }
        storage::save_servers(&paths, &[]).unwrap();
        assert!(!attempt(binding));
        assert!(!paths.state_dir.exists());
    }

    #[test]
    fn unrelated_coordinates_and_cancelled_requests_never_dispatch() {
        let root = tempfile::tempdir().unwrap();
        let paths = paths(root.path());
        let binding = fixture(&paths);
        let runtime = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        for requested in [request("other-site", 'a'), request("example", 'b')] {
            assert!(
                !runtime
                    .block_on(open(
                        binding.clone(),
                        requested,
                        paths.clone(),
                        root.path().into(),
                        Arc::new(DirectoryDispatch::default()),
                    ))
                    .unwrap()
            );
        }
        assert!(!binding.matches(&request("example", 'a'), Some("other-mapping")));
        let active = Arc::new(DirectoryDispatch::default());
        active.cancel();
        assert_eq!(
            runtime.block_on(open(
                binding,
                request("example", 'a'),
                paths.clone(),
                root.path().into(),
                active,
            )),
            Err(OpenError::Cancelled)
        );
        assert!(!paths.state_dir.exists());
    }
}
