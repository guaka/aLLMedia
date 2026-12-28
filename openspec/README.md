# OpenSpec for aLLMedia

`specs/` describes shipped behavior. `changes/` contains proposals and implementation checklists. Start with [model settings](specs/model-settings/spec.md) and the [Settings tabs proposal](changes/settings-tabs/proposal.md).

The CLI is optional for building and running aLLMedia. These examples use OpenSpec 1.6.0:

```sh
npx --yes @fission-ai/openspec@1.6.0 list
npx --yes @fission-ai/openspec@1.6.0 status --change settings-tabs
npx --yes @fission-ai/openspec@1.6.0 validate --all --strict
```

With the CLI installed, use `openspec new change <name>` and follow `openspec status --change <name>`. The repository includes generated OpenCode commands and skills in `.opencode/`. Use `/opsx:propose` to start a proposal. Archive after the corresponding implementation merges.
