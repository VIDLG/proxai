use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use serde_json::Value;

use super::super::ServiceTier;
use super::super::wire::CreateChatCompletionRequest;
use super::{
    ChatCompletionAudio, ChatCompletionStreamOptions, ChatCompletionToolChoiceOption,
    ChatCompletionTools, PredictionContent, PromptCacheRetention, ReasoningEffort, ResponseFormat,
    ResponseModalities, StopConfiguration, Verbosity, WebSearchOptions,
};

/// Protocol-focused OpenAI Chat Completions request projection.
///
/// Field order follows the OpenAI Chat Completions request schema
/// for the fields we intentionally retain.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct RequestProjection {
    // Intentionally omitted for now: `messages`.
    // Messages can be very large and private; request hints should not depend on
    // raw prompt body contents.
    pub model: Option<String>,
    pub modalities: Option<Vec<ResponseModalities>>,
    pub verbosity: Option<Verbosity>,
    pub reasoning_effort: Option<ReasoningEffort>,
    pub max_completion_tokens: Option<u32>,
    pub frequency_penalty: Option<f32>,
    pub presence_penalty: Option<f32>,
    pub web_search_options: Option<WebSearchOptions>,
    pub top_logprobs: Option<u8>,
    pub response_format: Option<ResponseFormat>,
    pub audio: Option<ChatCompletionAudio>,
    pub store: Option<bool>,
    pub stream: Option<bool>,
    pub stop: Option<StopConfiguration>,
    pub logit_bias: Option<HashMap<String, i8>>,
    pub logprobs: Option<bool>,
    pub max_tokens: Option<u32>,
    pub n: Option<u8>,
    pub prediction: Option<PredictionContent>,
    pub prompt_cache_retention: Option<PromptCacheRetention>,
    pub seed: Option<i64>,
    pub stream_options: Option<ChatCompletionStreamOptions>,
    pub service_tier: Option<ServiceTier>,
    pub temperature: Option<f32>,
    pub top_p: Option<f32>,
    pub tools: Option<Vec<ChatCompletionTools>>,
    pub tool_choice: Option<ChatCompletionToolChoiceOption>,
    pub parallel_tool_calls: Option<bool>,
    pub safety_identifier: Option<String>,
    pub prompt_cache_key: Option<String>,
    pub user: Option<String>,
    // Deprecated upstream: `function_call`, `functions`.
    pub metadata: Option<HashMap<String, String>>,
}

impl RequestProjection {
    pub fn from_payload(payload: &Value) -> Result<Self, serde_json::Error> {
        serde_json::from_value::<CreateChatCompletionRequest>(payload.clone()).map(Into::into)
    }
}

impl From<CreateChatCompletionRequest> for RequestProjection {
    fn from(request: CreateChatCompletionRequest) -> Self {
        #[allow(deprecated)]
        let max_tokens = request.max_tokens.into_non_null();
        let prompt_cache_key = request
            .prompt_cache_key
            .into_non_null()
            .filter(|value| !value.trim().is_empty());
        Self {
            model: Some(request.model),
            modalities: request.modalities.into_non_null(),
            verbosity: request.verbosity.into_non_null(),
            reasoning_effort: request.reasoning_effort.into_non_null(),
            max_completion_tokens: request.max_completion_tokens.into_non_null(),
            frequency_penalty: request.frequency_penalty.into_non_null(),
            presence_penalty: request.presence_penalty.into_non_null(),
            web_search_options: request.web_search_options,
            top_logprobs: request.top_logprobs.into_non_null(),
            response_format: request.response_format,
            audio: request.audio.into_non_null(),
            store: request.store.into_non_null(),
            stream: request.stream.into_non_null(),
            stop: request.stop.into_non_null(),
            logit_bias: request.logit_bias.into_non_null(),
            logprobs: request.logprobs.into_non_null(),
            max_tokens,
            n: request.n.into_non_null(),
            prediction: request.prediction.into_non_null(),
            prompt_cache_retention: request.prompt_cache_retention.into_non_null(),
            seed: request.seed.into_non_null(),
            stream_options: request.stream_options.into_non_null(),
            service_tier: request.service_tier.into_non_null(),
            temperature: request.temperature.into_non_null(),
            top_p: request.top_p.into_non_null(),
            tools: request.tools,
            tool_choice: request.tool_choice,
            parallel_tool_calls: request.parallel_tool_calls,
            safety_identifier: request.safety_identifier.into_non_null(),
            prompt_cache_key,
            user: request.user.into_non_null(),
            metadata: request.metadata.into_non_null(),
        }
    }
}
