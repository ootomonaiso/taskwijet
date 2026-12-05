# tbwidget 公開 API リファレンス（開発者向け）

`tbwidget`（`tbwidget/src/lib.rs`）がエクスポートする公開面（`pub` シンボル）をすべて
列挙する。他プロセスがこのエンジンを埋め込む際に使う、crate の呼び出しインターフェース
（関数シグネチャ・入出力の形）に特化したリファレンス。

ユーザー向けの操作・`state.json`/`config.json` の全項目は [`../README.md`](../README.md)
を参照。**値を決める責任は呼び出し側**で、このエンジンは `AppInfo` で渡された設定・パス・
フォールバックに従って `state.json` を描くだけ。

---

## 1. 公開シンボル一覧

```rust
pub use cli::apply_cli_env;
pub use paths::{default_base_dir, Paths};
pub use schema::{color_or, parse_color, Cfg, Pos, StateIn, Widget};

pub type FallbackFn = fn(&Cfg) -> Vec<Widget>;
pub struct AppInfo { /* §2 */ }
pub fn run(info: AppInfo);
```

薄いラッパバイナリ（`tbwidget-runner` 等）は `apply_cli_env(AppInfo) -> AppInfo` を通して
CLI/環境変数の上書きを適用する（§11）。

## 2. `AppInfo` — アプリ定義（ビルダ）

`AppInfo::new(app_id)` で作り、以下のビルダメソッドをチェーンして肉付けする
（いずれも `self` を消費して返す）。

| メソッド | シグネチャ | 既定値 | 効果 |
|---|---|---|---|
| `new` | `fn new(app_id: impl Into<String>) -> Self` | — | 必須。`app_id` が `window_title` の既定にもなる |
| `with_base_dir` | `fn with_base_dir(self, dir: impl Into<PathBuf>) -> Self` | `%APPDATA%\{app_id}` | `config`/`state`/`log` の格納先ディレクトリ |
| `with_file_names` | `fn with_file_names(self, config: &str, state: &str, log: &str) -> Self` | `"config.json"`/`"state.json"`/`"overlay.log"` | `base_dir` 配下のファイル名 |
| `with_config_path` | `fn with_config_path(self, p: impl Into<PathBuf>) -> Self` | なし | `config.json` の絶対パスを個別指定（`base_dir`/`config_name` を上書き） |
| `with_state_path` | `fn with_state_path(self, p: impl Into<PathBuf>) -> Self` | なし | `state.json` の絶対パスを個別指定 |
| `with_log_path` | `fn with_log_path(self, p: impl Into<PathBuf>) -> Self` | なし | ログの絶対パスを個別指定 |
| `with_title` | `fn with_title(self, t: impl Into<String>) -> Self` | `app_id` | ウィンドウタイトル（内部用。画面には出ない） |
| `with_tray` | `fn with_tray(self, tip: &str, emoji: &str, color: &str) -> Self` | `Cfg::default()` の値 | `defaults.tray_tip`/`tray_emoji`/`tray_color` を上書き |
| `with_defaults` | `fn with_defaults(self, cfg: Cfg) -> Self` | `Cfg::default()` | `config.json` 初回生成時の既定値一式を丸ごと差し替え |
| `with_fallback` | `fn with_fallback(self, f: FallbackFn) -> Self` | `None` | `state.json` が無い/空/壊れている時に呼ぶ関数を登録 |
| `with_tray_enabled` | `fn with_tray_enabled(self, enabled: bool) -> Self` | `None`（＝config/既定に従う） | トレイ表示を**config より優先して強制**（`--no-tray` 相当）。既存 config があっても確実に効く |
| `with_http_port` | `fn with_http_port(self, port: u16) -> Self` | `None`（＝config の `http_port`） | ローカル HTTP 制御APIのポートを**config より優先して強制**（`--http-port` 相当）。`0` で無効 |

個別パス指定（`with_*_path`）は `with_base_dir`/`with_file_names` より**優先**される
（`Paths::resolve` が個別指定→base_dir+ファイル名の順で解決）。

**パス解決の優先順位**（`Paths::resolve`、ファイルごとに独立）:
1. `with_config_path`/`with_state_path`/`with_log_path` で個別指定したパス
2. `with_base_dir` で指定したディレクトリ ＋ `with_file_names` のファイル名（既定
   `config.json`/`state.json`/`overlay.log`）
3. いずれも無指定なら `%APPDATA%\{app_id}\{既定ファイル名}`（`default_base_dir`）

## 3. `FallbackFn`

```rust
pub type FallbackFn = fn(&Cfg) -> Vec<Widget>;
```

`state.json` が存在しない・空・パース失敗のときに1回呼ばれ、戻り値の `Widget` 列を
代わりに描画する（例: 内蔵の CPU/MEM 表示に使う）。普通の `fn` ポインタなので
キャプチャ付きクロージャは渡せない — 必要な値は `Cfg`（`extra` 経由のアプリ固有キーを
含む）から読む。

