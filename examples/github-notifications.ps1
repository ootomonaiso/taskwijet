<#
.SYNOPSIS
  GitHub の未読通知数をタスクバーに出す例（gh CLI 使用）。

.DESCRIPTION
  gh CLI が認証済みであること（gh auth login）。未読通知があれば橙、無ければ灰。

  先に待ち受け側を起動しておく:
      tbwidget-runner --http-port 8899

.EXAMPLE
  .\github-notifications.ps1 -Interval 60
#>
param(
    [int]$Port = 8899,
    [double]$Interval = 60.0,
    [string]$Token = ""
)

$uri = "http://127.0.0.1:$Port/state"
$headers = @{}
if ($Token) { $headers["X-Token"] = $Token }

Write-Host "pushing GitHub notification count to $uri every ${Interval}s (Ctrl+C to stop)"
while ($true) {
    $n = 0
    try { $n = [int](gh api notifications --jq 'length' 2>$null) } catch { $n = 0 }
    $fg = if ($n -gt 0) { "#E8A33D" } else { "#8A93A0" }
    $widgets = @(
        @{ type = "icon"; glyph = "🔔"; fg = $fg },
        @{ type = "chip"; label = "GH"; value = "$n"; fg = $fg }
    )
    $json = @{ widgets = $widgets } | ConvertTo-Json -Depth 5 -Compress
    try {
        Invoke-RestMethod -Method Post -Uri $uri -Body $json -ContentType "application/json" -Headers $headers -TimeoutSec 5 | Out-Null
    } catch {
        Write-Warning "push failed: $_"
    }
    Start-Sleep -Seconds $Interval
}
