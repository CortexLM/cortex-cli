//! Starlark-based rules parser for ExecPolicy.
//!
//! This module provides parsing of policy rules written in Starlark syntax.
//! Rules are defined using the `prefix_rule()` function which specifies
//! command patterns and their associated decisions.

use std::cell::RefCell;
use std::cell::RefMut;
use std::path::Path;
use std::sync::Arc;

use starlark::any::ProvidesStaticType;
use starlark::environment::GlobalsBuilder;
use starlark::environment::Module;
use starlark::eval::Evaluator;
use starlark::starlark_module;
use starlark::syntax::AstModule;
use starlark::syntax::Dialect;
use starlark::values::Value;
use starlark::values::list::ListRef;
use starlark::values::list::UnpackList;
use starlark::values::none::NoneType;
use thiserror::Error;

// ============================================================================
// Error Types
// ============================================================================

/// Errors that can occur during rule parsing.
#[derive(Debug, Error)]
pub enum ParseError {
    /// IO error reading file
    #[error("failed to read file: {0}")]
    IoError(#[from] std::io::Error),

    /// Starlark parsing/evaluation error
    #[error("starlark error: {0}")]
    StarlarkError(String),

    /// Invalid pattern specification
    #[error("invalid pattern: {0}")]
    InvalidPattern(String),

    /// Invalid example specification
    #[error("invalid example: {0}")]
    InvalidExample(String),

    /// Invalid decision value
    #[error("invalid decision: {0}")]
    InvalidDecision(String),

    /// Invalid rule definition
    #[error("invalid rule: {0}")]
    InvalidRule(String),

    /// Example validation failed - example should match but doesn't
    #[error("example did not match rule: {examples:?}")]
    ExampleDidNotMatch { examples: Vec<String> },

    /// Example validation failed - example should not match but does
    #[error("example unexpectedly matched rule '{rule}': {example}")]
    ExampleDidMatch { rule: String, example: String },
}

impl From<starlark::Error> for ParseError {
    fn from(err: starlark::Error) -> Self {
        ParseError::StarlarkError(err.to_string())
    }
}

// ============================================================================
// Core Types
// ============================================================================

/// Decision for a matched rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Decision {
    /// Command is allowed without confirmation
    Allow,
    /// Command requires user confirmation
    Prompt,
    /// Command is denied/forbidden
    Deny,
}

impl Decision {
    /// Parse a decision from string.
    pub fn parse(raw: &str) -> Result<Self, ParseError> {
        match raw.to_lowercase().as_str() {
            "allow" => Ok(Self::Allow),
            "prompt" => Ok(Self::Prompt),
            "deny" | "forbidden" => Ok(Self::Deny),
            other => Err(ParseError::InvalidDecision(other.to_string())),
        }
    }
}

impl std::fmt::Display for Decision {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Decision::Allow => write!(f, "allow"),
            Decision::Prompt => write!(f, "prompt"),
            Decision::Deny => write!(f, "deny"),
        }
    }
}

/// A single token in a pattern - either a literal string or a set of alternatives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PatternToken {
    /// A single literal string to match
    Literal(String),
    /// A set of alternative strings (any one can match)
    Alternatives(Vec<String>),
}

impl PatternToken {
    /// Check if this token matches the given command token.
    pub fn matches(&self, token: &str) -> bool {
        match self {
            PatternToken::Literal(expected) => expected == token,
            PatternToken::Alternatives(alts) => alts.iter().any(|alt| alt == token),
        }
    }

    /// Get all possible alternatives for this token.
    pub fn alternatives(&self) -> &[String] {
        match self {
            PatternToken::Literal(s) => std::slice::from_ref(s),
            PatternToken::Alternatives(alts) => alts,
        }
    }
}

