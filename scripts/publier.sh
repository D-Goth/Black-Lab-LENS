#!/usr/bin/env bash
set -euo pipefail

repo="D-Goth/Black-Lab-LENS"

git fetch origin --tags --force
version=$(git show origin/main:Cargo.toml | sed -n 's/^version = "\(.*\)"/\1/p' | head -1)
if [ -z "$version" ]; then
  echo "Version introuvable dans Cargo.toml."
  exit 1
fi
if ! git show origin/main:CHANGELOG.md | grep -q "^## $version "; then
  echo "CHANGELOG.md n'a pas de section « ## $version — date » : ajoutez-la avant de publier."
  exit 1
fi
tag="v$version"
sha=$(git rev-parse origin/main)

echo
echo "Version à publier : $tag"
echo "Commit            : $sha"
echo

if git ls-remote --exit-code --tags origin "refs/tags/$tag" >/dev/null 2>&1; then
  echo "Le tag $tag existe déjà sur GitHub."
  echo "Ne le reposez que si sa publication a échoué (croix rouge dans Actions)."
  read -r -p "Le reposer sur ce commit et relancer la publication ? [o/N] " ok
  [ "$ok" = "o" ] || [ "$ok" = "O" ] || exit 1
  git push origin ":refs/tags/$tag"
else
  read -r -p "Publier $tag ? [o/N] " ok
  [ "$ok" = "o" ] || [ "$ok" = "O" ] || exit 1
fi

git tag -f "$tag" "$sha"
git push origin "refs/tags/$tag"
echo
echo "Envoyé. La publication tourne sur GitHub (environ 30 minutes) :"
echo "https://github.com/$repo/actions/workflows/release.yml"
echo "En cas d'échec, ne supprimez pas le passage : relancez simplement ce script."
