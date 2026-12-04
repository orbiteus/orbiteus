# Diagram sources (Orbiteus 2.0)

Mermaid files can be rendered in GitHub, VS Code, or exported:

```bash
# example — if @mermaid-js/mermaid-cli is installed
npx --yes @mermaid-js/mermaid-cli -i context.mmd -o context.svg
```

| File | Diagram |
|------|---------|
| [context.mmd](./context.mmd) | System context |
| [containers.mmd](./containers.mmd) | Runtime containers |
| [kernel.mmd](./kernel.mmd) | Kernel components |
| [action-dispatch.mmd](./action-dispatch.mmd) | Action sequence |
| [mcp-shortage-flow.mmd](./mcp-shortage-flow.mmd) | Example MCP use case |
| [spa-explicit-route.mmd](./spa-explicit-route.mmd) | SPA without registry |
| [deployment-default.mmd](./deployment-default.mmd) | Default deploy |
| [module-lifecycle.mmd](./module-lifecycle.mmd) | Module load vs UI |
| [knowledge-ingest.mmd](./knowledge-ingest.mmd) | Document upload → chunks → embeddings |

Canonical copies also live inline in `docs/2.0/*.md`. If they drift, **markdown
wins** until someone regenerates these files.
