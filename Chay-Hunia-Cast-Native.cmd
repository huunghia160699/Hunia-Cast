@echo off
setlocal EnableExtensions DisableDelayedExpansion
title Hunia Cast - Continuous Native Update
pushd "%~dp0" || exit /b 1
where git.exe >nul 2>&1 || goto :fail
if exist "%USERPROFILE%\.cargo\bin\cargo.exe" set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
where cargo.exe >nul 2>&1 || goto :fail
set "CAST_ROOT=%CD%"
set "CAST_SCRIPT=%~f0"
powershell.exe -NoProfile -Command "$ErrorActionPreference='Stop'; $lines=Get-Content -LiteralPath $env:CAST_SCRIPT; $idx=[Array]::IndexOf($lines,'# POWERSHELL'); & ([scriptblock]::Create(($lines[($idx+1)..($lines.Length-1)] -join [Environment]::NewLine)))"
set "RC=%ERRORLEVEL%"
popd
exit /b %RC%
:fail
echo Git or Cargo not found.
pause
popd
exit /b 1
# POWERSHELL
Set-Location -LiteralPath $env:CAST_ROOT
$interval=15
$branch=git branch --show-current
if ($LASTEXITCODE -ne 0 -or $branch -ne 'rust-native') {
 Write-Host 'Switch to rust-native first: git switch rust-native'
 Read-Host 'Press Enter'
 exit 1
}
$env:CARGO_TARGET_DIR=Join-Path $env:CAST_ROOT 'native\target'
$exe=Join-Path $env:CARGO_TARGET_DIR 'debug\hunia-cast-native.exe'
$staged=Join-Path $env:CARGO_TARGET_DIR 'debug\hunia-cast-live.exe'
$app=$null
$built=''
$pending=''
$existing=@(Get-Process -Name 'hunia-cast-live' -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $staged })
if ($existing.Count -gt 1) {
 Write-Warning 'More than one Hunia Cast process is running. Close them and run this file again.'
 Read-Host 'Press Enter'
 exit 1
}
if ($existing.Count -eq 1) {
 $app=$existing[0]
 Write-Host 'Found the existing Hunia Cast process.'
}
try {
 while ($true) {
  # A successful build is retained until the previous process has exited.
  # A delayed restart never stops the watcher or force-kills the app.
  if ($pending) {
   if ($app -and -not $app.HasExited) {
    Start-Sleep -Seconds 1
    continue
   }
   try {
    Copy-Item -LiteralPath $exe -Destination $staged -Force
    $app=Start-Process -FilePath $staged -WorkingDirectory $env:CAST_ROOT -PassThru -NoNewWindow
    $built=$pending
    $pending=''
    Write-Host ('Running latest build: ' + $built.Substring(0,7))
   } catch {
    Write-Warning ('Cannot start new build yet: ' + $_.Exception.Message)
    Start-Sleep -Seconds 5
    continue
   }
  }
  # A normal user exit, when no update is waiting, ends the watcher.
  if ($app -and $app.HasExited) { break }
  git fetch origin rust-native
  if ($LASTEXITCODE -eq 0) {
   git merge --ff-only FETCH_HEAD
   if ($LASTEXITCODE -eq 0) {
    $head=git rev-parse HEAD
    if ($LASTEXITCODE -eq 0 -and $head -ne $built) {
     Write-Host 'Building latest Rust Native version...'
     cargo build --manifest-path native/Cargo.toml
     if ($LASTEXITCODE -eq 0 -and (Test-Path -LiteralPath $exe)) {
      if ($app -and $app.HasExited) { break }
      $pending=$head
      if ($app) {
       Write-Host 'Restarting for update...'
       $sent=$false
       try { $app.Refresh(); $sent=$app.CloseMainWindow() } catch {}
       if ($sent -and $app.WaitForExit(10000)) {
        Write-Host 'Previous app closed.'
       } else {
        Write-Warning 'New build ready. Close Hunia Cast manually when convenient.'
        Write-Host 'Watcher remains running and will restart the app automatically.'
       }
      }
      continue
     } else {
      Write-Warning 'Build failed; current app is unchanged.'
     }
    }
   } else {
    Write-Warning 'Git merge blocked; local changes preserved.'
   }
  } else {
   Write-Warning 'Fetch failed; retrying.'
  }
  for ($i=0; $i -lt $interval; $i++) {
   if ($app -and $app.HasExited) { break }
   Start-Sleep -Seconds 1
  }
 }
} finally {
 Write-Host 'Update watcher stopped.'
}
