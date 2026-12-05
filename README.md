# tbwidget — 汎用タスクバー追従ウィジェット描画エンジン（Windows）

Windows のタスクバー上（トレイの左）に、最前面レイヤードウィンドウを重ねて追従描画する
“埋め込み風”オーバーレイ。Rust（`windows` crate）製の **単一 exe・ランタイム DLL 不要**。

```
┌─ taskbar ───────────────────────────────────────────────┐
│ ⊞  🔍            … (ここに tbwidget) …     ▲ 🔊 📶 🕐 │
└──────────────────────────────────────────────▲──────────┘
          “トレイの左” に貼り付いて追従 ─────────┘
```

このエンジンは「**何を表示するか**」を一切知りません。表示内容は外部プロセス（Python でも
何でも）が **`state.json`（型付き要素列）** に書き、本エンジンは読んで描くだけ、という
責任分離です。アプリ固有の値（パス・名前・配色・フォールバック）は呼び出し側が注入します。

```
[値を決める人(例: Python)] --(state.json を書く)--> [tbwidget が読んで描画]
         “何を” の責任                                  “どう描くか” の責任
```

だから同じ exe が、環境センサにも・ビルド状況にも・株価にも・猫の機嫌にもなれます。

Rust から埋め込む際の公開関数・型のシグネチャ単位リファレンスは
[`docs/API.md`](docs/API.md) を参照。

## すぐ使う: システムモニタ（`tbwidget-sysmon`）

外部プロデューサを書かなくても、`tbwidget-sysmon.exe` を起動するだけで、タスクバーに
**時計 / CPU（使用率＋ミニグラフ）/ RAM / ネットワーク上下速度 / バッテリー**を表示する。

```powershell
Start-Process "target\release\tbwidget-sysmon.exe"
```

表示項目は `%APPDATA%\tbwidget-sysmon\config.json` の追加キーで切り替えられる（既定は全オン）:

| キー | 既定 | 意味 |
|---|---|---|
| `show_clock` | `true` | 時計（HH:MM） |
| `show_cpu` | `true` | CPU 使用率チップ |
| `cpu_spark` | `true` | CPU 履歴のミニグラフ（area） |
| `show_ram` | `true` | RAM 使用率ゲージ |
| `show_net` | `true` | ネットワーク↓↑速度 |
| `show_battery` | `true` | バッテリー残量（無い機器では自動で非表示） |
| `cpu_label` / `ram_label` | `"CPU"` / `"RAM"` | ラベル文字列 |

CPU のミニグラフは下記 `spark` ウィジェットを使っている。`tbwidget-sysmon` は
`tbwidget` の薄い利用例でもあり、`src/main.rs` を読めば自作モニタの作り方がわかる。

---

## 0. 構成（cargo workspace）

```
taskwijet/
  Cargo.toml          … workspace（profile.release を集約）
  tbwidget/           … 再利用エンジン crate（アプリ非依存）
    src/lib.rs        … 公開 API（AppInfo / run / apply_cli_env / Cfg / Widget）
    src/cli.rs        … CLI 引数・環境変数による AppInfo 上書き
    src/schema.rs     … config.json / state.json のスキーマ＋色パース
    src/paths.rs      … ベースディレクトリ・各ファイルパスの解決
    src/render.rs     … 型付き Widget の幅測定＋描画（フローレイアウト）
    src/engine.rs     … Win32 本体（窓・追従・ドラッグ・トレイ・ループ）
  tbwidget-runner/    … ブランド中立の汎用ランナー（任意アプリの外部プロデューサ用）
    src/main.rs       … 既定 app-id = tbwidget。内蔵フォールバックは持たない
  tbwidget-sysmon/    … すぐ使えるシステムモニタ（CPU/RAM/ネット/時計/バッテリー）
    src/main.rs       … sysinfo でフォールバックを実装した tbwidget の利用例
```

