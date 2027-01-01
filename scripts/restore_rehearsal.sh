#!/usr/bin/env bash
# W1-05: 备份恢复演练脚本。
# 在隔离临时目录重复执行「备份 → 变更现场 → 前置备份 → 校验 → 恢复 → 数据/资产一致性校验」
# 全链路；不触碰真实用户数据目录（docs/15 §9.2 隔离目录演练并记录结果）。
#
# 用法：bash scripts/restore_rehearsal.sh
# 依赖：cargo 可用；演练目录由 CREATOR_OS_W1_05_DIR 覆盖，便于重复执行。
set -euo pipefail

cd "$(dirname "$0")/.."

WORK_DIR="$(mktemp -d "${TMPDIR:-/tmp}/creator-os-restore-rehearsal.XXXXXX")"
export CREATOR_OS_W1_05_DIR="$WORK_DIR"
trap 'rm -rf "$WORK_DIR"' EXIT

echo "restore rehearsal isolated dir: $WORK_DIR"
cargo test -p infra-sqlite --test backup_restore_integration -- --nocapture
echo "restore rehearsal passed: backup/verify/restore round-trip verified in $WORK_DIR"
