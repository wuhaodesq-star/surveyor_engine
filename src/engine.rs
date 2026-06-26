//! End-to-end integration: a [`LocalFrame`] anchored at a geodetic origin
//! plus a [`TileManager`] driving LOD and a sink of [`RenderBatch`]es.
//!
//! Typical workflow:
//!
//! ```no_run
//! use surveyor_engine::{SurveyorEngine, CameraState, coord::GeoCoordinate};
//!
//! let mut eng = SurveyorEngine::new(
//!     GeoCoordinate::new(116.391, 39.907, 50.0),
//!     ([-10_000.0, -10_000.0], [10_000.0, 10_000.0]), // world bounds (meters, local frame)
//! );
//!
//! // Per frame:
//! let camera = CameraState {
//!     position: [0.0, 0.0, 500.0],
//!     view_proj: /* 4x4 row-major */ Default::default(),
//!     viewport_height_px: 720.0,
//!     vertical_fov_rad: 45f32.to_radians(),
//! };
//! let requests = eng.update(&camera);
//! // ... fetch the requested tiles, then call `eng.insert_tile(...)` ...
//! let batches = eng.collect_batches();
//! ```

use coord_engine::{GeoCoordinate, LocalFrame};
use output_layer::{builder::point_cloud, RenderBatch};
use tile_manager::{TileData, TileId, TileManager, TileRequest};

/// Camera state for one frame.
#[derive(Debug, Clone, Copy)]
pub struct CameraState {
    /// Camera position in the engine's local frame (meters).
    pub position: [f32; 3],
    /// Row-major view-projection matrix.
    pub view_proj: [[f32; 4]; 4],
    /// Viewport height in pixels (used for SSE → pixel conversion).
    pub viewport_height_px: f32,
    /// Vertical field of view in radians.
    pub vertical_fov_rad: f32,
}

impl Default for CameraState {
    fn default() -> Self {
        Self {
            position: [0.0, 0.0, 0.0],
            view_proj: identity4(),
            viewport_height_px: 720.0,
            vertical_fov_rad: 45f32.to_radians(),
        }
    }
}

fn identity4() -> [[f32; 4]; 4] {
    let mut m = [[0.0; 4]; 4];
    m[0][0] = 1.0;
    m[1][1] = 1.0;
    m[2][2] = 1.0;
    m[3][3] = 1.0;
    m
}

/// High-level engine wrapping the coordinate frame and tile manager.
pub struct SurveyorEngine {
    /// Local ENU frame anchored at the engine origin.
    pub frame: LocalFrame,
    /// Quadtree tile scheduler.
    pub tile_manager: TileManager,
    /// Default visual style applied to converted point clouds.
    pub point_color: [f32; 4],
    /// Default point sprite size in pixels.
    pub point_size: f32,
}

impl SurveyorEngine {
    /// Construct a new engine.
    ///
    /// * `origin` — geodetic anchor for the local frame.
    /// * `local_bounds` — world extent for the quadtree, in local-frame meters.
    pub fn new(origin: GeoCoordinate, local_bounds: ([f32; 2], [f32; 2])) -> Self {
        Self {
            frame: LocalFrame::new(origin),
            tile_manager: TileManager::new(local_bounds.0, local_bounds.1),
            point_color: [1.0, 1.0, 1.0, 1.0],
            point_size: 2.0,
        }
    }

    /// Drive one frame. Returns the tile fetch requests the host should
    /// satisfy (or an empty `Vec` if the cache is hot).
    pub fn update(&mut self, camera: &CameraState) -> Vec<TileRequest> {
        self.tile_manager.update(
            camera.position,
            &camera.view_proj,
            camera.viewport_height_px,
            camera.vertical_fov_rad,
        );
        self.tile_manager.take_pending_requests()
    }

    /// Install a tile loaded by the host.
    pub fn insert_tile(&mut self, id: TileId, data: TileData) {
        self.tile_manager.insert_tile(id, data);
    }

