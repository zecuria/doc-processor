extern crate napi_build;
use std::env;
use std::path::PathBuf;
use std::fs;

fn main() {
    // Always run napi_build setup first
    napi_build::setup();

    // Always output debug info
    eprintln!("BUILD.RS: Starting build script");
    eprintln!("BUILD.RS: SKIP_WORKER_EMBED env var = {:?}", env::var("SKIP_WORKER_EMBED"));
    eprintln!("BUILD.RS: CARGO_BIN_NAME = {:?}", env::var("CARGO_BIN_NAME"));
    eprintln!("BUILD.RS: CARGO_PKG_NAME = {:?}", env::var("CARGO_PKG_NAME"));

    // Check if we should skip worker binary embedding
    if env::var("CARGO_FEATURE_SKIP_WORKER_EMBED").is_ok() || env::var("SKIP_WORKER_EMBED").is_ok() {
        eprintln!("BUILD.RS: Skipping worker embed due to SKIP_WORKER_EMBED");
        let out_dir = env::var("OUT_DIR").expect("OUT_DIR not set");
        let dummy_path = PathBuf::from(&out_dir).join("dummy-worker");
        fs::write(&dummy_path, b"SKIP_EMBED").ok();
        println!("cargo:rustc-env=WORKER_BINARY_PATH={}", dummy_path.display());
        return;
    }

    // Check if we're building the pdf-worker binary itself
    let bin_name = env::var("CARGO_BIN_NAME").unwrap_or_default();
    let crate_name = env::var("CARGO_CRATE_NAME").unwrap_or_default();
    let pkg_name = env::var("CARGO_PKG_NAME").unwrap_or_default();

    // Multiple ways to detect if we're building the worker binary
    let is_building_worker = bin_name == "pdf-worker"
        || crate_name == "pdf-worker"
        || env::var("BUILDING_PDF_WORKER").is_ok()
        || env::args().any(|arg| arg.contains("pdf-worker"));

    eprintln!("BUILD.RS: bin_name={}, crate_name={}, pkg_name={}, is_building_worker={}",
              bin_name, crate_name, pkg_name, is_building_worker);

    // Only respect SKIP_WORKER_EMBED when actually building the worker binary
    if is_building_worker && env::var("SKIP_WORKER_EMBED").is_ok() {
        eprintln!("BUILD.RS: Building worker binary, skipping embed");
        let out_dir = env::var("OUT_DIR").expect("OUT_DIR not set");
        let dummy_path = PathBuf::from(&out_dir).join("dummy-worker");
        fs::write(&dummy_path, b"BUILDING_WORKER").ok();
        println!("cargo:rustc-env=WORKER_BINARY_PATH={}", dummy_path.display());
        return;
    }

    // When building the main library, ignore SKIP_WORKER_EMBED entirely
    if !is_building_worker {
        eprintln!("BUILD.RS: Building main library, will embed worker if found");
    }

    // Only run the embedding logic when building the main library
    let out_dir = env::var("OUT_DIR").expect("OUT_DIR not set");
    let profile = env::var("PROFILE").unwrap_or_else(|_| "debug".to_string());
    let target = env::var("TARGET").unwrap_or_else(|_| {
        // If TARGET is not set, use the host target
        env::var("HOST").unwrap_or_else(|_| "unknown".to_string())
    });
    let host = env::var("HOST").unwrap_or_default();

    // Determine binary name based on OS
    let worker_binary_name = if target.contains("windows") {
        "pdf-worker.exe"
    } else {
        "pdf-worker"
    };

    // Build a list of possible locations where the worker binary might be
    let mut possible_locations = Vec::new();

    // ALWAYS check common target directories first, including the host architecture
    // This is important because even when building natively, the worker might have been
    // built with an explicit --target flag
    let common_targets = vec![
        "aarch64-apple-darwin",
        "x86_64-apple-darwin",
        "x86_64-unknown-linux-gnu",
        "aarch64-unknown-linux-gnu",
        "x86_64-pc-windows-msvc",
        "x86_64-unknown-linux-musl",
    ];

    // Add all common targets first (these are checked first)
    for target_arch in common_targets {
        possible_locations.push(
            PathBuf::from("target").join(target_arch).join(&profile).join(worker_binary_name)
        );
    }

    // Then add the current target if it's not already in the list
    if !target.is_empty() && target != "unknown" {
        let target_location = PathBuf::from("target").join(&target).join(&profile).join(worker_binary_name);
        if !possible_locations.contains(&target_location) {
            possible_locations.push(target_location);
        }
    }

    // Finally add the default directory (when no --target specified)
    // This goes AFTER the target-specific directories
    possible_locations.push(
        PathBuf::from("target").join(&profile).join(worker_binary_name)
    );

    // Add host-specific directory as final fallback
    if !host.is_empty() {
        let host_location = PathBuf::from("target").join(&host).join(&profile).join(worker_binary_name);
        if !possible_locations.contains(&host_location) {
            possible_locations.push(host_location);
        }
    }

    // Find the first existing worker binary
    let worker_src = match possible_locations.into_iter().find(|path| {
        if path.exists() {
            println!("cargo:warning=Found worker binary at: {}", path.display());
            true
        } else {
            false
        }
    }) {
        Some(found_path) => found_path,
        None => {
            // If not found, use the default location and let the error handling below deal with it
            println!("cargo:warning=Worker binary not found in any expected location");
            println!("cargo:warning=Searched locations:");
            println!("cargo:warning=  - target/{}/{}", target, profile);
            println!("cargo:warning=  - target/{}", profile);
            if !host.is_empty() && host != target {
                println!("cargo:warning=  - target/{}/{}", host, profile);
            }
            PathBuf::from("target").join(&profile).join(worker_binary_name)
        }
    };

    let worker_dest_with_ext = if target.contains("windows") {
        PathBuf::from(&out_dir).join("pdf-worker.exe")
    } else {
        PathBuf::from(&out_dir).join("pdf-worker")
    };

    // Check if the worker binary exists
    if !worker_src.exists() {
        // Fallback: If worker binary doesn't exist, create a dummy and skip embedding
        let dummy_path = PathBuf::from(&out_dir).join("dummy-worker");
        fs::write(&dummy_path, b"WORKER_NOT_FOUND").ok();
        println!("cargo:rustc-env=WORKER_BINARY_PATH={}", dummy_path.display());
        println!("cargo:warning=Worker binary not found at {:?}. Build worker first with: SKIP_WORKER_EMBED=1 cargo build --bin pdf-worker", worker_src);
        return;
    }

    // Verify it's a real binary, not a placeholder
    let metadata = fs::metadata(&worker_src)
        .expect(&format!("Failed to get metadata for {:?}", worker_src));

    if metadata.len() < 1000 {
        // This is likely a dummy file, create a proper dummy and warn
        let dummy_path = PathBuf::from(&out_dir).join("dummy-worker");
        fs::write(&dummy_path, b"WORKER_INVALID").ok();
        println!("cargo:rustc-env=WORKER_BINARY_PATH={}", dummy_path.display());
        println!(
            "cargo:warning=Worker binary at {:?} appears to be invalid (size: {} bytes). Please rebuild with: SKIP_WORKER_EMBED=1 cargo build --bin pdf-worker",
            worker_src,
            metadata.len()
        );
        return;
    }

    // Copy the actual worker binary
    fs::copy(&worker_src, &worker_dest_with_ext)
        .expect(&format!("Failed to copy worker binary from {:?} to {:?}", worker_src, worker_dest_with_ext));

    println!("cargo:warning=Successfully embedded worker binary from {:?} (size: {} bytes)", worker_src, metadata.len());

    // Pass the worker binary path to the compiler via environment variable
    println!("cargo:rustc-env=WORKER_BINARY_PATH={}", worker_dest_with_ext.display());
}
