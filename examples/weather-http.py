#!/usr/bin/env python3
"""現在の外気温を tbwidget に HTTP で push する例（Open-Meteo、APIキー不要）。

標準ライブラリのみ。先に待ち受け側を起動しておく:
    tbwidget-runner --http-port 8899

使い方（既定は東京の緯度経度）:
    python weather-http.py --lat 35.68 --lon 139.76
"""
from __future__ import annotations

import argparse
import json
import time
import urllib.request


def push(port: int, token: str, widgets: list[dict]) -> None:
    data = json.dumps({"widgets": widgets}).encode("utf-8")
    headers = {"Content-Type": "application/json"}
    if token:
        headers["X-Token"] = token
    req = urllib.request.Request(
        f"http://127.0.0.1:{port}/state", data=data, headers=headers, method="POST"
    )
    urllib.request.urlopen(req, timeout=5).read()


def fetch_temp(lat: float, lon: float) -> float:
    url = (
        "https://api.open-meteo.com/v1/forecast"
        f"?latitude={lat}&longitude={lon}&current=temperature_2m"
    )
    with urllib.request.urlopen(url, timeout=10) as r:
        d = json.load(r)
    return float(d["current"]["temperature_2m"])


def color_for(t: float) -> str:
    if t >= 30:
        return "#E24C4C"  # 暑い
    if t <= 5:
        return "#4C8DEC"  # 寒い
    return "#3BA55D"


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--lat", type=float, default=35.68)
    ap.add_argument("--lon", type=float, default=139.76)
    ap.add_argument("--port", type=int, default=8899)
    ap.add_argument("--token", default="")
    ap.add_argument("--interval", type=float, default=600.0, help="取得間隔(秒)")
    a = ap.parse_args()

    print(f"pushing weather to 127.0.0.1:{a.port} every {a.interval}s (Ctrl+C で停止)")
    while True:
        try:
            t = fetch_temp(a.lat, a.lon)
            push(
                a.port,
                a.token,
                [
                    {"type": "icon", "glyph": "🌡"},
                    {"type": "chip", "label": "外気温", "value": f"{t:.1f}℃", "fg": color_for(t)},
                ],
            )
        except Exception as e:  # ネット断・サーバ未起動でも落ちない
            print("error:", e)
        time.sleep(a.interval)


if __name__ == "__main__":
    main()
