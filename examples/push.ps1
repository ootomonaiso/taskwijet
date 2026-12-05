<#
.SYNOPSIS
  tbwidget の HTTP 制御APIにウィジェット列を1回 push する最小ヘルパ。

.DESCRIPTION
  先に tbwidget-runner（または tbwidget-sysmon）を --http-port 付きで起動しておく:
      tbwidget-runner --http-port 8899

.EXAMPLE
  .\push.ps1 -Json '{"widgets":[{"type":"chip","label":"Build","value":"OK","fg":"#3BA55D"}]}'

.EXAMPLE
  # 解除してフォールバック表示に戻す
  .\push.ps1 -Release
#>
param(
    [int]$Port = 8899,
    [string]$Json,
    [string]$Token = "",
    [switch]$Release
)

$headers = @{}
if ($Token) { $headers["X-Token"] = $Token }
$uri = "http://127.0.0.1:$Port/state"

if ($Release) {
    Invoke-RestMethod -Method Delete -Uri $uri -Headers $headers -TimeoutSec 5
    return
}
if (-not $Json) { throw "-Json '<state json>' か -Release を指定してください。" }
Invoke-RestMethod -Method Post -Uri $uri -Body $Json -ContentType "application/json" -Headers $headers -TimeoutSec 5
