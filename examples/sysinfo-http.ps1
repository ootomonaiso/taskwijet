<#
.SYNOPSIS
  CPU / RAM / 時計を HTTP 制御API 経由で tbwidget に流し続ける例（追加依存なし）。

.DESCRIPTION
  内蔵の tbwidget-sysmon と同等の表示を、外部プロデューサ（PowerShell）から
  HTTP で駆動するデモ。tbwidget の「表示内容は書き手が決める」思想の実例。

  先に待ち受け側を起動しておく:
      tbwidget-runner --http-port 8899

.EXAMPLE
  .\sysinfo-http.ps1 -Port 8899 -Interval 2
#>
param(
    [int]$Port = 8899,
    [double]$Interval = 2.0,
    [string]$Token = ""
)

$uri = "http://127.0.0.1:$Port/state"
$headers = @{}
if ($Token) { $headers["X-Token"] = $Token }
$hist = New-Object System.Collections.Generic.List[double]

function Color([double]$p) {
    if ($p -ge 85) { "#E24C4C" } elseif ($p -ge 60) { "#E8A33D" } else { "#3BA55D" }
}

Write-Host "pushing CPU/RAM/clock to $uri every ${Interval}s (Ctrl+C to stop)"
while ($true) {
    # CIM 版（カウンタ名がロケール依存の Get-Counter より多言語環境で確実）。
    $cpu = (Get-CimInstance Win32_PerfFormattedData_PerfOS_Processor -Filter "Name='_Total'" -ErrorAction SilentlyContinue).PercentProcessorTime
    if ($null -eq $cpu) { $cpu = 0 }
    $os = Get-CimInstance Win32_OperatingSystem
    $memPct = [math]::Round(($os.TotalVisibleMemorySize - $os.FreePhysicalMemory) / $os.TotalVisibleMemorySize * 100)

    $hist.Add([math]::Round($cpu, 1))
    while ($hist.Count -gt 32) { $hist.RemoveAt(0) }

    $widgets = @(
        @{ type = "text";  value = (Get-Date).ToString("HH:mm") },
        @{ type = "sep" },
        @{ type = "chip";  label = "CPU"; value = ("{0:N0}%" -f $cpu); fg = (Color $cpu) },
        @{ type = "spark"; values = $hist.ToArray(); style = "area"; min = 0; max = 100; fg = (Color $cpu) },
        @{ type = "sep" },
        @{ type = "gauge"; label = "RAM"; value = "$memPct%"; ratio = ($memPct / 100.0); fg = (Color $memPct) }
    )
    $json = @{ widgets = $widgets } | ConvertTo-Json -Depth 6 -Compress
    try {
        Invoke-RestMethod -Method Post -Uri $uri -Body $json -ContentType "application/json" -Headers $headers -TimeoutSec 5 | Out-Null
    } catch {
        Write-Warning "push failed: $_"
    }
    Start-Sleep -Seconds $Interval
}
