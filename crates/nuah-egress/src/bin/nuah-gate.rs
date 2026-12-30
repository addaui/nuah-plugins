// SPDX-License-Identifier: Apache-2.0
//! The only way out for foreign code. Rooms reach it at one address; its orders come over a socket no room can see.
use nuah_egress::{Config, Gate, Internet};
use std::os::unix::fs::PermissionsExt;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let set = |name: &str, or: &str| std::env::var(name).unwrap_or(or.into());
    let socket = std::path::PathBuf::from(set("NUAH_GATE_SOCKET", "/run/gate/gate.sock"));
    // the address in the closed network, or the name it has there
    let listen = set("NUAH_GATE_LISTEN", "127.0.0.1");
    let listen = std::net::ToSocketAddrs::to_socket_addrs(&(listen.as_str(), 0))?.next().ok_or("NUAH_GATE_LISTEN names no address")?.ip();
    if listen.is_unspecified() {
        return Err("NUAH_GATE_LISTEN must be the one address rooms reach".into());
    }
    let refuse = set("NUAH_GATE_REFUSE", "").split(',').map(str::trim).filter(|s| !s.is_empty()).map(String::from).collect();
    // without them it works as ever, only no secret can be lent
    let roots = std::fs::read_to_string(set("NUAH_GATE_ROOTS", "/etc/ssl/certs/ca-certificates.crt")).ok();
    let gate = Gate::new(Config { listen, refuse, roots, ..Config::default() }, Box::new(Internet));
    // a socket of an earlier life would be in the way
    if socket.exists() {
        std::fs::remove_file(&socket)?;
    }
    let orders = std::os::unix::net::UnixListener::bind(&socket)?;
    std::fs::set_permissions(&socket, std::fs::Permissions::from_mode(0o660))?;
    eprintln!("nuah-gate: open at {listen}");
    std::sync::Arc::new(gate).serve(orders);
    Ok(())
}