/// A prefix rule that matches commands by their prefix tokens.
#[derive(Debug, Clone)]
pub struct PrefixRule {
    /// The pattern tokens to match (first token is the program name)
    pub pattern: Vec<PatternToken>,
    /// The decision to apply when matched
    pub decision: Decision,
    /// Human-readable justification for the rule
    pub justification: String,
    /// Examples that should match this rule (for validation)
    pub match_patterns: Vec<Vec<String>>,
    /// Examples that should NOT match this rule (for validation)
    pub not_match_patterns: Vec<Vec<String>>,
}

impl PrefixRule {
    /// Get the program name (first token) for this rule.
    pub fn program(&self) -> Option<&str> {
        self.pattern.first().and_then(|token| match token {
            PatternToken::Literal(s) => Some(s.as_str()),
            PatternToken::Alternatives(alts) => alts.first().map(|s| s.as_str()),
        })
    }

    /// Check if this rule matches the given command tokens.
    pub fn matches(&self, cmd: &[String]) -> Option<PrefixRuleMatch> {
        if cmd.len() < self.pattern.len() {
            return None;
        }

        // Check each pattern token
        for (i, pattern_token) in self.pattern.iter().enumerate() {
            if !pattern_token.matches(&cmd[i]) {
                return None;
            }
        }

        Some(PrefixRuleMatch {
            matched_prefix: cmd[..self.pattern.len()].to_vec(),
            decision: self.decision,
            justification: if self.justification.is_empty() {
                None
            } else {
                Some(self.justification.clone())
            },
        })
    }
}

/// Result of a successful rule match.
#[derive(Debug, Clone)]
pub struct PrefixRuleMatch {
    /// The actual command tokens that matched
    pub matched_prefix: Vec<String>,
    /// The decision from the rule
    pub decision: Decision,
    /// Optional justification
    pub justification: Option<String>,
}

// ============================================================================
// Rules Parser
// ============================================================================

/// Parser for Starlark-based policy rules.
pub struct RulesParser {
    builder: RefCell<RulesBuilder>,
}

impl Default for RulesParser {
    fn default() -> Self {
        Self::new()
    }
}

impl RulesParser {
    /// Create a new rules parser.
    pub fn new() -> Self {
        Self {
            builder: RefCell::new(RulesBuilder::new()),
        }
    }

    /// Parse rules from a file path.
    pub fn parse_rules_file(path: &Path) -> Result<Vec<PrefixRule>, ParseError> {
        let content = std::fs::read_to_string(path)?;
        let identifier = path.to_string_lossy().to_string();
        Self::parse_rules_string_with_id(&content, &identifier)
    }

    /// Parse rules from a string.
    pub fn parse_rules_string(content: &str) -> Result<Vec<PrefixRule>, ParseError> {
        Self::parse_rules_string_with_id(content, "<inline>")
    }

    /// Parse rules from a string with a custom identifier.
    pub fn parse_rules_string_with_id(
        content: &str,
        identifier: &str,
    ) -> Result<Vec<PrefixRule>, ParseError> {
        let mut parser = Self::new();
        parser.parse(identifier, content)?;
        Ok(parser.build())
    }

    /// Parse a policy file, tagging errors with the identifier.
    pub fn parse(
        &mut self,
        policy_identifier: &str,
        policy_file_contents: &str,
    ) -> Result<(), ParseError> {
        let mut dialect = Dialect::Extended.clone();
        dialect.enable_f_strings = true;

        let ast = AstModule::parse(
            policy_identifier,
            policy_file_contents.to_string(),
            &dialect,
        )?;

        let globals = GlobalsBuilder::standard().with(policy_builtins).build();
        let module = Module::new();

        {
            let mut eval = Evaluator::new(&module);
            eval.extra = Some(&self.builder);
            eval.eval_module(ast, &globals)?;
        }

        Ok(())
    }

    /// Build and return all parsed rules.
    pub fn build(self) -> Vec<PrefixRule> {
        self.builder.into_inner().build()
    }
}

// ============================================================================
// Rules Builder (internal)
// ============================================================================

#[derive(Debug, ProvidesStaticType)]
struct RulesBuilder {
    rules: Vec<Arc<PrefixRule>>,
}

