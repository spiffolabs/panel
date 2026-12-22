use std::io::Read;

use bollard::query_parameters::DownloadFromContainerOptionsBuilder;
use bollard::{Docker, API_DEFAULT_VERSION};
use futures::StreamExt;
use spiffo_api::archive;
use spiffo_api::config::{Config, RuntimeKind};
use spiffo_api::models::ServerRow;
use spiffo_api::runtime::docker::DockerRuntime;
use spiffo_api::runtime::Runtime;
use uuid::Uuid;

fn probe_server() -> ServerRow {
    let short = &Uuid::new_v4().to_string()[..8];
    let base = 30000 + (Uuid::new_v4().as_u128() % 10000) as i64;
    ServerRow {
        id: Uuid::new_v4().to_string(),
        name: "Docker Restore Probe".to_string(),
        slug: format!("restore-probe-{short}"),
        description: String::new(),
        runtime: "docker".to_string(),
        container_name: format!("spiffo-test-restore-{short}"),
        image: "alpine:3.22".to_string(),
        status: "stopped".to_string(),
        health: "unknown".to_string(),
        server_name: format!("probe{short}"),
        public_name: "Probe".to_string(),
        port: base,
        udp_port: base + 1,
        rcon_port: base + 2,
        rcon_password: "probe-rcon".to_string(),
        admin_password: "probe-admin".to_string(),
        max_players: 8,
        map_name: "Riverside, KY".to_string(),
        version: "41.78.16".to_string(),
        pvp: 0,
        password_protected: 0,
        public_listing: 1,
        cpu_cores: 0.5,
        memory_mb: 512,
        disk_gb: 10,
        auto_backup_enabled: 0,
        auto_backup_interval_hours: 24,
        auto_backup_retention_days: 14,
        auto_backup_max_count: 10,
        auto_backup_compression: "zstd".to_string(),
        auto_restart_enabled: 0,
        auto_restart_daily_at: "04:30".to_string(),
        auto_restart_save_first: 1,
        restart_required: 0,
        created_at: spiffo_api::util::now_iso(),
        updated_at: spiffo_api::util::now_iso(),
        last_started_at: None,
        last_auto_backup_at: None,
        last_auto_restart_date: None,
    }
}

async fn read_container_file(docker: &Docker, container: &str, path: &str) -> Option<String> {
    let options = DownloadFromContainerOptionsBuilder::new()
        .path(path)
        .build();
    let mut stream = docker.download_from_container(container, Some(options));
    let mut bytes = Vec::new();
    while let Some(chunk) = stream.next().await {
        match chunk {
            Ok(chunk) => bytes.extend_from_slice(&chunk),
            Err(_) => return None,
        }
    }
    let mut archive = tar::Archive::new(std::io::Cursor::new(bytes));
    for entry in archive.entries().ok()? {
        let mut entry = entry.ok()?;
        if entry.header().entry_type().is_file() {
            let mut content = String::new();
            entry.read_to_string(&mut content).ok()?;
            return Some(content);
        }
    }
    None
}

#[tokio::test]
async fn docker_restore_extracts_under_home_steam_zomboid() {
    let socket = "/var/run/docker.sock";
    if !std::path::Path::new(socket).exists() {
        eprintln!("skipping docker restore test: no Docker socket");
        return;
    }
    let Ok(docker) = Docker::connect_with_unix(socket, 5, API_DEFAULT_VERSION) else {
        eprintln!("skipping docker restore test: cannot connect");
        return;
    };
    if docker
        .inspect_image(
            "alpine:3.22",
            None::<bollard::query_parameters::InspectImageOptions>,
        )
        .await
        .is_err()
    {
        eprintln!("skipping docker restore test: alpine:3.22 not present");
        return;
    }

    let temp = tempfile::tempdir().expect("tempdir");
    let mut cfg = Config::for_test(temp.path());
    cfg.runtime = RuntimeKind::Docker;
    cfg.docker_host = format!("unix://{socket}");
    std::fs::create_dir_all(cfg.tmp_dir()).unwrap();
    let runtime = DockerRuntime::new(&cfg);
    let server = probe_server();

    let src = temp.path().join("world");
    std::fs::create_dir_all(src.join("Server")).unwrap();
    std::fs::write(
        src.join("Server/servertest.ini"),
        "PublicName=Restore Path Probe\n",
    )
    .unwrap();
    let tar_path = temp.path().join("restore.tar");
    archive::create_dir_tar(&src, "Zomboid", &tar_path).unwrap();

    let result = async {
        runtime.ensure(&server).await?;
        runtime.import_world(&server, &tar_path).await?;
        runtime
            .write_server_file(
                &server,
                "Server/servertest.ini",
                "PublicName=Atomic Write\n",
            )
            .await?;
        let content = read_container_file(
            &docker,
            &server.container_name,
            "/home/steam/Zomboid/Server/servertest.ini",
        )
        .await;
        let wrong = read_container_file(
            &docker,
            &server.container_name,
            "/Zomboid/Server/servertest.ini",
        )
        .await;
        Ok::<_, spiffo_api::runtime::RuntimeError>((content, wrong))
    }
    .await;

    let _ = runtime.remove(&server, true, true).await;
    let (content, wrong) = result.expect("restore");
    assert_eq!(
        content.as_deref(),
        Some("PublicName=Atomic Write\n"),
        "archive must land in /home/steam/Zomboid and atomic write must apply"
    );
    assert!(wrong.is_none(), "archive must not land in /Zomboid");
}
