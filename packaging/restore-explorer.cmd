@echo off
rem Task Manager, "Run new task": restore-explorer
"%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -ExecutionPolicy Bypass -File "%~dp0restore-explorer.ps1" %*
if errorlevel 1 pause
