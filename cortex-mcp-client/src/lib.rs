//! MCP Client implementation for Cortex

pub mod client;
pub mod discovery;
pub mod elicitation;
pub mod oauth;
pub mod perform_oauth_login;
pub mod transport;

pub use client::McpClient;
pub use discovery::ToolDiscovery;
pub use elicitation::{
    Elicitation, ElicitationResponse, SendElicitation, cancelling_elicitation_handler,
    declining_elicitation_handler,
};
pub use oauth::{
    OAuthConfig, OAuthCredentialsStoreMode, OAuthFlowState, OAuthPersistor, OAuthTokens,
    StoredOAuthTokens, exchange_code_for_tokens, refresh_access_token, start_oauth_flow,
};
pub use perform_oauth_login::perform_oauth_login;
pub use transport::Transport;
