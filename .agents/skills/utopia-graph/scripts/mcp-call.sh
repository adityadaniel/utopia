#!/bin/sh
set -eu
usage='usage: mcp-call.sh <graph.utopia> <tool> [<json arguments>]
One call to a Utopia MCP tool through `ut mcp --graph <graph.utopia>` on stdio. The arguments
are one JSON object, given as the third word or on stdin. $UT is the path of the binary
(default: ut).
Exit 0: the result is on stdout. Exit 1: the tool refused or failed (its text is on stderr);
read back before retrying a write unless it says nothing was written. Exit 2: the call never reached a tool. Exit 3: the outcome
is unknown (the call may have run): read back before you try a write again.'
if [ $# -lt 2 ] || [ $# -gt 3 ]; then printf '%s\n' "$usage" >&2; exit 2; fi
graph=$1 tool=$2 ut=${UT:-ut}
command -v jq >/dev/null || { echo "mcp-call.sh needs jq" >&2; exit 2; }
command -v "$ut" >/dev/null || { echo "no binary $ut: put ut on PATH or set UT" >&2; exit 2; }
build='if length == 1 and (.[0] | type) == "object" then .[0]
  else error("the arguments must be one JSON object") end
  | {jsonrpc: "2.0", id: 1, method: "tools/call", params: {name: $tool, arguments: .,
     _meta: {"io.modelcontextprotocol/protocolVersion": "2026-07-28",
             "io.modelcontextprotocol/clientCapabilities": {}}}}'
if [ $# -eq 3 ]; then
  request=$(printf '%s' "$3" | jq -cs --arg tool "$tool" "$build") || exit 2
else
  request=$(jq -cs --arg tool "$tool" "$build") || exit 2
fi
log=$(mktemp) || exit 2
trap 'rm -f "$log"' EXIT
answer=$(printf '%s\n' "$request" | "$ut" mcp --graph "$graph" 2>"$log") || true
kind=none
if [ -n "$answer" ]; then
  kind=$(printf '%s' "$answer" | jq -rs 'if length == 1 and (.[0] | type) == "object"
    then (if .[0] | has("result") then "result" elif .[0] | has("error") then "error"
          else "none" end) else "none" end' 2>/dev/null) || kind=none
fi
case $kind in
  error) printf '%s' "$answer" | jq -r '.error.message' >&2; exit 2 ;;
  result) ;;
  *)
    echo "no answer from $ut mcp: the call may have run; read back before you try again" >&2
    grep -v '^utopia mcp: era=' "$log" >&2 || true
    exit 3 ;;
esac
text=$(printf '%s' "$answer" | jq -r '[.result.content[]?.text] | join("\n")')
if printf '%s' "$answer" | jq -e '.result.isError == true' >/dev/null; then
  printf '%s\n' "$text" >&2; exit 1
fi
printf '%s\n' "$text"
