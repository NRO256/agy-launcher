#![cfg_attr(not(test), windows_subsystem = "windows")]

use agy_launcher_lib::config::resolve_data_paths;
use agy_launcher_lib::gui::{run_gui, show_fatal_error};
use agy_launcher_lib::process::execute_refresh_cache_worker;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--refresh-cache") {
        let paths = resolve_data_paths();
        if execute_refresh_cache_worker(&paths.cache_path).is_err() {
            std::process::exit(1);
        }
        return;
    }

    std::panic::set_hook(Box::new(|info| {
        let msg = format!("予期しないエラーが発生しました:\n{info}");
        show_fatal_error("agy-launcher 異常終了", &msg);
    }));

    if let Err(err) = run_gui() {
        show_fatal_error("agy-launcher 起動エラー", &err);
        std::process::exit(1);
    }
}