- **`tbwidget`** … 他プロジェクトから `tbwidget = { path = "..." }` で組み込める汎用エンジン。
- **`tbwidget-runner`** … 「単体 exe ＋外部プロデューサ」で任意アプリに使うためのブランド中立
  ランナー。既定で `%APPDATA%\tbwidget\{config,state,log}.json` を読み書きし、state.json が
  無いときは控えめなプレースホルダを描く（アプリ固有の内蔵表示は持たない）。CLI/環境変数で
  差し替え可能。
- **`tbwidget-sysmon`** … 外部プロデューサ不要で CPU/RAM/ネット/時計/バッテリーを表示する
  “すぐ使える”システムモニタ（上記「すぐ使う」節）。`tbwidget` の実装例も兼ねる。

### 最小の組み込み例（他アプリ）

```rust
let app = tbwidget::AppInfo::new("MyApp")
    .with_tray(" 自作ウィジェット", "⚡", "#4C8DEC");
tbwidget::run(tbwidget::apply_cli_env(app)); // メッセージループへ（終了までブロック）
// → %APPDATA%\MyApp\{config,state}.json を読み書きして描画
```

Rust を書かずに「単体 exe ＋外部プロデューサ」で済ませたいだけなら、ビルド済みの
`tbwidget-runner.exe` を起動し、下記「state.json」節の形式で state.json を書くだけでよい:

```powershell
tbwidget-runner.exe --app-id MyApp --state C:\myapp\widget.json
```

## API で制御する（ローカル HTTP）

`state.json` を書く代わりに、**ローカル HTTP で表示をリアルタイム更新**できる。
`http_port` を指定して起動すると `127.0.0.1:port` で待ち受け、`POST /state` に
state.json と同じ形の JSON を送るだけ（ファイル不要・即再描画）。

```powershell
# ポート指定で起動（config.json を書かずに試せる）
tbwidget-runner --http-port 8899
```

```bash
# どの言語からでも1行で更新
curl -X POST http://127.0.0.1:8899/state -d '{"widgets":[
  {"type":"chip","label":"Build","value":"OK","fg":"#3BA55D"},
  {"type":"spark","values":[2,5,3,8,6,4,9],"style":"area","min":0,"max":10,"fg":"#4C8DEC"}
]}'

curl http://127.0.0.1:8899/state      # 直近 push した内容を取得
curl -X DELETE http://127.0.0.1:8899/state   # 制御を解除し state.json/フォールバックへ戻す
```

| メソッド | パス | 説明 |
|---|---|---|
| `POST` | `/state` | body の JSON（`{"widgets":[...]}`、`visible`/`dock`/`opacity` も可）で更新 |
| `DELETE` | `/state` | HTTP 制御を解除し、`state.json`/フォールバック表示へ戻す |
| `GET` | `/state` | 直近 push した JSON を返す |
| `GET` | `/healthz` | 稼働確認（`{"ok":true}`） |

- `127.0.0.1` 限定で待ち受ける。共有PCでは config.json の `http_token` を設定すると、
  `X-Token` ヘッダまたは `?t=トークン` が一致しないと `403`。
- config.json で常時有効化するには `"http_port": 8899`（起動時に1回参照。変更は再起動で反映）。
- CORS 許可済みなのでブラウザの `fetch` からも叩ける。

すぐ動くプロデューサ例（システム情報・天気・GitHub 通知）は [`examples/`](examples/) を参照。

---

## 1. 入手 / ビルド

### ビルド不要でそのまま使う

