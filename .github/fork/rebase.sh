#!/usr/bin/env bash
# Puts this fork's commits (everything on this branch since the ytm-rs release it was
# made on) on top of the ytm-rs release $TAG, in the checkout, without pushing.
# The upstream tags go to refs/upstream-tags/, apart from this fork's own tags.
# Writes the fork's commits as a patch to fork.patch.
#
# Where ytm-rs changed the same lines as the fork, git's recorded resolutions in
# .github/fork/rr-cache settle the clashes seen before (git rerere). They are
# recorded on a checkout with LF line endings, so the checkout must have them too
# (core.autocrlf false). A clash none of them settles stops it, naming the files.
set -euo pipefail

UPSTREAM=https://github.com/grapedjuice/ytm-rs
: "${TAG:?TAG must be set, e.g. v0.4.3}"

if [ "$(git config --get core.autocrlf || true)" = "true" ]; then
  echo "This checkout turns line endings into CRLF; the recorded resolutions need LF (core.autocrlf false)."
  exit 1
fi

git config user.name "fork-bot"
git config user.email "fork-bot@users.noreply.github.com"
git config rerere.enabled true
git config rerere.autoupdate true
git_dir=$(git rev-parse --git-dir)
mkdir -p "$git_dir/rr-cache"
cp -r .github/fork/rr-cache/. "$git_dir/rr-cache/"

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

rebasing() { [ -d "$git_dir/rebase-merge" ] || [ -d "$git_dir/rebase-apply" ]; }
git rebase --onto "refs/upstream-tags/$TAG" "refs/upstream-tags/$base" || true
while rebasing; do
  left=$(git diff --name-only --diff-filter=U)
  if [ -n "$left" ]; then
    echo "::error::The fork's commits clash with ytm-rs $TAG in: $(echo $left)"
    git rebase --abort
    exit 1
  fi
  echo "Settled by a recorded resolution; going on."
  GIT_EDITOR=true git rebase --continue || true
done
git merge-base --is-ancestor "refs/upstream-tags/$TAG" HEAD || { echo "the rebase didn't finish"; exit 1; }

git format-patch "refs/upstream-tags/$TAG..HEAD" --stdout > fork.patch
