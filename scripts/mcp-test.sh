#!/usr/bin/env bash
# mcp-test.sh — Test rscope MCP server tools from the terminal.
#
# Usage:
#   ./scripts/mcp-test.sh blast_radius compute_recall 2
#   ./scripts/mcp-test.sh callers compute_recall 1
#   ./scripts/mcp-test.sh calls run_search_phase 2
#   ./scripts/mcp-test.sh impact compute_recall 2
#   ./scripts/mcp-test.sh map crates/ 2
#   ./scripts/mcp-test.sh trace_data compute_recall ground_truth 2
#   ./scripts/mcp-test.sh list                    # list all tools
#   ./scripts/mcp-test.sh all                     # run all tools

set -euo pipefail

TOOL="${1:-list}"
ROOT="${RSCOPE_PROJECT_ROOT:-$(pwd)}"
MCP_BIN="${MCP_BIN:-rscope-mcp}"

# Build the JSON-RPC messages
init='{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"mcp-test","version":"0.1"}}}'
notif='{"jsonrpc":"2.0","method":"notifications/initialized"}'

call_tool() {
  local name="$1"
  local args="$2"
  echo "{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"tools/call\",\"params\":{\"name\":\"$name\",\"arguments\":$args}}"
}

run_mcp() {
  local tool_call="$1"
  # Feed init + notification + tool call, then wait for responses
  (
    echo "$init"
    sleep 0.3
    echo "$notif"
    sleep 0.3
    echo "$tool_call"
    sleep 15
  ) |
    "$MCP_BIN" --root "$ROOT" 2>/dev/null |
    tail -1 |
    python3 -c "
import sys, json
try:
    d = json.load(sys.stdin)
    if 'result' in d:
        text = d['result'].get('content', [{}])[0].get('text', '')
        is_err = d['result'].get('isError', False)
        if is_err:
            print(f'ERROR: {text}')
        else:
            print(text)
    elif 'error' in d:
        print(f'PROTOCOL ERROR: {d[\"error\"]}')
    else:
        print(json.dumps(d, indent=2))
except Exception as e:
    print(f'PARSE ERROR: {e}')
    print(sys.stdin.read()[:200])
"
}

case "$TOOL" in
  list)
    (
      echo "$init"
      sleep 0.3
      echo "$notif"
      sleep 0.3
      echo '{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}'
      sleep 3
    ) |
      "$MCP_BIN" --root "$ROOT" 2>/dev/null |
      tail -1 |
      python3 -c "
import sys, json
d = json.load(sys.stdin)
tools = d['result']['tools']
print(f'{len(tools)} tools:')
for t in tools:
    print(f'  {t[\"name\"]:15s}  {t[\"description\"][:70]}')
"
    ;;

  blast_radius)
    fn="${2:?usage: mcp-test.sh blast_radius <function> [depth]}"
    depth="${3:-3}"
    run_mcp "$(call_tool blast_radius "{\"function\":\"$fn\",\"depth\":$depth}")"
    ;;

  callers)
    fn="${2:?usage: mcp-test.sh callers <function> [depth]}"
    depth="${3:-1}"
    run_mcp "$(call_tool callers "{\"function\":\"$fn\",\"depth\":$depth}")"
    ;;

  calls)
    fn="${2:?usage: mcp-test.sh calls <function> [depth]}"
    depth="${3:-5}"
    run_mcp "$(call_tool calls "{\"function\":\"$fn\",\"depth\":$depth}")"
    ;;

  impact)
    fn="${2:?usage: mcp-test.sh impact <function> [depth]}"
    depth="${3:-5}"
    run_mcp "$(call_tool impact "{\"function\":\"$fn\",\"depth\":$depth}")"
    ;;

  map)
    path="${2:-}"
    depth="${3:-3}"
    if [ -n "$path" ]; then
      run_mcp "$(call_tool map "{\"path\":\"$path\",\"depth\":$depth}")"
    else
      run_mcp "$(call_tool map "{\"depth\":$depth}")"
    fi
    ;;

  trace_data)
    fn="${2:?usage: mcp-test.sh trace_data <function> <expression> [depth]}"
    expr="${3:?usage: mcp-test.sh trace_data <function> <expression> [depth]}"
    depth="${4:-5}"
    run_mcp "$(call_tool trace_data "{\"function\":\"$fn\",\"expression\":\"$expr\",\"depth\":$depth}")"
    ;;

  all)
    echo "=== tools/list ==="
    "$0" list
    echo ""
    echo "=== blast_radius ==="
    "$0" blast_radius compute_recall 2
    echo ""
    echo "=== callers ==="
    "$0" callers compute_recall 1
    echo ""
    echo "=== calls ==="
    "$0" calls run_search_phase 2
    echo ""
    echo "=== impact ==="
    "$0" impact compute_recall 2
    echo ""
    echo "=== map ==="
    "$0" map crates/ 2
    echo ""
    echo "=== trace_data ==="
    "$0" trace_data compute_recall ground_truth 2
    ;;

  *)
    echo "Usage: mcp-test.sh <tool> [args...]"
    echo "Tools: list, blast_radius, callers, calls, impact, map, trace_data, all"
    exit 1
    ;;
esac
