#!/usr/bin/env bash
# W1-02 建立迁移编号段、命名、唯一性/递增与非空校验，并输出每个迁移文件的 SHA-256；
# W1-07 增加 --base <git-ref>：逐条比对已合并迁移内容的 SHA-256，变更/删除即失败
# （docs/04 V1.2.17 已执行迁移不可修改；docs/22 §4.1、附录 D 号段与交付物）。
# 运行环境：CI linux-check job（W1 0001–0099、W2 0100–0199、W3 0200–0299）。
set -euo pipefail

cd "$(dirname "$0")/.."

MIG_DIR="crates/infra-sqlite/migrations"
BASE_REF=""

while [[ $# -gt 0 ]]; do
  case "$1" in
    --base)
      if [[ $# -lt 2 || -z "$2" ]]; then
        echo "::error::--base requires a git ref"
        exit 1
      fi
      BASE_REF="$2"
      shift 2
      ;;
    -h|--help)
      echo "usage: bash scripts/check_migrations.sh [--base <git-ref>]"
      exit 0
      ;;
    *)
      echo "::error::unknown argument: $1"
      exit 1
      ;;
  esac
done

if [[ ! -d "$MIG_DIR" ]]; then
  echo "::error::missing migration directory $MIG_DIR"
  exit 1
fi

shopt -s nullglob
files=("$MIG_DIR"/*.sql)
shopt -u nullglob

if [[ ${#files[@]} -eq 0 ]]; then
  echo "::error::no migration files under $MIG_DIR"
  exit 1
fi

declare -A current_sha=()
prev=0
for file in "${files[@]}"; do
  base="$(basename "$file")"
  if [[ ! "$base" =~ ^([0-9]{4})_[a-z0-9][a-z0-9_]*\.sql$ ]]; then
    echo "::error::invalid migration filename: $base (expected 0001_name.sql)"
    exit 1
  fi

  version=$((10#${BASH_REMATCH[1]}))
  if ! (( (version >= 1 && version <= 99) || (version >= 100 && version <= 199) || (version >= 200 && version <= 299) || (version >= 300 && version <= 399) )); then
    echo "::error::migration version $version outside allocated segments 0001–0099 (W1) / 0100–0199 (W2) / 0200–0299 (W3) / 0300–0399 (W6): $base"
    exit 1
  fi
  if (( version <= prev )); then
    echo "::error::migration versions must strictly increase: $base after $prev"
    exit 1
  fi
  if [[ ! -s "$file" ]]; then
    echo "::error::empty migration file: $base"
    exit 1
  fi

  sha="$(sha256sum "$file" | awk '{print $1}')"
  current_sha["$file"]="$sha"
  printf '%s  %s\n' "$sha" "$file"
  prev=$version
done

if [[ -n "$BASE_REF" ]]; then
  if ! git rev-parse --verify "${BASE_REF}^{commit}" >/dev/null 2>&1; then
    echo "::error::base ref not found: $BASE_REF"
    exit 1
  fi

  mapfile -t base_files < <(git ls-tree -r --name-only "$BASE_REF" -- "$MIG_DIR" | grep -E '\.sql$' || true)
  base_max_version=0
  failed=0

  for file in "${base_files[@]}"; do
    base_name="$(basename "$file")"
    if [[ ! "$base_name" =~ ^([0-9]{4})_ ]]; then
      echo "::error::base migration has invalid filename: $file"
      failed=1
      continue
    fi
    base_version=$((10#${BASH_REMATCH[1]}))
    if (( base_version > base_max_version )); then
      base_max_version=$base_version
    fi

    if [[ ! -f "$file" ]]; then
      echo "::error::merged migration deleted or renamed: $file (present in $BASE_REF)"
      failed=1
      continue
    fi

    base_sha="$(git show "${BASE_REF}:${file}" | sha256sum | awk '{print $1}')"
    if [[ "${current_sha[$file]}" != "$base_sha" ]]; then
      echo "::error::merged migration checksum changed: $file"
      echo "::error::  base=$BASE_REF sha256=$base_sha"
      echo "::error::  current   sha256=${current_sha[$file]}"
      echo "::error::  已执行迁移不可修改，任何修正走新的前向迁移 (docs/04 V1.2.17)"
      failed=1
    fi
  done

  if (( failed != 0 )); then
    echo "migration immutability check FAILED against $BASE_REF"
    exit 1
  fi
  if (( prev < base_max_version )); then
    echo "::error::current max migration version $prev is lower than base max version $base_max_version ($BASE_REF)"
    exit 1
  fi

  new_count=$(( ${#files[@]} - ${#base_files[@]} ))
  echo "migration immutability check passed against $BASE_REF: ${#base_files[@]} merged migration(s) unchanged, $new_count new migration(s)"
fi

echo "migration checksum/numbering check passed: ${#files[@]} file(s)"
