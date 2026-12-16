#!/bin/bash
# Source: https://github.community/t5/How-to-use-Git-and-GitHub/How-to-create-full-release-from-command-line-not-just-a-tag/m-p/16072/highlight/true#M4943

set -e

version=$1
shift || true

# Release steps, in execution order. Use --from/--skip to resume a partial run.
STEPS=(changelog version tag npm cargo release signature)

usage() {
    echo "Usage: $0 <version> [--from <step>] [--skip <step>[,<step>...]]"
    echo "Steps (in order): ${STEPS[*]}"
    echo "  --from <step>  start at this step (skip every step before it)"
    echo "  --skip <step>  comma-separated list of steps to skip"
}

FROM_STEP=""
SKIP_LIST=""
while [ $# -gt 0 ]; do
    case "$1" in
        --from)
            FROM_STEP="$2"
            shift 2
            ;;
        --from=*)
            FROM_STEP="${1#*=}"
            shift
            ;;
        --skip)
            SKIP_LIST="$2"
            shift 2
            ;;
        --skip=*)
            SKIP_LIST="${1#*=}"
            shift
            ;;
        -h|--help)
            usage
            exit 0
            ;;
        *)
            echo "Unknown argument: $1" > /dev/stderr
            usage > /dev/stderr
            exit 1
            ;;
    esac
done

step_index() {
    local name="$1" i=0 s
    for s in "${STEPS[@]}"; do
        if [ "$s" = "$name" ]; then
            echo "$i"
            return 0
        fi
        i=$((i + 1))
    done
    return 1
}

if [ -n "$FROM_STEP" ] && ! step_index "$FROM_STEP" > /dev/null; then
    echo "Unknown step '$FROM_STEP'. Valid steps: ${STEPS[*]}" > /dev/stderr
    exit 1
fi
if [ -n "$SKIP_LIST" ]; then
    IFS=',' read -r -a _skip_check <<< "$SKIP_LIST"
    for _s in "${_skip_check[@]}"; do
        if ! step_index "$_s" > /dev/null; then
            echo "Unknown step '$_s'. Valid steps: ${STEPS[*]}" > /dev/stderr
            exit 1
        fi
    done
fi

should_run() {
    local name="$1" idx fidx s
    idx="$(step_index "$name")" || return 1
    if [ -n "$FROM_STEP" ]; then
        fidx="$(step_index "$FROM_STEP")"
        if [ "$idx" -lt "$fidx" ]; then
            return 1
        fi
    fi
    if [ -n "$SKIP_LIST" ]; then
        IFS=',' read -r -a _skip <<< "$SKIP_LIST"
        for s in "${_skip[@]}"; do
            if [ "$s" = "$name" ]; then
                return 1
            fi
        done
    fi
    return 0
}

if [ -z "$version" ]; then
    echo 'Version is empty. Please add a version as first argument';
    exit 1;
fi

if [[ "$version" =~ [a-z]+ ]]; then
    echo 'Version must not contain any letter, "v" prefix is added in the script.';
    exit 1;
fi

if ! command -v jq &> /dev/null
then
    echo "jq could not be found"
    exit
fi

if ! command -v gpg &> /dev/null
then
    echo "gpg could not be found"
    exit
fi

if ! command -v curl &> /dev/null
then
    echo "curl could not be found"
    exit
fi

branch=$(git rev-parse --abbrev-ref HEAD)
token=$(git config github.token)

if [ -z "$token" ]; then
    echo 'Token is empty. Please run git config --add github.token "123"';
    exit 1;
fi

repo_full_name=$(git config --get remote.origin.url)
url=$repo_full_name
re="^(https|git)(:\/\/|@)([^\/:]+)[\/:]([^\/:]+)\/(.+).git$"

if [[ $url =~ $re ]]; then
    protocol=${BASH_REMATCH[1]}
    separator=${BASH_REMATCH[2]}
    hostname=${BASH_REMATCH[3]}
    user=${BASH_REMATCH[4]}
    repo=${BASH_REMATCH[5]}
fi

check_token() {
    RELEASES="$(curl -s -H "Authorization: token $token" -H "Accept: application/vnd.github+json" "https://api.github.com/repos/$user/$repo/releases")"

    if [ "$(echo "${RELEASES}" | jq -r 'if type=="object" then has("message") else "false" end')" != "false" ]; then
        echo "Your token is invalid !" > /dev/stderr
        echo "invalid: $RELEASES" > /dev/stderr
        echo 'Please run: git config --add github.token "new_token"';
        exit 1
    fi

    echo 'Token is valid.'
}

