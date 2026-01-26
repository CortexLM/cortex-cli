//! Policy manager that combines Starlark rules with heuristic analysis.
//!
//! This module provides a unified interface for evaluating commands against
//! both explicit Starlark rules and built-in heuristic safety checks.

use std::path::PathBuf;
use std::sync::Arc;

use crate::rules_loader::{LoadError, LoadedRules, RulesIndex, RulesLoader, RulesLoaderConfig};
use crate::rules_parser::{Decision as RulesDecision, PrefixRule, PrefixRuleMatch};
use crate::{DangerDetection, Decision, ExecPolicy, ExecutionContext, ParsedCommand, PolicyConfig};

// ============================================================================
// Policy Manager
// ============================================================================

/// Unified policy manager combining Starlark rules with heuristic analysis.
pub struct PolicyManager {
    /// Loaded Starlark rules
    rules_index: RulesIndex,

    /// Built-in heuristic policy engine
    heuristic_policy: ExecPolicy,

    /// Configuration
    config: PolicyManagerConfig,
}

/// Configuration for the policy manager.
#[derive(Debug, Clone)]
pub struct PolicyManagerConfig {
    /// Whether to use heuristics as fallback when no rules match
    pub heuristics_fallback: bool,

    /// Whether rules take priority over heuristics
    pub rules_priority: bool,

    /// Whether to log rule matches
    pub log_matches: bool,

    /// Custom rules file paths (in addition to default search paths)
    pub extra_rules_paths: Vec<PathBuf>,
}

impl Default for PolicyManagerConfig {
    fn default() -> Self {
        Self {
            heuristics_fallback: true,
            rules_priority: true,
            log_matches: false,
            extra_rules_paths: Vec::new(),
        }
    }
}

impl PolicyManagerConfig {
    /// Enable or disable heuristics fallback.
    pub fn with_heuristics_fallback(mut self, enabled: bool) -> Self {
        self.heuristics_fallback = enabled;
        self
    }

    /// Set whether rules take priority over heuristics.
    pub fn with_rules_priority(mut self, priority: bool) -> Self {
        self.rules_priority = priority;
        self
    }

    /// Add extra rules paths.
    pub fn with_extra_rules_paths(mut self, paths: Vec<PathBuf>) -> Self {
        self.extra_rules_paths = paths;
        self
    }
}

impl Default for PolicyManager {
    fn default() -> Self {
        Self::new()
    }
}

impl PolicyManager {
    /// Create a new policy manager with default configuration.
    pub fn new() -> Self {
        Self {
            rules_index: RulesIndex::new(),
            heuristic_policy: ExecPolicy::new(),
            config: PolicyManagerConfig::default(),
        }
    }

    /// Create a policy manager with custom configuration.
    pub fn with_config(config: PolicyManagerConfig) -> Self {
        Self {
            rules_index: RulesIndex::new(),
            heuristic_policy: ExecPolicy::new(),
            config,
        }
    }

    /// Create a policy manager with execution context.
    pub fn with_context(context: ExecutionContext) -> Self {
        Self {
            rules_index: RulesIndex::new(),
            heuristic_policy: ExecPolicy::with_context(context),
            config: PolicyManagerConfig::default(),
        }
    }

    /// Create a fully configured policy manager.
    pub fn with_all(
        config: PolicyManagerConfig,
        policy_config: PolicyConfig,
        context: ExecutionContext,
    ) -> Self {
        Self {
            rules_index: RulesIndex::new(),
            heuristic_policy: ExecPolicy::with_config_and_context(policy_config, context),
            config,
        }
    }

    /// Load rules from the default search paths.
    pub fn load_rules(&mut self) -> Result<LoadedRules, LoadError> {
        let mut loader_config = RulesLoaderConfig::default();

        // Add extra paths
        for path in &self.config.extra_rules_paths {
            loader_config.search_paths.push(path.clone());
        }

        let loader = RulesLoader::with_config(loader_config);
        let loaded = loader.load_all_rules()?;

        self.rules_index = RulesIndex::from_rules(loaded.rules.clone());

        Ok(loaded)
    }

