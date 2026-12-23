#!/usr/bin/env bash
# Runs the handheld end-to-end tests (K6, client/mobile/integration_test) against a fresh stack:
#   ./scripts/run-handheld.sh [--skip-build] [--device macos|linux]
# Starts the same compose stack as the web suite, runs `flutter test integration_test` on a
# desktop build of the app, saves the server log and stops the stack. On Linux without a display
# (CI), it runs under xvfb-run.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
E2E_DIR="$(cd "${SCRIPT_DIR}/.." && pwd)"
REPO_ROOT="$(cd "${E2E_DIR}/.." && pwd)"
export E2E_IMAGE="${E2E_IMAGE:-open-wms:e2e}"
COMPOSE=(docker compose -f "${E2E_DIR}/docker-compose-e2e.yml")

BUILD=true
DEVICE="$([ "$(uname)" = Darwin ] && echo macos || echo linux)"
while [ $# -gt 0 ]; do
  case "$1" in
    --skip-build) BUILD=false ;;
    --device) DEVICE="$2"; shift ;;
    *) echo "Unknown argument: $1" >&2; exit 2 ;;
  esac
  shift
done

RUN_ID="$(date +%Y%m%d_%H%M%S)_$(openssl rand -hex 4)_handheld"
export RUN_DIR="${E2E_BASE_DIR:-/tmp/open-wms-e2e}/${RUN_ID}"
mkdir -p "${RUN_DIR}"/{data,service-logs}
chmod 777 "${RUN_DIR}/data"
# Secrets for this run only; never written into the repo.
export E2E_PASSWORD="${E2E_PASSWORD:-e2e-$(openssl rand -hex 12)}"
export E2E_JWT_SECRET="${E2E_JWT_SECRET:-$(openssl rand -hex 32)}"
echo "Run dir : ${RUN_DIR} (device ${DEVICE})"

if [ "$BUILD" = true ]; then
  docker build -t "${E2E_IMAGE}" "${REPO_ROOT}"
fi

stop() {
  "${COMPOSE[@]}" logs --no-color open-wms > "${RUN_DIR}/service-logs/open-wms.log" 2>&1 || true
  "${COMPOSE[@]}" down -v >/dev/null 2>&1 || true
}
trap stop EXIT
"${COMPOSE[@]}" up -d --wait --wait-timeout 180

cd "${REPO_ROOT}/client/mobile"
RUN=(flutter test integration_test -d "${DEVICE}"
  --dart-define=E2E_BASE_URL="${BASE_URL:-http://localhost:9080}" --dart-define=E2E_PASSWORD="${E2E_PASSWORD}")
if [ "${DEVICE}" = linux ] && [ -z "${DISPLAY:-}" ]; then
  RUN=(xvfb-run -a "${RUN[@]}")
fi
"${RUN[@]}"
