use std::sync::Arc;

use axum::http::StatusCode;
use serde_json::{Value, json};

use super::common::*;

fn chat_stream_content(body: &str) -> String {
    body.lines()
        .filter_map(|line| line.strip_prefix("data: "))
        .filter(|data| *data != "[DONE]")
        .filter_map(|data| serde_json::from_str::<Value>(data).ok())
        .flat_map(|chunk| {
            chunk["choices"]
                .as_array()
                .cloned()
                .unwrap_or_default()
                .into_iter()
        })
        .filter_map(|choice| choice["delta"]["content"].as_str().map(str::to_owned))
        .collect()
}

// Trigger: MiniMax Responses (MiniMax-M4/M3) omitted required wire fields on
// successful responses: `output_text` parts without `logprobs`, `tools: null`
// when the request carried no tools, echoed function tools without `strict`, and
// usage without `output_tokens_details` (plus `usage: null` on in-progress stream
// snapshots). Symptom: a Chat inbound request routed to the Responses provider
// failed with `500 failed to deserialize OpenAI Responses response payload at JSON
// path output[0]: missing field logprobs`.
// Provenance: local Zed/proxai requests through api.minimaxi.com on 2026-12-05;
// prompts and tool names are synthetic and response ids are upstream-issued.
#[tokio::test]
async fn regression_minimax_responses_provider_reaches_chat_completions() {
    let capture = Arc::new(Capture::default());
    let upstream_address = spawn_minimax_responses_upstream(capture.clone()).await;
    let shim_address = spawn_chat_to_minimax_responses_shim(upstream_address).await;

    let response = local_client()
        .post(format!("http://{shim_address}/v1/chat/completions"))
        .json(&json!({
            "model": "MiniMax-M4",
            "messages": [{"role": "user", "content": "Which is bigger, 9.11 or 9.9?"}],
            "stream": false
        }))
        .send()
        .await
        .unwrap();

    let status = response.status();
    let body = response.text().await.unwrap();
    assert_eq!(status, StatusCode::OK, "response body: {body}");
    let body: Value = serde_json::from_str(&body).expect("chat response must be JSON");
    assert_eq!(body["object"], "chat.completion");
    assert_eq!(body["model"], "MiniMax-M4");
    assert_eq!(body["choices"][0]["message"]["role"], "assistant");
    assert!(
        body["choices"][0]["message"]["content"]
            .as_str()
            .is_some_and(|content| content.contains("9.9 is bigger")),
        "chat response body: {body}"
    );

    let payloads = capture.payloads.lock().await;
    assert_eq!(payloads.len(), 1);
    assert_eq!(payloads[0]["model"], "MiniMax-M4");
    let paths = capture.paths.lock().await;
    assert_eq!(paths.as_slice(), &["/v1/responses".to_string()]);
}

// Trigger: the same MiniMax omissions on a tool-calling response, where the echoed
// function tool additionally omitted the required-nullable `strict` carrier.
// Symptom: Chat inbound translation could not deserialize the upstream Responses
// payload before projecting the tool call.
// Provenance: local Zed/proxai request through api.minimaxi.com on 2026-12-05;
// tool name and arguments are synthetic.
#[tokio::test]
async fn regression_minimax_responses_provider_tool_call_reaches_chat_completions() {
    let capture = Arc::new(Capture::default());
    let upstream_address = spawn_minimax_responses_upstream(capture.clone()).await;
    let shim_address = spawn_chat_to_minimax_responses_shim(upstream_address).await;

    let response = local_client()
        .post(format!("http://{shim_address}/v1/chat/completions"))
        .json(&json!({
            "model": "MiniMax-M4",
            "messages": [{"role": "user", "content": "Use the get_weather tool for Paris."}],
            "stream": false,
            "tools": [{
                "type": "function",
                "function": {
                    "name": "get_weather",
                    "description": "Get current weather for a city",
                    "parameters": {
                        "type": "object",
                        "properties": {"city": {"type": "string"}},
                        "required": ["city"]
                    }
                }
            }]
        }))
        .send()
        .await
        .unwrap();

    let status = response.status();
    let body = response.text().await.unwrap();
    assert_eq!(status, StatusCode::OK, "response body: {body}");
    let body: Value = serde_json::from_str(&body).expect("chat response must be JSON");
    assert_eq!(body["choices"][0]["finish_reason"], "tool_calls");
    assert_eq!(
        body["choices"][0]["message"]["tool_calls"][0]["function"]["name"],
        "get_weather"
    );

    let paths = capture.paths.lock().await;
    assert_eq!(paths.as_slice(), &["/v1/responses".to_string()]);
}

