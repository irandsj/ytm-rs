#!/usr/bin/env bash
# Puts this fork's commits (everything on this branch since the ytm-rs release it was
# made on) on top of the ytm-rs release $TAG, in the checkout, without pushing.
# The upstream tags go to refs/upstream-tags/, apart from this fork's own tags.
# Writes the fork's commits as a patch to fork.patch.
set -euo pipefail

UPSTREAM=https://github.com/grapedjuice/ytm-rs
: "${TAG:?TAG must be set, e.g. v0.4.3}"

git config user.name "fork-bot"
git config user.email "fork-bot@users.noreply.github.com"
git fetch --no-tags --quiet "$UPSTREAM" '+refs/tags/v*:refs/upstream-tags/v*'
git rev-parse --verify --quiet "refs/upstream-tags/$TAG" >/dev/null || { echo "ytm-rs has no tag $TAG"; exit 1; }

# The newest ytm-rs release this branch is built on.
base=""
for t in $(git for-each-ref --format='%(refname:lstrip=2)' refs/upstream-tags | grep -E '^v[0-9]+\.[0-9]+\.[0-9]+$' | sort -rV); do
  if git merge-base --is-ancestor "refs/upstream-tags/$t" HEAD; then
    base=$t
    break
  fi
done
[ -n "$base" ] || { echo "no ytm-rs release under this branch"; exit 1; }

echo "Fork commits from $base, onto $TAG:"
git log --oneline "refs/upstream-tags/$base..HEAD"
git rebase --onto "refs/upstream-tags/$TAG" "refs/upstream-tags/$base"
git format-patch "refs/upstream-tags/$TAG..HEAD" --stdout > fork.patch
