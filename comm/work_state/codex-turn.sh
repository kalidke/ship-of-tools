# Sourced only by Codex hooks. Keep opaque ids as a JSON pair, including any punctuation.
# The session also keys the refusal warning on events without a turn id. Extract both in one pass.
SOT_CODEX_TURN=$(jq -rse 'select(length == 1) | .[0] |
    ((.session_id | strings | select(test("^[A-Za-z0-9-]{1,64}$"))) // "") + "|" +
    (if .agent_id != null then "0" elif ([.session_id,.turn_id] | all(.[]; type=="string" and length>0))
     then ([.session_id,.turn_id] | tojson) else "" end)' 2>/dev/null) || SOT_CODEX_TURN=
export SOT_CODEX_HOOK_SESSION="${SOT_CODEX_TURN%%|*}"
SOT_CODEX_TURN="${SOT_CODEX_TURN#*|}"
SOT_CODEX_ROOT=1
SOT_CODEX_TURN="${SOT_CODEX_TURN%$'\r'}"
[ "$SOT_CODEX_TURN" != 0 ] || { SOT_CODEX_ROOT=; SOT_CODEX_TURN=; }
export SOT_CODEX_TURN
