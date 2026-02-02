//! Forge orchestration system for code validation.
//!
//! The Forge system provides a comprehensive validation framework for
//! analyzing codebases through specialized validation agents.
//!
//! # Architecture
//!
//! - **ValidationAgent**: Trait defining the interface for all validation agents
//! - **SecurityAgent**: Security-focused analysis (secrets, vulnerabilities, unsafe code)
//! - **QualityAgent**: Code quality checks (TODOs, unwrap, documentation)
//! - **AggregatorAgent**: Combines results from all agents into a final report
//! - **ForgeOrchestrator**: DAG-based orchestration for agent execution
//! - **ForgeConfig**: TOML-based configuration system
//!
//! # Example
//!
//! ```rust,ignore
//! use cortex_agents::forge::agents::{
//!     ValidationAgent, ValidationContext, SecurityAgent, QualityAgent, AggregatorAgent
//! };
//!
//! // Create agents
//! let security = SecurityAgent::new();
//! let quality = QualityAgent::new();
//! let aggregator = AggregatorAgent::new();
//!
//! // Run validation
//! let ctx = ValidationContext::new("/path/to/project");
//! let security_result = security.validate(&ctx).await?;
//! let quality_result = quality.validate(&ctx).await?;
//!
//! // Aggregate results
//! let ctx = ctx
//!     .with_previous_result(security_result)
//!     .with_previous_result(quality_result);
//! let final_result = aggregator.validate(&ctx).await?;
//! ```
//!
//! # Orchestration
//!
//! For complex workflows with dependencies:
//!
//! ```rust,ignore
//! use cortex_agents::forge::{ForgeOrchestrator, ForgeConfig};
//! use cortex_agents::forge::config::AgentConfig as OrchestratorAgentConfig;
//! use cortex_agents::forge::protocol::ValidationResult as OrchestratorValidationResult;
//!
//! let mut config = ForgeConfig::new();
//! config.add_agent(OrchestratorAgentConfig::new("lint").with_priority(10));
//! config.add_agent(
//!     OrchestratorAgentConfig::new("security")
//!         .depends_on("lint")
//!         .with_priority(5)
//! );
//!
//! let orchestrator = ForgeOrchestrator::new(config);
//! let response = orchestrator.run(|agent_id, config| async move {
//!     // Execute agent logic
//!     Ok(OrchestratorValidationResult::pass(agent_id))
//! }).await?;
//! ```

pub mod agents;
pub mod config;
pub mod orchestrator;
pub mod protocol;

// Re-export commonly used types at the forge module level
pub use agents::{
    AgentConfig, AgentError, AggregatorAgent, Finding, QualityAgent, RuleInfo, SecurityAgent,
    Severity, ValidationAgent, ValidationContext, ValidationResult, ValidationStatus,
};

// Re-export aggregator-specific types
pub use agents::aggregator::{AgentSummary, ForgeRecommendation, ForgeResponse};

// Re-export config types for orchestration
pub use config::{
    ConfigError, ConfigLoader, ConfigResult, ForgeConfig, GlobalConfig, OutputFormat,
};

// Re-export orchestrator types
pub use orchestrator::{
    ForgeOrchestrator, OrchestratorBuilder, OrchestratorError, OrchestratorOptions,
    OrchestratorResult,
};
