# Baut den Rechenkern für Android und legt die Bibliotheken in app/src/main/jniLibs ab (ADR-0043).
# Voraussetzungen: Rust mit den Zielen aarch64-linux-android und x86_64-linux-android, Android-NDK (Umgebungsvariable
# ANDROID_NDK_HOME oder %LOCALAPPDATA%\Android\Sdk\ndk\<Version>). Aufruf: pwsh apps/mobile/build-rust.ps1 [-Profile debug|release]
param([ValidateSet("debug", "release")][string]$Profile = "release")
$ErrorActionPreference = "Stop"
$root = Resolve-Path (Join-Path $PSScriptRoot "..\..")
$ndk = $env:ANDROID_NDK_HOME
if (-not $ndk) {
    $ndk = Get-ChildItem "$env:LOCALAPPDATA\Android\Sdk\ndk" -Directory | Sort-Object Name -Descending | Select-Object -First 1 -ExpandProperty FullName
}
if (-not $ndk -or -not (Test-Path $ndk)) { throw "Android-NDK nicht gefunden (ANDROID_NDK_HOME setzen)." }
$bin = Join-Path $ndk "toolchains\llvm\prebuilt\windows-x86_64\bin"
$api = 26   # minSdk der App
$targets = @(
    @{ triple = "aarch64-linux-android"; abi = "arm64-v8a" },
    @{ triple = "x86_64-linux-android"; abi = "x86_64" }
)
$env:CARGO_TARGET_DIR = Join-Path $root "target\android"
foreach ($t in $targets) {
    $triple = $t.triple
    $upper = $triple.ToUpper().Replace("-", "_")
    $clang = Join-Path $bin "$triple$api-clang.cmd"
    Set-Item "env:CARGO_TARGET_${upper}_LINKER" $clang
    Set-Item "env:CC_$($triple.Replace('-', '_'))" $clang
    Set-Item "env:AR_$($triple.Replace('-', '_'))" (Join-Path $bin "llvm-ar.exe")
    $flags = @(if ($Profile -eq "release") { "--release" })
    cargo build -p pp-mobile-jni --target $triple @flags
    if ($LASTEXITCODE -ne 0) { throw "cargo build für $triple fehlgeschlagen" }
    $dest = Join-Path $PSScriptRoot "app\src\main\jniLibs\$($t.abi)"
    New-Item -ItemType Directory -Force $dest | Out-Null
    Copy-Item (Join-Path $env:CARGO_TARGET_DIR "$triple\$Profile\libpp_mobile_jni.so") $dest -Force
    Write-Host "OK $($t.abi): $dest\libpp_mobile_jni.so"
}
