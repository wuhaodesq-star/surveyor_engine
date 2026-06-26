# surveyor_engine

Unified facade over the five sub-crates of the survey-grade rendering core.
Pure Rust, no C dependencies. Packages as a **Rust library**, a **C ABI
dynamic library**, or a **WebAssembly module** from one source tree.

| Sub-crate                                                                     | Re-exported as           | Purpose                                                            |
|-------------------------------------------------------------------------------|--------------------------|--------------------------------------------------------------------|
| [`coord_engine`](https://github.com/wuhaodesq-star/coord_engine)             | `surveyor_engine::coord`   | WGS84 ↔ ECEF ↔ UTM ↔ ENU. Survey-grade accuracy.                   |
| [`data_parsers`](https://github.com/wuhaodesq-star/data_parsers)             | `surveyor_engine::parsers` | LAS/LAZ, GeoTIFF, POS, MAVLink frame decode.                        |
| [`spatial_algorithms`](https://github.com/wuhaodesq-star/spatial_algorithms) | `surveyor_engine::spatial` | Douglas-Peucker, frustum culling, earcut, DEM profile, screen projection. |
| [`tile_manager`](https://github.com/wuhaodesq-star/tile_manager)             | `surveyor_engine::tiles`   | Quadtree LOD scheduler + O(1) LRU cache.                            |
| [`output_layer`](https://github.com/wuhaodesq-star/output_layer)             | `surveyor_engine::output`  | `RenderBatch` packaging (vertex / index / material).                |

Plus an integration facade `SurveyorEngine` that owns a `LocalFrame` and a
`TileManager`, giving you a single `update()` call per frame.

## Three packaging targets

| Target              | Command                                                              | Output                                  |
|---------------------|----------------------------------------------------------------------|-----------------------------------------|
| **Rust rlib**       | `cargo build --release`                                              | `target/release/libsurveyor_engine.rlib` |
| **C ABI dynlib**    | `cargo build --release --features ffi`                               | `target/release/surveyor_engine.{dll,so,dylib}` |
| **WebAssembly**     | `wasm-pack build --target web --no-default-features --features wasm` | `pkg/surveyor_engine_bg.wasm` + JS glue |

The `wasm` build is single-threaded by design (the `parallel` feature must
be off). The other two targets enable Rayon by default.

## Quick start

```toml
[dependencies]
surveyor_engine = { git = "https://github.com/wuhaodesq-star/surveyor_engine.git" }
```

### Rust

```rust
use surveyor_engine::{SurveyorEngine, CameraState, coord::GeoCoordinate};

let mut eng = SurveyorEngine::new(
    GeoCoordinate::new(116.391, 39.907, 50.0),
    ([-10_000.0, -10_000.0], [10_000.0, 10_000.0]), // local-frame bounds (m)
);

// Each frame:
let camera = CameraState {
    position: [0.0, 0.0, 500.0],
    view_proj: /* row-major 4x4 */ Default::default(),
    viewport_height_px: 720.0,
    vertical_fov_rad: 45f32.to_radians(),
};

let requests = eng.update(&camera);     // missing tiles
// ... fetch each request, hand the bytes back:
// eng.insert_tile(req.id, surveyor_engine::TileData::new_geometry(verts, None));

let batches = eng.collect_batches();    // Vec<RenderBatch> ready for the renderer
```

### C / C++

```c
#include "surveyor_engine.h"   // see /include for the hand-written header

CGeoCoord origin = {116.391, 39.907, 50.0};
CAabb2    bounds = {-10000.f, -10000.f, 10000.f, 10000.f};
SurveyorEngine* eng = surveyor_engine_new(origin, bounds);

CCamera cam = {0};
cam.pos_z = 500.f;
/* fill cam.view_proj_row_major ... */
size_t pending = surveyor_engine_update(eng, &cam);

surveyor_engine_free(eng);
```

The full coordinate-engine C ABI (`coord_local_frame_new` etc.) is also
linked into the same `cdylib`. See `coord_engine`'s docs for those symbols.

### JavaScript / TypeScript (WASM)

```js
import init, { SurveyorEngine, version } from "./pkg/surveyor_engine.js";

await init();
console.log("surveyor_engine v" + version());

const eng = new SurveyorEngine(
    116.391, 39.907, 50.0,     // origin
    -10000, -10000, 10000, 10000, // bounds
);

// 4x4 row-major view-proj matrix as Float32Array(16):
const vp = new Float32Array([/* ... */]);

const pending = eng.update(0, 0, 500.0, vp, 720.0, Math.PI / 4);

// Bulk geodetic → local ENU, ready for a WebGL/WebGPU buffer:
const geo  = new Float64Array([116.395, 39.905, 60, 116.40, 39.91, 80]);
const xyz  = eng.geoToLocalBatch(geo); // Float32Array of length 6
```

## Feature flags

| Flag        | Effect                                                                   | Default |
|-------------|--------------------------------------------------------------------------|---------|
| `parallel`  | Enables Rayon in coord_engine + spatial_algorithms.                      | on      |
| `ffi`       | Compiles the C ABI surface in `src/ffi.rs`.                              | off     |
| `wasm`      | Compiles the wasm-bindgen surface in `src/wasm.rs`.                      | off     |
| `serde`     | Derives `Serialize`/`Deserialize` on public types.                       | off     |
| `laz`       | Enables `data_parsers::parse_laz_points` (LAZ compressed LAS).           | off     |
| `tiff`      | Enables `data_parsers::geotiff` (GeoTIFF reader).                        | off     |

Recommended feature sets:

- **Server / desktop**: default (`parallel`), optionally `laz` + `tiff` + `serde`.
- **C/C++ host**: `ffi` + `parallel`.
- **Browser**: `wasm` only — leave `parallel` off.

## Architecture

```text
┌───────────────────────────────────────────────────────────────┐
│                       surveyor_engine                          │
│                                                               │
│   SurveyorEngine  ─►  LocalFrame  ─►  TileManager  ─► batches │
│       │                  │              │                     │
│       │                  │              ▼                     │
│       │                  │           LruCache                 │
│       ▼                  ▼              ▲                     │
│     parsers          spatial            │                     │
│   (LAS/POS/…)      (DP/cull/…)          │                     │
│       │                  │              │                     │
│       └──── feed tiles ──┴──► output ───┘                     │
└───────────────────────────────────────────────────────────────┘
```

- **No globals**: every state lives in a `SurveyorEngine` instance.
- **No I/O inside the engine**: the host fetches tile bytes; the engine
  emits requests and consumes finished `TileData`.
- **f64 internally, f32 at the GPU boundary**: millimeter precision is
  preserved out to ~100 km from the local-frame origin.

## Sub-crate version pinning

This crate references the sub-crates by their `main` branch. If you need
reproducible builds, pin them in your downstream `Cargo.toml` with `rev =
"<hash>"`.

## Tests

```bash
cargo test                       # integration + downstream unit tests
cargo test --features ffi        # FFI surface still compiles
```

(Per-sub-crate test counts: coord_engine 14, data_parsers 10,
spatial_algorithms 14, tile_manager 9, output_layer 5. Total 52 + 2
integration tests in this crate.)

## License

MIT OR Apache-2.0
