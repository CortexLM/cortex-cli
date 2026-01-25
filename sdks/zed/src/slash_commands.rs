//! Slash command handlers for Cortex AI integration.
//!
//! This module implements slash commands that allow users to interact
//! with Cortex AI directly from the Zed editor.

use zed_extension_api::{
    self as zed, SlashCommand, SlashCommandArgumentCompletion, SlashCommandOutput,
    SlashCommandOutputSection, Worktree,
};

use crate::CortexExtension;

/// Available slash command names.
pub mod commands {
    pub const Cortex: &str = "Cortex";
    pub const ASK: &str = "ask";
    pub const EXPLAIN: &str = "explain";
    pub const REVIEW: &str = "review";
    pub const REFACTOR: &str = "refactor";
    pub const TEST: &str = "test";
    pub const DOC: &str = "doc";
}

/// Model options for completions.
const MODEL_OPTIONS: &[(&str, &str)] = &[
    ("gpt-4", "GPT-4 (Most capable)"),
    ("gpt-4-turbo", "GPT-4 Turbo (Faster)"),
    ("gpt-3.5-turbo", "GPT-3.5 Turbo (Fast & cheap)"),
    ("claude-3-opus", "Claude 3 Opus (Most capable)"),
    ("claude-3-sonnet", "Claude 3 Sonnet (Balanced)"),
    ("claude-3-haiku", "Claude 3 Haiku (Fastest)"),
];

/// Refactoring options.
const REFACTOR_OPTIONS: &[(&str, &str)] = &[
    ("simplify", "Simplify code"),
    ("extract-function", "Extract function"),
    ("extract-variable", "Extract variable"),
    ("inline", "Inline code"),
    ("rename", "Rename symbol"),
    ("optimize", "Optimize performance"),
    ("clean", "Clean up code"),
    ("modernize", "Modernize syntax"),
];

/// Complete slash command arguments.
pub fn complete_argument(
    command: &SlashCommand,
    args: &[String],
) -> Result<Vec<SlashCommandArgumentCompletion>, String> {
    match command.name.as_str() {
        commands::Cortex | commands::ASK => {
            // Provide model suggestions for the first argument if it starts with @
            if args.is_empty() || args.len() == 1 {
                let prefix = args.first().map(|s| s.as_str()).unwrap_or("");

                if prefix.starts_with('@') || prefix.is_empty() {
                    return Ok(MODEL_OPTIONS
                        .iter()
                        .map(|(model, desc)| SlashCommandArgumentCompletion {
                            label: format!("@{} - {}", model, desc),
                            new_text: format!("@{} ", model),
                            run_command: false,
                        })
                        .collect());
                }
            }
            Ok(vec![])
        }
        commands::EXPLAIN => Ok(vec![
            SlashCommandArgumentCompletion {
                label: "brief - Short explanation".to_string(),
                new_text: "brief".to_string(),
                run_command: true,
            },
            SlashCommandArgumentCompletion {
                label: "detailed - Comprehensive explanation".to_string(),
                new_text: "detailed".to_string(),
                run_command: true,
            },
            SlashCommandArgumentCompletion {
                label: "beginner - Explain for beginners".to_string(),
                new_text: "beginner".to_string(),
                run_command: true,
            },
        ]),
        commands::REVIEW => Ok(vec![
            SlashCommandArgumentCompletion {
                label: "security - Focus on security issues".to_string(),
                new_text: "security".to_string(),
                run_command: true,
            },
            SlashCommandArgumentCompletion {
                label: "performance - Focus on performance".to_string(),
                new_text: "performance".to_string(),
                run_command: true,
            },
            SlashCommandArgumentCompletion {
                label: "style - Focus on code style".to_string(),
                new_text: "style".to_string(),
                run_command: true,
            },
            SlashCommandArgumentCompletion {
                label: "all - Comprehensive review".to_string(),
                new_text: "all".to_string(),
                run_command: true,
            },
        ]),
        commands::REFACTOR => Ok(REFACTOR_OPTIONS
            .iter()
            .map(|(opt, desc)| SlashCommandArgumentCompletion {
                label: format!("{} - {}", opt, desc),
                new_text: opt.to_string(),
                run_command: true,
            })
            .collect()),
        commands::TEST => Ok(vec![
            SlashCommandArgumentCompletion {
                label: "unit - Generate unit tests".to_string(),
                new_text: "unit".to_string(),
                run_command: true,
            },
            SlashCommandArgumentCompletion {
                label: "integration - Generate integration tests".to_string(),
                new_text: "integration".to_string(),
                run_command: true,
            },
            SlashCommandArgumentCompletion {
                label: "edge-cases - Focus on edge cases".to_string(),
                new_text: "edge-cases".to_string(),
                run_command: true,
            },
        ]),
        commands::DOC => Ok(vec![
            SlashCommandArgumentCompletion {
                label: "inline - Add inline documentation".to_string(),
                new_text: "inline".to_string(),
                run_command: true,
            },
            SlashCommandArgumentCompletion {
                label: "readme - Generate README section".to_string(),
                new_text: "readme".to_string(),
                run_command: true,
            },
            SlashCommandArgumentCompletion {
                label: "api - Generate API documentation".to_string(),
                new_text: "api".to_string(),
                run_command: true,
            },
        ]),
        _ => Err(format!("Unknown slash command: {}", command.name)),
    }
}