## 4. `run(info: AppInfo)`

```rust
pub fn run(info: AppInfo);
```

- パス解決 → 旧ログ削除 → グローバル状態 `App`（`OnceLock<Mutex<App>>`）を初期化
  → `config.json` を読込（無ければ `defaults` を書き出して使用）→ 初回 `state.json` 読込
  → `engine::run_window(info)` で Win32 メッセージループに入る。
- **戻らない**（プロセス終了まで内部でブロックする）。呼び出し側は別プロセスとして
  spawn するか、このバイナリ自体をアプリの `main()` とする想定。
- **多重起動不可**: app-id ごとの名前付きミューテックスで単一起動に制限される
  （[`../README.md`](../README.md) の「起動・終了」節）。
- `run` を同一プロセス内で複数回・多重に呼ぶことは想定されていない（`APP` は
  `OnceLock` で1個のみ）。

## 5. `Cfg` — 設定（`config.json` の Rust 側表現）

`#[serde(default)]` 付き構造体。JSON との対応・既定値・意味は
[`../README.md`](../README.md) の「設定 config.json」節の表が正（本リファレンスでは
型のみ要約）。

| フィールド | 型 | 既定値 |
|---|---|---|
| `dock` | `String`(`"taskbar"`\|`"free"`) | `"taskbar"` |
| `pos` | `Pos { x: i32, y: i32 }` | `{1500, 1020}` |
| `gap` | `i32` | `8` |
| `auto_width` | `bool` | `true` |
| `width` | `i32` | `200` |
| `value_digits` | `i32` | `3` |
| `layout` | `String`(`"inline"`\|`"stacked"`) | `"inline"` |
| `opacity` | `u8`(0..255) | `235` |
| `bg_color`/`text_color`/`muted_color`/`accent_color` | `String`(`"#RRGGBB"`) | README「設定」節参照 |
| `font_face`/`value_font_size`/`label_font_size`/`font_weight` | `String`/`i32` | `"Segoe UI"`/`13`/`9`/`600` |
| `corner_radius` | `i32` | `8` |
| `align` | `String`(`"left"`\|`"center"`\|`"right"`) | `"center"` |
| `grip_width` | `i32` | `12` |
| `update_interval_ms` | `u32` | `1000` |
| `separator` | `String` | `"   "` |
| `hide_on_fullscreen` | `bool` | `true` |
| `tray_emoji`/`tray_color`/`tray_tip` | `String` | `"📊"`/`"#4C8DEC"`/`"tbwidget"` |
| `tray_enabled` | `bool` | `true`（false でトレイアイコンを出さない＝二重化回避） |
| `http_port` | `u16` | `0`（HTTP 制御API のポート。0=無効。起動時に1回参照） |
| `http_token` | `String` | `""`（空=認証なし/127.0.0.1限定。非空なら `X-Token` か `?t=` 一致が必要） |
| `extra` | `serde_json::Map<String, Value>`（`#[serde(flatten)]`） | `{}` |

`extra` はアプリ固有キー（例: `show_cpu`/`cpu_label`）を未知キーのまま保持する前方互換
フィールド。`Cfg::extra_bool(key, default)` / `Cfg::extra_str(key, default)` で読む
（他に `pub` ヘルパは無い — 型変換は呼び出し側で `serde_json::Value` を直接見る）。

## 6. `Widget` — 表示要素（`state.json` の型付き列）

`#[serde(tag = "type", rename_all = "lowercase")]` の enum。フィールドはすべて
`#[serde(default)]`（省略可）。

| variant | `type` 値 | フィールド |
|---|---|---|
| `Text` | `"text"` | `value: String`, `fg: String` |
| `Chip` | `"chip"` | `label: String`, `value: String`, `fg: String` |
| `Gauge` | `"gauge"` | `label: String`, `value: String`, `ratio: f32`, `fg: String`, `track: String` |
| `Bar` | `"bar"` | `ratio: f32`, `fg: String`, `track: String` |
| `Dot` | `"dot"` | `fg: String` |
| `Icon` | `"icon"` | `glyph: String`, `fg: String` |
| `Spark` | `"spark"` | `values: Vec<f32>`, `fg: String`, `track: String`, `style: String`, `min: Option<f32>`, `max: Option<f32>`, `width: i32` |
| `Sep` | `"sep"` | （無し） |

`Spark` はミニグラフ。`style` は `"line"`（既定）/ `"area"` / `"bars"`。`min`/`max` を
省略するとエンジンが `values` の最小・最大で自動スケールする（CPU% のように固定レンジで
見せたいときは `min:0, max:100` を渡す）。`width` は px 幅、`0` で点数に応じて自動。

`Widget` は `Deserialize` のみ（エンジン内部での消費専用。呼び出し側がこの型を直接構築
して返すのは `FallbackFn` の戻り値としてのみ — その場合は `Serialize` が無いため `state.json`
へ書き出すプロデューサ側〔例: Python〕は独自に同じ JSON 形を素で組み立てる）。