[GitHub Releases](https://github.com/ootomonaiso/taskwijet/releases) から
`tbwidget-sysmon.exe` / `tbwidget-runner.exe`（または zip）をダウンロードして起動するだけ。
Rust は不要。タグ `v*` を push すると GitHub Actions が自動でビルドして添付する:

```powershell
git tag v0.1.0; git push origin v0.1.0
```

### 自分でビルドする

前提: Rust ツールチェーン（`cargo`）。リポジトリ直下で:

```powershell
cargo build --release
```

出力: `target\release\tbwidget-runner.exe`（約 450KB）。単一ファイル・ランタイム DLL 不要。
テスト: `cargo test -p tbwidget`（スキーマのパース/後方互換/色解決/tray_enabled）。

> MSVC ツールチェーンなら日本語を含むパスでもビルドできる。mingw（gnu）ツールチェーンは
> 日本語パスでリンカが失敗することがあるため、その場合は ASCII のみのパスへ
> `CARGO_TARGET_DIR` を逃がす（例: `$env:CARGO_TARGET_DIR = "C:/tbwidget-target"`）。

## 2. 起動・終了

```powershell
Start-Process "target\release\tbwidget-runner.exe"
```

- **多重起動しない**（app-id ごとの名前付きミューテックスで単一起動）。
- **終了**: トレイアイコンを右クリック →「終了」。強制停止は `taskkill /IM tbwidget-runner.exe /F`。
- トレイメニュー: 「タスクバーに戻す」「設定ファイルを開く」「終了」。

### CLI / 環境変数での上書き

`tbwidget-runner` は以下のフラグ／環境変数で設定を上書きできる（内部で共通の
`tbwidget::apply_cli_env` を通す）。任意アプリ用に流用したいときはこれで差し替える。

| CLI | 環境変数 | 意味 |
|---|---|---|
| `--app-id NAME` | `TBWIDGET_APP_ID` | ベースフォルダ名・クラス・単一起動キーの基 |
| `--title T` | `TBWIDGET_TITLE` | ウィンドウタイトル（内部用） |
| `--data-dir DIR` | `TBWIDGET_DATA_DIR` | ベースディレクトリ |
| `--config PATH` | `TBWIDGET_CONFIG` | config.json の絶対パス |
| `--state PATH` | `TBWIDGET_STATE` | state.json の絶対パス |
| `--log PATH` | `TBWIDGET_LOG` | ログの絶対パス |
| `--no-tray` | `TBWIDGET_NO_TRAY`（`1`/`true` 等） | トレイアイコンを出さない（自前トレイを持つ別アプリに組み込むとき） |

```powershell
# 例: 別アプリのウィジェットとして使う
tbwidget-runner --app-id MyApp --data-dir C:\myapp --state C:\myapp\widget.json
```

- CLI が環境変数より優先。
- `tbwidget-runner` の未指定時の既定は `%APPDATA%\tbwidget\{config,state,log}.json`。
- `--no-tray`/`TBWIDGET_NO_TRAY` は **config より優先する実行時強制**。既存 config.json に
  `"tray_enabled": true` があっても、その起動は確実にトレイ無しになる（config ファイルは
  書き換えない＝次回フラグ無しで起動すれば config に従う）。恒久的に消すなら「設定」節で
  `"tray_enabled": false` を設定する。

## 3. 操作

| 操作 | 挙動 |
|---|---|
| 左端の **グリップ `|`** を掴んでドラッグ | 移動。当たり判定は見た目より広め |
| タスクバー上でドラッグ | **レール移動**（縦はバー固定・横はバー内クランプ）。トレイ左端からの距離を `gap` に記憶 |
| バーの外（上）へ引き出す | **free モード**＝背景パネル付きで自由配置。位置を `pos` に記憶 |
| トレイ右クリック →「タスクバーに戻す」 | taskbar モードへ復帰（透過・追従） |
| 全画面アプリを開く | **自動で隠れる**（`hide_on_fullscreen`）。戻すと再表示 |

## 4. モードと見た目

- **taskbar モード（既定）**: 背景は透過（colorkey `#010101`）＝文字だけがバーに乗る。トレイ左に追従。
- **free モード**: 背景パネル（`bg_color`＋`opacity`、角丸 `corner_radius`）で自由配置。

## 5. ファイルの場所

`tbwidget-runner` 既定（上書きしない場合、app-id = `tbwidget`）:

| ファイル | 役割 | 書き手 |
|---|---|---|
| `%APPDATA%\tbwidget\config.json` | 見た目・配置の設定 | ユーザー（手編集）＋本体（位置保存時） |
| `%APPDATA%\tbwidget\state.json` | 表示内容（要素列） | 外部プロデューサ（例: Python） |
| `%APPDATA%\tbwidget\overlay.log` | 起動ログ（デバッグ用） | 本体 |

汎用エンジンの既定ベースは `%APPDATA%\{app_id}\`（CLI/環境変数や `AppInfo` で上書き可）。

## 6. 表示内容を流す `state.json`（外部インターフェース）

「何を出すか」を伝える唯一の口。**単一書き手・原子的書き込み**で更新すること
（`*.tmp` に書いて `os.replace` 等）。ファイルが無い/壊れている/空のときは、注入された
フォールバック（`AppInfo::with_fallback`。`tbwidget-runner` ではプレースホルダ）へ
自動フォールバックする。

```json
{
  "visible": true,
  "dock": "taskbar",
  "opacity": 0.95,
  "widgets": [
    {"type": "chip",  "label": "会議室A", "value": "35.2℃", "fg": "#E24C4C"},
    {"type": "sep"},
    {"type": "gauge", "label": "MEM", "value": "62%", "ratio": 0.62, "fg": "#E8A33D"},
    {"type": "dot",   "fg": "#3BA55D"},
    {"type": "bar",   "ratio": 0.8, "fg": "#4C8DEC"},
    {"type": "icon",  "glyph": "⚡", "fg": "#E8A33D"},
    {"type": "text",  "value": "OK"}
  ]
}
```

### トップレベル（任意）

| フィールド | 既定 | 意味 |
|---|---|---|
| `visible` | `true` | `false` でウィンドウを隠す（プロセスは常駐のまま） |
| `dock` | config に従う | `"taskbar"` / `"free"` を state から上書き |
| `opacity` | config に従う | free 背景の不透明度 `0.0..1.0`（state 上書き） |

### `widgets`（型付き要素。`type` でディスパッチ）

| type | フィールド | 描画 |
|---|---|---|
| `text` | `value`, `fg?` | 文字 |
| `chip` | `label`, `value`, `fg?` | ラベル＋値（inline は "ラベル 値"、stacked は上下2段） |
| `gauge` | `label?`, `value?`, `ratio`, `fg?`, `track?` | 値＋下端の充填バー（`ratio` 0..1） |
| `bar` | `ratio`, `fg?`, `track?` | 単独の水平バー |
| `dot` | `fg?` | 状態ドット（丸） |
| `icon` | `glyph`, `fg?` | 絵文字/記号1文字 |
| `spark` | `values`, `style?`, `fg?`, `track?`, `min?`, `max?`, `width?` | ミニグラフ（折れ線/エリア/バー） |
| `sep` | — | 縦の区切り線 |

`spark` の `style` は `"line"`（既定）/ `"area"` / `"bars"`。`min`/`max` 省略時は `values` の
最小・最大で自動スケール（CPU% 等は `"min":0,"max":100` で固定推奨）。`width` は px、`0`=自動。
例: `{"type":"spark","values":[12,20,35,28,60,45],"style":"area","min":0,"max":100,"fg":"#4C8DEC"}`

- `fg`/`track` は色解決済みの `#RRGGBB`。**色の判断は書き手の責任**（省略で既定色）。
- `fg` 省略時: text/chip/icon は `text_color`、gauge/bar/dot は `accent_color`、track は `muted_color`。
- 旧スキーマ `{"chips":[{label,value,fg}]}` も受理（`chip` ウィジェットへ変換）＝**後方互換**。
  `widgets` が非空ならそちらを優先。

### 最小の書き手（Python 例）

```python
import json, os
STATE = os.path.join(os.environ["APPDATA"], "tbwidget", "state.json")
def write(widgets):
    tmp = f"{STATE}.{os.getpid()}.tmp"
    with open(tmp, "w", encoding="utf-8") as f:
        json.dump({"widgets": widgets}, f, ensure_ascii=False)
    os.replace(tmp, STATE)  # 原子的に差し替え
write([{"type": "chip", "label": "CPU", "value": "12%", "fg": "#3BA55D"}])
```

## 7. 設定 `config.json`（全項目）

編集して保存すると **再起動なしで反映**（ホットリロード、最大1秒）。

```jsonc
{
  "dock": "taskbar",        // "taskbar"=透過・トレイ左追従 / "free"=背景付き自由配置
  "pos": { "x": 1462, "y": 943 }, // free時/ドラッグ後の位置（本体が自動更新）
  "gap": 31,                // taskbar時: トレイ左端からの間隔(px)（ドラッグで更新）

  "auto_width": true,       // 内容に合わせて幅自動。falseなら width を使用
  "width": 190,             // auto_width=false のときの固定幅
  "value_digits": 3,        // 値の桁数ぶん幅を常に確保（桁変化でガタつかない）。0で無効

  "layout": "inline",       // "inline"=1行 / "stacked"=ラベル+値の2段組み

  "opacity": 235,           // free背景の不透明度 0..255
  "bg_color": "#1E222A",    // free背景色
  "text_color": "#E9EBEF",  // text/chip/icon の既定色
  "muted_color": "#8A93A0", // グリップ・ラベル・バーのトラック色
  "accent_color": "#4C8DEC",// gauge/bar/dot のフィル既定色
  "corner_radius": 8,       // free背景の角丸(px)。0で四角

  "font_face": "Segoe UI",
  "value_font_size": 13,    // 値の文字サイズ
  "label_font_size": 9,     // stackedのラベル文字サイズ
  "font_weight": 600,       // 400=標準 600=太め 700=太字
  "grip_width": 12,         // グリップの見た目幅(px)。当たり判定は+8pxで広め
  "separator": "   ",       // inline 要素間の間隔を決める基準文字列

  "update_interval_ms": 1000, // 値取得・再描画の間隔
  "hide_on_fullscreen": true, // 全画面アプリ検出時に自動で隠す

  "tray_emoji": "📊",       // トレイアイコンに使う絵文字（単色シルエットで描画）
  "tray_color": "#4C8DEC",  // トレイアイコンの色
  "tray_tip": "tbwidget",   // トレイのツールチップ
  "tray_enabled": true      // false でトレイアイコンを出さない（自前トレイを持つ別アプリに
                            // 組み込む際の二重化回避）。起動時に1回だけ参照

  // アプリ固有キーは素通しで保持（前方互換）。組み込みアプリが内蔵フォールバック用に
  // 任意のキー（例: show_cpu/show_mem/cpu_label/mem_label）を足してもよい。
}
```

## 8. 仕組み（概要）

- **タスクバー検出**: `FindWindow("Shell_TrayWnd")` でバー、`FindWindowEx(.. "TrayNotifyWnd")`
  で通知領域。通知領域の左に `gap` だけ空けて配置し、1秒ごとに再計算して追従。
- **配置方式**: 最前面レイヤードウィンドウを重ねる「オーバーレイ追従」方式
  （`SetParent` 埋め込みは Win11 で描画されず不採用）。
- **透過**: taskbar=カラーキー(`#010101`)、free=α合成（`opacity`）。
- **当たり判定**: グリップ領域だけ掴める（`HTCLIENT`）、他は貫通（`HTTRANSPARENT`）で
  タスクバー操作を邪魔しない。
- **描画**: 型付き Widget を measure（幅測定）と paint（描画）で一致させたフローレイアウト。

## 9. 既知の制限

- **プライマリの横（上/下）タスクバー向け**。縦置き/副モニタのタスクバーは未対応。
- カラー絵文字ではなく**単色シルエット**アイコン（GDI 描画のため）。
- 透過は per-pixel α ではなくカラーキー方式（`#010101` は表示に使えない）。

## ライセンス

`MIT OR Apache-2.0` のデュアルライセンス。
[`LICENSE-MIT`](LICENSE-MIT) / [`LICENSE-APACHE`](LICENSE-APACHE) を参照。
どちらを選んでもよい。
