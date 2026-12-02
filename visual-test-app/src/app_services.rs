use gpui_kit::component::ResizableState;
use gpui_kit::{App, AppContext, Entity, Global};
use std::sync::Arc;

use crate::server_client::ServerClient;

pub struct AppServices {
    pub split_state: Entity<ResizableState>,
    pub server_client: Arc<ServerClient>,
}

impl Global for AppServices {}

impl AppServices {
    pub fn init(cx: &mut App) {
        let split_state = cx.new(|_| ResizableState::default());
        let server_client = Arc::new(ServerClient::configured());
        cx.set_http_client(server_client.clone());
        cx.set_global(Self {
            split_state,
            server_client,
        });
    }
}
