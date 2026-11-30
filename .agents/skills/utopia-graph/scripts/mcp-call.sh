#!/bin/sh
set -eu
usage='usage: mcp-call.sh <graph.utopia> <tool> [<json arguments>]
One call to a Utopia MCP tool through `ut mcp --graph <graph.utopia>` on stdio. The arguments
are a JSON object, given as the third word or on stdin. $UT names the binary (default: ut).
Exit 0: the result is on stdout. Exit 1: the tool refused or failed, and its text (which says
whether anything was written) is on stderr. Exit 2: the call did not reach a tool.'
[ $# -ge 2 ] || { printf '%s\n' "$usage" >&2; exit 2; }
graph=$1 tool=$2
if [ $# -ge 3 ]; then args=$3; else args=$(cat); fi
command -v jq >/dev/null || { echo "mcp-call.sh needs jq" >&2; exit 2; }
request=$(jq -cn --arg tool "$tool" --argjson args "$args" '{jsonrpc: "2.0", id: 1,
  method: "tools/call", params: {name: $tool, arguments: $args, _meta: {
  "io.modelcontextprotocol/protocolVersion": "2026-07-28",
  "io.modelcontextprotocol/clientCapabilities": {}}}}') || exit 2
log=$(mktemp)
trap 'rm -f "$log"' EXIT
answer=$(printf '%s\n' "$request" | ${UT:-ut} mcp --graph "$graph" 2>"$log") || true
printf '%s' "$answer" | jq -e 'has("result")' >/dev/null 2>&1 || {
  printf '%s\n' "${answer:-no answer from ${UT:-ut} mcp}" >&2
  grep -v '^utopia mcp: era=' "$log" >&2 || true
  exit 2; }
text=$(printf '%s' "$answer" | jq -r '[.result.content[]?.text] | join("\n")')
if printf '%s' "$answer" | jq -e '.result.isError == true' >/dev/null; then
  printf '%s\n' "$text" >&2; exit 1
fi
printf '%s\n' "$text"
