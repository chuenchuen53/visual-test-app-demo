use gpui_kit::Context;
use std::sync::Arc;

use crate::server_api::CatalogResponse;
use crate::server_client::ServerClient;
use crate::settings;

pub struct CatalogStore {
    pub catalog: Option<CatalogResponse>,
    pub projects_in_tab: Vec<String>,
    pub loading: bool,
    pub error: Option<String>,
    client: Arc<ServerClient>,
    request_revision: u64,
}

impl CatalogStore {
    pub fn new(client: Arc<ServerClient>, cx: &mut Context<Self>) -> Self {
        let mut this = Self {
            catalog: None,
            projects_in_tab: settings::read_projects_in_tab(),
            loading: false,
            error: None,
            client,
            request_revision: 0,
        };
        this.refresh(cx);
        this
    }

    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        self.request_revision += 1;
        let revision = self.request_revision;
        self.loading = true;
        self.error = None;
        cx.notify();

        let client = self.client.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { client.catalog() })
                .await;
            this.update(cx, |this, cx| {
                if revision != this.request_revision {
                    return;
                }
                this.loading = false;
                match result {
                    Ok(catalog) => {
                        let projects = catalog
                            .projects
                            .iter()
                            .map(|project| project.name.clone())
                            .collect::<Vec<_>>();
                        this.projects_in_tab
                            .retain(|project| projects.contains(project));
                        if this.projects_in_tab.is_empty() {
                            this.projects_in_tab = projects.first().cloned().into_iter().collect();
                        }
                        this.catalog = Some(catalog);
                    }
                    Err(error) => {
                        this.error = Some(error);
                    }
                }
                cx.notify();
            })
        })
        .detach();
    }

    pub fn set_projects_in_tab(&mut self, projects: Vec<String>, cx: &mut Context<Self>) {
        self.projects_in_tab = projects;
        let _ = settings::write_projects_in_tab(&self.projects_in_tab);
        cx.notify();
    }
}
