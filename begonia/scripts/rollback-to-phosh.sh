#!/usr/bin/env bash
set -euo pipefail

if [ "$(id -u)" -ne 0 ]; then
  echo "Run with sudo: sudo $0" >&2
  exit 1
fi

systemctl disable aether-session.service || true
systemctl stop aether-session.service || true
systemctl enable phosh.service
systemctl start phosh.service
echo "Откат выполнен: возвращён Phosh."
