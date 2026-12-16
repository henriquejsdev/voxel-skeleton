//! Dedicated Java-protocol server binary (beta.6.5): a vanilla
//! 1.21.11 client joins with Multiplayer -> Direct Connection.
//!
//! Usage: voxel-server [--port 25565] [--seed 1337] [--view-distance 2]

use std::process::ExitCode;

fn arg_value(name: &str) -> Option<String> {
    let args: Vec<String> = std::env::args().collect();
    args.windows(2).find(|w| w[0] == name).map(|w| w[1].clone())
}

fn main() -> ExitCode {
    let port: u16 = arg_value("--port")
        .and_then(|v| v.parse().ok())
        .unwrap_or(voxel_skeleton::javaproto::DEFAULT_PORT);
    let seed: u64 = arg_value("--seed")
        .and_then(|v| v.parse().ok())
        .unwrap_or(1337);
    let view_distance: i32 = arg_value("--view-distance")
        .and_then(|v| v.parse().ok())
        .unwrap_or(2);
    match voxel_skeleton::javaproto::run_server(seed, port, view_distance) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("voxel-server failed: {e}");
            ExitCode::FAILURE
        }
    }
}