// Trigger: the same MiniMax omissions on Responses stream events. Symptom: Chat
// inbound streaming returned HTTP 200 with an immediate `error` SSE event carrying
// `stream translation error: failed to deserialize OpenAI Responses stream event at
// JSON path .: invalid type: null, expected a sequence`.
// Provenance: local Zed/proxai request through api.minimaxi.com on 2026-12-05;
// prompt is synthetic and the response id is upstream-issued.
#[tokio::test]
async fn regression_minimax_responses_provider_stream_reaches_chat_completions_stream() {
    let capture = Arc::new(Capture::default());
    let upstream_address = spawn_minimax_responses_upstream(capture).await;
    let shim_address = spawn_chat_to_minimax_responses_shim(upstream_address).await;

    let response = local_client()
        .post(format!("http://{shim_address}/v1/chat/completions"))
        .json(&json!({
            "model": "MiniMax-M4",
            "messages": [{"role": "user", "content": "Which is bigger, 9.11 or 9.9?"}],
            "stream": true
        }))
        .send()
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        response
            .headers()
            .get("content-type")
            .and_then(|value| value.to_str().ok()),
        Some("text/event-stream")
    );
    let body = response.text().await.unwrap();
    assert!(body.contains("chat.completion.chunk"), "SSE body: {body}");
    assert!(
        chat_stream_content(&body).contains("9.9 is bigger"),
        "SSE body: {body}"
    );
    assert!(body.contains("data: [DONE]"), "SSE body: {body}");
    assert!(
        !body.contains("stream translation error"),
        "SSE body: {body}"
    );
}

// Trigger: MiniMax-M3 emitted `service_tier: "standard"` in Responses payloads, using
// Anthropic's response-tier spelling instead of OpenAI's `default`. Symptom: a Chat
// inbound request routed to the Responses provider failed with `500 failed to
// deserialize OpenAI Responses response payload at JSON path service_tier: unknown
// variant standard`.
// Provenance: local Zed/proxai request through api.minimaxi.com on 2026-12-05;
// prompt is synthetic and the response id is upstream-issued.
#[tokio::test]
async fn regression_minimax_m3_responses_service_tier_reaches_chat_completions() {
    let capture = Arc::new(Capture::default());
    let upstream_address = spawn_minimax_responses_upstream(capture.clone()).await;
    let shim_address = spawn_chat_to_minimax_m3_responses_shim(upstream_address).await;

    let response = local_client()
        .post(format!("http://{shim_address}/v1/chat/completions"))
        .json(&json!({
            "model": "MiniMax-M3",
            "messages": [{"role": "user", "content": "Which is bigger, 9.11 or 9.9?"}],
            "stream": false
        }))
        .send()
        .await
        .unwrap();

    let status = response.status();
    let body = response.text().await.unwrap();
    assert_eq!(status, StatusCode::OK, "response body: {body}");
    let body: Value = serde_json::from_str(&body).expect("chat response must be JSON");
    assert_eq!(body["model"], "MiniMax-M3");
    assert!(
        body["choices"][0]["message"]["content"]
            .as_str()
            .is_some_and(|content| content.contains("9.9 is bigger")),
        "chat response body: {body}"
    );

    let payloads = capture.payloads.lock().await;
    assert_eq!(payloads.len(), 1);
    assert_eq!(payloads[0]["model"], "MiniMax-M3");
}

