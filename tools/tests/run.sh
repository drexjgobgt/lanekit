#!/bin/bash
powershell -NoProfile -File tools/tests/live.ps1 -Exe "$(cygpath -w "$PWD/app/target/release/lanekit.exe")" -Out "$(cygpath -w "$(cat /tmp/S)/live")" -Only "$1"
