@echo off
setlocal EnableExtensions DisableDelayedExpansion
title Hunia Cast - Development
pushd "%~dp0" || goto :fail_directory

if not exist "package.json" (
    echo [ERROR] Put this file in the Hunia-Cast project folder.
    goto :fail
)
where git.exe >nul 2>&1 || goto :fail_git
where npm.cmd >nul 2>&1 || goto :fail_npm

set "BRANCH="
for /f "delims=" %%B in ('git branch --show-current') do set "BRANCH=%%B"
if /i not "%BRANCH%"=="develop" (
    echo [ERROR] Please switch to the develop branch first.
    goto :fail
)

set "BEFORE="
for /f "delims=" %%C in ('git rev-parse HEAD') do set "BEFORE=%%C"
if not defined BEFORE goto :fail

echo [1/3] Updating Hunia Cast from GitHub...
git pull --ff-only origin develop
if errorlevel 1 goto :fail

echo [2/3] Checking dependencies...
set "INSTALL="
if not exist "node_modules\@tauri-apps\cli\package.json" set "INSTALL=1"
git diff --quiet "%BEFORE%" HEAD -- package.json package-lock.json
if errorlevel 1 set "INSTALL=1"
if defined INSTALL (
    call npm ci
    if errorlevel 1 goto :fail
)

echo [3/3] Starting Hunia Cast...
call npm run dev
if errorlevel 1 goto :fail
popd
exit /b 0

:fail_git
echo [ERROR] Git is not installed or not on PATH.
goto :fail
:fail_npm
echo [ERROR] Node.js/npm is not installed or not on PATH.
goto :fail
:fail
echo.
echo Hunia Cast could not start. See the error above.
popd
pause
exit /b 1
:fail_directory
echo [ERROR] Could not open the project folder.
pause
exit /b 1
