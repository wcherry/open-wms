#!/usr/bin/env bash
# Runs the end-to-end suite (agent_docs/roadmaps/group-k-e2e-testing.md):
#   ./scripts/run-tests.sh [--skip-build] [--report] [playwright args, e.g. tests/smoke]
# Builds the image from the repo (unless --skip-build), makes a run folder with fresh secrets,
# and runs Playwright, whose global setup starts the stack and whose teardown keeps the evidence.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
E2E_DIR="$(cd "${SCRIPT_DIR}/.." && pwd)"
REPO_ROOT="$(cd "${E2E_DIR}/.." && pwd)"
export E2E_IMAGE="${E2E_IMAGE:-open-wms:e2e}"

BUILD=true
SHOW_REPORT=false
PW_ARGS=()
for arg in "$@"; do
  case "$arg" in
    --skip-build) BUILD=false ;;
    --report) SHOW_REPORT=true ;;
    *) PW_ARGS+=("$arg") ;;
  esac
done

RUN_ID="$(date +%Y%m%d_%H%M%S)_$(openssl rand -hex 4)"
export RUN_DIR="${E2E_BASE_DIR:-/tmp/open-wms-e2e}/${RUN_ID}"
mkdir -p "${RUN_DIR}"/{data,service-logs,browser-logs,databases,auth,playwright-artifacts,playwright-report}
# The container runs as its own user: let it write the bind-mounted data folder on Linux too.
chmod 777 "${RUN_DIR}/data"

# Secrets for this run only. They are never written into the repo.
export E2E_PASSWORD="${E2E_PASSWORD:-e2e-$(openssl rand -hex 12)}"
export E2E_JWT_SECRET="${E2E_JWT_SECRET:-$(openssl rand -hex 32)}"

echo "Run ID  : ${RUN_ID}"
echo "Run dir : ${RUN_DIR}"

if [ "$BUILD" = true ]; then
  echo "Building ${E2E_IMAGE} from ${REPO_ROOT}..."
  docker build -t "${E2E_IMAGE}" "${REPO_ROOT}"
elif ! docker image inspect "${E2E_IMAGE}" >/dev/null 2>&1; then
  echo "No ${E2E_IMAGE} image: run without --skip-build first" >&2
  exit 1
fi

cleanup() {
  echo "Interrupted: stopping the stack..."
  docker compose -f "${E2E_DIR}/docker-compose-e2e.yml" down -v >/dev/null 2>&1 || true
  exit 130
}
trap cleanup INT TERM

cd "${E2E_DIR}"
EXIT_CODE=0
yarn playwright test "${PW_ARGS[@]+"${PW_ARGS[@]}"}" || EXIT_CODE=$?

echo ""
echo "Run artifacts: ${RUN_DIR}"
echo "  Report       : yarn playwright show-report ${RUN_DIR}/playwright-report"
echo "  Server log   : ${RUN_DIR}/service-logs/open-wms.log"
echo "  Browser logs : ${RUN_DIR}/browser-logs/"
echo "  Databases    : ${RUN_DIR}/databases/"

if [ "$SHOW_REPORT" = true ]; then
  yarn playwright show-report "${RUN_DIR}/playwright-report"
fi
exit $EXIT_CODE
