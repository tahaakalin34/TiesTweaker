# Topluluk sunucusunu Cloudflare'e kurar. Ücretsiz hesap yeter, kart istemez.
# Kullanım: bu klasörde  powershell -ExecutionPolicy Bypass -File kur.ps1
# İkinci kez çalıştırırsan sadece yeni kodu yükler; temalar ve beğeniler durur.
# wrangler writes notes to stderr; Windows PowerShell would take those for errors, so every step is checked by hand.
$ErrorActionPreference = 'Continue'
$env:WRANGLER_SEND_METRICS = 'false'
Set-Location $PSScriptRoot
function Invoke-Wrangler { & npx --yes wrangler@4 @args; if ($LASTEXITCODE) { throw "Bu adım olmadı: wrangler $($args -join ' ')" } }
if (-not (Get-Command npx -ErrorAction SilentlyContinue)) { throw 'Önce Node.js kurmalısın: https://nodejs.org' }

Write-Host "`n1/5  Cloudflare'e giriş (tarayıcı açılırsa izin ver)" -ForegroundColor Cyan
& npx --yes wrangler@4 whoami *> $null
if ($LASTEXITCODE -or ((& npx --yes wrangler@4 whoami 2>&1 | Out-String) -match 'not authenticated')) { Invoke-Wrangler login }

Write-Host "`n2/5  Veritabanı" -ForegroundColor Cyan
$toml = [IO.File]::ReadAllText("$PSScriptRoot\wrangler.toml")
if ($toml -match 'BURAYA-NUMARA') {
  function Get-Database { $t = & npx --yes wrangler@4 d1 list --json 2>$null | Out-String; $i = $t.IndexOf('['); if ($i -lt 0) { return $null }; (ConvertFrom-Json $t.Substring($i)) | Where-Object { $_.name -eq 'ties-tweaker' } | Select-Object -First 1 }
  $db = Get-Database
  if (-not $db) { 'n' | & npx --yes wrangler@4 d1 create ties-tweaker; $db = Get-Database }
  if (-not $db -or $db.uuid -notmatch '^[0-9a-f-]{36}$') { throw 'Veritabanı oluşturulamadı.' }
  # d1 create may have written its own block; ours is the one the worker knows.
  $toml = $toml.Replace('BURAYA-NUMARA', $db.uuid)
  [IO.File]::WriteAllText("$PSScriptRoot\wrangler.toml", $toml)
}

Write-Host "`n3/5  Tablolar" -ForegroundColor Cyan
Invoke-Wrangler d1 execute ties-tweaker --remote --yes --file=schema.sql

Write-Host "`n4/5  Sunucu kodu (ilk seferde bir alt alan adı seçmeni isteyebilir)" -ForegroundColor Cyan
Invoke-Wrangler deploy

Write-Host "`n5/5  Gizli tuz" -ForegroundColor Cyan
$have = & npx --yes wrangler@4 secret list 2>$null | Out-String
if ($have -notmatch '"SALT"') {
  $b = New-Object byte[] 32; $r = [Security.Cryptography.RandomNumberGenerator]::Create(); $r.GetBytes($b)
  -join ($b | ForEach-Object { $_.ToString('x2') }) | & npx --yes wrangler@4 secret put SALT
  if ($LASTEXITCODE) { throw 'Gizli tuz yazılamadı.' }
}
Write-Host "`nBitti. Yukarıdaki https://ties-tweaker.….workers.dev adresini Ties Tweaker > Ayarlar > Veri > Topluluk sunucusu kutusuna yapıştır." -ForegroundColor Green