    /// Load rules from specific file paths.
    pub fn load_rules_from_paths(&mut self, paths: &[PathBuf]) -> Result<LoadedRules, LoadError> {
        let loader = RulesLoader::new();
        let loaded = loader.load_rules_files(paths)?;

        self.rules_index = RulesIndex::from_rules(loaded.rules.clone());

        Ok(loaded)
    }

    /// Add rules programmatically.
    pub fn add_rule(&mut self, rule: PrefixRule) {
        self.rules_index.add_rule(rule);
    }

    /// Add multiple rules programmatically.
    pub fn add_rules(&mut self, rules: Vec<PrefixRule>) {
        for rule in rules {
            self.rules_index.add_rule(rule);
        }
    }

    /// Set the execution context.
    pub fn set_context(&mut self, context: ExecutionContext) {
        self.heuristic_policy.set_context(context);
    }

    /// Set the policy configuration.
    pub fn set_policy_config(&mut self, config: PolicyConfig) {
        self.heuristic_policy.set_config(config);
    }

    /// Get the current execution context.
    pub fn context(&self) -> &ExecutionContext {
        self.heuristic_policy.context()
    }

    /// Get the number of loaded rules.
    pub fn rule_count(&self) -> usize {
        self.rules_index.len()
    }

    /// Evaluate a command and return the decision.
    pub fn evaluate(&self, command: &[String]) -> Evaluation {
        if command.is_empty() {
            return Evaluation {
                decision: Decision::Deny,
                matched_rules: Vec::new(),
                heuristic_result: None,
                reason: "empty command".to_string(),
            };
        }

        // Parse the command
        let parsed = match ParsedCommand::from_args(command) {
            Ok(p) => p,
            Err(e) => {
                return Evaluation {
                    decision: Decision::Deny,
                    matched_rules: Vec::new(),
                    heuristic_result: None,
                    reason: format!("invalid command: {e}"),
                };
            }
        };

        self.evaluate_parsed(&parsed)
    }

    /// Evaluate a parsed command and return the decision.
    pub fn evaluate_parsed(&self, parsed: &ParsedCommand) -> Evaluation {
        // Get rule matches
        let rule_matches = self.get_rule_matches(parsed);

        // Get heuristic result
        let (heuristic_decision, heuristic_danger) = self.heuristic_policy.evaluate_with_details(
            &[std::iter::once(parsed.program.clone())
                .chain(parsed.args.iter().cloned())
                .collect::<Vec<_>>()]
            .concat()
            .as_slice()
            .to_vec()
            .as_slice(),
        );

        // Determine final decision
        let decision =
            self.compute_final_decision(&rule_matches, heuristic_decision, &heuristic_danger);

        // Build reason string
        let reason = self.build_reason(&rule_matches, &heuristic_danger);

        Evaluation {
            decision,
            matched_rules: rule_matches,
            heuristic_result: Some(HeuristicResult {
                decision: heuristic_decision,
                danger: heuristic_danger,
            }),
            reason,
        }
    }

    /// Get all rule matches for a command.
    fn get_rule_matches(&self, parsed: &ParsedCommand) -> Vec<RuleMatchResult> {
        let mut matches = Vec::new();

        // Build command tokens
        let cmd_tokens: Vec<String> = std::iter::once(parsed.program.clone())
            .chain(parsed.args.iter().cloned())
            .collect();

        // Check rules for this program
        let rules = self.rules_index.rules_for_program(&parsed.program_basename);

        for rule in rules {
            if let Some(rule_match) = rule.matches(&cmd_tokens) {
                matches.push(RuleMatchResult {
                    rule: rule.clone(),
                    match_info: rule_match,
                });
            }
        }

        matches
    }

    /// Compute the final decision based on rules and heuristics.
    fn compute_final_decision(
        &self,
        rule_matches: &[RuleMatchResult],
        heuristic_decision: Decision,
        heuristic_danger: &DangerDetection,
    ) -> Decision {
        // Get the strictest rule decision (if any rules matched)
        let rule_decision = rule_matches
            .iter()
            .map(|m| m.match_info.decision)
            .max()
            .map(|d| self.convert_rules_decision(d));

        match (rule_decision, self.config.rules_priority) {
            // Rules matched and have priority
            (Some(decision), true) => decision,

            // Rules matched but heuristics have priority - use strictest
            (Some(rule_dec), false) => {
                if heuristic_danger.is_dangerous {
                    // Heuristics found danger - use strictest between rule and Deny
                    std::cmp::max(rule_dec, Decision::Deny)
                } else {
                    rule_dec
                }
            }

            // No rules matched - use heuristics if enabled
            (None, _) if self.config.heuristics_fallback => heuristic_decision,

            // No rules and no fallback - default to Allow
            (None, _) => Decision::Allow,
        }
    }

