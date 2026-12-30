//! Clean, strongly-typed IPC Data Transfer Objects (DTOs) exchanged between
//! the Rust Core and React frontend.
//!
//! Security & UX invariants:
//! - Never exposes `ValidatedExecutionPlan` or internal execution handles to JS.
//! - Never leaks raw Rust `Debug` strings, nanosecond ISO timestamps, or raw UUIDs into UI labels.
//! - Every user-controlled package ID is validated through `PackageId::parse` in Rust.

mod device;
mod execution;
mod formatting;
mod package;
mod recovery;
mod system;

pub use device::*;
pub use execution::*;
pub use formatting::*;
pub use package::*;
pub use recovery::*;
pub use system::*;
