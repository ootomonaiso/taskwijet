//! tbwidget-runner — 汎用エンジン [`tbwidget`] のブランド中立な単体ランナー。
//!
//! 「何を表示するか」は外部プロデューサ（Python 等）が state.json に書く。
//! このバイナリ自体はアプリ固有の値を一切持たず、CLI/環境変数で差し替えられる
//! 最小限の既定（app-id = `tbwidget`、`%APPDATA%\tbwidget\{config,state,log}.json`）だけを与える。
//!
//! このランナー自体はアプリ固有の内蔵フォールバックを持たない。
//! state.json が無い/空のときは「データ待ち」を示す控えめなプレースホルダを描く。
//!
//! ```text
//! tbwidget-runner
//! tbwidget-runner --app-id MyApp --state C:\myapp\widget.json
//! tbwidget-runner --no-tray        # 別アプリに組み込む等でトレイを出したくない場合
//! ```
#![windows_subsystem = "windows"]

use std::sync::atomic::{AtomicUsize, Ordering};

use tbwidget::{apply_cli_env, AppInfo, Cfg, Widget};

/// プレースホルダのアニメ用フレームカウンタ（フォールバックは毎 tick 呼ばれる）。
static FRAME: AtomicUsize = AtomicUsize::new(0);

/// state.json が無い/空のときのプレースホルダ。
///
/// ただの固定文字だと「生きてるのか」分からず味気ないので、ドットをくるくる回して
/// 「プロデューサからの state.json 待ち」であることを動きで示す。色は書き手の責任に
/// 従い fg 空（= config の `accent_color`/`text_color`）。
fn placeholder(_cfg: &Cfg) -> Vec<Widget> {
    // 回転ドット（4コマ）。tick ごとに 1 コマ進む。
    const SPINNER: [&str; 4] = ["◐", "◓", "◑", "◒"];
    let frame = FRAME.fetch_add(1, Ordering::Relaxed) % SPINNER.len();
    vec![
        Widget::Icon { glyph: SPINNER[frame].into(), fg: String::new() },
        Widget::Text { value: "state.json 待ち".into(), fg: String::new() },
    ]
}

fn runner_defaults() -> Cfg {
    let mut cfg = Cfg::default();
    cfg.tray_tip = "tbwidget".into();
    cfg.tray_emoji = "▦".into();
    cfg
}

fn main() {
    let app = AppInfo::new("tbwidget")
        .with_title("tbwidget-runner")
        .with_defaults(runner_defaults())
        .with_fallback(placeholder);

    let app = apply_cli_env(app);
    tbwidget::run(app);
}
