//! Shared fixtures for the `App` unit tests, extracted from `app.rs` so tests
//! can follow their methods into the feature modules.

use crate::application::container::traits::MockContainerRepository;
use crate::application::container::{
    ContainerDto, ContainerRuntimeStatsDto, ContainerService, ContainerStatsSubscription,
};
use crate::application::image::traits::MockImageRepository;
use crate::application::image::{ImageDto, ImageService};
use crate::application::network::traits::MockNetworkRepository;
use crate::application::network::{NetworkContainerDto, NetworkDto, NetworkService};
use crate::application::stack::traits::MockStackRepository;
use crate::application::stack::{StackContainerDto, StackDto, StackService};
use crate::application::volume::traits::MockVolumeRepository;
use crate::application::volume::{VolumeDto, VolumeService};
use crate::domain::container::ContainerState;
use crate::domain::image::{Image, ImageId, ImageSize};
use crate::domain::stack::{Stack, StackContainerState, StackName};
use crate::presentation::tui::app::App;
use crate::presentation::tui::container::ContainerActions;
use crate::presentation::tui::exec::ExecCommandConfig;
use crate::presentation::tui::image::ImageActions;
use crate::presentation::tui::network::NetworkActions;
use crate::presentation::tui::stack::StackActions;
use crate::presentation::tui::volume::VolumeActions;
use chrono::Utc;
use ratatui::{backend::TestBackend, buffer::Buffer, Terminal};
use std::sync::Arc;

pub(crate) struct CwdGuard {
    previous: std::path::PathBuf,
}

impl CwdGuard {
    pub(crate) fn new(dir: &std::path::Path) -> Self {
        let previous = std::env::current_dir().unwrap();
        std::env::set_current_dir(dir).unwrap();
        CwdGuard { previous }
    }
}

impl Drop for CwdGuard {
    fn drop(&mut self) {
        std::env::set_current_dir(&self.previous).unwrap();
    }
}

pub(crate) fn buffer_text(buffer: &Buffer) -> String {
    buffer
        .content
        .iter()
        .map(|cell| cell.symbol())
        .collect::<String>()
}

pub(crate) fn make_container_dto() -> ContainerDto {
    ContainerDto {
        id: "abc123".to_string(),
        short_id: "abc123".to_string(),
        name: "web".to_string(),
        image: "nginx:latest".to_string(),
        state: ContainerState::Running,
        status: "Up 5 minutes".to_string(),
        created: "2024-01-01".to_string(),
        ports: "80:80".to_string(),
        networks: "bridge".to_string(),
        can_start: false,
        can_stop: true,
        can_delete: true,
        can_restart: true,
        can_pause: true,
        can_unpause: false,
        env_vars: vec!["RUST_LOG=info".to_string()],
        runtime_stats: Some(ContainerRuntimeStatsDto {
            cpu_percent: 12.5,
            memory_usage: crate::domain::shared::ByteSize::new(512 * 1024 * 1024),
            memory_limit: crate::domain::shared::ByteSize::new(1024 * 1024 * 1024),
            memory_percent: 50.0,
            network_rx: crate::domain::shared::ByteSize::new(2_048),
            network_tx: crate::domain::shared::ByteSize::new(1_024),
        }),
    }
}

pub(crate) fn make_stopped_container_dto() -> ContainerDto {
    ContainerDto {
        can_start: true,
        can_stop: false,
        can_pause: false,
        can_unpause: false,
        can_restart: false,
        state: ContainerState::Stopped,
        status: "Exited".to_string(),
        ..make_container_dto()
    }
}

pub(crate) fn make_volume_dto(in_use: bool, can_delete: bool) -> VolumeDto {
    VolumeDto {
        id: "vol-1".to_string(),
        name: "db-data".to_string(),
        driver: "local".to_string(),
        mountpoint: "/var/lib/docker/volumes/db-data/_data".to_string(),
        size: "10 MB".to_string(),
        created: "2024-01-01".to_string(),
        in_use,
        linked_containers: if in_use {
            vec!["/web".to_string(), "/worker".to_string()]
        } else {
            Vec::new()
        },
        can_delete,
    }
}

pub(crate) fn make_image_dto(in_use: bool) -> ImageDto {
    ImageDto {
        id: "sha256:abc".to_string(),
        short_id: "abc".to_string(),
        repository: "nginx".to_string(),
        tag: "latest".to_string(),
        full_name: "nginx:latest".to_string(),
        size: "12 MB".to_string(),
        created: "2024-01-01".to_string(),
        in_use,
        is_dangling: false,
        can_delete: true,
    }
}

