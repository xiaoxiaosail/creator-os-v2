//! Exports the tauri-specta TypeScript bindings to apps/desktop/src/ipc/bindings.ts.

use std::path::Path;
use std::process::ExitCode;

use specta_typescript::Typescript;

fn main() -> ExitCode {
    let bindings_path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("src")
        .join("ipc")
        .join("bindings.ts");

    match creator_desktop_lib::builder().export(Typescript::default(), bindings_path) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("failed to export TypeScript bindings: {error}");
            ExitCode::FAILURE
        }
    }
}
