//! Test-only in-memory repository implementing `RescueMeshRepository`.
//! Strictly gated behind `#[cfg(any(test, feature = "test-utils"))]` — never compiled into production binaries.

use crate::mem_store::MemoryStore;

pub type InMemoryTestRepository = MemoryStore;