    /// Collect render batches for every currently-visible tile that has a
    /// vertex buffer in cache. Each tile becomes one point-cloud batch by
    /// default; replace this with your own conversion as needed.
    pub fn collect_batches(&self) -> Vec<RenderBatch> {
        let color = self.point_color;
        let size = self.point_size;
        self.tile_manager
            .visible_tiles()
            .into_iter()
            .filter(|t| !t.vertices.is_empty())
            .map(|t| {
                // Vertices are interleaved-positions f32; re-interpret as
                // `[f32; 3]` triples for the point_cloud helper.
                let pts: &[[f32; 3]] = bytemuck_view(&t.vertices);
                point_cloud(pts, color, size)
            })
            .collect()
    }

    /// Convert a slice of geodetic coordinates to local-frame floats in one
    /// call. Use this to feed your tile fetcher's reply data into the
    /// engine's frame before storing it as `TileData`.
    pub fn geo_to_local_batch(&self, points: &[GeoCoordinate]) -> Vec<[f32; 3]> {
        coord_engine::batch::geo_to_local_batch(&self.frame, points)
    }
}

/// Safe-ish reinterpret of a `&[f32]` whose length is a multiple of 3 as
/// `&[[f32; 3]]`. Truncates any trailing remainder.
fn bytemuck_view(v: &[f32]) -> &[[f32; 3]] {
    let n = v.len() / 3;
    // SAFETY:
    // - `[f32; 3]` has the same layout as 3 consecutive `f32`s, no padding
    //   (Rust guarantees `repr(transparent)` for arrays of fundamental
    //   numeric types in this sense).
    // - The returned slice covers `n * 3` original elements, all valid.
    // - Alignment of `[f32; 3]` is the alignment of `f32`.
    unsafe { core::slice::from_raw_parts(v.as_ptr() as *const [f32; 3], n) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn perspective(fovy: f32, aspect: f32, near: f32, far: f32) -> [[f32; 4]; 4] {
        let f = 1.0 / (fovy / 2.0).tan();
        let nf = 1.0 / (near - far);
        let mut m = [[0.0; 4]; 4];
        m[0][0] = f / aspect;
        m[1][1] = f;
        m[2][2] = (far + near) * nf;
        m[2][3] = 2.0 * far * near * nf;
        m[3][2] = -1.0;
        m
    }

    #[test]
    fn engine_construction_and_update() {
        let mut eng = SurveyorEngine::new(
            GeoCoordinate::new(116.391, 39.907, 50.0),
            ([-1000.0, -1000.0], [1000.0, 1000.0]),
        );
        let cam = CameraState {
            position: [0.0, 0.0, 100.0],
            view_proj: perspective(45f32.to_radians(), 1.0, 0.1, 10_000.0),
            viewport_height_px: 720.0,
            vertical_fov_rad: 45f32.to_radians(),
        };
        let _requests = eng.update(&cam);
        // No tiles inserted yet → no batches.
        assert!(eng.collect_batches().is_empty());
    }

    #[test]
    fn batches_emerge_after_inserting_a_tile() {
        let mut eng = SurveyorEngine::new(
            GeoCoordinate::new(0.0, 0.0, 0.0),
            ([-1000.0, -1000.0], [1000.0, 1000.0]),
        );
        // Camera far enough that the root tile is the only visible one.
        let cam = CameraState {
            position: [0.0, 0.0, 500_000.0],
            view_proj: perspective(45f32.to_radians(), 1.0, 0.1, 10_000_000.0),
            viewport_height_px: 720.0,
            vertical_fov_rad: 45f32.to_radians(),
        };
        let _ = eng.update(&cam);

        // Synthesize a 2-point cloud and stick it under the root tile.
        let verts: Vec<f32> = vec![0.0, 0.0, 0.0, 10.0, 0.0, 0.0];
        eng.insert_tile(TileId::ROOT, TileData::new_geometry(verts, None));

        // Re-run to refresh visibility, then collect.
        let _ = eng.update(&cam);
        let batches = eng.collect_batches();
        assert!(!batches.is_empty(), "expected at least one batch");
        assert_eq!(batches[0].primitive_type, output_layer::PrimitiveType::Points);
    }
}
