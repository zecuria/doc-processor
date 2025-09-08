use once_cell::sync::Lazy;
use std::path::PathBuf;
use std::fs;

// Include the worker binary from the path set by build.rs
// This will be resolved at compile time to the actual path
const WORKER_BINARY: &[u8] = include_bytes!(env!("WORKER_BINARY_PATH"));

// Lazy static to store the extracted worker binary path
pub static WORKER_BINARY_PATH: Lazy<Result<PathBuf, String>> = Lazy::new(|| {
    extract_worker_binary()
});


pub fn extract_worker_binary() -> Result<PathBuf, String> {
    // Check if we have a valid worker binary embedded
    if WORKER_BINARY == b"BUILDING_WORKER" {
        return Err(
            "Worker binary not embedded (found placeholder). Please rebuild after running: cargo build --bin pdf-worker".to_string()
        );
    }

    // Check if the binary looks valid (has some minimum size)
    if WORKER_BINARY.len() < 1000 {
        return Err(
            format!("Worker binary appears invalid (size: {} bytes). Please rebuild with: cargo build --bin pdf-worker", WORKER_BINARY.len())
        );
    }

    // Get temp directory for this process
    let temp_dir = std::env::temp_dir();
    let process_id = std::process::id();

    // Create a unique directory for this process
    let worker_dir = temp_dir.join(format!("pdf-worker-{}", process_id));
    fs::create_dir_all(&worker_dir)
        .map_err(|e| format!("Failed to create worker directory: {}", e))?;

    // Determine binary name based on OS
    #[cfg(windows)]
    let binary_name = "pdf-worker.exe";
    #[cfg(not(windows))]
    let binary_name = "pdf-worker";

    let worker_path = worker_dir.join(binary_name);

    // Write the embedded binary to the temp location
    fs::write(&worker_path, WORKER_BINARY)
        .map_err(|e| format!("Failed to write worker binary: {}", e))?;

    // Make it executable on Unix systems
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = fs::metadata(&worker_path)
            .map_err(|e| format!("Failed to get permissions: {}", e))?
            .permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&worker_path, perms)
            .map_err(|e| format!("Failed to set executable permission: {}", e))?;
    }

    Ok(worker_path)
}

// Cleanup function to remove extracted binary
pub fn cleanup_worker_binary() {
    if let Ok(ref path) = *WORKER_BINARY_PATH {
        if let Some(parent) = path.parent() {
            let _ = fs::remove_dir_all(parent);
        }
    }
}
