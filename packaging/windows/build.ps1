# Construit Omnivia-setup.exe et son empreinte SHA-256 (DST-01, DST-04).
#   powershell -ExecutionPolicy RemoteSigned -File packaging\windows\build.ps1 -Ffmpeg CHEMIN\ffmpeg.exe -FfmpegLicense CHEMIN\FFmpeg-LGPL-2.1.txt
# Il faut : Rust avec les outils MSVC, Node 22 ou plus récent, Edge ou Chrome, Inno Setup 7,
# et ffmpeg.exe construit par packaging/ffmpeg/build.sh.
param(
  [Parameter(Mandatory)][string]$Ffmpeg,
  [Parameter(Mandatory)][string]$FfmpegLicense,
  [string]$Iscc = "$env:ProgramFiles\Inno Setup 7\ISCC.exe",
  [string]$Output,
  [string]$TestSuffix = ''
)
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path "$PSScriptRoot\..\..").Path
$target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR -replace '/', '\' } else { "$root\target" }
if (-not $Output) { $Output = "$target\installateur" }
foreach ($file in $Ffmpeg, $FfmpegLicense, $Iscc) { if (-not (Test-Path -LiteralPath $file)) { throw "Fichier introuvable : $file" } }
function Invoke-Step([scriptblock]$Step, [string]$What) { & $Step; if ($LASTEXITCODE) { throw "$What : code $LASTEXITCODE" } }

# Une seule source pour la version : le programme et l'installateur ne peuvent pas diverger.
$version = (Get-Content "$root\app\tauri.conf.json" -Raw -Encoding UTF8 | ConvertFrom-Json).version
if (-not (Select-String -LiteralPath "$root\Cargo.toml" -SimpleMatch "version = `"$version`"" -Quiet)) { throw 'Versions differentes : Cargo.toml et tauri.conf.json' }

Push-Location $root
try {
  Invoke-Step { node packaging\windows\visuals.mjs --check } 'Icones'
  Invoke-Step { cargo build --release --locked -p omnivia } 'Compilation'

  $work = "$target\installateur-prep$TestSuffix"
  if (Test-Path -LiteralPath $work) { Remove-Item -LiteralPath $work -Recurse -Force }
  New-Item -ItemType Directory -Force "$work\stage\licences", $Output | Out-Null
  Invoke-Step { node packaging\windows\visuals.mjs "$work\visuels" } 'Images'
  Copy-Item -LiteralPath "$target\release\omnivia.exe", $Ffmpeg "$work\stage"
  Copy-Item -LiteralPath LICENSE "$work\stage\licences\Omnivia-MIT.txt"
  Copy-Item -LiteralPath $FfmpegLicense "$work\stage\licences\FFmpeg-LGPL-2.1.txt"
  # Inno Setup reconnaît l'UTF-8 à sa marque de début ; le Bloc-notes aussi.
  foreach ($language in 'fr', 'en') {
    $text = Get-Content -LiteralPath "legal\CLUF.$language.txt" -Raw -Encoding UTF8
    [IO.File]::WriteAllText("$work\stage\licences\CLUF.$language.txt", ($text -replace '\r?\n', "`r`n"), (New-Object Text.UTF8Encoding $true))
  }
  Copy-Item packaging\ffmpeg\NOTICE.txt "$work\stage\licences\FFmpeg-NOTICE.txt"
  Copy-Item packaging\ffmpeg\build.sh "$work\stage\licences\FFmpeg-build.sh"
  Copy-Item ui\OFL-HankenGrotesk.txt "$work\stage\licences\HankenGrotesk-OFL.txt"

  Invoke-Step { & $Iscc /Qp "/O$Output" "/DVersion=$version" "/DStage=$work\stage" "/DVisuals=$work\visuels" "/DTestSuffix=$TestSuffix" packaging\windows\omnivia.iss } 'Inno Setup'
  $hash = (Get-FileHash "$Output\Omnivia-setup.exe" -Algorithm SHA256).Hash.ToLower()
  [IO.File]::WriteAllText("$Output\Omnivia-setup.exe.sha256", "$hash *Omnivia-setup.exe`n")
  "Omnivia-setup.exe $version : $hash"
} finally { Pop-Location }
