#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Until the native sign-in flow is ready, never import a Web session implicitly.
    cirroport::run(None)
}
