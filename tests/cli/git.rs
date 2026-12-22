use {super::*, std::process::Command as Git};

fn git(cwd: &Path, args: &[&str]) -> String {
    let out = Git::new("git")
        .current_dir(cwd)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .args([
            "-c",
            "user.name=Fixture",
            "-c",
            "user.email=test@example.org",
            "-c",
            "commit.gpgsign=false",
            "-c",
            "core.hooksPath=off",
            "-c",
            "core.autocrlf=false",
        ])
        .args(args)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap().trim().into()
}
fn commit(cwd: &Path, message: &str) {
    git(cwd, &["add", "--all"]);
    git(cwd, &["commit", "--quiet", "-m", message]);
}
#[test]
fn impact_is_one_reverse_hop_and_git_is_explicit() {
    let dir = project();
    let cwd = dir.path();
    rule(
        cwd,
        "primary",
        "x-openctx-owner: payments\nx-openctx-paths: [src/**]\n",
        "Details",
    );
    rule(cwd, "other", "", "[link](primary.md)");
    rule(cwd, "far", "", "[link](other.md)");
    rule(cwd, "gone", "", "Removed");
    write(cwd, "src/old name.rs", "file");
    let v = ok(cwd, &["impact", "--path", "src/test.rs"]);
    assert!(v["code_ref"].is_null());
    assert_eq!(v["indirect"].as_array().unwrap().len(), 1);
    assert_eq!(v["indirect"][0]["id"], "local:other");
    assert_eq!(v["direct"][0]["owner"], "payments");
    response(cwd, &["impact", "--base", "HEAD"], 3);
    if Git::new("git").arg("--version").output().is_err() {
        return;
    }
    git(cwd, &["init", "-q"]);
    commit(cwd, "Initial");
    let base = git(cwd, &["rev-parse", "HEAD"]);
    fs::rename(cwd.join("src/old name.rs"), cwd.join("src/new name.rs")).unwrap();
    fs::remove_file(cwd.join("knowledge/gone.md")).unwrap();
    write(cwd, "-flag", "file");
    commit(cwd, "Move");
    write(cwd, "src/untracked.rs", "untracked");
    write(cwd, "src/new name.rs", "unstaged");
    let v = ok(cwd, &["impact", "--base", "HEAD~1", "--path", "extra.txt"]);
    assert_eq!(v["code_base"], base);
    assert_eq!(v["code_ref"], git(cwd, &["rev-parse", "HEAD"]));
    assert_eq!(
        v["paths"],
        json!([
            "-flag",
            "extra.txt",
            "knowledge/gone.md",
            "src/new name.rs",
            "src/old name.rs"
        ])
    );
    assert_eq!(v["unresolved"], json!(["knowledge/gone.md"]));
    let p = ok(cwd, &["pack", "--base", &base]);
    assert_eq!(p["code_base"], base);
    assert_eq!(ids(&p), ["local:primary"]);
    let check = ok(cwd, &["check", "--base", &base, "--head", "HEAD"]);
    assert_eq!(check["impact"]["direct"], v["direct"]);
    for rev in ["--help", "HEAD;echo", "$(pwd)", "HEAD..HEAD", "HEAD\n"] {
        response(cwd, &["impact", &format!("--base={rev}")], 2);
    }
    #[cfg(unix)]
    {
        write(cwd, "src/new\nline.rs", "newline");
        commit(cwd, "Control character");
        response(cwd, &["impact", "--base", "HEAD~1"], 2);
    }
}
