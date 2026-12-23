@echo off
chcp 65001 >nul
setlocal

set "SERVER_URL=%ARENA_SERVER%"
if "%SERVER_URL%"=="" set "SERVER_URL=__ARENA_SERVER_URL__"
set "SRC_FILE=src\lib.rs"
set "OUT_FILE=my_bot.wasm"

if "%~1"=="--local" goto :local_build

if not exist "%SRC_FILE%" (
  echo [ERROR] Source file not found: %SRC_FILE%
  exit /b 1
)

echo [AI ARENA] Cloud compiling %SRC_FILE% via %SERVER_URL%/api/compile ...
curl.exe -sS -w "%%{http_code}" -X POST --data-binary "@%SRC_FILE%" "%SERVER_URL%/api/compile" -o "%OUT_FILE%.tmp" > "%OUT_FILE%.code"
set /p HTTP_CODE=<"%OUT_FILE%.code"
del /f /q "%OUT_FILE%.code" >nul 2>&1

if "%HTTP_CODE%"=="200" goto :ok

echo [FAIL] Compile failed, HTTP %HTTP_CODE%:
type "%OUT_FILE%.tmp"
echo.
del /f /q "%OUT_FILE%.tmp" >nul 2>&1
exit /b 1

:ok
move /Y "%OUT_FILE%.tmp" "%OUT_FILE%" >nul
echo [OK] Cloud compile and sandbox check passed! Output: %OUT_FILE%
exit /b 0

:local_build
echo [AI ARENA] Using local Rust toolchain...
cargo build --target wasm32-unknown-unknown --release
if errorlevel 1 exit /b 1
copy /Y "target\wasm32-unknown-unknown\release\ai_arena_rust_bot.wasm" "%OUT_FILE%" >nul
echo [OK] Compiled locally: %OUT_FILE%
exit /b 0
