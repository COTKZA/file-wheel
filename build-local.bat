@echo off
setlocal enabledelayedexpansion
cd /d "%~dp0"

set "ROOT_DIR=%~dp0"
set "APP_DIR=%~dp0crates\fw-app"
set "DIST_DIR=%~dp0dist"
set "RELEASE_DIR=%~dp0target\release"
set "INTERACTIVE=0"
set "EXIT_CODE=0"
set "TAURI_CMD="

set "ARG=%~1"
if "%ARG%"=="" goto :menu
if /i "%ARG%"=="--help" goto :show_help
if /i "%ARG%"=="-h" goto :show_help
if /i "%ARG%"=="/?" goto :show_help
if /i "%ARG%"=="portable" goto :build_portable
if /i "%ARG%"=="1" goto :build_portable
if /i "%ARG%"=="nsis" goto :build_nsis
if /i "%ARG%"=="2" goto :build_nsis
if /i "%ARG%"=="dev" goto :run_dev
if /i "%ARG%"=="3" goto :run_dev
if /i "%ARG%"=="clean" goto :clean_dist
if /i "%ARG%"=="4" goto :clean_dist

echo [ERROR] Unknown option: %ARG%
echo Run "build-local.bat --help" to see available commands.
set "EXIT_CODE=1"
goto :done

:show_help
echo File Wheel - Local Windows Build Helper
echo.
echo Usage:
echo   build-local.bat              Open interactive menu
echo   build-local.bat portable     Build portable .exe into dist\File-Wheel-local.exe
echo   build-local.bat nsis         Build unsigned NSIS installer .exe into dist\
echo   build-local.bat dev          Run Tauri dev mode
echo   build-local.bat clean        Remove local dist\ folder
echo   build-local.bat --help       Show this help message
echo.
echo Notes:
echo   - All builds pass --no-sign so no signing key is needed locally.
echo   - Local outputs in dist\ and *.exe are excluded by .gitignore.
set "EXIT_CODE=0"
goto :done

:menu
set "INTERACTIVE=1"
echo ============================================================
echo   File Wheel - Local Build Helper
echo ============================================================
echo   [1] Build portable .exe (fast local test -^> dist\File-Wheel-local.exe)
echo   [2] Build Windows NSIS installer .exe (unsigned local test -^> dist\)
echo   [3] Run Dev Mode (tauri dev)
echo   [4] Clean dist\ folder
echo   [0] Exit
echo ============================================================
set "CHOICE="
set /p "CHOICE=Select an option [0-4]: "
if "%CHOICE%"=="1" goto :build_portable
if "%CHOICE%"=="2" goto :build_nsis
if "%CHOICE%"=="3" goto :run_dev
if "%CHOICE%"=="4" goto :clean_dist
if "%CHOICE%"=="0" goto :done
echo [ERROR] Invalid selection: %CHOICE%
set "EXIT_CODE=1"
goto :done

:check_tools
where cargo >nul 2>&1
if errorlevel 1 goto :err_no_cargo

where tauri.cmd >nul 2>&1
if not errorlevel 1 goto :use_tauri_cmd

cargo tauri --version >nul 2>&1
if not errorlevel 1 goto :use_cargo_tauri

echo [ERROR] Tauri CLI v2 was not found.
echo Install it with one of:
echo   npm install -g @tauri-apps/cli@^2
echo   cargo install tauri-cli@^2
exit /b 1

:use_tauri_cmd
set "TAURI_CMD=call tauri.cmd"
goto :check_linker

:use_cargo_tauri
set "TAURI_CMD=cargo tauri"
goto :check_linker

:err_no_cargo
echo [ERROR] Rust/Cargo was not found in PATH.
echo Install Rust from: https://rustup.rs/
exit /b 1

:check_linker
set "HAS_MSVC=0"
set "HAS_DLLTOOL=0"
set "IS_GNU=0"
set "IS_MSVC=0"

where cl.exe >nul 2>&1
if not errorlevel 1 set "HAS_MSVC=1"

set "VSWHERE=%ProgramFiles(x86)%\Microsoft Visual Studio\Installer\vswhere.exe"
if exist "%VSWHERE%" goto :probe_vswhere
goto :after_vswhere

:probe_vswhere
set "VS_PATH="
for /f "usebackq delims=" %%I in (`"%VSWHERE%" -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath`) do set "VS_PATH=%%I"
if not "!VS_PATH!"=="" set "HAS_MSVC=1"

:after_vswhere
where dlltool.exe >nul 2>&1
if not errorlevel 1 set "HAS_DLLTOOL=1"

where rustup >nul 2>&1
if errorlevel 1 exit /b 0

for /f "usebackq delims=" %%T in (`rustup show active-toolchain`) do (
    echo %%T | findstr /i "gnu" >nul 2>&1
    if not errorlevel 1 set "IS_GNU=1"
    echo %%T | findstr /i "msvc" >nul 2>&1
    if not errorlevel 1 set "IS_MSVC=1"
)

