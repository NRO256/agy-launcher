use std::path::PathBuf;

use agy_launcher_lib::app::{ActiveTab, AppState};
use agy_launcher_lib::catalog::{
    CatalogSource, build_catalog, deserialize_cache, load_catalog_from_cache, parse_help_choices,
    parse_models_tsv, serialize_cache,
};
use agy_launcher_lib::command::{
    LaunchTarget, build_agy_args, build_preview_command, build_pwsh_script, build_wt_args,
    encode_utf16le_base64,
};
use agy_launcher_lib::config::{AppConfig, DataPaths, atomic_write_file, load_config};
use agy_launcher_lib::maintenance::{
    MaintenanceOpKind, MaintenanceOpResult, strip_ansi_and_normalize_newlines,
};
use agy_launcher_lib::plugin::json::{parse_plugin_list_json, parse_plugin_validate_json};
use agy_launcher_lib::plugin::validate::build_plugin_cli_args;
use agy_launcher_lib::plugin::{PluginListState, PluginOpKind};
use agy_launcher_lib::process::{find_executable, run_command_capture_exit};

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

#[test]
fn test_end_to_end_plugin_parsing_validation_state_and_capture_exit() {
    let dir = make_temp_dir("plugin_e2e");
    let config_path = dir.join("agy-launcher.ini");
    let cache_path = dir.join("agy-models.cache");
    let paths = DataPaths {
        config_path,
        cache_path: cache_path.clone(),
        using_fallback_dir: false,
    };

    let mut state = AppState::new(
        AppConfig::default(),
        load_catalog_from_cache(&cache_path),
        paths,
    );
    assert_eq!(state.active_tab, ActiveTab::Launch);
    assert_eq!(state.plugin_list_state, PluginListState::Idle);
    assert!(!state.plugin_loaded_once);

    let list_json = r#"[
      {
        "name": "gdocs",
        "enabled": true,
        "version": "0.0.10",
        "path": "C:\\plugins\\gdocs",
        "skills": ["gdocs"]
      },
      {
        "name": "gdrive",
        "enabled": false,
        "version": "0.0.12",
        "path": "C:\\plugins\\gdrive",
        "skills": ["gdrive"],
        "rules": ["drive-rule"]
      }
    ]"#;
    let parsed = parse_plugin_list_json(list_json).expect("list json");
    state.apply_plugin_list_result(Ok(parsed));
    assert!(state.plugin_loaded_once);
    assert_eq!(
        state.selected_plugin().map(|p| p.name.as_str()),
        Some("gdocs")
    );

    // 選択切り替え後に再取得しても選択状態が復元されること
    state.select_plugin_by_index(Some(1));
    assert_eq!(
        state.selected_plugin().map(|p| p.name.as_str()),
        Some("gdrive")
    );
    assert!(state.plugin_detail_text.contains("[無効]"));
    assert!(state.plugin_detail_text.contains("drive-rule"));

    let reloaded = parse_plugin_list_json(list_json).expect("reloaded list");
    state.apply_plugin_list_result(Ok(reloaded));
    assert_eq!(state.selected_plugin_index(), Some(1));

    // validate JSON（警告あり・エラーなし）を反映して詳細テキストへ統合表示
    let validate_json = r#"{
      "dir": "C:\\plugins\\gdrive",
      "manifest": "plugin.json",
      "name": "gdrive",
      "agentPluginsSpec": false,
      "components": { "skills": 1, "rules": 1, "hooks": 0, "mcpServers": 0, "agents": 0, "sidecars": 0 },
      "findings": [
        { "severity": "warning", "file": "SKILL.md", "message": "size warning" }
      ]
    }"#;
    let report = parse_plugin_validate_json(validate_json).expect("validate report");
    state.last_validate_report = Some(report);
    state.refresh_plugin_detail_text();
    assert!(state.plugin_detail_text.contains("直近の検証結果:"));
    assert!(
        state
            .plugin_detail_text
            .contains("[警告] (SKILL.md) size warning")
    );

    // CLI 引数構築と入力サニタイズ
    assert_eq!(
        build_plugin_cli_args(PluginOpKind::Enable, "gdrive").unwrap(),
        vec!["plugin", "enable", "gdrive"]
    );
    assert!(build_plugin_cli_args(PluginOpKind::Install, "--help").is_err());
    assert!(build_plugin_cli_args(PluginOpKind::Uninstall, "../evil").is_err());

    // run_command_capture_exit による非 0 終了 + stdout/stderr 回収
    let cmd = find_executable("cmd.exe").expect("cmd.exe");
    let out = run_command_capture_exit(
        &cmd,
        &[
            "/C",
            "echo plugin_stdout & echo plugin_stderr 1>&2 & exit /B 1",
        ],
        5_000,
    )
    .expect("capture exit");
    assert_eq!(out.exit_code, Some(1));
    assert!(!out.success);
    assert!(out.stdout.contains("plugin_stdout"));
    assert!(out.stderr.contains("plugin_stderr"));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn test_end_to_end_maintenance_tab_state_commands_and_output_formatting() {
    let dir = make_temp_dir("maintenance_e2e");
    let config_path = dir.join("agy-launcher.ini");
    let cache_path = dir.join("agy-models.cache");
    let paths = DataPaths {
        config_path,
        cache_path: cache_path.clone(),
        using_fallback_dir: false,
    };

    let mut state = AppState::new(
        AppConfig::default(),
        load_catalog_from_cache(&cache_path),
        paths,
    );

    // 3タブ循環（順方向・逆方向）
    assert_eq!(state.active_tab, ActiveTab::Launch);
    assert_eq!(state.active_tab.next(), ActiveTab::Plugins);
    assert_eq!(state.active_tab.next().next(), ActiveTab::Maintenance);
    assert_eq!(state.active_tab.prev(), ActiveTab::Maintenance);

    // 管理タブへ切替・実行中状態・結果反映・クリア
    state.active_tab = ActiveTab::Maintenance;
    assert_eq!(state.format_persistent_status(), "管理: 準備完了");

    let ops = [
        (MaintenanceOpKind::CliUpdate, "agy update", true),
        (MaintenanceOpKind::ServerStatus, "agy server status", false),
        (MaintenanceOpKind::ServerStart, "agy server start", false),
        (MaintenanceOpKind::ServerStop, "agy server stop", true),
        (
            MaintenanceOpKind::RemoteControlStatus,
            "agy remote-control status",
            false,
        ),
        (
            MaintenanceOpKind::RemoteControlStart,
            "agy remote-control start",
            true,
        ),
        (
            MaintenanceOpKind::RemoteControlStop,
            "agy remote-control stop",
            true,
        ),
        (
            MaintenanceOpKind::ConversationsCleanDryRun,
            "agy conversations clean --older-than 30d --keep-recent 10 --dry-run",
            false,
        ),
        (
            MaintenanceOpKind::ConversationsCleanExecute,
            "agy conversations clean --older-than 30d --keep-recent 10 --yes",
            true,
        ),
        (
            MaintenanceOpKind::ConversationsCompactDryRun,
            "agy conversations compact --dry-run",
            false,
        ),
        (
            MaintenanceOpKind::ConversationsCompactExecute,
            "agy conversations compact --yes",
            true,
        ),
        (
            MaintenanceOpKind::ConversationsDeleteBackupsDryRun,
            "agy conversations compact --delete-backups --dry-run",
            false,
        ),
        (
            MaintenanceOpKind::ConversationsDeleteBackupsExecute,
            "agy conversations compact --delete-backups --yes",
            true,
        ),
    ];

    for (op, expected_cmd, needs_confirm) in ops {
        assert_eq!(op.command_preview(), expected_cmd);
        assert_eq!(op.requires_confirmation(), needs_confirm);
        assert_eq!(op.confirm_prompt().is_some(), needs_confirm);
    }

    state.maintenance_busy = true;
    state.maintenance_running_op = Some(MaintenanceOpKind::ConversationsCleanDryRun);
    assert!(state.is_any_operation_busy());
    assert!(
        state
            .format_persistent_status()
            .contains("古い会話の削除（プレビュー）を実行中")
    );

    let res = MaintenanceOpResult {
        op: MaintenanceOpKind::ConversationsCleanDryRun,
        success: true,
        exit_code: Some(0),
        summary: "古い会話の削除（プレビュー）が完了しました".to_string(),
        raw_output: "\x1b[36mWould delete 2 conversations (4.5 MB)\x1b[0m\nKept 10 recent.\n"
            .to_string(),
    };
    state.apply_maintenance_result(res);
    assert!(!state.is_any_operation_busy());
    assert!(state.maintenance_output_text.contains("[成功]"));
    assert!(
        state
            .maintenance_output_text
            .contains("Would delete 2 conversations (4.5 MB)\r\nKept 10 recent.")
    );
    assert!(!state.maintenance_output_text.contains('\x1b'));

    let clean_ansi = strip_ansi_and_normalize_newlines("\x1b[1;31mError\x1b[0m\r\ndetail\n");
    assert_eq!(clean_ansi, "Error\r\ndetail");

    state.clear_maintenance_output();
    assert!(state.last_maintenance_result.is_none());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn test_end_to_end_launch_targets_and_remote_options_roundtrip() {
    let dir = make_temp_dir("launch_targets_e2e");
    let config_path = dir.join("agy-launcher.ini");
    let cache_path = dir.join("agy-models.cache");

    // 1. リモートエージェント + Web UI (--hub) + リモートプロジェクト名の INI 往復
    let mut state = AppState::new(
        AppConfig::default(),
        load_catalog_from_cache(&cache_path),
        DataPaths {
            config_path: config_path.clone(),
            cache_path: cache_path.clone(),
            using_fallback_dir: false,
        },
    );
    state.launch_target = LaunchTarget::WebHub;
    state.remote_agent = true;
    state.remote_project = "my-cloud-proj".to_string();
    state.continue_session = true;
    state.save_config("").expect("save remote hub config");

    let reloaded = AppState::new(
        load_config(&config_path),
        load_catalog_from_cache(&cache_path),
        DataPaths {
            config_path: config_path.clone(),
            cache_path: cache_path.clone(),
            using_fallback_dir: false,
        },
    );
    assert_eq!(reloaded.launch_target, LaunchTarget::WebHub);
    assert!(reloaded.remote_agent);
    assert_eq!(reloaded.remote_project, "my-cloud-proj");
    assert!(reloaded.continue_session);
    assert!(!reloaded.requires_local_workspace());

    // ワークスペース空文字でもリモート起動仕様とプレビューが生成できること
    let spec = reloaded.build_launch_spec("").expect("remote hub spec");
    let args = build_agy_args(&spec).expect("remote hub args");
    assert!(args.contains(&"--hub".to_string()));
    assert!(args.contains(&"--remote-agent".to_string()));
    assert!(args.contains(&"--project".to_string()));
    assert!(args.contains(&"my-cloud-proj".to_string()));
    assert!(args.contains(&"--continue".to_string()));
    let preview = build_preview_command(&spec).expect("preview");
    assert!(preview.starts_with("agy --hub "));

    // 2. Agent View（ワークスペース不要・モデル引数なし）の往復
    let mut av_state = reloaded;
    av_state.launch_target = LaunchTarget::AgentView;
    av_state.remote_agent = false;
    av_state.save_config("").expect("save agentview config");

    let av_reloaded = AppState::new(
        load_config(&config_path),
        load_catalog_from_cache(&cache_path),
        DataPaths {
            config_path: config_path.clone(),
            cache_path: cache_path.clone(),
            using_fallback_dir: false,
        },
    );
    assert_eq!(av_reloaded.launch_target, LaunchTarget::AgentView);
    assert!(!av_reloaded.requires_local_workspace());
    let av_spec = av_reloaded.build_launch_spec("").expect("agentview spec");
    assert_eq!(
        build_agy_args(&av_spec).expect("av args"),
        vec!["agentview"]
    );

    // 3. ローカル通常チャット + リモートコントロール有効の往復
    let mut rc_state = av_reloaded;
    rc_state.launch_target = LaunchTarget::Chat;
    rc_state.remote_agent = false;
    rc_state.remote_control = true;
    rc_state
        .save_config("C:\\Antigravity")
        .expect("save remote control config");

    let rc_reloaded = AppState::new(
        load_config(&config_path),
        load_catalog_from_cache(&cache_path),
        DataPaths {
            config_path,
            cache_path,
            using_fallback_dir: false,
        },
    );
    assert_eq!(rc_reloaded.launch_target, LaunchTarget::Chat);
    assert!(rc_reloaded.remote_control);
    assert!(rc_reloaded.requires_local_workspace());
    let rc_spec = rc_reloaded
        .build_launch_spec("C:\\Antigravity")
        .expect("rc spec");
    let rc_args = build_agy_args(&rc_spec).expect("rc args");
    assert!(rc_args.contains(&"--remote-control".to_string()));

    let _ = std::fs::remove_dir_all(&dir);
}
