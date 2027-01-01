#!/usr/bin/env bash
# W1-02 / W1-07: 迁移编号段、命名、唯一性/递增与非空校验，并输出每个迁移文件的 SHA-256 校验值。
# 运行环境：CI linux-check job（docs/22 附录 D：W1 0001–0099、W2 0100–0199、W3 0200–0299、W6 0300–0399）。
set -euo pipefail

cd "$(dirname "$0")/.."

MIG_DIR="crates/infra-sqlite/migrations"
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

  prev=$version
  sha256sum "$file"
done

echo "migration checksum/numbering check passed: ${#files[@]} file(s)"
