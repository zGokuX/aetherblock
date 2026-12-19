@echo off
rem AetherBlock dedicated server: runs your last played world (or: Start Server.bat --world "My World")
cd /d "%~dp0game"
start "" AetherBlock.exe --server %*
