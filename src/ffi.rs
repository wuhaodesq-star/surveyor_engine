//! C ABI exposed by `surveyor-engine` (feature `ffi`).
//!
//! Mirrors a small, useful subset of the integration facade. For the full
//! coordinate-engine C ABI, the underlying [`coord_engine::ffi`] symbols
//! are linked into the same `cdylib` and are usable directly.

#![allow(non_snake_case)]
#![allow(missing_docs)]

use crate::engine::{CameraState, SurveyorEngine};
use coord_engine::GeoCoordinate;

#[repr(C)]
pub struct CGeoCoord {
    pub lon: f64,
    pub lat: f64,
    pub alt: f64,
}

#[repr(C)]
pub struct CAabb2 {
    pub min_x: f32,
    pub min_y: f32,
    pub max_x: f32,
    pub max_y: f32,
}

#[repr(C)]
pub struct CCamera {
    pub pos_x: f32,
    pub pos_y: f32,
    pub pos_z: f32,
    pub view_proj_row_major: [f32; 16],
    pub viewport_height_px: f32,
    pub vertical_fov_rad: f32,
}

/// Construct a new surveyor engine. Returns an opaque handle.
#[no_mangle]
pub extern "C" fn surveyor_engine_new(
    origin: CGeoCoord,
    bounds: CAabb2,
) -> *mut SurveyorEngine {
    let eng = SurveyorEngine::new(
        GeoCoordinate::new(origin.lon, origin.lat, origin.alt),
        (
            [bounds.min_x, bounds.min_y],
            [bounds.max_x, bounds.max_y],
        ),
    );
    Box::into_raw(Box::new(eng))
}

/// Free a handle returned from `surveyor_engine_new`.
///
/// # Safety
/// `handle` must come from `surveyor_engine_new` and not be freed already.
#[no_mangle]
pub unsafe extern "C" fn surveyor_engine_free(handle: *mut SurveyorEngine) {
    if !handle.is_null() {
        unsafe { drop(Box::from_raw(handle)) };
    }
}

/// Drive one frame. Returns the number of pending tile requests.
///
/// # Safety
/// `handle` must be a live engine pointer; `camera` must be readable.
#[no_mangle]
pub unsafe extern "C" fn surveyor_engine_update(
    handle: *mut SurveyorEngine,
    camera: *const CCamera,
) -> usize {
    if handle.is_null() || camera.is_null() {
        return 0;
    }
    let eng = unsafe { &mut *handle };
    let c = unsafe { &*camera };

    let mut view_proj = [[0.0; 4]; 4];
    for r in 0..4 {
        for col in 0..4 {
            view_proj[r][col] = c.view_proj_row_major[r * 4 + col];
        }
    }
    let cam = CameraState {
        position: [c.pos_x, c.pos_y, c.pos_z],
        view_proj,
        viewport_height_px: c.viewport_height_px,
        vertical_fov_rad: c.vertical_fov_rad,
    };
    eng.update(&cam).len()
}