    /// Convert rules decision to policy decision.
    fn convert_rules_decision(&self, decision: RulesDecision) -> Decision {
        match decision {
            RulesDecision::Allow => Decision::Allow,
            RulesDecision::Prompt => Decision::Ask,
            RulesDecision::Deny => Decision::Deny,
        }
    }

    /// Build a human-readable reason string.
    fn build_reason(&self, rule_matches: &[RuleMatchResult], danger: &DangerDetection) -> String {
        let mut reasons = Vec::new();

        // Add rule match reasons
        for m in rule_matches {
            let prefix = m.match_info.matched_prefix.join(" ");
            let decision = m.match_info.decision;
            let mut reason = format!("rule matched: '{}' -> {}", prefix, decision);
            if let Some(ref justification) = m.match_info.justification {
                reason.push_str(&format!(" ({})", justification));
            }
            reasons.push(reason);
        }

        // Add heuristic danger reason
        if danger.is_dangerous {
            reasons.push(format!("heuristic: {}", danger.reason));
        }

        if reasons.is_empty() {
            "no rules matched, heuristics allowed".to_string()
        } else {
            reasons.join("; ")
        }
    }
}

// ============================================================================
// Evaluation Result
// ============================================================================

/// Result of evaluating a command.
#[derive(Debug)]
pub struct Evaluation {
    /// Final decision
    pub decision: Decision,

    /// Rules that matched (if any)
    pub matched_rules: Vec<RuleMatchResult>,

    /// Heuristic analysis result (if performed)
    pub heuristic_result: Option<HeuristicResult>,

    /// Human-readable reason for the decision
    pub reason: String,
}

impl Evaluation {
    /// Check if any explicit rules matched.
    pub fn has_rule_matches(&self) -> bool {
        !self.matched_rules.is_empty()
    }

    /// Get the number of matched rules.
    pub fn rule_match_count(&self) -> usize {
        self.matched_rules.len()
    }

    /// Check if heuristics detected danger.
    pub fn heuristics_detected_danger(&self) -> bool {
        self.heuristic_result
            .as_ref()
            .map(|r| r.danger.is_dangerous)
            .unwrap_or(false)
    }
}

/// Result of a rule match.
#[derive(Debug, Clone)]
pub struct RuleMatchResult {
    /// The rule that matched
    pub rule: Arc<PrefixRule>,

    /// Match details
    pub match_info: PrefixRuleMatch,
}

/// Result of heuristic analysis.
#[derive(Debug)]
pub struct HeuristicResult {
    /// Decision from heuristics
    pub decision: Decision,

    /// Danger detection details
    pub danger: DangerDetection,
}

// ============================================================================
// Builder Pattern
// ============================================================================

/// Builder for PolicyManager.
pub struct PolicyManagerBuilder {
    config: PolicyManagerConfig,
    policy_config: PolicyConfig,
    context: ExecutionContext,
    rules_paths: Vec<PathBuf>,
    inline_rules: Vec<PrefixRule>,
}

impl Default for PolicyManagerBuilder {
    fn default() -> Self {
        Self::new()
    }
}

impl PolicyManagerBuilder {
    /// Create a new builder.
    pub fn new() -> Self {
        Self {
            config: PolicyManagerConfig::default(),
            policy_config: PolicyConfig::default(),
            context: ExecutionContext::default(),
            rules_paths: Vec::new(),
            inline_rules: Vec::new(),
        }
    }

    /// Set the policy manager configuration.
    pub fn config(mut self, config: PolicyManagerConfig) -> Self {
        self.config = config;
        self
    }

    /// Set the heuristic policy configuration.
    pub fn policy_config(mut self, config: PolicyConfig) -> Self {
        self.policy_config = config;
        self
    }

    /// Set the execution context.
    pub fn context(mut self, context: ExecutionContext) -> Self {
        self.context = context;
        self
    }