/// Execute a slash command.
pub fn run_command(
    extension: &CortexExtension,
    command: &SlashCommand,
    args: &[String],
    worktree: Option<&Worktree>,
) -> Result<SlashCommandOutput, String> {
    match command.name.as_str() {
        commands::Cortex => run_Cortex_command(extension, args, worktree),
        commands::ASK => run_ask_command(extension, args, worktree),
        commands::EXPLAIN => run_explain_command(extension, args, worktree),
        commands::REVIEW => run_review_command(extension, args, worktree),
        commands::REFACTOR => run_refactor_command(extension, args, worktree),
        commands::TEST => run_test_command(extension, args, worktree),
        commands::DOC => run_doc_command(extension, args, worktree),
        _ => Err(format!("Unknown slash command: {}", command.name)),
    }
}

/// Run the main /Cortex command.
fn run_Cortex_command(
    extension: &CortexExtension,
    args: &[String],
    worktree: Option<&Worktree>,
) -> Result<SlashCommandOutput, String> {
    if args.is_empty() {
        return Err("Please provide a message for Cortex".to_string());
    }

    let (model, message) = parse_model_and_message(args);
    let context = build_context(worktree);

    let prompt = format!(
        "{}{}",
        context
            .map(|c| format!("Context:\n{}\n\n", c))
            .unwrap_or_default(),
        message
    );

    // Build the response using the Cortex API
    let response = call_Cortex_api(extension, &prompt, model)?;

    let text = format!(
        "## Cortex Response\n\n{}\n\n---\n*Model: {}*",
        response,
        model.unwrap_or(&extension.config.default_model)
    );

    Ok(SlashCommandOutput {
        sections: vec![SlashCommandOutputSection {
            range: (0..text.len() as u32).into(),
            label: "Cortex".to_string(),
        }],
        text,
    })
}

/// Run the /ask command for questions.
fn run_ask_command(
    extension: &CortexExtension,
    args: &[String],
    worktree: Option<&Worktree>,
) -> Result<SlashCommandOutput, String> {
    if args.is_empty() {
        return Err("Please provide a question".to_string());
    }

    let (model, question) = parse_model_and_message(args);
    let context = build_context(worktree);

    let prompt = format!(
        "You are a helpful coding assistant. Answer the following question clearly and concisely.\n\n{}{}\n\nQuestion: {}",
        context
            .map(|c| format!("Code context:\n```\n{}\n```\n\n", c))
            .unwrap_or_default(),
        get_project_info(worktree),
        question
    );

    let response = call_Cortex_api(extension, &prompt, model)?;

    let text = format!("## Answer\n\n{}", response);

    Ok(SlashCommandOutput {
        sections: vec![SlashCommandOutputSection {
            range: (0..text.len() as u32).into(),
            label: "Answer".to_string(),
        }],
        text,
    })
}

