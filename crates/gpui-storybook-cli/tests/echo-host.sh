#!/bin/sh
# Echo the tool request as a structured result without starting a renderer.
set -eu
IFS= read -r _
printf '%s\n' '{"jsonrpc":"2.0","id":1,"result":{}}'
IFS= read -r _
IFS= read -r request
if [ -n "${STORYBOOK_FIXTURE_RESULT:-}" ]; then
    printf '{"jsonrpc":"2.0","id":2,"result":{"structuredContent":%s}}\n' "$STORYBOOK_FIXTURE_RESULT"
    exit 0
fi
printf '{"jsonrpc":"2.0","id":2,"result":{"structuredContent":{"capture_selectors":"%s","request":%s}}}\n' \
    "${FRAME_CAPTURE_ROUTE+x}${FRAME_CAPTURE_PATH+x}${WGPU_CAPTURE_ROUTE+x}${WGPU_CAPTURE_PATH+x}" "$request"
