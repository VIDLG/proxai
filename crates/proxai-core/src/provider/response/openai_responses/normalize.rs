use serde_json::{Map, Value, json};

pub(crate) fn normalize_response_payload(mut payload: Value) -> Value {
    if let Some(response) = payload.as_object_mut() {
        normalize_response(response);
    }
    payload
}

pub(crate) fn normalize_stream_event_payload(mut payload: Value) -> Value {
    let Some(event) = payload.as_object_mut() else {
        return payload;
    };

    // Responses stream events carry the same response/item/part shapes as the
    // non-streaming payload plus text events that repeat the `logprobs` carrier.
    normalize_text_event_logprobs(event);
    if let Some(response) = event.get_mut("response").and_then(Value::as_object_mut) {
        normalize_response(response);
    }
    if let Some(item) = event.get_mut("item").and_then(Value::as_object_mut) {
        normalize_output_item(item);
    }
    if let Some(part) = event.get_mut("part").and_then(Value::as_object_mut) {
        normalize_output_text_part(part);
    }

    payload
}

fn normalize_response(response: &mut Map<String, Value>) {
    normalize_service_tier(response);
    normalize_tools(response);
    normalize_usage(response);
    if let Some(output) = response.get_mut("output").and_then(Value::as_array_mut) {
        for item in output {
            if let Some(item) = item.as_object_mut() {
                normalize_output_item(item);
            }
        }
    }
}

fn normalize_service_tier(response: &mut Map<String, Value>) {
    // MiniMax-M3 leaked Anthropic's `standard` response-tier spelling into a
    // Responses payload (local Zed/proxai request, 2026-12-05). OpenAI calls the
    // equivalent standard pricing/performance tier `default`.
    if response.get("service_tier").and_then(Value::as_str) == Some("standard") {
        response.insert(
            "service_tier".to_string(),
            Value::String("default".to_string()),
        );
    }
}

fn normalize_tools(response: &mut Map<String, Value>) {
    // MiniMax Responses payloads report `tools: null` when the request carried no
    // tools (local Zed/proxai request, 2026-12-05). The official schema requires an
    // array, so `null` means "no tools", not a protocol error.
    if matches!(response.get("tools"), Some(Value::Null)) {
        response.insert("tools".to_string(), Value::Array(Vec::new()));
        return;
    }

    let Some(Value::Array(tools)) = response.get_mut("tools") else {
        return;
    };
    for tool in tools {
        let Some(tool) = tool.as_object_mut() else {
            continue;
        };
        // Echoed function tools omit the required-nullable `strict` carrier; an
        // omitted carrier means "unspecified", which the wire model models as null.
        if tool.get("type").and_then(Value::as_str) == Some("function") {
            tool.entry("strict".to_string()).or_insert(Value::Null);
        }
    }
}

fn normalize_usage(response: &mut Map<String, Value>) {
    // MiniMax Responses snapshots report `usage: null` before the response
    // completes (local Zed/proxai request, 2026-12-05). A null usage carries no
    // counters, and the wire model only accepts a concrete usage object, so
    // compatible mode treats null as an omitted field.
    if matches!(response.get("usage"), Some(Value::Null)) {
        response.remove("usage");
        return;
    }

    let Some(usage) = response.get_mut("usage").and_then(Value::as_object_mut) else {
        return;
    };

    // OpenAI added the required `cache_write_tokens` counter in the 2026-07
    // schema. Older Responses-compatible providers emit the otherwise complete
    // usage object without it; compatible mode uses zero as the neutral fallback
    // when the provider did not report a cache-write count.
    if let Some(details) = usage
        .get_mut("input_tokens_details")
        .and_then(Value::as_object_mut)
    {
        details
            .entry("cache_write_tokens".to_string())
            .or_insert_with(|| Value::from(0));
    }

    // MiniMax Responses usage omits the required `output_tokens_details` object
    // (local Zed/proxai request, 2026-12-05). A provider that reported no
    // reasoning-token count is zero, matching the cache-write fallback above.
    if matches!(usage.get("output_tokens_details"), None | Some(Value::Null)) {
        usage.insert(
            "output_tokens_details".to_string(),
            json!({"reasoning_tokens": 0}),
        );
    } else if let Some(details) = usage
        .get_mut("output_tokens_details")
        .and_then(Value::as_object_mut)
    {
        details
            .entry("reasoning_tokens".to_string())
            .or_insert_with(|| Value::from(0));
    }
}

fn normalize_output_item(item: &mut Map<String, Value>) {
    let Some(content) = item.get_mut("content").and_then(Value::as_array_mut) else {
        return;
    };
    for part in content {
        if let Some(part) = part.as_object_mut() {
            normalize_output_text_part(part);
        }
    }
}

fn normalize_output_text_part(part: &mut Map<String, Value>) {
    // MiniMax `output_text` parts omit the required `logprobs` array while still
    // reporting `annotations` (local Zed/proxai request, 2026-12-05). Omitted
    // logprobs mean "none reported", so repair with an empty array and keep the
    // wire struct strict. Other content kinds stay untouched.
    if part.get("type").and_then(Value::as_str) == Some("output_text") {
        part.entry("logprobs".to_string())
            .or_insert_with(|| Value::Array(Vec::new()));
    }
}

fn normalize_text_event_logprobs(event: &mut Map<String, Value>) {
    if matches!(
        event.get("type").and_then(Value::as_str),
        Some("response.output_text.delta" | "response.output_text.done")
    ) {
        event
            .entry("logprobs".to_string())
            .or_insert_with(|| Value::Array(Vec::new()));
    }
}
