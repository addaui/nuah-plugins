// SPDX-License-Identifier: Apache-2.0
//! Starts foreign code behind the light wall. It listens on one socket and nowhere else.
#[cfg(target_os = "linux")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use nuah_wall_light::{count_if_asked, Config, Hand};
    use std::os::unix::fs::PermissionsExt;
    use std::path::PathBuf;

    nuah_wall::break_out_if_asked();
    count_if_asked();
    let set = |name: &str, or: &str| std::env::var(name).unwrap_or(or.into());
    let socket = PathBuf::from(set("NUAH_HAND_SOCKET", "/run/hand/hand.sock"));
    let hand = Hand::new(
        Config {
            rooms: set("NUAH_HAND_ROOMS", "/hand/rooms").into(),
            store: set("NUAH_HAND_STORE", "/hand/store").into(),
            program: std::env::current_exe()?,
            shows: ["/usr", "/lib", "/lib64", "/bin", "/etc"]
                .map(PathBuf::from)
                .into_iter()
                .filter(|p| p.exists())
                .collect(),
            files_mb: 64,
            results_mb: 22, // 20 MB of files and an answer
            log_mb: 1,
            reserve_mb: set("NUAH_HAND_RESERVE_MB", "20480").parse()?,
        },
        Box::new(nuah_wall::Light),
    )?;
    let p = hand.proven();
    for (name, _) in p.tried.iter().filter(|(_, held)| !held) {
        eprintln!("nuah-hand: the wall does not hold: {name}");
    }
    let n = p.tried.len();
    eprintln!(
        "nuah-hand: Linux {}, {n} attempts, {}",
        p.kernel,
        if p.holds {
            "the wall holds"
        } else {
            "nothing will be started"
        }
    );
    // a socket of an earlier life would be in the way
    if socket.exists() {
        std::fs::remove_file(&socket)?;
    }
    let listener = std::os::unix::net::UnixListener::bind(&socket)?;
    std::fs::set_permissions(&socket, std::fs::Permissions::from_mode(0o660))?;
    std::sync::Arc::new(hand).serve(listener);
    Ok(())
}
#[cfg(not(target_os = "linux"))]
fn main() {
    eprintln!("nuah-hand runs on Linux only");
    std::process::exit(1)
}
