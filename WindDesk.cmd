@echo off
setlocal
set "EXE=%~dp0artifacts\review-final\WindDesk.exe"
if not exist "%EXE%" (
  echo WindDesk review build does not exist.
  echo Run scripts\build-review.ps1 first.
  pause
  exit /b 1
)
start "" "%EXE%"
