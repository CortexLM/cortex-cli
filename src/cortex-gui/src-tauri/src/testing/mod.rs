//! Testing module - Test discovery and execution for various frameworks
//!
//! Supports: Jest, Vitest, Mocha, Pytest, Cargo test
//!
//! Features:
//! - Test discovery and execution
//! - Watch mode with file change detection
//! - Code coverage with LCOV/Istanbul parsing

pub mod coverage;
pub mod detection;
pub mod discovery;
pub mod execution;
pub mod single_test;
pub mod types;
pub mod watch;

// Re-export types
pub use types::{
    FrameworkDetection, TestFramework, TestItem, TestItemKind, TestResult, TestRunResult,
    TestStatus,
};

// Re-export coverage types
pub use coverage::{
    BranchCoverage, CoverageReport, CoverageSummary, FileCoverage, LineCoverage,
};

// Re-export watch state
pub use watch::TestWatcherState;

// Re-export Tauri commands
pub use coverage::{testing_coverage, testing_get_file_coverage};
pub use detection::testing_detect_framework;
pub use discovery::testing_discover;
pub use execution::{glob_files, testing_run, testing_run_streaming, testing_stop};
pub use single_test::testing_run_single_test;
pub use watch::{testing_stop_all_watchers, testing_stop_watch, testing_watch};
