#!/usr/bin/env bash
# System libraries eframe / winit need to build on Ubuntu (CI and release runners).
set -euo pipefail
sudo apt-get update
sudo apt-get install -y --no-install-recommends \
  libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev libxkbcommon-dev \
  libwayland-dev libgl1-mesa-dev