/// Run the /explain command.
fn run_explain_command(
    extension: &CortexExtension,
    args: &[String],
    worktree: Option<&Worktree>,
) -> Result<SlashCommandOutput, String> {
    let detail_level = args.first().map(|s| s.as_str()).unwrap_or("detailed");
    let context = build_context(worktree);

    let detail_instruction = match detail_level {
        "brief" => "Provide a brief, one-paragraph explanation.",
        "beginner" => {
            "Explain as if teaching a beginner programmer. Use simple terms and analogies."
        }
        _ => "Provide a comprehensive explanation with details about how the code works.",
    };

    let prompt = if let Some(code) = context {
        format!(
            "Explain the following code. {}\n\n```\n{}\n```",
            detail_instruction, code
        )
    } else {
        return Err("No code context available. Please select some code first.".to_string());
    };

    let response = call_Cortex_api(extension, &prompt, None)?;

    let text = format!("## Code Explanation\n\n{}", response);

    Ok(SlashCommandOutput {
        sections: vec![SlashCommandOutputSection {
            range: (0..text.len() as u32).into(),
            label: format!("Explanation ({})", detail_level),
        }],
        text,
    })
}

/// Run the /review command.
fn run_review_command(
    extension: &CortexExtension,
    args: &[String],
    worktree: Option<&Worktree>,
) -> Result<SlashCommandOutput, String> {
    let focus = args.first().map(|s| s.as_str()).unwrap_or("all");
    let context = build_context(worktree);

    let focus_instruction = match focus {
        "security" => {
            "Focus specifically on security vulnerabilities, input validation, authentication issues, and potential exploits."
        }
        "performance" => {
            "Focus on performance issues, inefficient algorithms, memory usage, and optimization opportunities."
        }
        "style" => "Focus on code style, naming conventions, code organization, and readability.",
        _ => {
            "Provide a comprehensive review covering correctness, security, performance, and code style."
        }
    };

    let prompt = if let Some(code) = context {
        format!(
            "Review the following code. {}\n\nProvide specific, actionable feedback with line references where applicable.\n\n```\n{}\n```",
            focus_instruction, code
        )
    } else {
        return Err("No code context available. Please select some code first.".to_string());
    };

    let response = call_Cortex_api(extension, &prompt, None)?;

    let text = format!(
        "## Code Review ({})\n\n{}\n\n---\n*Review by Cortex AI*",
        focus, response
    );

    Ok(SlashCommandOutput {
        sections: vec![SlashCommandOutputSection {
            range: (0..text.len() as u32).into(),
            label: format!("Review: {}", focus),
        }],
        text,
    })
}

/// Run the /refactor command.
fn run_refactor_command(
    extension: &CortexExtension,
    args: &[String],
    worktree: Option<&Worktree>,
) -> Result<SlashCommandOutput, String> {
    if args.is_empty() {
        return Err(
            "Please specify a refactoring type (e.g., simplify, extract-function)".to_string(),
        );
    }

    let refactor_type = &args[0];
    let context = build_context(worktree);

    let refactor_instruction = match refactor_type.as_str() {
        "simplify" => {
            "Simplify this code while maintaining functionality. Remove unnecessary complexity."
        }
        "extract-function" => {
            "Identify parts of this code that should be extracted into separate functions."
        }
        "extract-variable" => {
            "Identify expressions that should be extracted into named variables for clarity."
        }
        "inline" => "Identify opportunities to inline unnecessary abstractions.",
        "rename" => "Suggest better names for variables, functions, and types in this code.",
        "optimize" => "Optimize this code for better performance without sacrificing readability.",
        "clean" => {
            "Clean up this code by removing dead code, fixing formatting, and improving organization."
        }
        "modernize" => "Modernize this code using current language idioms and best practices.",
        _ => return Err(format!("Unknown refactoring type: {}", refactor_type)),
    };

    let prompt = if let Some(code) = context {
        format!(
            "{}\n\nProvide the refactored code with explanations for each change.\n\n```\n{}\n```",
            refactor_instruction, code
        )
    } else {
        return Err("No code context available. Please select some code first.".to_string());
    };

    let response = call_Cortex_api(extension, &prompt, None)?;

    let text = format!(
        "## Refactoring: {}\n\n{}\n\n---\n*Generated by Cortex AI*",
        refactor_type, response
    );

    Ok(SlashCommandOutput {
        sections: vec![SlashCommandOutputSection {
            range: (0..text.len() as u32).into(),
            label: format!("Refactor: {}", refactor_type),
        }],
        text,
    })
}

