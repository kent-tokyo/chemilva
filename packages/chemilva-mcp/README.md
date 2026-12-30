# chemilva-mcp

<!-- mcp-name: io.github.kent-tokyo/chemilva -->

The [Model Context Protocol](https://modelcontextprotocol.io) server of
[Chemilva](https://github.com/kent-tokyo/chemilva), so that an AI assistant can
run chemical safety checks. With [uv](https://docs.astral.sh/uv/):

```json
{"mcpServers": {"chemilva": {"command": "uvx", "args": ["chemilva-mcp"]}}}
```

Five read-only tools, which work offline from bundled data:

- check a CAS number against a Japanese chemical law list
- calculate the GHS classification of a mixture (CLP or JIS rules)
- check a safety data sheet (SDS) held as JSON
- search HS codes for chemicals
- look up a UN number (US 49 CFR, Japan air and sea)

Every answer keeps its sources, basis date and unconfirmed items. None is a
compliance or classification decision.

This package only starts the server: the code and the data are in
[`chemilva`](https://pypi.org/project/chemilva/), which it installs at the same version.
