//! CLI 引数・環境変数による [`AppInfo`] の上書き（薄いバイナリ間で共有する）。
//!
//! これにより `tbwidget` をラップするどのバイナリも、同じフラグ／環境変数で
//! パス・app-id・トレイ有無を差し替えられる。CLI が環境変数より優先。
//!
//! | CLI | 環境変数 | 意味 |
//! |---|---|---|
//! | `--app-id NAME` | `TBWIDGET_APP_ID` | ベースフォルダ名・クラス・単一起動キーの基 |
//! | `--title T`     | `TBWIDGET_TITLE`   | ウィンドウタイトル（内部用） |
//! | `--data-dir DIR`| `TBWIDGET_DATA_DIR`| ベースディレクトリ |
//! | `--config PATH` | `TBWIDGET_CONFIG`  | config.json の絶対パス |
//! | `--state PATH`  | `TBWIDGET_STATE`   | state.json の絶対パス |
//! | `--log PATH`    | `TBWIDGET_LOG`     | ログの絶対パス |
//! | `--no-tray`     | `TBWIDGET_NO_TRAY` | トレイアイコンを出さない（config より優先する実行時強制。ファイルは書き換えない） |
//! | `--http-port N` | `TBWIDGET_HTTP_PORT` | ローカル HTTP 制御APIを 127.0.0.1:N で起動（config より優先） |

use std::path::PathBuf;

use crate::AppInfo;

/// 環境変数 → CLI の順で上書きを適用する（CLI が最優先）。
///
/// 真偽フラグ環境変数（`TBWIDGET_NO_TRAY`）は、`1`/`true`/`yes`/`on`（大小無視）を
/// 真とみなす。空文字・`0`・未設定は無効。
pub fn apply_cli_env(mut app: AppInfo) -> AppInfo {
    // --- 環境変数 ---
    if let Ok(v) = std::env::var("TBWIDGET_APP_ID") {
        app.app_id = v;
    }
    if let Ok(v) = std::env::var("TBWIDGET_TITLE") {
        app.window_title = v;
    }
    if let Ok(v) = std::env::var("TBWIDGET_DATA_DIR") {
        app.base_dir = Some(PathBuf::from(v));
    }
    if let Ok(v) = std::env::var("TBWIDGET_CONFIG") {
        app.config_path = Some(PathBuf::from(v));
    }
    if let Ok(v) = std::env::var("TBWIDGET_STATE") {
        app.state_path = Some(PathBuf::from(v));
    }
    if let Ok(v) = std::env::var("TBWIDGET_LOG") {
        app.log_path = Some(PathBuf::from(v));
    }
    if std::env::var("TBWIDGET_NO_TRAY").map(|v| is_truthy(&v)).unwrap_or(false) {
        app.tray_enabled_override = Some(false);
    }
    if let Ok(v) = std::env::var("TBWIDGET_HTTP_PORT") {
        if let Ok(p) = v.trim().parse::<u16>() {
            app.http_port_override = Some(p);
        }
    }

    // --- CLI 引数（`--key value` と、値を取らない `--no-tray`）---
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut i = 0;
    while i < args.len() {
        let key = args[i].as_str();
        let val = args.get(i + 1).cloned();
        let mut took = false; // 次の引数を値として消費したか
        match key {
            "--app-id" => took = set(&mut app.app_id, val),
            "--title" => took = set(&mut app.window_title, val),
            "--data-dir" => took = set_path(&mut app.base_dir, val),
            "--config" => took = set_path(&mut app.config_path, val),
            "--state" => took = set_path(&mut app.state_path, val),
            "--log" => took = set_path(&mut app.log_path, val),
            "--no-tray" => app.tray_enabled_override = Some(false),
            "--http-port" => {
                if let Some(v) = val.as_ref().and_then(|s| s.trim().parse::<u16>().ok()) {
                    app.http_port_override = Some(v);
                    took = true;
                }
            }
            _ => {}
        }
        i += if took { 2 } else { 1 };
    }
    app
}

fn is_truthy(v: &str) -> bool {
    matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "true" | "yes" | "on")
}

fn set(dst: &mut String, val: Option<String>) -> bool {
    match val {
        Some(v) => {
            *dst = v;
            true
        }
        None => false,
    }
}

fn set_path(dst: &mut Option<PathBuf>, val: Option<String>) -> bool {
    match val {
        Some(v) => {
            *dst = Some(PathBuf::from(v));
            true
        }
        None => false,
    }
}
