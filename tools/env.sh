#!/usr/bin/env bash
# Portable environment helper for LARAS verification scripts.
# Removes hardcoded developer paths while respecting explicit ELAN_HOME /
# LARAS_ELAN_HOME / PATH settings and failing with a precise prerequisite error.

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

  laras_require_cmd cargo "install Rust toolchain or add cargo to PATH" || return $?
  laras_require_cmd rustc "install Rust toolchain or add rustc to PATH" || return $?
  laras_require_cmd lean "set ELAN_HOME or LARAS_ELAN_HOME to a Lean 4.37.1 elan home" || return $?
  laras_require_cmd lake "set ELAN_HOME or LARAS_ELAN_HOME to a Lean 4.37.1 elan home" || return $?
  laras_require_cmd ld "install GNU binutils" || return $?
  laras_require_cmd objdump "install GNU binutils" || return $?
  laras_require_cmd python3 "install Python 3" || return $?
}

laras_resolve_env || exit $?
