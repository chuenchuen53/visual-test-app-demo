use futures::AsyncReadExt;
use futures::channel::oneshot;
use futures::executor::ThreadPool;
use gpui_kit::http_client::{AsyncBody, HttpClient, Request, Response};
use serde::Serialize;
use serde::de::DeserializeOwned;
use std::sync::OnceLock;
use std::time::Duration;

use crate::server_api::{
    CatalogResponse, ComparisonDetail, ComparisonSummary, CreateComparisonRequest, ErrorResponse,
    Review, SaveReviewRequest, ScreenshotSetDetail,
};

pub const DEFAULT_SERVER_URL: &str = "http://127.0.0.1:8787";

#[derive(Clone)]
pub struct ServerClient {
    base_url: String,
    client: reqwest::blocking::Client,
}

fn configured_server_url() -> String {
    let url = env!("VISUAL_TEST_APP_SERVER_URL").trim();
    if url.is_empty() {
        DEFAULT_SERVER_URL.to_string()
    } else {
        url.trim_end_matches('/').to_string()
    }
}

impl ServerClient {
    pub fn configured() -> Self {
        let base_url = configured_server_url();
        let client = reqwest::blocking::Client::builder()
            .timeout(Duration::from_secs(30))
            .build()
            .expect("failed to build the visual test server HTTP client");
        Self { base_url, client }
    }

    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    pub fn catalog(&self) -> Result<CatalogResponse, String> {
        self.get_json("/catalog")
    }

    pub fn screenshot_set(&self, set_id: &str) -> Result<ScreenshotSetDetail, String> {
        self.get_json(&format!("/screenshot-sets/{}", path_segment(set_id)))
    }

    pub fn comparison(&self, comparison_id: &str) -> Result<ComparisonDetail, String> {
        self.get_json(&format!("/comparisons/{}", path_segment(comparison_id)))
    }

    pub fn comparison_when_terminal(
        &self,
        comparison_id: &str,
    ) -> Result<ComparisonDetail, String> {
        loop {
            let detail = self.comparison(comparison_id)?;
            match detail.summary.status {
                crate::server_api::ComparisonStatus::Queued
                | crate::server_api::ComparisonStatus::Running => {
                    std::thread::sleep(Duration::from_millis(500));
                }
                crate::server_api::ComparisonStatus::Ready
                | crate::server_api::ComparisonStatus::Failed => return Ok(detail),
            }
        }
    }

    pub fn create_comparison(
        &self,
        request: &CreateComparisonRequest,
    ) -> Result<ComparisonSummary, String> {
        self.send_json(reqwest::Method::POST, "/comparisons", request)
    }

    pub fn save_review(
        &self,
        comparison_id: &str,
        story_id: &str,
        request: &SaveReviewRequest,
    ) -> Result<Review, String> {
        self.send_json(
            reqwest::Method::PUT,
            &format!(
                "/comparisons/{}/reviews/{}",
                path_segment(comparison_id),
                path_segment(story_id)
            ),
            request,
        )
    }

    pub fn delete_review(&self, comparison_id: &str, story_id: &str) -> Result<(), String> {
        self.send_empty(
            reqwest::Method::DELETE,
            &format!(
                "/comparisons/{}/reviews/{}",
                path_segment(comparison_id),
                path_segment(story_id)
            ),
        )
    }

    pub fn delete_screenshot_set(&self, set_id: &str) -> Result<(), String> {
        self.send_empty(
            reqwest::Method::DELETE,
            &format!("/screenshot-sets/{}", path_segment(set_id)),
        )
    }

    pub fn delete_branch(&self, branch_id: &str) -> Result<(), String> {
        self.send_empty(
            reqwest::Method::DELETE,
            &format!("/branches/{}", path_segment(branch_id)),
        )
    }

    pub fn delete_project(&self, project_id: &str) -> Result<(), String> {
        self.send_empty(
            reqwest::Method::DELETE,
            &format!("/projects/{}", path_segment(project_id)),
        )
    }

    pub fn delete_comparison(&self, comparison_id: &str) -> Result<(), String> {
        self.send_empty(
            reqwest::Method::DELETE,
            &format!("/comparisons/{}", path_segment(comparison_id)),
        )
    }

    fn get_json<T: DeserializeOwned>(&self, path: &str) -> Result<T, String> {
        let response = self
            .client
            .get(self.url(path))
            .send()
            .map_err(|error| self.network_error(error))?;
        Self::decode_response(response)
    }

