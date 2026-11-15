use std::path::PathBuf;

use agy_launcher_lib::app::AppState;
use agy_launcher_lib::catalog::{
    CatalogSource, build_catalog, deserialize_cache, load_catalog_from_cache, parse_help_choices,
    parse_models_tsv, serialize_cache,
};
use agy_launcher_lib::command::{
    build_agy_args, build_pwsh_script, build_wt_args, encode_utf16le_base64,
};
use agy_launcher_lib::config::{AppConfig, DataPaths, atomic_write_file, load_config};

fn make_temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("agy_launcher_it_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

#[test]
fn test_end_to_end_dynamic_catalog_config_and_command_generation() {
    let dir = make_temp_dir("e2e");
    let config_path = dir.join("agy-launcher.ini");
    let cache_path = dir.join("agy-models.cache");

    let live_models_output = "\
Fetching available models...
gemini-5-next-low\tGemini 5 Next (Low)
gemini-5-next-ultra\tGemini 5 Next (Ultra)
gemini-pro-orchestrator-g1-pro\tOrchestrator (Argon)
";
    let live_help_output = "\
  --effort   Reasoning effort for the current CLI session (low|medium|high|xhigh|max|ultra)
  --mode     Set the agent execution mode (accept-edits, auto, plan)
";

    let entries = parse_models_tsv(live_models_output);
    let (efforts, modes) = parse_help_choices(live_help_output);
    let cache_str = serialize_cache(&entries, &efforts, &modes, 1_800_000_000);
    atomic_write_file(&cache_path, &cache_str).expect("write cache");

    let loaded_cache = deserialize_cache(&std::fs::read_to_string(&cache_path).expect("read"))
        .expect("parse cache");
    assert_eq!(loaded_cache.models.len(), 2);
    assert_eq!(loaded_cache.models[0].base_name, "Gemini 5 Next");
    assert_eq!(loaded_cache.models[0].efforts.len(), 2);
    assert_eq!(loaded_cache.models[0].efforts[1].label, "Ultra");

    let paths = DataPaths {
        config_path: config_path.clone(),
        cache_path: cache_path.clone(),
        using_fallback_dir: false,
    };
    let mut cfg = AppConfig::default();
    cfg.push_workspace("C:\\Work\\semi;colon");
    let mut state = AppState::new(cfg, load_catalog_from_cache(&cache_path), paths);
    state.select_model(0);
    state.selected_effort_idx = 1; // Ultra
    state.selected_mode_idx = 3; // plan
    state.sandbox = true;
    state.dangerously_skip_permissions = true;

    state
        .save_config("C:\\Work\\semi;colon")
        .expect("save config");

    // 再起動時: dangerously_skip_permissions は保存・復元されないこと（常に false）
    let reloaded_cfg = load_config(&config_path);
    assert_eq!(reloaded_cfg.workspaces[0], "C:\\Work\\semi;colon");
    assert_eq!(reloaded_cfg.last_model, "Gemini 5 Next");
    assert_eq!(reloaded_cfg.last_effort, "Ultra");
    assert!(reloaded_cfg.sandbox);

    let reloaded_state = AppState::new(
        reloaded_cfg,
        load_catalog_from_cache(&cache_path),
        DataPaths {
            config_path: config_path.clone(),
            cache_path: cache_path.clone(),
            using_fallback_dir: false,
        },
    );
    assert!(!reloaded_state.dangerously_skip_permissions);

    let spec = reloaded_state
        .build_launch_spec("C:\\Work\\semi;colon")
        .expect("launch spec");
    assert_eq!(spec.model_id, "gemini-5-next-ultra");
    assert_eq!(spec.effort, None);
    let args = build_agy_args(&spec).expect("args");
    assert_eq!(
        args,
        vec![
            "--model",
            "gemini-5-next-ultra",
            "--mode",
            "plan",
            "--sandbox"
        ]
    );

    let script = build_pwsh_script("C:\\agy\\agy.exe", &args, Some(&spec.workspace));
    let b64 = encode_utf16le_base64(&script);
    let wt_args = build_wt_args(&spec.workspace, "pwsh.exe", &b64, false);
    assert!(!wt_args.contains(&"-d".to_string()));
    assert!(wt_args.contains(&"-EncodedCommand".to_string()));

    // Catalog 再ビルドテスト（Liveソース）
    let live_cat = build_catalog(&entries, efforts, modes, 1_800_000_000, CatalogSource::Live);
    assert!(!live_cat.is_expired(1_800_000_100));
    assert!(live_cat.is_expired(1_800_050_000));

    let _ = std::fs::remove_dir_all(&dir);
}
