//! Linear integration module.
//!
//! This module provides Linear API client and OAuth authentication
//! for integrating with Linear issue tracking.

pub mod client;

pub use client::{
    Comment, CommentsConnection, Issue, IssueDetails, IssueState, LINEAR_OAUTH_AUTHORIZE,
    LINEAR_OAUTH_TOKEN, Label, LabelsConnection, LinearClient, Team, TeamInfo, User,
};
