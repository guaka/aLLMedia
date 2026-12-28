# Working on aLLMedia

## Worktrees

- Use a dedicated Git worktree and branch for each independent change. Keep the primary checkout on `main` and leave its files untouched.
- Check `git status --short --branch` and `git worktree list` before starting. Fetch `origin` and base new work on `origin/main` unless the task depends on a specific branch.
- Example: `git worktree add -b feature/chat-tabs .local/chat-tabs origin/main`. Run edits, builds, tests and packaging inside that worktree.
- Continue related work in its existing worktree. Give parallel agents separate worktrees when their changes overlap. Preserve other people's changes, stashes and worktrees.

## Pull requests

- Deliver changes through pull requests. Stage only the intended files, review the staged diff, and run `git diff --cached --check`.
- Run `sh scripts/ci.sh` for code changes. For Mac UI changes, include native checks and describe any manual verification. Document skipped checks and any changes to network or local file access.
- Push the task branch and open a draft PR against `main` using the repository PR template. Update an existing PR for follow-up work on the same branch. Link dependencies if the PR targets another branch.
- Report the PR URL and test results. Leave merging, force-pushing and worktree removal to the user unless explicitly requested.

## OpenSpec

- Check `openspec/specs/` for current behavior and `openspec/changes/` for active proposals before changing a feature.
- For a new capability, run `openspec new change <name>` in the task worktree. Record requirements as scenarios and link the change to its implementation PR.
- Validate with `openspec validate --all --strict`. After the feature lands, archive the change with `openspec archive <name>` and review the resulting specs.
