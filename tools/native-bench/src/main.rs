//! Rust-side kernel benchmark. With a built `native_bench.dll` and a JDK on
//! `JAVA_HOME`/`PATH`, it also compiles and runs the Java-vs-native harness so
//! one command prints both tables.

use std::path::{Path, PathBuf};
use std::process::Command;

use native_bench::{
    collision, compress, frustum, light, matrix, mesh, rng::Rng, timing,
};

const TARGET_NS: u64 = 10_000_000; // 10 ms per measured round

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let rust_only = args.iter().any(|a| a == "--rust-only");

    println!("# Rust kernels (native-bench, release)");
    println!();
    println!("{}", timing::TABLE_HEADER);

    bench_collision();
    bench_frustum();
    bench_transform();
    bench_mesh();
    bench_light();
    bench_hash();
    bench_deflate();

    if rust_only {
        return;
    }
    match run_java_harness() {
        Some(true) => {}
        Some(false) => std::process::exit(1),
        None => println!(
            "\nJava harness skipped: build the cdylib (`cargo build -p native-bench --release --offline`) and put a JDK on JAVA_HOME or PATH."
        ),
    }
}

fn bench_collision() {
    let sizes = [64usize, 256, 1024, 4096, 16384];
    let max = *sizes.last().unwrap();
    let mut rng = Rng::new(0xC0111DE);
    let mut boxes = vec![0f32; max * collision::BOX_STRIDE];
    for i in 0..max {
        let x = rng.next_f32() * 32.0 - 16.0;
        let y = rng.next_f32() * 4.0;
        let z = rng.next_f32() * 32.0 - 16.0;
        boxes[i * 6] = x;
        boxes[i * 6 + 1] = y;
        boxes[i * 6 + 2] = z;
        boxes[i * 6 + 3] = x + 0.5 + rng.next_f32();
        boxes[i * 6 + 4] = y + 0.5 + rng.next_f32();
        boxes[i * 6 + 5] = z + 0.5 + rng.next_f32();
    }
    let entity = [-0.3, 0.0, -0.3, 0.3, 1.8, 0.3];
    let motion = [0.4, -0.08, 0.25];
    let mut out = [0f32; 3];
    for &n in &sizes {
        let m = timing::measure(TARGET_NS, || {
            let overlaps = collision::sweep(
                std::hint::black_box(&boxes[..n * collision::BOX_STRIDE]),
                std::hint::black_box(&entity),
                std::hint::black_box(&motion),
                &mut out,
            );
            (overlaps as u64) ^ ((out[0].to_bits() as u64) << 1) ^ (out[2].to_bits() as u64)
        });
        println!("{}", timing::row("collision", &n.to_string(), &m, n));
    }
}

fn bench_frustum() {
    let sizes = [64usize, 256, 1024, 4096, 8192];
    let max = *sizes.last().unwrap();
    let mut rng = Rng::new(0xF2057);
    let mut planes = [0f32; 24];
    for p in planes.chunks_exact_mut(4) {
        let x = rng.next_f32() - 0.5;
        let y = rng.next_f32() - 0.5;
        let z = rng.next_f32() - 0.5;
        let len = (x * x + y * y + z * z).sqrt().max(1e-3);
        p[0] = x / len;
        p[1] = y / len;
        p[2] = z / len;
        p[3] = 1.0 + rng.next_f32() * 64.0;
    }
    let mut boxes = vec![0f32; max * 6];
    for b in boxes.chunks_exact_mut(6) {
        let x = rng.next_f32() * 256.0 - 128.0;
        let y = rng.next_f32() * 64.0;
        let z = rng.next_f32() * 256.0 - 128.0;
        b[0] = x;
        b[1] = y;
        b[2] = z;
        b[3] = x + 16.0;
        b[4] = y + 16.0;
        b[5] = z + 16.0;
    }
    let mut mask = vec![0i32; max / 32 + 1];
    for &n in &sizes {
        let m = timing::measure(TARGET_NS, || {
            let visible = frustum::cull(
                std::hint::black_box(&planes),
                std::hint::black_box(&boxes[..n * 6]),
                n,
                &mut mask,
            );
            (visible as u64) ^ (mask[0] as u32 as u64)
        });
        println!("{}", timing::row("frustum", &n.to_string(), &m, n));
    }
}

fn bench_transform() {
    let sizes = [16usize, 64, 256, 1024, 4096];
    let max = *sizes.last().unwrap();
    let mut rng = Rng::new(0x7A11);
    let mut a = [0f32; 16];
    let mut b = [0f32; 16];
    for v in a.iter_mut().chain(b.iter_mut()) {
        *v = rng.next_f32() * 2.0 - 1.0;
    }
    let mut xs = vec![0f32; max];
    let mut ys = vec![0f32; max];
    let mut zs = vec![0f32; max];
    let mut ws = vec![0f32; max];
    for i in 0..max {
        xs[i] = rng.next_f32() * 64.0;
        ys[i] = rng.next_f32() * 32.0;
        zs[i] = rng.next_f32() * 64.0;
        ws[i] = 1.0;
    }
    let (mut ox, mut oy, mut oz, mut ow) = (
        vec![0f32; max],
        vec![0f32; max],
        vec![0f32; max],
        vec![0f32; max],
    );
    let mut m4 = [0f32; 16];
    for &n in &sizes {
        let m = timing::measure(TARGET_NS, || {
            matrix::mul4(std::hint::black_box(&a), std::hint::black_box(&b), &mut m4);
            matrix::transform_soa(
                &m4,
                &xs[..n],
                &ys[..n],
                &zs[..n],
                &ws[..n],
                &mut ox[..n],
                &mut oy[..n],
                &mut oz[..n],
                &mut ow[..n],
            );
            (ox[n - 1].to_bits() as u64) ^ (ow[n - 1].to_bits() as u64)
        });
        println!("{}", timing::row("transform", &n.to_string(), &m, n));
    }
}

