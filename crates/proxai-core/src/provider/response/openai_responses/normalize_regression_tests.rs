use serde_json::Value;

use crate::protocol::openai::responses::{Response, ResponseStreamEvent};

use super::{normalize_response_payload, normalize_stream_event_payload};

const RESPONSE_FIXTURE: &str = include_str!(
    "../../../../../../tests/fixtures/regression/minimax-responses-omitted-required-fields-response.json"
);
const TOOL_RESPONSE_FIXTURE: &str = include_str!(
    "../../../../../../tests/fixtures/regression/minimax-responses-omitted-required-fields-tool-response.json"
);
const STREAM_FIXTURE: &str = include_str!(
    "../../../../../../tests/fixtures/regression/minimax-responses-omitted-required-fields-stream.sse"
);
const TOOL_STREAM_FIXTURE: &str = include_str!(
    "../../../../../../tests/fixtures/regression/minimax-responses-omitted-required-fields-tool-stream.sse"
);
const M3_RESPONSE_FIXTURE: &str = include_str!(
    "../../../../../../tests/fixtures/regression/minimax-responses-m3-standard-service-tier-response.json"
);
const M3_STREAM_FIXTURE: &str = include_str!(
    "../../../../../../tests/fixtures/regression/minimax-responses-m3-standard-service-tier-stream.sse"
);
const NULL_USER_FIXTURE: &str = include_str!(
    "../../../../../../tests/fixtures/regression/openai-responses-null-user-response.json"
);

fn fixture_json(fixture: &str) -> Value {
    serde_json::from_str(fixture).expect("fixture must be JSON")
}

fn fixture_sse_events(fixture: &str) -> Vec<Value> {
    fixture
        .lines()
        .filter_map(|line| line.strip_prefix("data: "))
        .filter(|data| *data != "[DONE]")
        .map(|data| serde_json::from_str::<Value>(data).expect("fixture data must be JSON"))
        .collect()
}

// Trigger: MiniMax Responses (MiniMax-M4/M3) emitted `output_text` parts without the
// required `logprobs` array, `tools: null` when the request carried no tools, echoed
// function tools without the required-nullable `strict` carrier, and usage without
// `output_tokens_details`. Symptom: Chat inbound requests routed to the Responses
// provider failed with `failed to deserialize OpenAI Responses response payload at
// JSON path output[0]: missing field logprobs`.
// Provenance: local Zed/proxai requests through api.minimaxi.com on 2026-12-05;
// prompts and tool names are synthetic and response ids are upstream-issued.
#[test]
fn regression_minimax_responses_payload_omits_required_fields() {
    for fixture in [RESPONSE_FIXTURE, TOOL_RESPONSE_FIXTURE] {
        let normalized = normalize_response_payload(fixture_json(fixture));

        assert_eq!(
            normalized["usage"]["input_tokens_details"]["cache_write_tokens"],
            0
        );
        assert_eq!(
            normalized["usage"]["output_tokens_details"]["reasoning_tokens"],
            0
        );
        for item in normalized["output"].as_array().expect("output array") {
            for part in item["content"].as_array().into_iter().flatten() {
                if part["type"] == "output_text" {
                    assert_eq!(part["logprobs"], serde_json::json!([]));
                }
            }
        }

        serde_json::from_value::<Response>(normalized)
            .expect("normalized real-world Responses payload should match the official wire model");
    }
}

// Trigger: the same MiniMax omissions on Responses stream events (`response.*` snapshots,
// `item`, `part`, and text events). Symptom: Chat inbound streaming returned
// `stream translation error: failed to deserialize OpenAI Responses stream event at
// JSON path .: invalid type: null, expected a sequence`.
// Provenance: local Zed/proxai requests through api.minimaxi.com on 2026-12-05;
// prompts and tool names are synthetic and response ids are upstream-issued.
#[test]
fn regression_minimax_responses_stream_events_omit_required_fields() {
    for fixture in [STREAM_FIXTURE, TOOL_STREAM_FIXTURE] {
        let events = fixture_sse_events(fixture);
        assert!(!events.is_empty(), "fixture must contain SSE data events");

        for event in events {
            let normalized = normalize_stream_event_payload(event);

            if normalized["type"] == "response.output_text.delta"
                || normalized["type"] == "response.output_text.done"
            {
                assert_eq!(normalized["logprobs"], serde_json::json!([]));
            }
            if let Some(response) = normalized.get("response") {
                assert!(
                    response["tools"].is_array(),
                    "response tools must be an array: {response}"
                );
            }

            serde_json::from_value::<ResponseStreamEvent>(normalized).expect(
                "normalized real-world Responses stream event should match the official wire model",
            );
        }
    }
}

// Trigger: MiniMax-M3 emitted `service_tier: "standard"` in a Responses payload, using
// Anthropic's response-tier spelling. Symptom: Chat inbound requests routed to the
// Responses provider failed with `failed to deserialize OpenAI Responses response
// payload at JSON path service_tier: unknown variant standard, expected one of auto,
// default, flex, scale, priority` (and the streaming equivalent).
// Provenance: local Zed/proxai requests through api.minimaxi.com on 2026-12-05;
// prompt is synthetic and the response id is upstream-issued.
#[test]
fn regression_minimax_responses_m3_standard_service_tier() {
    let normalized = normalize_response_payload(fixture_json(M3_RESPONSE_FIXTURE));
    assert_eq!(normalized["service_tier"], "default");
    serde_json::from_value::<Response>(normalized)
        .expect("normalized real-world Responses payload should match the official wire model");

    let events = fixture_sse_events(M3_STREAM_FIXTURE);
    assert!(!events.is_empty(), "fixture must contain SSE data events");
    for event in events {
        let normalized = normalize_stream_event_payload(event);
        if let Some(response) = normalized.get("response") {
            assert_eq!(response["service_tier"], "default");
        }
        serde_json::from_value::<ResponseStreamEvent>(normalized).expect(
            "normalized real-world Responses stream event should match the official wire model",
        );
    }
}

// Trigger: GPT-6.3 Astra Responses payloads report the deprecated attribution field
// as `user: null`. Symptom: Chat inbound requests routed to the Responses provider
// failed with `500 failed to deserialize OpenAI Responses response payload at JSON
// path user: invalid type: null, expected a string`, because the wire field read
// `user` through `deserialize_present` and rejected the schema-legal null.
// Provenance: local Zed/proxai request against GPT-6.3 Astra on 2026-12-12; prompt is
// synthetic and the response id is upstream-issued.
#[test]
fn regression_openai_responses_null_user_payload() {
    let fixture = fixture_json(NULL_USER_FIXTURE);
    assert!(fixture["user"].is_null(), "fixture must carry `user: null`");

    let normalized = normalize_response_payload(fixture);
    assert_eq!(normalized["user"], Value::Null);

    let response = serde_json::from_value::<Response>(normalized)
        .expect("Responses payload with `user: null` should match the official wire model");
    assert!(
        response.user.is_null(),
        "an explicit null user stays a present null on the wire model"
    );
}
