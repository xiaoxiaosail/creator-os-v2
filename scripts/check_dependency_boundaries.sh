#!/usr/bin/env bash
# Dependency boundary static check (M0-N-01; docs/22 §3, docs/06 §5.1).
#
# Asserts the layering direction application → domain → shared, and that `shared` and
# `domain` never pull infrastructure crates or forbidden runtimes. Direct path/registry
# dependencies declared in each crate's `[dependencies]`, `[dev-dependencies]` and
# `[build-dependencies]` blocks are inspected; transitive dependencies are enforced by
# the adapter crates staying behind the domain ports.
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/.."

FORBIDDEN_RUNTIME="sqlx tokio tauri reqwest keyring rmcp"
FAIL=0

check() {
  local manifest="$1"
  local label="$1"
  shift 2
  local name section
  for name in "$@"; do
    for section in dependencies dev-dependencies build-dependencies; do
      if awk -v sec="[${section}]" '
        $0 == sec { f=1; next }
        /^\[/{ f=0 }
        f { print }
      ' "$manifest" | grep -Eq "^[[:space:]]*${name}[[:space:]]*="; then
        echo "BOUNDARY VIOLATION: ${label} depends on forbidden crate '${name}' in [${section}] (${manifest})"
        FAIL=1
      fi
    done
  done
}

# shared: contract-only; no sibling domain/application/infra crates, no runtime frameworks.
check crates/shared/Cargo.toml shared \
  domain application infra-ai infra-security infra-sqlite infra-storage mcp-server worker \
  ${FORBIDDEN_RUNTIME}

# domain: no application/infra crates, no infrastructure runtimes.
check crates/domain/Cargo.toml domain \
  application infra-ai infra-security infra-sqlite infra-storage mcp-server worker \
  ${FORBIDDEN_RUNTIME}

# application: no infra-* crates; orchestrates through domain ports only.
check crates/application/Cargo.toml application \
  infra-ai infra-security infra-sqlite infra-storage mcp-server worker \
  ${FORBIDDEN_RUNTIME}

if [ "$FAIL" -ne 0 ]; then
  echo "dependency boundary check FAILED"
  exit 1
fi

echo "dependency boundary check passed"
