#!/usr/bin/env bash
set -euo pipefail

VENV_DIR="${HOME}/.mcraft/venvs/indic-photo-ocr"
REPO_DIR="${HOME}/.mcraft/vendor/IndicPhotoOCR"

echo "Setting up local offline IndicPhotoOCR environment in ${VENV_DIR}..."
mkdir -p "$(dirname "${VENV_DIR}")" "$(dirname "${REPO_DIR}")"

python3 -m venv "${VENV_DIR}"
"${VENV_DIR}/bin/pip" install --upgrade pip wheel

if [ ! -d "${REPO_DIR}/.git" ]; then
  git clone --depth 1 https://github.com/Bhashini-IITJ/IndicPhotoOCR.git "${REPO_DIR}"
fi

"${VENV_DIR}/bin/pip" install -e "${REPO_DIR}"
echo "IndicPhotoOCR installed cleanly at ${VENV_DIR}."
