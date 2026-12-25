#!/usr/bin/env bash
# Portable environment helper for LARAS verification scripts.
# Product path uses the Laras compiler (bootstrap/C + bootstrap/E1).
# Legacy Rust/Lean replay requirements are not active product dependencies.

laras_require_cmd() {
  local cmd="$1"
  local hint="${2:-}"
  if ! command -v "$cmd" >/dev/null 2>&1; then
    echo "PREREQ_ERROR: missing required command '$cmd'${hint:+ ($hint)}" >&2
    return 127
  fi
}

laras_resolve_env() {
  if [[ -n "${LARAS_ELAN_HOME:-}" ]]; then
    export ELAN_HOME="$LARAS_ELAN_HOME"
    if [[ -d "$ELAN_HOME/bin" ]]; then
      export PATH="$ELAN_HOME/bin:$PATH"
    fi
  elif [[ -n "${ELAN_HOME:-}" ]]; then
    if [[ -d "$ELAN_HOME/bin" ]]; then
      export PATH="$ELAN_HOME/bin:$PATH"
    fi
  elif [[ -d "${HOME:-}/.elan/bin" ]]; then
    export ELAN_HOME="${HOME}/.elan"
    export PATH="$ELAN_HOME/bin:$PATH"
  elif [[ -d "${HOME:-}/.cache/m00/elan-home/bin" ]]; then
    export ELAN_HOME="${HOME}/.cache/m00/elan-home"
    export PATH="$ELAN_HOME/bin:$PATH"
  fi

  laras_require_cmd python3 "install Python 3" || return $?
}