impl RulesBuilder {
    fn new() -> Self {
        Self { rules: Vec::new() }
    }

    fn add_rule(&mut self, rule: PrefixRule) {
        self.rules.push(Arc::new(rule));
    }

    fn build(self) -> Vec<PrefixRule> {
        self.rules.into_iter().map(|arc| (*arc).clone()).collect()
    }
}

// ============================================================================
// Starlark Helper Functions
// ============================================================================

fn parse_pattern<'v>(pattern: UnpackList<Value<'v>>) -> Result<Vec<PatternToken>, ParseError> {
    let tokens: Vec<PatternToken> = pattern
        .items
        .into_iter()
        .map(parse_pattern_token)
        .collect::<Result<_, _>>()?;

    if tokens.is_empty() {
        Err(ParseError::InvalidPattern(
            "pattern cannot be empty".to_string(),
        ))
    } else {
        Ok(tokens)
    }
}

fn parse_pattern_token<'v>(value: Value<'v>) -> Result<PatternToken, ParseError> {
    if let Some(s) = value.unpack_str() {
        Ok(PatternToken::Literal(s.to_string()))
    } else if let Some(list) = ListRef::from_value(value) {
        let tokens: Vec<String> = list
            .content()
            .iter()
            .map(|v| {
                v.unpack_str()
                    .ok_or_else(|| {
                        ParseError::InvalidPattern(format!(
                            "pattern alternative must be a string (got {})",
                            v.get_type()
                        ))
                    })
                    .map(str::to_string)
            })
            .collect::<Result<_, _>>()?;

        match tokens.as_slice() {
            [] => Err(ParseError::InvalidPattern(
                "pattern alternatives cannot be empty".to_string(),
            )),
            [single] => Ok(PatternToken::Literal(single.clone())),
            _ => Ok(PatternToken::Alternatives(tokens)),
        }
    } else {
        Err(ParseError::InvalidPattern(format!(
            "pattern element must be a string or list of strings (got {})",
            value.get_type()
        )))
    }
}

fn parse_examples<'v>(examples: UnpackList<Value<'v>>) -> Result<Vec<Vec<String>>, ParseError> {
    examples.items.into_iter().map(parse_example).collect()
}

fn parse_example<'v>(value: Value<'v>) -> Result<Vec<String>, ParseError> {
    if let Some(raw) = value.unpack_str() {
        parse_string_example(raw)
    } else if let Some(list) = ListRef::from_value(value) {
        parse_list_example(list)
    } else {
        Err(ParseError::InvalidExample(format!(
            "example must be a string or list of strings (got {})",
            value.get_type()
        )))
    }
}

fn parse_string_example(raw: &str) -> Result<Vec<String>, ParseError> {
    let tokens = shlex::split(raw).ok_or_else(|| {
        ParseError::InvalidExample("example string has invalid shell syntax".to_string())
    })?;

    if tokens.is_empty() {
        Err(ParseError::InvalidExample(
            "example cannot be an empty string".to_string(),
        ))
    } else {
        Ok(tokens)
    }
}

fn parse_list_example(list: &ListRef) -> Result<Vec<String>, ParseError> {
    let tokens: Vec<String> = list
        .content()
        .iter()
        .map(|v| {
            v.unpack_str()
                .ok_or_else(|| {
                    ParseError::InvalidExample(format!(
                        "example tokens must be strings (got {})",
                        v.get_type()
                    ))
                })
                .map(str::to_string)
        })
        .collect::<Result<_, _>>()?;

    if tokens.is_empty() {
        Err(ParseError::InvalidExample(
            "example cannot be an empty list".to_string(),
        ))
    } else {
        Ok(tokens)
    }
}

