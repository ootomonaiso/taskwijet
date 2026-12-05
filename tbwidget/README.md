# tbwidget

> タスクバーの隅に“埋め込み風”で居座る小さなウィジェットを、**単一 exe・ランタイム DLL なし**で。
> 中身は知らん。描くだけ。

Windows のタスクバー（トレイの左）に、最前面レイヤードウィンドウを重ねて追従描画する
Win32（`windows` crate）製エンジンです。

```
┌─ taskbar ───────────────────────────────────────────────┐
│ ⊞  🔍            … (ここに tbwidget) …     ▲ 🔊 📶 🕐 │
└──────────────────────────────────────────────▲──────────┘
          “トレイの左” に貼り付いて追従 ─────────┘
```

## 思想: エンジンは「何を出すか」を知らない

tbwidget は**内容を一切解釈しません**。表示する要素は、外部プロセス（Python でも何でも）が
`state.json` に型付きで書き、エンジンはそれを読んで描くだけ。アプリ固有の値
（パス・名前・配色・フォールバック）は呼び出し側が [`AppInfo`] で注入します。

```
[値を決める人(Python/Go/…)] ──(state.json を書く)──▶ [tbwidget が読んで描画]
         “何を” の責任                                   “どう描くか” の責任
```

だから同じ exe が、環境センサにも・ビルド状況にも・株価にも・猫の機嫌にもなれます。

## 使い方は 2 通り

**(1) Rust を書かずに** — ビルド済みの `tbwidget-runner.exe` を起動し、`state.json` を書くだけ:

```powershell
tbwidget-runner --app-id MyApp --state C:\myapp\widget.json
```

```python
# 外部プロデューサ（原子的に書き換えるのが作法）
import json, os
state = os.path.expandvars(r"%APPDATA%\MyApp\state.json")
tmp = f"{state}.{os.getpid()}.tmp"
json.dump({"widgets": [
    {"type": "chip",  "label": "Build", "value": "OK",  "fg": "#3BA55D"},
    {"type": "gauge", "label": "CPU",   "value": "42%", "ratio": 0.42},
]}, open(tmp, "w", encoding="utf-8"), ensure_ascii=False)
os.replace(tmp, state)  # ← 単一書き手・原子的差し替え
```

state.json が未着のあいだは、ランナーがドットをくるくる回して「待ってます」を主張します。

**(2) Rust に組み込む** — `tbwidget = { path = "../tbwidget" }` して:

```rust
let app = tbwidget::AppInfo::new("MyApp")
    .with_tray(" My widget", "⚡", "#4C8DEC")
    .with_tray_enabled(false); // 自前トレイがあるアプリはこれで二重化を回避
tbwidget::run(tbwidget::apply_cli_env(app)); // メッセージループへ（終了までブロック）
```

## 要素（`state.json` の `widgets`）

`text` / `chip` / `gauge` / `bar` / `dot` / `icon` / `sep`。色解決済みの `#RRGGBB` を渡す
（色を決めるのは書き手の責任）。旧 `{"chips":[...]}` 形式も後方互換で読みます。

## もっと詳しく

- ユーザー向けの操作・`state.json`/`config.json` の全項目・CLI/環境変数・`tray_enabled`:
  [`../README.md`](../README.md)
- `AppInfo`/`Cfg`/`Widget`/`apply_cli_env` のシグネチャ単位リファレンス:
  [`../docs/API.md`](../docs/API.md)

## ビルド & テスト

```powershell
cargo test -p tbwidget
cargo build --release --manifest-path ../Cargo.toml
```

## ライセンス

`MIT OR Apache-2.0` のデュアルライセンス。リポジトリ直下の
[`LICENSE-MIT`](../LICENSE-MIT) / [`LICENSE-APACHE`](../LICENSE-APACHE) を参照。