## 7. `StateIn` — `state.json` 全体

```rust
pub struct StateIn {
    pub visible: Option<bool>,
    pub dock: Option<String>,
    pub opacity: Option<f32>,   // 0.0..1.0
    pub widgets: Vec<Widget>,
    pub chips: Vec<ChipIn>,     // 旧スキーマ（後方互換）
}
impl StateIn {
    pub fn into_widgets(self) -> Vec<Widget>;
}
```

`into_widgets()` は `widgets` が非空ならそれを返し、空なら `chips`
（`{label,value,fg}` の旧形式）を `Widget::Chip` へ変換して返す。`ChipIn` 自体は
`pub` エクスポートされていない（`StateIn`/`Widget` 経由でのみ外部から扱う）。

## 8. `Paths` / `default_base_dir`

```rust
pub struct Paths { pub config: PathBuf, pub state: PathBuf, pub log: PathBuf }
pub fn default_base_dir(app_id: &str) -> PathBuf; // %APPDATA%\{app_id}（取得不可ならカレント）
```

`Paths::resolve(...)` 自体は非公開（`AppInfo` 経由でのみ呼ばれる内部実装）。外部から
直接パス解決ロジックを再利用したい場合は `default_base_dir` のみが使える。

## 9. 色ヘルパ

```rust
pub fn parse_color(s: &str, default: u32) -> windows::Win32::Foundation::COLORREF;
pub fn color_or(fg: &str, fallback: COLORREF) -> COLORREF;
```

- `parse_color`: `"#RRGGBB"` を GDI の `COLORREF`（`0x00BBGGRR` 順）へ変換。`#` 無し6桁
  hexも受理。パース失敗時は `default` をそのまま `COLORREF` として返す。
- `color_or`: `fg` が空文字（トリム後）なら `fallback`、そうでなければ `parse_color(fg, fallback.0)`。
  `Widget` の `fg`/`track` が省略時にどの既定色へフォールバックするかはエンジン内部
  （`render.rs`）が `Cfg` の `text_color`/`accent_color`/`muted_color` を使って決める
  （README「state.json」節の「`fg` 省略時」表を参照）。

## 10. 最小の組み込み例

```rust
// Cargo.toml: tbwidget = { path = "../tbwidget" }

fn my_fallback(cfg: &tbwidget::Cfg) -> Vec<tbwidget::Widget> {
    vec![tbwidget::Widget::Chip {
        label: cfg.extra_str("label", "VAL"),
        value: "--".into(),
        fg: String::new(),
    }]
}

fn main() {
    let app = tbwidget::AppInfo::new("MyApp")
        .with_tray("自作ウィジェット", "⚡", "#4C8DEC")
        .with_fallback(my_fallback);
    tbwidget::run(app); // ブロックする
}
```

外部プロセス（Rust 以外でもよい）は `%APPDATA%\MyApp\state.json` に
`{"widgets": [...]}` を原子的に書けば、このバイナリが読んで描画する。

## 11. `apply_cli_env(info: AppInfo) -> AppInfo`

```rust
pub fn apply_cli_env(info: AppInfo) -> AppInfo;
```

環境変数 → CLI 引数の順で `AppInfo` を上書きする（**CLI が最優先**）。ラッパバイナリを
自前で書かずとも、`tbwidget-runner`（ブランド中立ランナー）をそのまま任意アプリ用に
流用できる。独自バイナリでも `run(apply_cli_env(app))` と1行挟むだけでよい。

| CLI | 環境変数 | 上書き対象 |
|---|---|---|
| `--app-id NAME` | `TBWIDGET_APP_ID` | `app_id` |
| `--title T` | `TBWIDGET_TITLE` | `window_title` |
| `--data-dir DIR` | `TBWIDGET_DATA_DIR` | `base_dir` |
| `--config PATH` | `TBWIDGET_CONFIG` | `config_path` |
| `--state PATH` | `TBWIDGET_STATE` | `state_path` |
| `--log PATH` | `TBWIDGET_LOG` | `log_path` |
| `--no-tray`（値を取らない） | `TBWIDGET_NO_TRAY`（`1`/`true`/`yes`/`on`） | `tray_enabled_override = Some(false)` |
| `--http-port N` | `TBWIDGET_HTTP_PORT` | `http_port_override = Some(N)`（ローカル HTTP 制御APIを 127.0.0.1:N で起動） |

HTTP 制御API（エンドポイント・認証）の詳細は [`../README.md`](../README.md) の
「API で制御する（ローカル HTTP）」節を参照。

> `--no-tray`/`TBWIDGET_NO_TRAY` は **config の `tray_enabled` より優先する実行時強制**で、
> 既存の `config.json` に `"tray_enabled": true` があっても確実にトレイを抑止する
> （`config.json` 自体は書き換えない＝次回 `--no-tray` 無しで起動すれば config に従う）。
> Rust から組み込む場合は `AppInfo::with_tray_enabled(false)` が同じ強制上書きになる。
