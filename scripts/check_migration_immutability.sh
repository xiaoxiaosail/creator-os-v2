#!/usr/bin/env bash
# W1-07: 已合并迁移 checksum 不可变校验（docs/04 V1.2.17；docs/22 §4.1、附录 D）
#
# 与 W1-02 的 scripts/check_migrations.sh 互补：
#   - check_migrations.sh 负责文件名/号段/递增/非空与当前 checksum 输出；
#   - 本脚本对比基准提交（origin/main 或 MIGRATION_BASE_SHA）中已合并迁移的
#     blob SHA-256 与当前工作树，任何修改、删除、改名均失败（fail-closed）。
# 只在 CI（或本地验证脚本行为）运行，不在数据库事务中执行 IO/哈希。
set -euo pipefail

cd "$(dirname "$0")/.."

MIG_DIR="crates/infra-sqlite/migrations"
BASE_SHA="${MIGRATION_BASE_SHA:-}"

if [[ ! -d "$MIG_DIR" ]]; then
  echo "::error::missing migration directory $MIG_DIR"
  exit 1
fi

if [[ -n "$BASE_SHA" ]]; then
  if ! git cat-file -e "${BASE_SHA}^{commit}" 2>/dev/null; then
    echo "::error::MIGRATION_BASE_SHA is not a valid commit: $BASE_SHA"
    exit 1
  fi
elif git rev-parse --verify -q origin/main >/dev/null 2>&1; then
  BASE_SHA="$(git rev-parse origin/main)"
elif git rev-parse --verify -q HEAD^1 >/dev/null 2>&1; then
  BASE_SHA="$(git rev-parse HEAD^1)"
else
  echo "::error::cannot resolve base commit for immutability check (no origin/main, no HEAD^1, no MIGRATION_BASE_SHA)"
  exit 1
fi

mapfile -t base_files < <(git ls-tree -r --name-only "$BASE_SHA" -- "$MIG_DIR" | grep -E '\.sql$' || true)
shopt -s nullglob
current_files=("$MIG_DIR"/*.sql)
shopt -u nullglob

if [[ ${#current_files[@]} -eq 0 ]]; then
  echo "::error::no migration files under $MIG_DIR"
  exit 1
fi

errors=0

# 1. 已合并迁移必须逐字节不变（checksum 变化即失败）。
for base_path in "${base_files[@]}"; do
  if [[ ! -f "$base_path" ]]; then
    echo "::error::already-merged migration deleted or renamed: $base_path (base $BASE_SHA)"
    errors=$((errors + 1))
    continue
  fi
  base_hash="$(git show "${BASE_SHA}:${base_path}" | sha256sum | awk '{print $1}')"
  current_hash="$(sha256sum "$base_path" | awk '{print $1}')"
  if [[ "$base_hash" != "$current_hash" ]]; then
    echo "::error::already-merged migration checksum changed: $base_path"
    echo "         base=${base_hash} (${BASE_SHA})"
    echo "         head=${current_hash}"
    echo "         fix: never edit executed migrations; add a new forward migration (docs/04 V1.2.17)"
    errors=$((errors + 1))
  else
    echo "OK immutable: $base_path  sha256=$current_hash"
  fi
done

# 2. 当前所有迁移仍在已分配号段内且严格递增（含 W6 0300–0399）。
declare -A seen_versions=()
prev=0
for file in "${current_files[@]}"; do
  base="$(basename "$file")"
  if [[ ! "$base" =~ ^([0-9]{4})_[a-z0-9][a-z0-9_]*\.sql$ ]]; then
    echo "::error::invalid migration filename: $base (expected 0001_name.sql)"
    errors=$((errors + 1))
    continue
  fi
  version=$((10#${BASH_REMATCH[1]}))
  if ! (( (version >= 1 && version <= 99) || (version >= 100 && version <= 199) || (version >= 200 && version <= 299) || (version >= 300 && version <= 399) )); then
    echo "::error::migration version $version outside allocated segments 0001–0099 (W1) / 0100–0199 (W2) / 0200–0299 (W3) / 0300–0399 (W6): $base"
    errors=$((errors + 1))
    continue
  fi
  if (( version <= prev )); then
    echo "::error::migration versions must strictly increase: $base after $prev"
    errors=$((errors + 1))
    continue
  fi
  if [[ -n "${seen_versions[$version]:-}" ]]; then
    echo "::error::duplicate migration version $version: $base"
    errors=$((errors + 1))
  fi
  seen_versions[$version]="$base"
  prev=$version
done

# 3. 基准中不存在的编号不得被“改名复用”为已合并编号。
if (( ${#base_files[@]} > 0 )); then
  max_base=0
  for base_path in "${base_files[@]}"; do
    b="$(basename "$base_path")"
    [[ "$b" =~ ^([0-9]{4})_ ]] && v=$((10#${BASH_REMATCH[1]})) && (( v > max_base )) && max_base=$v
  done
  for file in "${current_files[@]}"; do
    b="$(basename "$file")"
    [[ "$b" =~ ^([0-9]{4})_ ]] || continue
    v=$((10#${BASH_REMATCH[1]}))
    if (( v <= max_base )); then
      present_in_base=0
      for base_path in "${base_files[@]}"; do
        [[ "$base_path" == "$file" ]] && present_in_base=1 && break
      done
      if (( present_in_base == 0 )); then
        echo "::error::new migration reuses an already-merged version range (<= $max_base): $file"
        errors=$((errors + 1))
      fi
    fi
  done
fi

if (( errors > 0 )); then
  echo "migration immutability check FAILED: $errors error(s) against base $BASE_SHA"
  exit 1
fi

new_count=$(( ${#current_files[@]} - ${#base_files[@]} ))
echo "migration immutability check passed: base=$BASE_SHA, immutable=${#base_files[@]}, current=${#current_files[@]}, new=$new_count"