/// Run the /test command.
fn run_test_command(
    extension: &CortexExtension,
    args: &[String],
    worktree: Option<&Worktree>,
) -> Result<SlashCommandOutput, String> {
    let test_type = args.first().map(|s| s.as_str()).unwrap_or("unit");
    let context = build_context(worktree);

    let test_instruction = match test_type {
        "unit" => "Generate comprehensive unit tests with good coverage of edge cases.",
        "integration" => {
            "Generate integration tests that verify the code works correctly with its dependencies."
        }
        "edge-cases" => "Focus on edge cases, boundary conditions, and error scenarios.",
        _ => "Generate comprehensive unit tests.",
    };

    let language = get_language_from_worktree(worktree);
    let framework_hint = get_test_framework_hint(&language);

    let prompt = if let Some(code) = context {
        format!(
            "{}\n\n{}\n\nGenerate tests for the following code:\n\n```{}\n{}\n```",
            test_instruction,
            framework_hint,
            language.as_deref().unwrap_or(""),
            code
        )
    } else {
        return Err("No code context available. Please select some code first.".to_string());
    };

    let response = call_Cortex_api(extension, &prompt, None)?;

    let text = format!(
        "## Generated Tests ({})\n\n{}\n\n---\n*Generated by Cortex AI*",
        test_type, response
    );

    Ok(SlashCommandOutput {
        sections: vec![SlashCommandOutputSection {
            range: (0..text.len() as u32).into(),
            label: format!("Tests: {}", test_type),
        }],
        text,
    })
}

/// Run the /doc command.
fn run_doc_command(
    extension: &CortexExtension,
    args: &[String],
    worktree: Option<&Worktree>,
) -> Result<SlashCommandOutput, String> {
    let doc_type = args.first().map(|s| s.as_str()).unwrap_or("inline");
    let context = build_context(worktree);

    let doc_instruction = match doc_type {
        "inline" => "Add comprehensive inline documentation (docstrings, comments) to this code.",
        "readme" => "Generate a README section documenting this code's purpose, usage, and API.",
        "api" => "Generate API documentation for the public interface of this code.",
        _ => "Add comprehensive documentation to this code.",
    };

    let language = get_language_from_worktree(worktree);
    let doc_style_hint = get_doc_style_hint(&language);

    let prompt = if let Some(code) = context {
        format!(
            "{}\n\n{}\n\n```{}\n{}\n```",
            doc_instruction,
            doc_style_hint,
            language.as_deref().unwrap_or(""),
            code
        )
    } else {
        return Err("No code context available. Please select some code first.".to_string());
    };

    let response = call_Cortex_api(extension, &prompt, None)?;

    let text = format!(
        "## Documentation ({})\n\n{}\n\n---\n*Generated by Cortex AI*",
        doc_type, response
    );

    Ok(SlashCommandOutput {
        sections: vec![SlashCommandOutputSection {
            range: (0..text.len() as u32).into(),
            label: format!("Documentation: {}", doc_type),
        }],
        text,
    })
}

