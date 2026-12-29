#!/usr/bin/env nu

const CODEBERG_USER = "wvhulle-bot"

def run-release-plz [subcommand: string]: nothing -> nothing {
  ^release-plz $subcommand --forge gitea --git-token $env.CODEBERG_TOKEN
}

def "main authenticate-git-origin" []: nothing -> nothing {
  ^git remote set-url origin $"https://($CODEBERG_USER):($env.CODEBERG_TOKEN)@codeberg.org/($env.CI_REPO).git"
}

def "main publish-unreleased-crate-version" []: nothing -> nothing {
  main authenticate-git-origin
  ^git checkout -B main $env.CI_COMMIT_SHA
  ^git fetch origin main:refs/remotes/origin/main
  ^git branch --set-upstream-to=origin/main main
  run-release-plz release
}

def "main open-or-update-release-pr" []: nothing -> nothing {
  run-release-plz release-pr
}

const FIREFOX_EXTENSION_DIR = "app-integration/src/browser/firefox/firefox-extension"
const FIREFOX_EXTENSION_LISTING = "app-integration/src/browser/firefox/firefox-extension/amo-listing.json"

def "main publish-released-firefox-extension" []: nothing -> nothing {
  let release_tag = $"v(open Cargo.toml | get workspace.package.version)"
  let release_tag_commits = ^git ls-remote --tags origin $"refs/tags/($release_tag)" $"refs/tags/($release_tag)^{}"
    | lines
    | each {|remote_tag_line| $remote_tag_line | split row "\t" | first }
  if $env.CI_COMMIT_SHA not-in $release_tag_commits {
    print $"($release_tag) is not on this commit, so there is no extension version to submit"
    return
  }
  let previous_release_tag = ^git describe --tags --abbrev=0 --match "v[0-9]*" $"($env.CI_COMMIT_SHA)^" | str trim
  let changed_extension_files = ^git diff --name-only $previous_release_tag $env.CI_COMMIT_SHA -- $FIREFOX_EXTENSION_DIR | str trim
  if ($changed_extension_files | is-empty) {
    print $"($FIREFOX_EXTENSION_DIR) is unchanged since ($previous_release_tag), so ($release_tag) is not submitted"
    return
  }
  let versioned_extension_source = ^nix build --quiet --no-link --print-out-paths .#firefox-extension-source | str trim
  let submission_workspace = mktemp --directory --tmpdir firefox-extension-submission.XXXXXX
  ^cp --recursive --no-preserve=mode $versioned_extension_source $"($submission_workspace)/source"
  (^web-ext sign
    --no-config-discovery
    --source-dir $"($submission_workspace)/source"
    --artifacts-dir $"($submission_workspace)/artifacts"
    --channel listed
    --amo-metadata $FIREFOX_EXTENSION_LISTING
    --approval-timeout 0
    --api-key $env.AMO_JWT_ISSUER
    --api-secret $env.AMO_JWT_SECRET)
}

def "main check-commit-messages" [
  --fetch-target-branch
  ...revision_ranges: string
]: nothing -> nothing {
  if $fetch_target_branch {
    ^git fetch --quiet origin $env.CI_COMMIT_TARGET_BRANCH
  }
  ^convco check ...$revision_ranges
}

def "main check-release-pr-is-current" []: nothing -> nothing {
  if (^git rev-parse --is-shallow-repository | str trim) == "true" {
    ^git fetch --quiet --unshallow origin
  }
  ^git fetch --quiet origin $env.CI_COMMIT_TARGET_BRANCH
  let target_branch_head = ^git rev-parse FETCH_HEAD | str trim
  let release_commit_parents = ^git rev-list --parents --max-count=1 HEAD | str trim | split row " " | skip 1
  if $release_commit_parents != [$target_branch_head] {
    error make {
      msg: $"The release pull request is not a single commit on top of ($env.CI_COMMIT_TARGET_BRANCH) at ($target_branch_head), so its changelog misses newer commits. Wait for open-or-update-release-pr to refresh it, or start the release-pr workflow manually."
    }
  }
}

def main []: nothing -> nothing {
  print "Run a subcommand, for example: check-commit-messages"
}
