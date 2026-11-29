#!/bin/sh
# DLL test bench (Linux / NI Linux RT x64 with Python). Open http://localhost:8765
cd "$(dirname "$0")" && exec python3 server.py
