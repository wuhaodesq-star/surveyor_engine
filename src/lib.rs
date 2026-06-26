//! # surveyor-engine
//!
//! Unified facade over the five engine sub-crates:
//!
//! | Re-export module | Source crate                                      | Purpose                                                  |
//! |------------------|---------------------------------------------------|----------------------------------------------------------|
//! | [`coord`]        | [`coord_engine`]                                  | WGS84 / UTM / ECEF / ENU coordinate transforms.          |
//! | [`parsers`]      | [`data_parsers`]                                  | LAS/LAZ, GeoTIFF, POS, MAVLink parsers.                  |
//! | [`spatial`]      | [`spatial_algorithms`]                            | Polyline simplification, frustum culling, earcut, etc.   |
//! | [`tiles`]        | [`tile_manager`]                                  | Quadtree LOD scheduler + LRU cache.                      |
//! | [`output`]       | [`output_layer`]                                  | `RenderBatch` packaging.                                 |
//!
//! Plus an end-to-end integration facade, [`SurveyorEngine`], that owns a
//! [`LocalFrame`] and a [`TileManager`] and gives you a single
//! `update()` call per frame.
//!
//! ## Packaging targets
//!
//! - **Native Rust** (`rlib` + `cdylib`): `cargo build --release`.
//! - **C ABI dynamic library**: `cargo build --release --features ffi`.
//! - **WebAssembly**: `wasm-pack build --target web --no-default-features --features wasm`.
//!
//! See the repository `README.md` for the full feature matrix.

#![warn(missing_docs)]
#![deny(unsafe_op_in_unsafe_fn)]

// ---- Sub-crate re-exports (modules) ----

/// Coordinate transforms (re-export of [`coord_engine`]).
pub mod coord {
    pub use coord_engine::*;
}

/// Binary format parsers (re-export of [`data_parsers`]).
pub mod parsers {
    pub use data_parsers::*;
}

/// Geometric algorithms (re-export of [`spatial_algorithms`]).
pub mod spatial {
    pub use spatial_algorithms::*;
}

/// Tile scheduling & caching (re-export of [`tile_manager`]).
pub mod tiles {
    pub use tile_manager::*;
}

/// Render batch packaging (re-export of [`output_layer`]).
pub mod output {
    pub use output_layer::*;
}

// ---- Top-level convenience re-exports ----

pub use coord_engine::{GeoCoordinate, LocalFrame};
pub use output_layer::{PrimitiveType, RenderBatch};
pub use tile_manager::{TileData, TileId, TileManager};

// ---- Integration facade ----

mod engine;
pub use engine::{CameraState, SurveyorEngine};

#[cfg(feature = "ffi")]
mod ffi;

#[cfg(feature = "wasm")]
mod wasm;

/// Library version (from `Cargo.toml`).
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
