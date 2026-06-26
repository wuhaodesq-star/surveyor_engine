//! `wasm-bindgen` surface for `surveyor-engine`.
//!
//! Build with:
//!
//! ```bash
//! wasm-pack build --target web --no-default-features --features wasm
//! ```
//!
//! Threads are not enabled by default (most browsers still ship a
//! single-threaded WASM module). The `parallel` feature should be left
//! **off** in WASM builds.

#![allow(missing_docs)]

use wasm_bindgen::prelude::*;

use crate::engine::{CameraState, SurveyorEngine as RsEngine};
use coord_engine::GeoCoordinate;

#[wasm_bindgen]
pub struct SurveyorEngine {
    inner: RsEngine,
}

#[wasm_bindgen]
impl SurveyorEngine {
    /// Construct a new engine. Bounds are in local-frame meters.
    #[wasm_bindgen(constructor)]
    pub fn new(
        origin_lon: f64,
        origin_lat: f64,
        origin_alt: f64,
        min_x: f32,
        min_y: f32,
        max_x: f32,
        max_y: f32,
    ) -> SurveyorEngine {
        SurveyorEngine {
            inner: RsEngine::new(
                GeoCoordinate::new(origin_lon, origin_lat, origin_alt),
                ([min_x, min_y], [max_x, max_y]),
            ),
        }
    }

    /// Drive one frame with a flat-row-major 16-float view-projection
    /// matrix. Returns the number of pending tile requests this frame.
    #[wasm_bindgen]
    pub fn update(
        &mut self,
        pos_x: f32,
        pos_y: f32,
        pos_z: f32,
        view_proj: &[f32],
        viewport_height_px: f32,
        vertical_fov_rad: f32,
    ) -> usize {
        if view_proj.len() != 16 {
            return 0;
        }
        let mut m = [[0.0_f32; 4]; 4];
        for r in 0..4 {
            for c in 0..4 {
                m[r][c] = view_proj[r * 4 + c];
            }
        }
        let cam = CameraState {
            position: [pos_x, pos_y, pos_z],
            view_proj: m,
            viewport_height_px,
            vertical_fov_rad,
        };
        self.inner.update(&cam).len()
    }

    /// Batch geodetic → local ENU. Input is a flat `Float64Array` of length
    /// `3*n` (`[lon₀,lat₀,alt₀,…]`); output is a flat `Float32Array` of the
    /// same length, ready for direct upload to a vertex buffer.
    #[wasm_bindgen(js_name = geoToLocalBatch)]
    pub fn geo_to_local_batch(&self, geo_flat: &[f64]) -> Box<[f32]> {
        let n = geo_flat.len() / 3;
        let coords: Vec<GeoCoordinate> = (0..n)
            .map(|i| {
                GeoCoordinate::new(
                    geo_flat[3 * i],
                    geo_flat[3 * i + 1],
                    geo_flat[3 * i + 2],
                )
            })
            .collect();
        let v = self.inner.geo_to_local_batch(&coords);
        // Flatten to a contiguous Float32Array layout.
        let mut out = Vec::with_capacity(n * 3);
        for p in &v {
            out.extend_from_slice(p);
        }
        out.into_boxed_slice()
    }
}

/// Library version string.
#[wasm_bindgen(js_name = version)]
pub fn version() -> String {
    crate::VERSION.to_string()
}
