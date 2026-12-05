use serde_json::json;

use super::{normalize_response_payload, normalize_stream_event_payload};

#[test]
fn completes_legacy_response_usage_cache_write_counter() {
    let normalized = normalize_response_payload(json!({
        "usage": {
            "input_tokens_details": {"cached_tokens": 7}
        }
    }));

    assert_eq!(
        normalized["usage"]["input_tokens_details"]["cache_write_tokens"],
        0
    );
}

#[test]
fn completes_legacy_stream_response_usage_cache_write_counter() {
    let normalized = normalize_stream_event_payload(json!({
        "type": "response.completed",
        "response": {
            "usage": {
                "input_tokens_details": {"cached_tokens": 7}
            }
        }
    }));

    assert_eq!(
        normalized["response"]["usage"]["input_tokens_details"]["cache_write_tokens"],
        0
    );
}

#[test]
fn preserves_reported_cache_write_counter() {
    let normalized = normalize_response_payload(json!({
        "usage": {
            "input_tokens_details": {
                "cached_tokens": 7,
                "cache_write_tokens": 3
            }
        }
    }));

    assert_eq!(
        normalized["usage"]["input_tokens_details"]["cache_write_tokens"],
        3
    );
}

#[test]
fn normalizes_anthropic_style_service_tier() {
    let normalized = normalize_response_payload(json!({"service_tier": "standard"}));

    assert_eq!(normalized["service_tier"], "default");

    let normalized = normalize_stream_event_payload(json!({
        "type": "response.completed",
        "response": {"service_tier": "standard"}
    }));
    assert_eq!(normalized["response"]["service_tier"], "default");

    let normalized = normalize_response_payload(json!({"service_tier": "priority"}));
    assert_eq!(normalized["service_tier"], "priority");
}

#[test]
fn drops_null_response_usage() {
    let normalized = normalize_response_payload(json!({"usage": null}));

    assert!(normalized.get("usage").is_none());
}

#[test]
fn completes_missing_output_text_logprobs() {
    let normalized = normalize_response_payload(json!({
        "output": [{
            "type": "message",
            "content": [{"type": "output_text", "text": "hello", "annotations": []}]
        }]
    }));

    assert_eq!(normalized["output"][0]["content"][0]["logprobs"], json!([]));
}

#[test]
fn completes_missing_logprobs_in_stream_item_part_and_text_events() {
    let item = normalize_stream_event_payload(json!({
        "type": "response.output_item.done",
        "item": {
            "type": "message",
            "content": [{"type": "output_text", "text": "hello", "annotations": []}]
        }
    }));
    assert_eq!(item["item"]["content"][0]["logprobs"], json!([]));

    let part = normalize_stream_event_payload(json!({
        "type": "response.content_part.added",
        "part": {"type": "output_text", "text": "", "annotations": []}
    }));
    assert_eq!(part["part"]["logprobs"], json!([]));

    for event_type in ["response.output_text.delta", "response.output_text.done"] {
        let event = normalize_stream_event_payload(json!({"type": event_type}));
        assert_eq!(event["logprobs"], json!([]), "event type {event_type}");
    }
}

#[test]
fn completes_null_response_tools_and_echoed_function_tool_strict() {
    let normalized = normalize_response_payload(json!({"tools": null}));
    assert_eq!(normalized["tools"], json!([]));

    let normalized = normalize_response_payload(json!({
        "tools": [
            {"type": "function", "name": "lookup", "parameters": {}},
            {"type": "function", "name": "strict_tool", "parameters": {}, "strict": true},
            {"type": "web_search_preview"}
        ]
    }));

    assert!(normalized["tools"][0]["strict"].is_null());
    assert_eq!(normalized["tools"][1]["strict"], json!(true));
    assert!(normalized["tools"][2].get("strict").is_none());
}

#[test]
fn completes_missing_output_tokens_details() {
    let normalized = normalize_response_payload(json!({
        "usage": {
            "input_tokens": 1,
            "output_tokens": 2,
            "total_tokens": 3,
            "input_tokens_details": {"cached_tokens": 0, "cache_write_tokens": 0}
        }
    }));

    assert_eq!(
        normalized["usage"]["output_tokens_details"]["reasoning_tokens"],
        0
    );

    let normalized = normalize_response_payload(json!({
        "usage": {"output_tokens_details": {"reasoning_tokens": 5}}
    }));
    assert_eq!(
        normalized["usage"]["output_tokens_details"]["reasoning_tokens"],
        5
    );
}

#[test]
fn preserves_reported_logprobs() {
    let normalized = normalize_response_payload(json!({
        "output": [{
            "type": "message",
            "content": [{
                "type": "output_text",
                "text": "hello",
                "annotations": [],
                "logprobs": [{"token": "hello", "logprob": -0.5, "bytes": [104], "top_logprobs": []}]
            }]
        }]
    }));

    assert_eq!(
        normalized["output"][0]["content"][0]["logprobs"][0]["token"],
        "hello"
    );
}

#[test]
fn leaves_non_output_text_content_untouched() {
    let payload = json!({
        "output": [
            {"type": "reasoning", "content": [{"type": "reasoning_text", "text": "think"}]},
            {"type": "message", "content": [{"type": "refusal", "refusal": "no"}]}
        ]
    });

    assert_eq!(normalize_response_payload(payload.clone()), payload);
}
