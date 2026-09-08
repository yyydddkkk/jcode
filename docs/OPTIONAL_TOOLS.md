# Optional built-in tools

The full tool profile keeps core coding tools directly visible. By default,
`browser`, `gmail`, `maintainer_feedback`, `schedule`, `initiative`, and
`side_panel` are available through a small `tool_catalog` interface rather than
shipping their full schemas in the initial prompt.

1. Call `tool_catalog` with `{"action":"list"}` to see available capabilities.
2. Use `{"action":"describe","name":"gmail"}` to retrieve one full schema.
3. Use `{"action":"call","name":"gmail","arguments_json":"{\"action\":\"labels\",\"intent\":\"List email labels\"}"}`
   to dispatch through the normal tool executor. Authentication requirements and
   confirmations are unchanged. Discovery itself does not authorize side effects.

The catalog is limited to these optional built-ins, not an arbitrary execution
escape hatch. Session allow/deny policy applies to both discovery and execution.
Explicit tool allow-lists remain eager. Disabling `tool_catalog` also keeps the
remaining optional tools eager so they cannot become inaccessible.

Discovery does not change the locked tool list or invalidate the provider prefix
cache. Retrieved schemas become ordinary tool-result context. This saves initial
context at the cost of a discovery round trip when an optional capability is used.
Direct calls to the original tool names remain supported for existing sessions.

To restore the previous eager surface, set this in `~/.jcode/config.toml` and
start a new session (restart the daemon if its config snapshot is already loaded):

```toml
[tools]
defer_optional_tools = false
```

MCP exposure remains separately controlled by `tools.mcp_tools`.

## Swarm schema

Swarm now advertises `message` for direct, channel, and broadcast messages
(selected by `to_session`, `channel`, or neither), `start` instead of
`start_task`, `to_session` for all single-agent targets, and `prompt` for spawn
instructions. The older action and argument spellings still execute unchanged.
Task-DAG, review gates, reporting, and recovery capabilities remain exposed.
