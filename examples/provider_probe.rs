//! Isolated verification client. No system defaults, no shell command execution.
#[cfg(windows)]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use native_bridge::host;
    use native_contracts::{
        Action, AppId,
        manifest::Intent,
        runtime::{Catalog, request},
    };
    let mut args = std::env::args().skip(1);
    let command = args.next().ok_or("command required")?;
    let catalog = Catalog::current()?;
    match command.as_str() {
        "disable" | "enable" => {
            catalog.set_enabled("native.peek", command == "enable")?;
            println!(
                "{}",
                serde_json::json!({"enabled": catalog.enabled("native.peek")})
            );
        }
        "hello" | "providers" | "open" | "dispatch" => {
            let action = match command.as_str() {
                "hello" => Action::Hello {},
                "providers" => Action::Providers {
                    intent: Intent::Preview,
                },
                _ => Action::OpenWith {
                    app: AppId::parse("native.peek")?,
                    intent: Intent::Preview,
                    path: args.next().ok_or("expected target path")?,
                },
            };
            let req = request("native.path", action)?;
            let res = if command == "dispatch" {
                host::dispatch(&catalog, &req)?
            } else {
                host::call(&req)?
            };
            println!("{}", serde_json::to_string(&res)?);
        }
        _ => return Err("unsupported probe command".into()),
    }
    Ok(())
}
#[cfg(not(windows))]
fn main() {}
