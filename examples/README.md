# examples — すぐ動くプロデューサ例

tbwidget の表示内容を外部から流し込む「プロデューサ」のサンプル集。いずれも
[ローカル HTTP 制御API](../README.md#api-%E3%81%A7%E5%88%B6%E5%BE%A1%E3%81%99%E3%82%8B%E3%83%AD%E3%83%BC%E3%82%AB%E3%83%AB-http)
を使う。まず待ち受け側を起動してから、別ウィンドウでプロデューサを動かす。

```powershell
# 1) 待ち受け側（どちらでもよい。sysmon でも可）
tbwidget-runner --http-port 8899

# 2) 下記のいずれかを起動
```

| スクリプト | 内容 | 必要なもの |
|---|---|---|
| [`push.ps1`](push.ps1) | 任意の JSON を1回 push する最小ヘルパ（`-Release` で解除） | PowerShell |
| [`sysinfo-http.ps1`](sysinfo-http.ps1) | CPU/RAM/時計を流し続ける（CPU はミニグラフ付き） | PowerShell のみ |
| [`weather-http.py`](weather-http.py) | 現在の外気温（Open-Meteo、APIキー不要） | Python 3（標準ライブラリのみ） |
| [`github-notifications.ps1`](github-notifications.ps1) | GitHub 未読通知数 | `gh` CLI（認証済み） |

## 使用例

```powershell
# 単発 push
.\push.ps1 -Json '{"widgets":[{"type":"chip","label":"Build","value":"OK","fg":"#3BA55D"},{"type":"spark","values":[2,5,3,8,6,4,9],"style":"area"}]}'

# システム情報を流し続ける
.\sysinfo-http.ps1 -Port 8899 -Interval 2

# 外気温（東京以外は --lat/--lon を指定）
python weather-http.py --lat 35.68 --lon 139.76

# GitHub 未読通知
.\github-notifications.ps1 -Interval 60

# 制御を解除してフォールバック表示へ戻す
.\push.ps1 -Release
```

## 自作のヒント

- ウィジェット型（`chip` / `gauge` / `bar` / `dot` / `icon` / `spark` / `text` / `sep`）と
  各フィールドは [`../README.md`](../README.md) の「state.json」節を参照。
- 色（`fg`）は書き手が決める。しきい値で緑/橙/赤に塗り分けると状態が一目で分かる。
- `token` を使う場合は config.json の `http_token` を設定し、各スクリプトの `-Token`/`--token` に渡す。
- HTTP を使わずファイルで渡したい場合は、`%APPDATA%\<app-id>\state.json` を原子的に
  書く方法もある（詳細は本体 README）。