// Helper functions

/// Parse model specification and message from args.
fn parse_model_and_message(args: &[String]) -> (Option<&str>, String) {
    if let Some(first) = args.first() {
        if first.starts_with('@') {
            let model = first.strip_prefix('@').unwrap();
            let message = args[1..].join(" ");
            return (Some(model), message);
        }
    }
    (None, args.join(" "))
}

/// Build context from worktree if available.
fn build_context(worktree: Option<&Worktree>) -> Option<String> {
    // In a real implementation, this would get the selected code
    // or current file content from the worktree
    worktree.map(|wt| format!("Working in project at: {}", wt.root_path()))
}

/// Get project information from worktree.
fn get_project_info(worktree: Option<&Worktree>) -> String {
    worktree
        .map(|wt| format!("Project root: {}", wt.root_path()))
        .unwrap_or_default()
}

/// Detect language from worktree.
fn get_language_from_worktree(worktree: Option<&Worktree>) -> Option<String> {
    // In a real implementation, this would detect the language
    // from the current file or selection
    worktree.map(|_| "rust".to_string())
}

/// Get test framework hint for a language.
fn get_test_framework_hint(language: &Option<String>) -> String {
    match language.as_deref() {
        Some("rust") => "Use Rust's built-in test framework with #[test] attributes.".to_string(),
        Some("typescript") | Some("javascript") => "Use Jest or Vitest for testing.".to_string(),
        Some("python") => "Use pytest for testing.".to_string(),
        Some("go") => "Use Go's built-in testing package.".to_string(),
        _ => String::new(),
    }
}

/// Get documentation style hint for a language.
fn get_doc_style_hint(language: &Option<String>) -> String {
    match language.as_deref() {
        Some("rust") => "Use Rust doc comments (///) with examples.".to_string(),
        Some("typescript") | Some("javascript") => "Use JSDoc style comments.".to_string(),
        Some("python") => "Use docstrings following Google or NumPy style.".to_string(),
        Some("go") => "Use Go's standard documentation comments.".to_string(),
        _ => String::new(),
    }
}

/// Call the Cortex API with a prompt.
fn call_Cortex_api(
    extension: &CortexExtension,
    prompt: &str,
    model: Option<&str>,
) -> Result<String, String> {
    // Build the request using Zed's HTTP client
    let request_body = serde_json::json!({
        "model": model.unwrap_or(&extension.config.default_model),
        "messages": [
            {
                "role": "user",
                "content": prompt
            }
        ],
        "stream": false
    });

    let body_bytes = serde_json::to_vec(&request_body)
        .map_err(|e| format!("Failed to serialize request: {}", e))?;

    let request = zed::http_client::HttpRequest {
        method: zed::http_client::HttpMethod::Post,
        url: format!("{}/api/chat", extension.config.api_endpoint),
        headers: vec![("Content-Type".to_string(), "application/json".to_string())],
        body: Some(body_bytes),
        redirect_policy: zed::http_client::RedirectPolicy::FollowAll,
    };

    // fetch() returns an error for non-2xx responses
    let response =
        zed::http_client::fetch(&request).map_err(|e| format!("API request failed: {}", e))?;

    // Parse the response body
    let response_json: serde_json::Value = serde_json::from_slice(&response.body)
        .map_err(|e| format!("Failed to parse response: {}", e))?;

    // Check if there's an error in the response
    if let Some(error) = response_json.get("error") {
        return Err(format!("API error: {}", error));
    }

    // Extract the content from the response
    // Support both OpenAI-style and Anthropic-style response formats
    if let Some(content) = response_json["choices"][0]["message"]["content"].as_str() {
        return Ok(content.to_string());
    }

    if let Some(content) = response_json["content"][0]["text"].as_str() {
        return Ok(content.to_string());
    }

    // Try direct response format
    if let Some(response) = response_json["response"].as_str() {
        return Ok(response.to_string());
    }

    Err("Invalid response format: could not extract content".to_string())
}
