//! Derives the build version from git (`STONYWAYSTONES_VERSION`).

use std::path::PathBuf;
use std::process::Command;

fn main() {
    watch_git();
    let version = version();
    println!("cargo:rustc-env=STONYWAYSTONES_VERSION={version}");
}

fn watch_git() {
    let Some(git_dir) = git(&["rev-parse", "--git-dir"]) else {
        return;
    };
    let dir = PathBuf::from(git_dir);
    for relative in ["HEAD", "packed-refs", "refs/tags", "index"] {
        let path = dir.join(relative);
        if path.exists() {
            println!("cargo:rerun-if-changed={}", path.display());
        }
    }
    if let Some(head_ref) = git(&["symbolic-ref", "-q", "HEAD"]) {
        let path = dir.join(head_ref);
        if path.exists() {
            println!("cargo:rerun-if-changed={}", path.display());
        }
    }
}

fn git(args: &[&str]) -> Option<String> {
    let output = Command::new("git").args(args).output().ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    if text.is_empty() { None } else { Some(text) }
}

fn version() -> String {
    let Some(short_sha) = git(&["rev-parse", "--short=7", "HEAD"]) else {
        return "0.0.0-dev".to_owned();
    };
    let dirty = if git(&["status", "--porcelain", "--untracked-files=no"]).is_some() {
        "-dirty"
    } else {
        ""
    };

    let Some(tag) = git(&["describe", "--tags", "--abbrev=0", "--match", "v[0-9]*"]) else {
        return format!("0.0.0-dev+g{short_sha}{dirty}");
    };
    let base = tag.trim_start_matches('v');

    let at_tag = git(&[
        "describe",
        "--tags",
        "--abbrev=0",
        "--match",
        "v[0-9]*",
        "--exact-match",
    ])
    .is_some_and(|found| found == tag);
    if at_tag {
        return format!("{base}{dirty}");
    }

    let commits =
        git(&["rev-list", "--count", &format!("{tag}..HEAD")]).unwrap_or_else(|| "0".to_owned());
    format!("{base}-dev.{commits}+g{short_sha}{dirty}")
}