    fn send_json<RequestBody: Serialize, ResponseBody: DeserializeOwned>(
        &self,
        method: reqwest::Method,
        path: &str,
        body: &RequestBody,
    ) -> Result<ResponseBody, String> {
        let body = serde_json::to_vec(body).map_err(|error| error.to_string())?;
        let response = self
            .client
            .request(method, self.url(path))
            .header(reqwest::header::CONTENT_TYPE, "application/json")
            .body(body)
            .send()
            .map_err(|error| self.network_error(error))?;
        Self::decode_response(response)
    }

    fn send_empty(&self, method: reqwest::Method, path: &str) -> Result<(), String> {
        let response = self
            .client
            .request(method, self.url(path))
            .send()
            .map_err(|error| self.network_error(error))?;
        if response.status().is_success() {
            Ok(())
        } else {
            Err(Self::response_error(response))
        }
    }

    fn decode_response<T: DeserializeOwned>(
        response: reqwest::blocking::Response,
    ) -> Result<T, String> {
        if !response.status().is_success() {
            return Err(Self::response_error(response));
        }
        let bytes = response.bytes().map_err(|error| error.to_string())?;
        serde_json::from_slice(&bytes).map_err(|error| error.to_string())
    }

    fn response_error(response: reqwest::blocking::Response) -> String {
        let status = response.status();
        let body = response.text().unwrap_or_default();
        if let Ok(error) = serde_json::from_str::<ErrorResponse>(&body) {
            return error.error;
        }
        let body = body.trim();
        if body.is_empty() {
            format!("The server returned HTTP {status}.")
        } else {
            let body = body.chars().take(300).collect::<String>();
            format!("The server returned HTTP {status}: {body}")
        }
    }

    fn network_error(&self, error: reqwest::Error) -> String {
        format!(
            "Could not reach the visual test server at {}: {error}",
            self.base_url
        )
    }

    fn url(&self, path: &str) -> String {
        format!("{}{path}", self.base_url)
    }
}

impl HttpClient for ServerClient {
    fn send(
        &self,
        request: Request<AsyncBody>,
    ) -> std::pin::Pin<
        Box<dyn std::future::Future<Output = anyhow::Result<Response<AsyncBody>>> + Send>,
    > {
        let client = self.client.clone();
        Box::pin(async move {
            let (parts, mut body) = request.into_parts();
            let mut body_bytes = Vec::new();
            body.read_to_end(&mut body_bytes).await?;
            let method = parts.method;
            let url = parts.uri.to_string();
            let headers = parts.headers;
            let (sender, receiver) = oneshot::channel();
            request_pool().spawn_ok(async move {
                let result = send_blocking(client, method, url, headers, body_bytes);
                let _ = sender.send(result);
            });
            receiver.await?
        })
    }

    fn user_agent(&self) -> Option<&gpui_kit::http_client::http::HeaderValue> {
        None
    }

    fn proxy(&self) -> Option<&gpui_kit::http_client::Url> {
        None
    }
}

fn request_pool() -> &'static ThreadPool {
    static POOL: OnceLock<ThreadPool> = OnceLock::new();
    POOL.get_or_init(|| ThreadPool::new().expect("failed to create the HTTP request pool"))
}

fn send_blocking(
    client: reqwest::blocking::Client,
    method: gpui_kit::http_client::Method,
    url: String,
    headers: gpui_kit::http_client::http::HeaderMap,
    body: Vec<u8>,
) -> anyhow::Result<Response<AsyncBody>> {
    let method = reqwest::Method::from_bytes(method.as_str().as_bytes())?;
    let mut request = client.request(method, url).body(body);
    for (name, value) in headers.iter() {
        request = request.header(name.as_str(), value.as_bytes());
    }
    let response = request.send()?;
    let status = response.status();
    let headers = response.headers().clone();
    let bytes = response.bytes()?.to_vec();
    let mut builder = Response::builder().status(status.as_u16());
    for (name, value) in headers.iter() {
        builder = builder.header(name.as_str(), value.as_bytes());
    }
    Ok(builder.body(AsyncBody::from(bytes))?)
}

pub fn path_segment(value: &str) -> String {
    value
        .bytes()
        .flat_map(|byte| {
            if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
                vec![(byte as char).to_string()]
            } else {
                vec![format!("%{byte:02X}")]
            }
        })
        .collect()
}

pub fn screenshot_image_url(base_url: &str, set_id: &str, story_id: &str) -> String {
    format!(
        "{}/screenshot-sets/{}/images/{}",
        base_url.trim_end_matches('/'),
        path_segment(set_id),
        path_segment(story_id)
    )
}

pub fn diff_image_url(base_url: &str, comparison_id: &str, story_id: &str) -> String {
    format!(
        "{}/comparisons/{}/diff-images/{}",
        base_url.trim_end_matches('/'),
        path_segment(comparison_id),
        path_segment(story_id)
    )
}