    /// Add rules file paths to load.
    pub fn rules_paths(mut self, paths: Vec<PathBuf>) -> Self {
        self.rules_paths = paths;
        self
    }

    /// Add a rules file path.
    pub fn add_rules_path(mut self, path: impl Into<PathBuf>) -> Self {
        self.rules_paths.push(path.into());
        self
    }

    /// Add inline rules.
    pub fn rules(mut self, rules: Vec<PrefixRule>) -> Self {
        self.inline_rules = rules;
        self
    }

    /// Add an inline rule.
    pub fn add_rule(mut self, rule: PrefixRule) -> Self {
        self.inline_rules.push(rule);
        self
    }

    /// Enable heuristics fallback.
    pub fn heuristics_fallback(mut self, enabled: bool) -> Self {
        self.config.heuristics_fallback = enabled;
        self
    }

    /// Enable rules priority.
    pub fn rules_priority(mut self, enabled: bool) -> Self {
        self.config.rules_priority = enabled;
        self
    }

    /// Build the policy manager.
    pub fn build(self) -> Result<PolicyManager, LoadError> {
        let mut manager = PolicyManager::with_all(self.config, self.policy_config, self.context);

        // Load rules from paths
        if !self.rules_paths.is_empty() {
            manager.load_rules_from_paths(&self.rules_paths)?;
        }

        // Add inline rules
        manager.add_rules(self.inline_rules);

        Ok(manager)
    }
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules_parser::PatternToken;

    fn create_test_rule(pattern: Vec<&str>, decision: RulesDecision) -> PrefixRule {
        PrefixRule {
            pattern: pattern
                .into_iter()
                .map(|s| PatternToken::Literal(s.to_string()))
                .collect(),
            decision,
            justification: String::new(),
            match_patterns: vec![],
            not_match_patterns: vec![],
        }
    }

    #[test]
    fn test_policy_manager_default() {
        let manager = PolicyManager::new();
        assert_eq!(manager.rule_count(), 0);
    }

    #[test]
    fn test_add_rule() {
        let mut manager = PolicyManager::new();
        let rule = create_test_rule(vec!["git", "status"], RulesDecision::Allow);
        manager.add_rule(rule);

        assert_eq!(manager.rule_count(), 1);
    }

    #[test]
    fn test_evaluate_with_rule() {
        let mut manager = PolicyManager::new();
        let rule = create_test_rule(vec!["git", "status"], RulesDecision::Allow);
        manager.add_rule(rule);

        let result = manager.evaluate(&["git".to_string(), "status".to_string()]);
        assert_eq!(result.decision, Decision::Allow);
        assert!(result.has_rule_matches());
    }

    #[test]
    fn test_evaluate_deny_rule() {
        let mut manager = PolicyManager::new();
        let rule = create_test_rule(vec!["rm", "-rf"], RulesDecision::Deny);
        manager.add_rule(rule);

        let result = manager.evaluate(&["rm".to_string(), "-rf".to_string(), "/tmp".to_string()]);
        assert_eq!(result.decision, Decision::Deny);
    }

    #[test]
    fn test_heuristics_fallback() {
        let manager = PolicyManager::new();

        // This should trigger heuristic detection for dangerous command
        let result = manager.evaluate(&["rm".to_string(), "-rf".to_string(), "/".to_string()]);

        // Should be denied by heuristics
        assert_eq!(result.decision, Decision::Deny);
    }

    #[test]
    fn test_builder() {
        let manager = PolicyManagerBuilder::new()
            .heuristics_fallback(true)
            .rules_priority(true)
            .context(ExecutionContext::container())
            .build()
            .unwrap();

        assert_eq!(manager.rule_count(), 0);
    }

    #[test]
    fn test_rules_priority() {
        let mut manager =
            PolicyManager::with_config(PolicyManagerConfig::default().with_rules_priority(true));

        // Add a rule that allows rm -rf (for testing purposes)
        let rule = create_test_rule(vec!["rm", "-rf"], RulesDecision::Allow);
        manager.add_rule(rule);

        // With rules_priority=true, the explicit rule should win over heuristics
        let result =
            manager.evaluate(&["rm".to_string(), "-rf".to_string(), "/tmp/test".to_string()]);
        assert_eq!(result.decision, Decision::Allow);
    }
}
