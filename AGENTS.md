# Agent Instructions

## Commits
- Do **not** add `Co-authored-by:` trailers for Claude, OpenCode, or any AI/agent to commit messages.
- Do **not** attribute commits to AI co-authors. Use only the configured Git user identity.
- Keep commit messages clear and descriptive.

## Branching & pushing
- Do **not** merge commits or branches (no `git merge`, no fast-forwarding `main`).
- **Never push to `main`** (or `origin/main`). Commit work on the current feature/release branch (e.g. `next_release`) and push only that branch; leave merging into `main` to the maintainer.
