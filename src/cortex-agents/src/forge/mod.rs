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

pub mod agents;

// Re-export commonly used types at the forge module level
pub use agents::{
    AgentConfig, AgentError, AggregatorAgent, Finding, QualityAgent, RuleInfo, SecurityAgent,
    Severity, ValidationAgent, ValidationContext, ValidationResult, ValidationStatus,
};

// Re-export aggregator-specific types
pub use agents::aggregator::{AgentSummary, ForgeRecommendation, ForgeResponse};