fn bench_mesh() {
    let sizes = [1usize, 2, 4, 8, 16];
    let max = *sizes.last().unwrap();
    let mut ids = vec![0u16; max * mesh::SECTION_VOLUME];
    for (s, section) in ids.chunks_exact_mut(mesh::SECTION_VOLUME).enumerate() {
        mesh::fill_section(section, 0x1234 + s as u32, 35);
    }
    let mut out = vec![0u32; max * 4096 * mesh::VERTS_PER_QUAD];
    for &n in &sizes {
        let m = timing::measure(TARGET_NS, || {
            let quads = mesh::mesh_sections(std::hint::black_box(&ids), n, &mut out);
            (quads as u64) ^ (out[0] as u64) ^ (out[(quads as usize).saturating_sub(1)] as u64)
        });
        println!("{}", timing::row("mesh", &n.to_string(), &m, n));
    }
}

fn bench_light() {
    let sizes = [1usize, 2, 4, 8, 16];
    let mut rng = Rng::new(0x1157);
    let mut opacity = vec![0u8; light::VOLUME];
    for v in opacity.iter_mut() {
        let r = rng.next_below(100);
        *v = if r < 8 { 15 } else if r < 12 { rng.next_below(15) as u8 } else { 0 };
    }
    let seeds: Vec<u32> = (0..32)
        .map(|_| ((rng.next_below(light::VOLUME as u32)) << 4) | 15)
        .collect();
    let mut out = vec![0u8; light::VOLUME];
    let mut queue = vec![0u32; light::QUEUE_LEN];
    for &reps in &sizes {
        let m = timing::measure(TARGET_NS, || {
            let mut updates = 0u32;
            for _ in 0..reps {
                out.fill(0);
                updates = updates.wrapping_add(light::propagate(
                    std::hint::black_box(&opacity),
                    &seeds,
                    seeds.len(),
                    &mut out,
                    &mut queue,
                ));
            }
            (updates as u64) ^ (out[300] as u64)
        });
        println!("{}", timing::row("light", &reps.to_string(), &m, reps));
    }
}

fn bench_hash() {
    let sizes = [1024usize, 4096, 16384, 65536, 262144];
    let max = *sizes.last().unwrap();
    let data = compress::chunk_payload(max);
    for &n in &sizes {
        let m = timing::measure(TARGET_NS, || {
            compress::fnv1a64(std::hint::black_box(&data[..n]))
        });
        println!("{}", timing::row("hash", &n.to_string(), &m, n));
    }
}

fn bench_deflate() {
    let sizes = [4096usize, 16384, 65536, 262144];
    let max = *sizes.last().unwrap();
    let data = compress::chunk_payload(max);
    let mut deflater = compress::Deflater::new(6);
    let mut out = vec![0u8; max + 1024];
    for &n in &sizes {
        let m = timing::measure(TARGET_NS, || {
            deflater.deflate(std::hint::black_box(&data[..n]), &mut out) as u64
        });
        println!("{}", timing::row("deflate", &n.to_string(), &m, n));
    }
}

// =========================================================================
// Java harness driver
// =========================================================================

fn run_java_harness() -> Option<bool> {
    let exe = std::env::current_exe().ok()?;
    let dll = exe.parent()?.join("native_bench.dll");
    if !dll.exists() {
        return None;
    }
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let source = manifest.join("java").join("NativeBench.java");
    if !source.exists() {
        return None;
    }
    let javac = find_tool("javac")?;
    let java = find_tool("java")?;
    let classes = std::env::temp_dir().join("native-bench-classes");
    std::fs::create_dir_all(&classes).ok()?;
    let status = Command::new(javac)
        .args(["-nowarn", "--release", "8", "-d"])
        .arg(&classes)
        .arg(&source)
        .status()
        .ok()?;
    if !status.success() {
        return None;
    }
    let output = Command::new(java)
        .arg("-cp")
        .arg(&classes)
        .arg("NativeBench")
        .arg(&dll)
        .output()
        .ok()?;
    print!("{}", String::from_utf8_lossy(&output.stdout));
    if !output.stderr.is_empty() {
        eprint!("{}", String::from_utf8_lossy(&output.stderr));
    }
    Some(output.status.success())
}

fn find_tool(name: &str) -> Option<PathBuf> {
    if let Some(home) = std::env::var_os("JAVA_HOME") {
        let candidate = Path::new(&home).join("bin").join(format!("{name}.exe"));
        if candidate.exists() {
            return Some(candidate);
        }
    }
    // Fall back to PATH via PATHEXT resolution.
    let path = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path) {
        let candidate = dir.join(format!("{name}.exe"));
        if candidate.exists() {
            return Some(candidate);
        }
    }
    None
}
