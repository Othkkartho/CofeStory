#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::PathBuf;

fn parse_db_arg(args: &[String]) -> Option<PathBuf> {
    for i in 0..args.len() {
        if args[i] == "--db"
            && let Some(val) = args.get(i + 1)
            && !val.trim().is_empty()
        {
            return Some(PathBuf::from(val.trim()));
        }
        if let Some(val) = args[i].strip_prefix("--db=")
            && !val.trim().is_empty()
        {
            return Some(PathBuf::from(val.trim()));
        }
    }
    None
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--mcp") {
        let db_override = parse_db_arg(&args);
        if let Err(err) = cofestory_app_lib::run_mcp_stdio_cli(db_override) {
            eprintln!("cofestory-app --mcp error: {err}");
            std::process::exit(1);
        }
        return;
    }

    cofestory_app_lib::run();
}
