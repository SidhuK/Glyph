use rig::{
    completion::{CompletionError, CompletionModel, CompletionRequest, CompletionResponse},
    http_client::{with_bearer_auth, Request},
    providers::openai::{self, completion::streaming::send_compatible_streaming_request},
    streaming::StreamingCompletionResponse,
};
use serde_json::json;

use super::http::ProviderHttp;

#[derive(Clone)]
pub struct OpenAiChat {
    model: openai::CompletionModel,
    http: ProviderHttp,
    address: String,
    key: String,
}

impl OpenAiChat {
    pub fn new(http: &reqwest::Client, base_url: &str, key: &str, model: &str) -> Self {
        let client = openai::Client::builder(key)
            .with_client(http.clone())
            .base_url(base_url)
            .build();
        Self {
            model: openai::CompletionModel::new(client, model),
            http: ProviderHttp(http.clone()),
            address: format!("{base_url}/chat/completions"),
            key: key.to_string(),
        }
    }

    fn streaming_body(&self, request: CompletionRequest) -> Result<Vec<u8>, CompletionError> {
        let name = self.model.model.clone();
        let request = openai::completion::CompletionRequest::try_from((name, request))?;
        let mut body = serde_json::to_value(request)?;
        body["stream"] = json!(true);
        body["stream_options"] = json!({"include_usage": true});
        Ok(serde_json::to_vec(&body)?)
    }
}

impl CompletionModel for OpenAiChat {
    type Response = openai::CompletionResponse;
    type StreamingResponse = openai::StreamingCompletionResponse;

    async fn completion(
        &self,
        request: CompletionRequest,
    ) -> Result<CompletionResponse<Self::Response>, CompletionError> {
        self.model.completion(request).await
    }

    async fn stream(
        &self,
        request: CompletionRequest,
    ) -> Result<StreamingCompletionResponse<Self::StreamingResponse>, CompletionError> {
        let body = self.streaming_body(request)?;
        let request = with_bearer_auth(Request::post(&self.address), &self.key)?
            .header("Content-Type", "application/json")
            .body(body)
            .map_err(|error| CompletionError::HttpError(error.into()))?;
        send_compatible_streaming_request(self.http.clone(), request).await
    }
}