function generate_post_data {
  local prev_tag vars_summary diff_cmd
  prev_tag="$(git describe --tags --abbrev=0 "v$version^" 2>/dev/null || echo "HEAD~1")"
  if [ -x ./target/release/mariadb-mysql-kbs ]; then
    diff_cmd=(./target/release/mariadb-mysql-kbs variables-diff)
  else
    diff_cmd=(cargo run --quiet --bin mariadb-mysql-kbs -- variables-diff)
  fi
  vars_summary="$("${diff_cmd[@]}" --from "$prev_tag" --to "v$version" --limit 1000 2>/dev/null \
      || echo "(variables diff unavailable)")"
  jq -n \
    --arg tag "v$version" \
    --arg branch "$branch" \
    --arg body "Version $version

## Variables added/removed since $prev_tag

\`\`\`
$vars_summary
\`\`\`" \
    '{tag_name: $tag, target_commitish: $branch, name: $tag, body: $body, draft: true, prerelease: false}'
}

function uploadArtifact {
    FILE_NAME="$1"
    MIME_TYPE="$2"
    ARTIFACT_OUT=$(curl -# -S -s -L \
        -H "Authorization: token ${token}" \
        -H "Content-Type: ${MIME_TYPE}" \
        --data-binary @${FILE_NAME} \
        "https://uploads.github.com/repos/$user/$repo/releases/$releaseId/assets?name=${FILE_NAME}")
    echo "Uploaded: $(echo $ARTIFACT_OUT | jq -r '.name')."
}

check_token

tmp=$(mktemp)

if should_run changelog; then
    echo "Update changelog file"
    NEXT_VERSION="v$version" npm run changelog-file-next
    git diff

    read -r -p "Are you sure to commit the diff? [Y/n]" response
    response=${response,,} # tolower
    if [[ $response =~ ^(yes|y| ) ]] || [[ -z $response ]]; then
        git add CHANGELOG.md
        git commit --allow-empty --message "update: changelog" --message "[changelog skip]"
    fi
else
    echo "Skipping step: changelog"
fi

if should_run version; then
    echo "Change package versions"

    jq --indent 4 --arg a "$version" '.version = $a' package.json > "$tmp" && mv "$tmp" package.json
    if [ -f package-lock.json ]; then
        jq --indent 4 --arg a "$version" '.version = $a' package-lock.json > "$tmp" && mv "$tmp" package-lock.json
    fi

    # Rust crate: bump the [package] version in Cargo.toml (the only line-anchored
    # `version =`) and the crate's own entry in Cargo.lock. `cargo publish` reads
    # these, so they must match the release version.
    sed -i -E 's/^version = ".*"/version = "'"$version"'"/' Cargo.toml
    sed -i -E '/^name = "mariadb-mysql-kbs"$/{n;s/^version = ".*"/version = "'"$version"'"/;}' Cargo.lock

    echo "Here is the diff"
    git diff

    read -r -p "Are you sure to commit the diff? [Y/n]" response
    response=${response,,} # tolower
    if [[ $response =~ ^(yes|y| ) ]] || [[ -z $response ]]; then
        git add package.json Cargo.toml Cargo.lock
        if [ -f package-lock.json ]; then
            git add package-lock.json
        fi
        git commit --allow-empty --message "update: package version to $version" --message "[changelog skip]"
    fi
else
    echo "Skipping step: version"
fi

if should_run tag; then
    echo "Make tag"
    git tag -f -s -a -m "v$version" "v$version"
    git show "v$version"
    read -r -p "Are you sure to push the tag? [Y/n]" response
    response=${response,,} # tolower
    if [[ $response =~ ^(yes|y| ) ]] || [[ -z $response ]]; then
        git push origin "v$version"
        echo "Tag pushed"
    fi
else
    echo "Skipping step: tag"
fi

if should_run npm; then
    echo "Publish on npm (dry-run)"
    npm publish --dry-run
    read -r -p "Are you sure to publish on npm? [Y/n]" response
    response=${response,,} # tolower
    if [[ $response =~ ^(yes|y| ) ]] || [[ -z $response ]]; then
        npm publish
        echo "Published on npm"
    fi
else
    echo "Skipping step: npm"
fi

if should_run cargo; then
    echo "Publish on crates.io (dry-run)"
    cargo publish --dry-run
    read -r -p "Are you sure to publish on crates.io? [Y/n]" response
    response=${response,,} # tolower
    if [[ $response =~ ^(yes|y| ) ]] || [[ -z $response ]]; then
        cargo publish
        echo "Published on crates.io"
    fi
else
    echo "Skipping step: cargo"
fi

if should_run release; then
    echo "Create release $version for repo: $user/$repo branch: $branch"
    read -r -p "Are you sure to publish the draft? [Y/n]" response
    response=${response,,} # tolower
    if [[ $response =~ ^(yes|y| ) ]] || [[ -z $response ]]; then
        RELEASE_OUT="$(curl -H "Authorization: token $token" -H "Accept: application/vnd.github+json" --data "$(generate_post_data)" "https://api.github.com/repos/$user/$repo/releases")"
    fi
else
    echo "Skipping step: release"
fi

if should_run signature; then
    GPG_KEY=${GPG_KEY:-C4D91FDFCEF6B4A3C653FD7890A0EF1B8251A889}

    # Standalone run (e.g. --from signature): look up the draft created earlier.
    if [ -z "$RELEASE_OUT" ]; then
        RELEASE_OUT="$(curl -s -H "Authorization: token $token" -H "Accept: application/vnd.github+json" "https://api.github.com/repos/$user/$repo/releases/tags/v$version")"
    fi

    echo "Make and publish the signature for this release."
    read -r -p "Are you sure to sign and upload to the draft? [Y/n]" response
    response=${response,,} # tolower
    if [[ $response =~ ^(yes|y| ) ]] || [[ -z $response ]]; then
        curl -L https://github.com/$user/$repo/archive/v$version.tar.gz -O
        gpg --detach-sign --armor --local-user "${GPG_KEY}" v$version.tar.gz
        releaseId=$(echo $RELEASE_OUT | jq -r '.id')
        echo "Created release ($releaseId): $(echo $RELEASE_OUT | jq -r '.html_url')"
        uploadArtifact "v$version.tar.gz.asc" 'application/pgp-signature'
    fi
else
    echo "Skipping step: signature"
fi

echo "Done."
