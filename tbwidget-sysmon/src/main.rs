//! tbwidget-sysmon — 汎用エンジン [`tbwidget`] を使った「すぐ使える」システムモニタ。
//!
//! 外部プロデューサ（state.json の書き手）を用意しなくても、ダウンロードして起動するだけで
//! タスクバーに CPU / RAM / ネットワーク / 時計 / バッテリーを表示する。表示内容は
//! `FallbackFn`（state.json が無いときに毎 tick 呼ばれる関数）として実装しており、
//! sysinfo で取得した値を型付き [`Widget`] に組み立ててエンジンへ渡すだけ。
//!
//! 表示項目は config.json の追加キーで切り替えられる（既定は全部オン）:
//! `show_clock` / `show_cpu` / `cpu_spark` / `show_ram` / `show_net` / `show_battery`、
//! ラベルは `cpu_label` / `ram_label`。
//!
//! ```text
//! tbwidget-sysmon
//! tbwidget-sysmon --no-tray     # 別のトレイ常駐アプリと併用する場合
//! ```
#![windows_subsystem = "windows"]

use std::sync::{Mutex, OnceLock};
use std::time::Instant;

use sysinfo::{Networks, System};
use tbwidget::{apply_cli_env, AppInfo, Cfg, Widget};
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::SystemInformation::GetLocalTime;

/// CPU 履歴（spark 用）の保持点数。
const HIST: usize = 32;

/// 計測のための永続状態（`FallbackFn` は `fn` ポインタでキャプチャを持てないため static に置く）。
struct Mon {
    sys: System,
    nets: Networks,
    cpu_hist: Vec<f32>,
    last: Option<Instant>,
    /// 初回 tick はネット差分が当てにならないので一度ならす。
    primed: bool,
}

static MON: OnceLock<Mutex<Mon>> = OnceLock::new();

fn mon() -> &'static Mutex<Mon> {
    MON.get_or_init(|| {
        Mutex::new(Mon {
            sys: System::new(),
            nets: Networks::new_with_refreshed_list(),
            cpu_hist: Vec::new(),
            last: None,
            primed: false,
        })
    })
}

/// 使用率を緑→橙→赤に色分け。
fn color_for(pct: f32) -> &'static str {
    if pct >= 85.0 {
        "#E24C4C"
    } else if pct >= 60.0 {
        "#E8A33D"
    } else {
        "#3BA55D"
    }
}

/// バイト/秒を短い単位表記に（例: 1.4M / 820K / 64B）。
fn human_rate(bps: f64) -> String {
    const K: f64 = 1024.0;
    if bps >= K * K {
        format!("{:.1}M", bps / K / K)
    } else if bps >= K {
        format!("{:.0}K", bps / K)
    } else {
        format!("{:.0}B", bps)
    }
}

fn now_hhmm() -> String {
    let st = unsafe { GetLocalTime() };
    format!("{:02}:{:02}", st.wHour, st.wMinute)
}

/// バッテリ残量(%)と充電中フラグ。バッテリの無い機器では `None`。
fn battery() -> Option<(u32, bool)> {
    let mut st = SYSTEM_POWER_STATUS::default();
    let ok = unsafe { GetSystemPowerStatus(&mut st) };
    if ok.is_ok() && st.BatteryLifePercent <= 100 {
        Some((st.BatteryLifePercent as u32, st.ACLineStatus == 1))
    } else {
        None
    }
}

/// state.json が無いときに毎 tick 呼ばれ、現在のシステム状態を Widget 列として返す。
fn sysmon(cfg: &Cfg) -> Vec<Widget> {
    // --- 計測（ロック内で済ませ、必要な値だけ取り出す） ---
    let (cpu, cpu_hist, mem_pct, rx_rate, tx_rate, primed) = {
        let mut m = mon().lock().unwrap();
        m.sys.refresh_cpu_usage();
        m.sys.refresh_memory();
        m.nets.refresh();

        let now = Instant::now();
        let dt = m
            .last
            .map(|l| now.duration_since(l).as_secs_f64())
            .unwrap_or(1.0)
            .max(0.001);
        m.last = Some(now);

        let cpu = m.sys.global_cpu_usage();
        m.cpu_hist.push(cpu);
        if m.cpu_hist.len() > HIST {
            let excess = m.cpu_hist.len() - HIST;
            m.cpu_hist.drain(0..excess);
        }

        let used = m.sys.used_memory() as f64;
        let total = m.sys.total_memory() as f64;
        let mem_pct = if total > 0.0 {
            (used / total * 100.0) as f32
        } else {
            0.0
        };

        let (mut rx, mut tx) = (0u64, 0u64);
        for (_name, data) in &m.nets {
            rx += data.received();
            tx += data.transmitted();
        }

        let primed = m.primed;
        m.primed = true;
        (
            cpu,
            m.cpu_hist.clone(),
            mem_pct,
            rx as f64 / dt,
            tx as f64 / dt,
            primed,
        )
    };

    // --- 表示要素の組み立て（色の判断もここ＝書き手の責任） ---
    let mut out: Vec<Widget> = Vec::new();

    if cfg.extra_bool("show_clock", true) {
        out.push(Widget::Text { value: now_hhmm(), fg: String::new() });
        out.push(Widget::Sep);
    }

    if cfg.extra_bool("show_cpu", true) {
        out.push(Widget::Chip {
            label: cfg.extra_str("cpu_label", "CPU"),
            value: format!("{:.0}%", cpu),
            fg: color_for(cpu).into(),
        });
        if cfg.extra_bool("cpu_spark", true) {
            out.push(Widget::Spark {
                values: cpu_hist,
                fg: color_for(cpu).into(),
                track: String::new(),
                style: "area".into(),
                min: Some(0.0),
                max: Some(100.0),
                width: 0,
            });
        }
        out.push(Widget::Sep);
    }

    if cfg.extra_bool("show_ram", true) {
        out.push(Widget::Gauge {
            label: cfg.extra_str("ram_label", "RAM"),
            value: format!("{:.0}%", mem_pct),
            ratio: mem_pct / 100.0,
            fg: color_for(mem_pct).into(),
            track: String::new(),
        });
        out.push(Widget::Sep);
    }

    if cfg.extra_bool("show_net", true) && primed {
        out.push(Widget::Chip { label: "↓".into(), value: human_rate(rx_rate), fg: String::new() });
        out.push(Widget::Chip { label: "↑".into(), value: human_rate(tx_rate), fg: String::new() });
        out.push(Widget::Sep);
    }

    if cfg.extra_bool("show_battery", true) {
        if let Some((pct, charging)) = battery() {
            let glyph = if charging { "⚡" } else { "🔋" };
            let fg = if pct <= 15 && !charging { "#E24C4C" } else { "" };
            out.push(Widget::Chip {
                label: glyph.into(),
                value: format!("{}%", pct),
                fg: fg.into(),
            });
            out.push(Widget::Sep);
        }
    }

    // 末尾の区切り線は不要なので落とす。
    while matches!(out.last(), Some(Widget::Sep)) {
        out.pop();
    }
    out
}

fn sysmon_defaults() -> Cfg {
    let mut cfg = Cfg::default();
    cfg.tray_tip = "System Monitor (tbwidget)".into();
    cfg.tray_emoji = "📊".into();
    cfg
}

fn main() {
    let app = AppInfo::new("tbwidget-sysmon")
        .with_title("tbwidget-sysmon")
        .with_defaults(sysmon_defaults())
        .with_fallback(sysmon);
    let app = apply_cli_env(app);
    tbwidget::run(app);
}