fn rules_builder<'v, 'a>(eval: &Evaluator<'v, 'a, '_>) -> RefMut<'a, RulesBuilder> {
    eval.extra
        .as_ref()
        .expect("rules_builder requires Evaluator.extra to be populated")
        .downcast_ref::<RefCell<RulesBuilder>>()
        .expect("Evaluator.extra must contain a RulesBuilder")
        .borrow_mut()
}

/// Validate that all match examples actually match at least one rule variant.
fn validate_match_examples(
    pattern: &[PatternToken],
    matches: &[Vec<String>],
) -> Result<(), ParseError> {
    let mut unmatched = Vec::new();

    for example in matches {
        // Check if example matches the pattern
        if example.len() < pattern.len() {
            unmatched.push(example.join(" "));
            continue;
        }

        let mut matched = true;
        for (i, token) in pattern.iter().enumerate() {
            if !token.matches(&example[i]) {
                matched = false;
                break;
            }
        }

        if !matched {
            unmatched.push(example.join(" "));
        }
    }

    if unmatched.is_empty() {
        Ok(())
    } else {
        Err(ParseError::ExampleDidNotMatch {
            examples: unmatched,
        })
    }
}

/// Validate that no not_match examples match the pattern.
fn validate_not_match_examples(
    pattern: &[PatternToken],
    not_matches: &[Vec<String>],
) -> Result<(), ParseError> {
    for example in not_matches {
        if example.len() >= pattern.len() {
            let mut matched = true;
            for (i, token) in pattern.iter().enumerate() {
                if !token.matches(&example[i]) {
                    matched = false;
                    break;
                }
            }

            if matched {
                return Err(ParseError::ExampleDidMatch {
                    rule: pattern
                        .iter()
                        .map(|t| match t {
                            PatternToken::Literal(s) => s.clone(),
                            PatternToken::Alternatives(alts) => format!("[{}]", alts.join("|")),
                        })
                        .collect::<Vec<_>>()
                        .join(" "),
                    example: example.join(" "),
                });
            }
        }
    }

    Ok(())
}

// ============================================================================
// Starlark Built-in Functions
// ============================================================================

#[starlark_module]
fn policy_builtins(builder: &mut GlobalsBuilder) {
    /// Define a prefix rule for command matching.
    ///
    /// Args:
    ///     pattern: List of tokens to match. Each element can be a string or a list of alternatives.
    ///     decision: "allow", "prompt", or "deny" (default: "allow")
    ///     justification: Human-readable reason for this rule
    ///     match: Examples that should match this rule (for validation)
    ///     not_match: Examples that should NOT match this rule (for validation)
    fn prefix_rule<'v>(
        pattern: UnpackList<Value<'v>>,
        decision: Option<&'v str>,
        justification: Option<&'v str>,
        r#match: Option<UnpackList<Value<'v>>>,
        not_match: Option<UnpackList<Value<'v>>>,
        eval: &mut Evaluator<'v, '_, '_>,
    ) -> anyhow::Result<NoneType> {
        let decision = match decision {
            Some(raw) => Decision::parse(raw)?,
            None => Decision::Allow,
        };

        let justification = match justification {
            Some(raw) if raw.trim().is_empty() => {
                return Err(
                    ParseError::InvalidRule("justification cannot be empty".to_string()).into(),
                );
            }
            Some(raw) => raw.to_string(),
            None => String::new(),
        };

        let pattern_tokens = parse_pattern(pattern)?;

        let matches: Vec<Vec<String>> =
            r#match.map(parse_examples).transpose()?.unwrap_or_default();
        let not_matches: Vec<Vec<String>> = not_match
            .map(parse_examples)
            .transpose()?
            .unwrap_or_default();

        // Validate examples
        validate_match_examples(&pattern_tokens, &matches)?;
        validate_not_match_examples(&pattern_tokens, &not_matches)?;

        let rule = PrefixRule {
            pattern: pattern_tokens,
            decision,
            justification,
            match_patterns: matches,
            not_match_patterns: not_matches,
        };

        let mut builder = rules_builder(eval);
        builder.add_rule(rule);

        Ok(NoneType)
    }
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_simple_rule() {
        let content = r#"
prefix_rule(
    pattern=["git", "status"],
    decision="allow",
    justification="Git status is safe"
)
"#;
        let rules = RulesParser::parse_rules_string(content).unwrap();
        assert_eq!(rules.len(), 1);
        assert_eq!(rules[0].decision, Decision::Allow);
        assert_eq!(rules[0].pattern.len(), 2);
    }

    #[test]
    fn test_parse_rule_with_alternatives() {
        let content = r#"
prefix_rule(
    pattern=["git", ["push", "pull"]],
    decision="prompt",
    justification="Network operations need confirmation"
)
"#;
        let rules = RulesParser::parse_rules_string(content).unwrap();
        assert_eq!(rules.len(), 1);
        assert_eq!(rules[0].decision, Decision::Prompt);

        // Check alternatives
        match &rules[0].pattern[1] {
            PatternToken::Alternatives(alts) => {
                assert!(alts.contains(&"push".to_string()));
                assert!(alts.contains(&"pull".to_string()));
            }
            _ => panic!("Expected alternatives"),
        }
    }

    #[test]
    fn test_parse_rule_with_examples() {
        let content = r#"
prefix_rule(
    pattern=["rm", "-rf"],
    decision="deny",
    justification="Recursive force delete is dangerous",
    match=[["rm", "-rf", "/tmp"], "rm -rf ./dir"],
    not_match=[["rm", "file.txt"]]
)
"#;
        let rules = RulesParser::parse_rules_string(content).unwrap();
        assert_eq!(rules.len(), 1);
        assert_eq!(rules[0].decision, Decision::Deny);
        assert_eq!(rules[0].match_patterns.len(), 2);
        assert_eq!(rules[0].not_match_patterns.len(), 1);
    }

    #[test]
    fn test_rule_matching() {
        let rule = PrefixRule {
            pattern: vec![
                PatternToken::Literal("git".to_string()),
                PatternToken::Alternatives(vec!["push".to_string(), "pull".to_string()]),
            ],
            decision: Decision::Prompt,
            justification: "Network operation".to_string(),
            match_patterns: vec![],
            not_match_patterns: vec![],
        };

        // Should match
        let cmd1 = vec!["git".to_string(), "push".to_string(), "origin".to_string()];
        assert!(rule.matches(&cmd1).is_some());

        let cmd2 = vec!["git".to_string(), "pull".to_string()];
        assert!(rule.matches(&cmd2).is_some());

        // Should not match
        let cmd3 = vec!["git".to_string(), "status".to_string()];
        assert!(rule.matches(&cmd3).is_none());

        let cmd4 = vec!["git".to_string()];
        assert!(rule.matches(&cmd4).is_none());
    }

    #[test]
    fn test_decision_parse() {
        assert_eq!(Decision::parse("allow").unwrap(), Decision::Allow);
        assert_eq!(Decision::parse("prompt").unwrap(), Decision::Prompt);
        assert_eq!(Decision::parse("deny").unwrap(), Decision::Deny);
        assert_eq!(Decision::parse("forbidden").unwrap(), Decision::Deny);
        assert!(Decision::parse("invalid").is_err());
    }

    #[test]
    fn test_pattern_token_matching() {
        let literal = PatternToken::Literal("git".to_string());
        assert!(literal.matches("git"));
        assert!(!literal.matches("hg"));

        let alts = PatternToken::Alternatives(vec!["push".to_string(), "pull".to_string()]);
        assert!(alts.matches("push"));
        assert!(alts.matches("pull"));
        assert!(!alts.matches("status"));
    }

    #[test]
    fn test_invalid_pattern() {
        let content = r#"
prefix_rule(
    pattern=[],
    decision="allow"
)
"#;
        let result = RulesParser::parse_rules_string(content);
        assert!(result.is_err());
    }

    #[test]
    fn test_invalid_decision() {
        let content = r#"
prefix_rule(
    pattern=["git"],
    decision="invalid"
)
"#;
        let result = RulesParser::parse_rules_string(content);
        assert!(result.is_err());
    }
}