pub(crate) fn make_network_dto(builtin: bool, containers: usize) -> NetworkDto {
    NetworkDto {
        id: "net-1".to_string(),
        name: if builtin {
            "bridge".to_string()
        } else {
            "app-net".to_string()
        },
        driver: "bridge".to_string(),
        scope: "local".to_string(),
        internal: false,
        attachable: false,
        subnet: Some("172.20.0.0/16".to_string()),
        gateway: Some("172.20.0.1".to_string()),
        created: "2024-01-01".to_string(),
        builtin,
        containers: (0..containers)
            .map(|index| NetworkContainerDto {
                name: format!("container-{index}"),
                ip: format!("172.20.0.{index}/16"),
            })
            .collect(),
        can_delete: !builtin && containers == 0,
        container_count: containers,
    }
}

pub(crate) fn make_stack_container(can_start: bool, can_stop: bool) -> StackContainerDto {
    StackContainerDto {
        id: "stack-1".to_string(),
        name: "web".to_string(),
        image: "nginx:latest".to_string(),
        state: if can_stop {
            StackContainerState::Running
        } else {
            StackContainerState::Stopped
        },
        status: if can_stop {
            "Up".to_string()
        } else {
            "Exited".to_string()
        },
        ports: "80/tcp".to_string(),
        can_start,
        can_stop,
        can_restart: can_stop,
        can_pause: can_stop,
        can_unpause: false,
        runtime_stats: None,
    }
}

pub(crate) fn make_stack_container_with_image(
    image: &str,
    can_start: bool,
    can_stop: bool,
) -> StackContainerDto {
    StackContainerDto {
        image: image.to_string(),
        ..make_stack_container(can_start, can_stop)
    }
}

pub(crate) fn make_stack_dto(containers: Vec<StackContainerDto>) -> StackDto {
    StackDto {
        name: "compose-app".to_string(),
        container_count: containers.len(),
        running_count: containers
            .iter()
            .filter(|container| container.can_stop)
            .count(),
        containers,
    }
}

pub(crate) fn make_image() -> Image {
    Image::new(
        ImageId::new("sha256:abc").unwrap(),
        "nginx",
        "latest",
        ImageSize::new(1_000_000),
        Utc::now(),
    )
}

pub(crate) fn make_stack(containers: usize) -> Stack {
    let domain_containers = (0..containers)
        .map(|index| {
            crate::domain::stack::StackContainer::new(
                format!("id-{index}"),
                format!("svc-{index}"),
                "nginx:latest",
                crate::domain::stack::StackContainerState::Running,
                "Up",
                "80/tcp",
            )
        })
        .collect();
    Stack::new(StackName::new("compose-app").unwrap(), domain_containers)
}

pub(crate) fn build_app(
    container_repo: MockContainerRepository,
    volume_repo: MockVolumeRepository,
    image_repo: MockImageRepository,
    stack_repo: MockStackRepository,
    network_repo: MockNetworkRepository,
) -> App {
    let container_actions = ContainerActions::new(ContainerService::new(Arc::new(container_repo)));
    let volume_actions = VolumeActions::new(VolumeService::new(Arc::new(volume_repo)));
    let image_actions = ImageActions::new(ImageService::new(Arc::new(image_repo)));
    let stack_actions = StackActions::new(StackService::new(Arc::new(stack_repo)));
    let network_actions = NetworkActions::new(NetworkService::new(Arc::new(network_repo)));
    App::new(
        container_actions,
        volume_actions,
        image_actions,
        stack_actions,
        network_actions,
        ExecCommandConfig::new("unix:///var/run/docker.sock"),
    )
}

pub(crate) fn expect_empty_stats_subscription(mock: &mut MockContainerRepository, times: usize) {
    mock.expect_subscribe_stats()
        .times(times)
        .returning(|_| Ok(ContainerStatsSubscription::empty()));
}

pub(crate) fn empty_app() -> App {
    build_app(
        MockContainerRepository::new(),
        MockVolumeRepository::new(),
        MockImageRepository::new(),
        MockStackRepository::new(),
        MockNetworkRepository::new(),
    )
}

pub(crate) fn render_app(app: &mut App) -> String {
    let backend = TestBackend::new(100, 20);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal.draw(|frame| app.render(frame)).unwrap();
    buffer_text(terminal.backend().buffer())
}

pub(crate) fn render_app_wide(app: &mut App) -> String {
    let backend = TestBackend::new(140, 20);
    let mut terminal = Terminal::new(backend).unwrap();
    terminal.draw(|frame| app.render(frame)).unwrap();
    buffer_text(terminal.backend().buffer())
}
