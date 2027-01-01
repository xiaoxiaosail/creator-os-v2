//! Creator OS MCP STDIO sidecar entrypoint.
//!
//! Spawned by an external MCP client over STDIO; bridges the session to the
//! running Creator OS core through the runtime bridge descriptor. This binary
//! holds no business logic and no database connection (docs/06 §2.3, docs/07 §1.3).

use std::io::{self, Write};
use std::path::Path;

use creator_mcp_stdio::{EmptyRegistry, SidecarError};

fn run() -> Result<(), SidecarError> {
    let bridge_path_str = creator_mcp_stdio::resolve_bridge_path();
    let bridge_path = Path::new(&bridge_path_str);
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut input = stdin.lock();
    let mut output = stdout.lock();
    creator_mcp_stdio::run_session(EmptyRegistry, &mut input, &mut output, bridge_path)?;
    Ok(())
}

fn main() {
    if let Err(bridge) = run() {
        // Diagnostics go to stderr only; the bridge token and descriptor contents
        // are never written to logs or the MCP stream (docs/16 §7).
        let _ = writeln!(io::stderr(), "creator-mcp-stdio: {bridge}");
        std::process::exit(1);
    }
}