// Trigger: GPT-6.3 Astra Responses payloads report the deprecated attribution field
// as `user: null`. Symptom: a Chat inbound request routed to the Responses provider
// failed with `500 failed to deserialize OpenAI Responses response payload at JSON
// path user: invalid type: null, expected a string`.
// Provenance: local Zed/proxai request against GPT-6.3 Astra on 2026-12-12; prompt is
// synthetic and the response id is upstream-issued.
#[tokio::test]
async fn regression_openai_responses_null_user_reaches_chat_completions() {
    let capture = Arc::new(Capture::default());
    let upstream_address = spawn_null_user_responses_upstream(capture.clone()).await;
    let shim_address = spawn_chat_to_openai_responses_shim(upstream_address).await;

    let response = local_client()
        .post(format!("http://{shim_address}/v1/chat/completions"))
        .json(&json!({
            "model": "gpt-6.3-astra",
            "messages": [{"role": "user", "content": "hi"}],
            "stream": false
        }))
        .send()
        .await
        .unwrap();

    let status = response.status();
    let body = response.text().await.unwrap();
    assert_eq!(status, StatusCode::OK, "response body: {body}");
    let body: Value = serde_json::from_str(&body).expect("chat response must be JSON");
    assert_eq!(body["object"], "chat.completion");
    assert_eq!(body["model"], "gpt-6.3-astra");
    assert!(
        body["choices"][0]["message"]["content"]
            .as_str()
            .is_some_and(|content| content.contains("What are we working on")),
        "chat response body: {body}"
    );

    let paths = capture.paths.lock().await;
    assert_eq!(paths.as_slice(), &["/v1/responses".to_string()]);
}

// Trigger: clients send the optional attribution field as `"user": null`. Symptom:
// `/v1/chat/completions` returned `400 failed to deserialize OpenAI Chat Completions
// request payload at JSON path user: invalid type: null, expected a string`, so a
// schema-legal request never reached the upstream.
// Provenance: reproduced against the local proxai shim on 2026-12-12; prompt is
// synthetic.
#[tokio::test]
async fn regression_chat_completions_null_user_request_reaches_upstream() {
    let capture = Arc::new(Capture::default());
    let upstream_address = spawn_upstream(capture.clone()).await;
    let shim_address = spawn_chat_shim(upstream_address).await;

    let response = local_client()
        .post(format!("http://{shim_address}/v1/chat/completions"))
        .json(&json!({
            "model": "gpt-6.3-astra",
            "messages": [{"role": "user", "content": "hi"}],
            "user": null
        }))
        .send()
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);

    let payloads = capture.payloads.lock().await;
    assert_eq!(payloads.len(), 1);
    assert_eq!(payloads[0]["user"], Value::Null);
}

// Trigger: the same MiniMax-M3 `service_tier: "standard"` spelling on Responses stream
// events. Symptom: Chat inbound streaming returned an immediate `error` SSE event with
// `unknown variant standard`.
// Provenance: local Zed/proxai request through api.minimaxi.com on 2026-12-05;
// prompt is synthetic and the response id is upstream-issued.
#[tokio::test]
async fn regression_minimax_m3_responses_service_tier_reaches_chat_completions_stream() {
    let capture = Arc::new(Capture::default());
    let upstream_address = spawn_minimax_responses_upstream(capture).await;
    let shim_address = spawn_chat_to_minimax_m3_responses_shim(upstream_address).await;

    let response = local_client()
        .post(format!("http://{shim_address}/v1/chat/completions"))
        .json(&json!({
            "model": "MiniMax-M3",
            "messages": [{"role": "user", "content": "Which is bigger, 9.11 or 9.9?"}],
            "stream": true
        }))
        .send()
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
    let body = response.text().await.unwrap();
    assert!(body.contains("chat.completion.chunk"), "SSE body: {body}");
    assert!(
        chat_stream_content(&body).contains("9.9 is bigger"),
        "SSE body: {body}"
    );
    assert!(body.contains("data: [DONE]"), "SSE body: {body}");
    assert!(
        !body.contains("stream translation error"),
        "SSE body: {body}"
    );
}
