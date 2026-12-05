#[path = "proxy_e2e/common.rs"]
mod common;

#[path = "proxy_e2e/openai_responses.rs"]
mod openai_responses;

#[path = "proxy_e2e/openai_responses_regression_tests.rs"]
mod openai_responses_regression_tests;

#[path = "proxy_e2e/openai_chat_completions.rs"]
mod openai_chat_completions;

#[path = "proxy_e2e/openai_chat_completions_regression_tests.rs"]
mod openai_chat_completions_regression_tests;

#[path = "proxy_e2e/anthropic_messages.rs"]
mod anthropic_messages;