if "%IS_GNU%"=="1" if "%HAS_DLLTOOL%"=="0" goto :err_gnu_no_dlltool
if "%IS_MSVC%"=="1" if "%HAS_MSVC%"=="0" goto :err_msvc_missing
exit /b 0

:err_gnu_no_dlltool
if "%HAS_MSVC%"=="1" goto :err_switch_to_msvc
echo [ERROR] Active Rust toolchain is GNU, but neither MinGW dlltool.exe nor Visual Studio C++ Build Tools was found.
echo Compiling fw-app locally on Windows requires native C/C++ build tools.
echo.
echo Recommended fix:
echo   1. Install Visual Studio Build Tools 2022 with "Desktop development with C++":
echo      https://visualstudio.microsoft.com/visual-cpp-build-tools/
echo   2. Switch Rust to the MSVC toolchain:
echo      rustup default stable-x86_64-pc-windows-msvc
echo   3. Re-run build-local.bat
echo.
echo Alternative: Install MinGW-w64 and ensure dlltool.exe is on PATH.
exit /b 1

:err_switch_to_msvc
echo [WARNING] Active Rust toolchain is GNU and dlltool.exe was not found,
echo           but Visual Studio C++ Build Tools IS installed on this machine.
echo Switch Rust to MSVC and re-run build-local.bat:
echo   rustup default stable-x86_64-pc-windows-msvc
exit /b 1

:err_msvc_missing
echo [ERROR] Active Rust toolchain is MSVC, but Visual Studio C++ Build Tools was not found.
echo Install Visual Studio Build Tools 2022 with "Desktop development with C++":
echo   https://visualstudio.microsoft.com/visual-cpp-build-tools/
exit /b 1

:build_portable
echo.
echo [1/2] Checking local build tools...
call :check_tools
if errorlevel 1 (
    set "EXIT_CODE=1"
    goto :done
)
echo [2/2] Building portable .exe with --no-bundle --no-sign...
pushd "%APP_DIR%"
%TAURI_CMD% build --no-bundle --no-sign
set "BUILD_ERR=!ERRORLEVEL!"
popd
if not "!BUILD_ERR!"=="0" (
    echo [ERROR] Build failed with exit code !BUILD_ERR!.
    set "EXIT_CODE=!BUILD_ERR!"
    goto :done
)
if not exist "%RELEASE_DIR%\fw-app.exe" (
    echo [ERROR] Expected output not found: %RELEASE_DIR%\fw-app.exe
    set "EXIT_CODE=1"
    goto :done
)
if not exist "%DIST_DIR%" mkdir "%DIST_DIR%"
copy /Y "%RELEASE_DIR%\fw-app.exe" "%DIST_DIR%\File-Wheel-local.exe" >nul
echo.
echo [OK] Portable executable ready:
echo      %DIST_DIR%\File-Wheel-local.exe
echo [NOTE] dist\ and *.exe are ignored by .gitignore and will not be pushed to GitHub.
set "EXIT_CODE=0"
goto :done

:build_nsis
echo.
echo [1/2] Checking local build tools...
call :check_tools
if errorlevel 1 (
    set "EXIT_CODE=1"
    goto :done
)
echo [2/2] Building unsigned Windows NSIS installer with -b nsis --no-sign...
pushd "%APP_DIR%"
%TAURI_CMD% build -b nsis --no-sign
set "BUILD_ERR=!ERRORLEVEL!"
popd
if not "!BUILD_ERR!"=="0" (
    echo [ERROR] Build failed with exit code !BUILD_ERR!.
    set "EXIT_CODE=!BUILD_ERR!"
    goto :done
)
if not exist "%RELEASE_DIR%\bundle\nsis\*.exe" (
    echo [ERROR] No NSIS installer .exe found under: %RELEASE_DIR%\bundle\nsis\
    set "EXIT_CODE=1"
    goto :done
)
if not exist "%DIST_DIR%" mkdir "%DIST_DIR%"
copy /Y "%RELEASE_DIR%\bundle\nsis\*.exe" "%DIST_DIR%\" >nul
echo.
echo [OK] NSIS installer copied to:
for %%F in ("%DIST_DIR%\*.exe") do echo      %%~fF
echo [NOTE] dist\ and *.exe are ignored by .gitignore and will not be pushed to GitHub.
set "EXIT_CODE=0"
goto :done

:run_dev
echo.
echo [1/2] Checking local build tools...
call :check_tools
if errorlevel 1 (
    set "EXIT_CODE=1"
    goto :done
)
echo [2/2] Starting Tauri dev mode...
pushd "%APP_DIR%"
%TAURI_CMD% dev
set "EXIT_CODE=!ERRORLEVEL!"
popd
goto :done

:clean_dist
if exist "%DIST_DIR%" (
    rmdir /s /q "%DIST_DIR%"
    echo [OK] Removed %DIST_DIR%
) else (
    echo [OK] Nothing to clean. %DIST_DIR% does not exist.
)
set "EXIT_CODE=0"
goto :done

:done
if "%INTERACTIVE%"=="1" (
    echo.
    pause
)
exit /b %EXIT_CODE%
