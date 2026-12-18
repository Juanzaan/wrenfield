//! Standalone benchmark crate for native-acceleration candidates.
//!
//! Two fronts, same kernels:
//! - `cargo run -p native-bench --release` benchmarks them directly in Rust,
//! - the `native-bench` cdylib is loaded by `java/NativeBench.java`, which runs
//!   the Java 8 baseline and the Rust version through JNI on identical data.
//!
//! The kernels mirror 1.8.9 hot paths: AABB collision, frustum culling, matrix
//! transforms, chunk-section meshing, light propagation and chunk
//! compression/hashing.

pub mod collision;
pub mod compress;
pub mod frustum;
pub mod jni_exports;
pub mod light;
pub mod matrix;
pub mod mesh;
pub mod rng;
pub mod timing;
