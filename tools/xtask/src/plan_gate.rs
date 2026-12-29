//! `cargo xtask plan-gate --base <rev> --head <rev>`: a pull request that changes code names a
//! plan, and that plan exists. CONTRIBUTING.md, "Working with plans", is the contributor's view.
//!
//! The plan is named by a `Plan: <id>` line in the PR description, read from the environment
//! variable `PLAN_GATE_PR_BODY` (unset means empty). Without one, every commit that touches code
//! carries an id in its conventional-commit scope or in a `Plan:` line of its message. An id
//! resolves to a `<id>-PLAN.md` under `.planning/phases/` or `.planning/quick/` in the head tree.
//!
//! Exempt paths: `.planning/**`, `docs/**`, `*.md` in the root, `*.md` directly in `.github/`,
//! and the root `LICENSE` and `NOTICE`. A commit label such as `docs(...)` never exempts.
//!
//! Independently, every added or edited `.planning/**/*SUMMARY.md` whose frontmatter says
//! `status: complete` needs a `Self-Check: PASSED` heading for the whole plan. One that only
//! moves, without a change, is not judged again.
//!
//! Reads commits only, never the working tree.
//!
//! Exit codes: 0 clean, 1 findings, 3 usage or git error.

use std::collections::HashSet;
use std::env::VarError;
use std::path::Path;
use std::process::{Command, ExitCode};

const BODY_VAR: &str = "PLAN_GATE_PR_BODY";
const FIX_NO_PLAN: &str = "Run /gsd-quick (or write a small PLAN.md by hand, see CONTRIBUTING.md, \
     \"Working with plans\"), then add `Plan: <id>` to the PR description.";

struct Commit {
    sha: String,
    message: String,
    files: Vec<String>,
}

/// Everything `evaluate` judges, as plain data.
struct Input {
    /// PR description.
    body: String,
    /// Paths changed between the merge base and the head, deleted ones included.
    changed: Vec<String>,
    /// Non-merge commits in `base..head`.
    commits: Vec<Commit>,
    /// Every path under `.planning/` in the head tree.
    planning: Vec<String>,
    /// Path and text of each added or edited SUMMARY, without those that only moved.
    summaries: Vec<(String, String)>,
}

pub fn run(args: &[String], root: &Path) -> Result<ExitCode, String> {
    let (base, head) = parse_args(args)?;
    let input = collect(root, &base, &head)?;
    let findings = evaluate(&input);
    for f in &findings {
        println!("plan-gate: {f}");
    }
    // Always printed, so a pass on an empty range is visible.
    println!(
        "plan-gate: {} changed files, {} not exempt, {} commits, {} findings",
        input.changed.len(),
        input.changed.iter().filter(|p| !is_exempt(p)).count(),
        input.commits.len(),
        findings.len()
    );
    Ok(if findings.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    })
}

/// Returns `(base, head)`.
fn parse_args(args: &[String]) -> Result<(String, String), String> {
    const USAGE: &str = "usage: cargo xtask plan-gate --base <rev> --head <rev>";
    let (mut base, mut head) = (None, None);
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let slot = match a.as_str() {
            "--base" => &mut base,
            "--head" => &mut head,
            _ => return Err(format!("unknown argument {a:?}; {USAGE}")),
        };
        let rev = it.next().ok_or(format!("`{a}` needs a value; {USAGE}"))?;
        // git would read it as an option.
        if rev.starts_with('-') {
            return Err(format!("{rev:?} is not a revision; {USAGE}"));
        }
        *slot = Some(rev.clone());
    }
    match (base, head) {
        (Some(base), Some(head)) => Ok((base, head)),
        _ => Err(USAGE.into()),
    }
}

/// Runs git without a shell. A git that cannot start or exits nonzero is an error, never an
/// empty result. Decoding is lossy: a replacement character can neither form a plan id nor
/// make a path exempt.
fn git(root: &Path, args: &[&str]) -> Result<String, String> {
    let out = Command::new("git")
        .current_dir(root)
        .args(args)
        .output()
        .map_err(|e| format!("cannot run git: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "git {args:?} failed ({}): {:?}",
            out.status,
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Splits `-z` output.
fn nul_list(text: &str) -> Vec<String> {
    text.split_terminator('\0').map(String::from).collect()
}

fn collect(root: &Path, base: &str, head: &str) -> Result<Input, String> {
    let body = match std::env::var(BODY_VAR) {
        Ok(body) => body,
        Err(VarError::NotPresent) => String::new(),
        Err(VarError::NotUnicode(_)) => return Err(format!("{BODY_VAR} is not UTF-8")),
    };
    if git(root, &["rev-parse", "--is-shallow-repository"])?.trim() != "false" {
        return Err("the repository is shallow; run `git fetch --unshallow` first".into());
    }
    let resolve = |rev: &str| {
        git(
            root,
            &["rev-parse", "--verify", &format!("{rev}^{{commit}}")],
        )
        .map(|sha| sha.trim().to_string())
    };
    let (base, head) = (resolve(base)?, resolve(head)?);
    let merge_base = git(root, &["merge-base", &base, &head])
        .map_err(|e| format!("base and head share no history: {e}"))?;

    // `--no-renames`: code moved into an exempt directory still shows its deleted code path.
    let diff = nul_list(&git(
        root,
        &[
            "diff",
            "--name-status",
            "--no-renames",
            "--ignore-submodules=none",
            "-z",
            merge_base.trim(),
            &head,
        ],
    )?);
    // Closing a milestone moves its summaries to `.planning/milestones/`, and some are older than
    // the self-check rule. Only exact renames from one summary path to another are left out: an
    // edited or copied summary is judged.
    let moved = nul_list(&git(
        root,
        &[
            "diff",
            "--name-only",
            "-z",
            "--find-renames=100%",
            "--diff-filter=R",
            merge_base.trim(),
            &head,
            "--",
            ".planning/*SUMMARY.md",
        ],
    )?);
    let mut changed = Vec::new();
    let mut summaries = Vec::new();
    for entry in diff.chunks(2) {
        let [status, path] = entry else {
            return Err(format!("unexpected git diff output: {entry:?}"));
        };
        if status != "D"
            && path.starts_with(".planning/")
            && path.ends_with("SUMMARY.md")
            && !moved.contains(path)
        {
            let text = git(root, &["show", &format!("{head}:{path}")])?;
            summaries.push((path.clone(), text));
        }
        changed.push(path.clone());
    }

    // From the base, not the merge base: commits that arrived by merging the base branch into
    // the PR are not the PR's own.
    let range = format!("{base}..{head}");
    let mut commits = Vec::new();
    for sha in git(root, &["rev-list", "--no-merges", &range])?.lines() {
        let files = git(
            root,
            &[
                "diff-tree",
                "--root",
                "--no-commit-id",
                "--name-only",
                "--no-renames",
                "--ignore-submodules=none",
                "-r",
                "-z",
                sha,
            ],
        )?;
        commits.push(Commit {
            sha: sha.into(),
            message: git(root, &["show", "-s", "--format=%B", sha])?,
            files: nul_list(&files),
        });
    }

    let tree = git(
        root,
        &[
            "ls-tree",
            "-r",
            "-z",
            "--name-only",
            &head,
            "--",
            ".planning",
        ],
    )?;
    Ok(Input {
        body,
        changed,
        commits,
        planning: nul_list(&tree),
        summaries,
    })
}

/// One line per finding. Text from the PR is printed with `{:?}`: a raw newline could start a
/// workflow command in the Actions log.
fn evaluate(input: &Input) -> Vec<String> {
    let mut findings = Vec::new();
    let code: Vec<&String> = input.changed.iter().filter(|p| !is_exempt(p)).collect();
    let body = plan_tokens(&input.body);
    if !code.is_empty() && !body.is_empty() {
        check_tokens("the PR description", &body, input, &mut findings);
    } else if !code.is_empty() {
        for c in &input.commits {
            if c.files.iter().all(|f| is_exempt(f)) {
                continue;
            }
            let subject = c.message.lines().next().unwrap_or("");
            let mut tokens = scope_ids(subject);
            tokens.extend(plan_tokens(&c.message));
            let who = format!("commit {} {subject:?}", &c.sha[..c.sha.len().min(8)]);
            if tokens.is_empty() {
                findings.push(format!(
                    "{who} changes code and names no plan. {FIX_NO_PLAN}"
                ));
            }
            check_tokens(&who, &tokens, input, &mut findings);
        }
        let touched: HashSet<&String> = input.commits.iter().flat_map(|c| &c.files).collect();
        for path in code.iter().filter(|p| !touched.contains(*p)) {
            findings.push(format!(
                "{path:?} changed only in a merge commit, so no commit names its plan. {FIX_NO_PLAN}"
            ));
        }
    }
    for (path, text) in &input.summaries {
        if claims_complete(text) && !self_check_passed(text) {
            findings.push(format!(
                "{path:?} says `status: complete` without a passing self-check of the whole plan. \
                 Finish the self-check and add the heading `## Self-Check: PASSED`, or set the \
                 status back to `checkpoint`."
            ));
        }
    }
    findings
}

fn check_tokens(who: &str, tokens: &[String], input: &Input, findings: &mut Vec<String>) {
    for token in tokens {
        if !is_plan_id(token) {
            findings.push(format!(
                "{who}: {token:?} is not a plan id. Write ids such as 10-11 or 261222-epk after \
                 `Plan:`, separated by commas, and nothing else on that line."
            ));
        } else if !input.planning.iter().any(|p| is_plan_file(p, token)) {
            findings.push(format!(
                "{who}: plan {token} has no {token}-PLAN.md under .planning/phases/ or \
                 .planning/quick/. Commit the PLAN.md in this PR, or merge the base branch if the \
                 plan is newer than your branch."
            ));
        }
    }
}

fn is_exempt(path: &str) -> bool {
    let root_or_github = path.strip_prefix(".github/").unwrap_or(path);
    path.starts_with(".planning/")
        || path.starts_with("docs/")
        || (root_or_github.ends_with(".md") && !root_or_github.contains('/'))
        || path == "LICENSE"
        || path == "NOTICE"
}

/// `NN-NN` or `NN.N-NN` for a phase plan, `YYMMDD-xxx` for a quick task.
fn is_plan_id(s: &str) -> bool {
    let digits = |s: &str, min| s.len() >= min && s.bytes().all(|b| b.is_ascii_digit());
    let Some((left, right)) = s.split_once('-') else {
        return false;
    };
    let quick = left.len() == 6
        && digits(left, 6)
        && right.len() == 3
        && right
            .bytes()
            .all(|b| b.is_ascii_digit() || b.is_ascii_lowercase());
    let phase = match left.split_once('.') {
        Some((major, minor)) => digits(major, 2) && digits(minor, 1),
        None => digits(left, 2),
    };
    quick || (phase && digits(right, 2))
}

/// `.planning/phases/<dir>/<id>-PLAN.md` or `.planning/quick/<id>-<slug>/<id>-PLAN.md`.
/// The plans of a closed milestone, under `.planning/milestones/`, do not resolve on purpose:
/// new code must not cite them.
fn is_plan_file(path: &str, id: &str) -> bool {
    let parts: Vec<&str> = path.split('/').collect();
    let [".planning", kind, dir, file] = parts[..] else {
        return false;
    };
    file.strip_suffix("-PLAN.md") == Some(id)
        && (kind == "phases"
            || (kind == "quick" && dir.strip_prefix(id).is_some_and(|s| s.starts_with('-'))))
}

fn strip_quick(token: &str) -> &str {
    token.strip_prefix("quick-").unwrap_or(token)
}

/// Every token after a line-leading `Plan:`, valid id or not.
fn plan_tokens(text: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    for line in strip_comments(text).lines() {
        let line = line.replace("**", "");
        let line = line.trim();
        let line = line
            .strip_prefix(['-', '*', '+'])
            .unwrap_or(line)
            .trim_start();
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        if key.eq_ignore_ascii_case("plan") {
            tokens.extend(
                value
                    .split(|c: char| c == ',' || c.is_whitespace())
                    .map(|t| t.trim_matches('`'))
                    .filter(|t| !t.is_empty())
                    .map(|t| strip_quick(t).to_string()),
            );
        }
    }
    tokens
}

/// Drops HTML comments. An unterminated one runs to the end.
fn strip_comments(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some((before, comment)) = rest.split_once("<!--") {
        out.push_str(before);
        rest = comment.split_once("-->").map_or("", |(_, after)| after);
    }
    out + rest
}

/// Plan ids in the scope of `type(scope): ...`; other scope tokens are component names.
fn scope_ids(subject: &str) -> Vec<String> {
    let Some((kind, rest)) = subject.split_once('(') else {
        return Vec::new();
    };
    let Some((scope, rest)) = rest.split_once(')') else {
        return Vec::new();
    };
    if kind.is_empty()
        || !kind.bytes().all(|b| b.is_ascii_alphabetic())
        || !rest.strip_prefix('!').unwrap_or(rest).starts_with(':')
    {
        return Vec::new();
    }
    scope
        .split(',')
        .map(|t| strip_quick(t.trim()))
        .filter(|t| is_plan_id(t))
        .map(String::from)
        .collect()
}

/// True when the frontmatter block, and only that, says `status: complete`.
fn claims_complete(text: &str) -> bool {
    let mut lines = text
        .trim_start_matches('\u{feff}')
        .lines()
        .map(str::trim_end);
    lines.next() == Some("---")
        && lines
            .take_while(|l| *l != "---")
            .filter_map(|l| l.strip_prefix("status:"))
            .any(|v| {
                let v = v.split('#').next().unwrap_or("").trim();
                v.trim_matches(['"', '\'']).eq_ignore_ascii_case("complete")
            })
}

/// `# Self-Check: PASSED` at any level, and no whole-plan heading that says FAILED.
fn self_check_passed(text: &str) -> bool {
    let headings: Vec<String> = text
        .lines()
        .filter(|l| l.starts_with('#'))
        .map(|l| l.trim_start_matches('#').trim().to_ascii_lowercase())
        .collect();
    headings.iter().any(|h| h == "self-check: passed")
        && !headings.iter().any(|h| h.starts_with("self-check: failed"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEMPLATE: &str = include_str!("../../../.github/pull_request_template.md");
    const CODE: &str = "crates/a/src/lib.rs";
    const SUMMARY: &str = ".planning/phases/10-x/10-11-SUMMARY.md";

    fn commit(sha: &str, message: &str, files: &[&str]) -> Commit {
        Commit {
            sha: sha.into(),
            message: message.into(),
            files: files.iter().map(|f| f.to_string()).collect(),
        }
    }

    /// A PR over `commits` whose diff is every file they touch. Plans 10-11, 10.1-01 and
    /// 261222-epk exist.
    fn pr(body: &str, commits: Vec<Commit>) -> Input {
        Input {
            body: body.into(),
            changed: commits.iter().flat_map(|c| c.files.clone()).collect(),
            commits,
            planning: [
                ".planning/STATE.md",
                ".planning/phases/10-x/10-11-PLAN.md",
                ".planning/phases/10.1-y/10.1-01-PLAN.md",
                ".planning/quick/261222-epk-gate/261222-epk-PLAN.md",
                ".planning/phases/10-x/10-12-SUMMARY.md",
                ".planning/phases/10-x/old/10-13-PLAN.md",
                ".planning/quick/other/261222-abc-PLAN.md",
            ]
            .map(String::from)
            .to_vec(),
            summaries: Vec::new(),
        }
    }

    fn summary_findings(text: &str) -> usize {
        let mut input = pr("", vec![commit("c1", "docs: summary", &[SUMMARY])]);
        input.summaries = vec![(SUMMARY.into(), text.into())];
        evaluate(&input).len()
    }

    #[track_caller]
    fn one_finding(input: &Input, needle: &str) {
        let findings = evaluate(input);
        assert_eq!(findings.len(), 1, "{findings:?}");
        assert!(findings[0].contains(needle), "{findings:?}");
    }

    #[test]
    fn exempt_paths() {
        for p in [
            ".planning/STATE.md",
            "docs/adr/0001-skia-binding.md",
            "CONTRIBUTING.md",
            ".github/pull_request_template.md",
            "LICENSE",
            "NOTICE",
        ] {
            assert!(is_exempt(p), "{p}");
        }
    }

    #[test]
    fn code_paths_are_not_exempt() {
        for p in [
            "crates/a/README.md",
            ".github/workflows/ci.yml",
            ".github/CODEOWNERS",
            ".github/x/y.md",
            ".claude/CLAUDE.md",
            "Cargo.toml",
            "docs.rs",
            "crates/a/LICENSE",
        ] {
            assert!(!is_exempt(p), "{p}");
        }
    }

    #[test]
    fn plan_id_forms() {
        for id in ["10-11", "10.1-01", "261222-epk"] {
            assert!(is_plan_id(id), "{id}");
        }
        for id in [
            "10",
            "10-1",
            "1-10",
            "10.-01",
            "utf-16",
            "261222-EPK",
            "261222-epkk",
            "",
        ] {
            assert!(!is_plan_id(id), "{id}");
        }
    }

    #[test]
    fn description_reference_forms() {
        for (text, want) in [
            ("Plan: 10-11", vec!["10-11"]),
            ("plan: 10-11, 261222-epk", vec!["10-11", "261222-epk"]),
            ("intro\r\n- **Plan:** 10-11\r\nmore", vec!["10-11"]),
            ("Plan: quick-261222-epk", vec!["261222-epk"]),
            ("Plan: `10-11`", vec!["10-11"]),
            ("Plan:", vec![]),
            ("The Plan: 10-11", vec![]),
        ] {
            assert_eq!(plan_tokens(text), want, "{text:?}");
        }
    }

    #[test]
    fn html_comments_hide_references() {
        for text in [
            "<!-- Plan: 10-11 -->",
            "<!--\nPlan: 10-11\n-->\ntext",
            "Plan: <!-- 10-11",
            "<!-- a --> x <!--\nPlan: 10-11",
        ] {
            assert_eq!(plan_tokens(text), Vec::<String>::new(), "{text:?}");
        }
    }

    #[test]
    fn untouched_template_is_no_reference() {
        assert!(TEMPLATE.contains("Plan:"));
        assert_eq!(plan_tokens(TEMPLATE), Vec::<String>::new());
    }

    #[test]
    fn malformed_tokens_are_reported() {
        for (body, token) in [("Plan: TBD", "TBD"), ("Plan: 10-11 1012", "1012")] {
            let input = pr(body, vec![commit("c1", "feat(a): x", &[CODE])]);
            one_finding(&input, token);
        }
    }

    #[test]
    fn exempt_only_pr_needs_no_plan() {
        let c = commit("c1", "docs: x", &["docs/a.md", "README.md"]);
        assert!(evaluate(&pr("", vec![c])).is_empty());
    }

    #[test]
    fn docs_label_does_not_exempt_code() {
        let c = commit("c1", "docs(text): x", &[CODE]);
        one_finding(&pr("", vec![c]), "c1");
    }

    #[test]
    fn description_covers_component_scopes() {
        let commits = vec![
            commit("c1", "feat(element): x", &[CODE]),
            commit("c2", "fix: y", &["Cargo.toml"]),
        ];
        assert!(evaluate(&pr("Plan: 10-11", commits)).is_empty());
    }

    #[test]
    fn commit_scopes_and_trailers_cover_the_pr() {
        let commits = vec![
            commit("c1", "feat(10-11): x", &[CODE]),
            commit("c2", "fix(text, quick-261222-epk)!: y", &[CODE]),
            commit("c3", "feat(element): z\n\nPlan: 10.1-01\n", &[CODE]),
        ];
        assert_eq!(evaluate(&pr("", commits)), Vec::<String>::new());
    }

    #[test]
    fn one_unscoped_code_commit_is_one_finding() {
        let commits = vec![
            commit("c1", "feat(10-11): x", &[CODE]),
            commit("c2", "feat(element): y", &[CODE]),
        ];
        one_finding(&pr("", commits), "c2");
    }

    #[test]
    fn unscoped_exempt_commit_is_no_finding() {
        let commits = vec![
            commit("c1", "feat(10-11): x", &[CODE]),
            commit("c2", "docs: y", &["docs/a.md"]),
        ];
        assert!(evaluate(&pr("", commits)).is_empty());
    }

    #[test]
    fn unresolved_ids_fail() {
        // 10-12 has only a SUMMARY, 10-13 is nested too deep, 261222-abc is in another id's folder.
        for id in ["99-99", "10-12", "10-13", "261222-abc"] {
            let c = || commit("c1", "feat(element): x", &[CODE]);
            one_finding(&pr(&format!("Plan: {id}"), vec![c()]), id);
            let scoped = commit("c1", &format!("feat({id}): x"), &[CODE]);
            one_finding(&pr("", vec![scoped]), id);
        }
    }

    #[test]
    fn merge_only_change_is_a_finding() {
        let mut input = pr("", vec![commit("c1", "feat(10-11): x", &[CODE])]);
        input.changed.push("crates/b/src/evil.rs".into());
        one_finding(&input, "crates/b/src/evil.rs");
        input.body = "Plan: 10-11".into();
        assert!(evaluate(&input).is_empty());
    }

    #[test]
    fn untrusted_text_stays_on_one_line() {
        let mut input = pr("", vec![commit("c1", "x\r::error::y", &[CODE])]);
        input.changed.push("crates/a\n::error::z".into());
        let findings = evaluate(&input);
        assert_eq!(findings.len(), 2, "{findings:?}");
        assert!(findings.iter().all(|f| !f.contains(['\n', '\r'])));
    }

    #[test]
    fn complete_summary_with_passing_self_check() {
        for heading in ["## Self-Check: PASSED", "## Self-check: PASSED"] {
            let text = format!("---\nphase: 10\nstatus: complete\n---\n\n{heading}\n");
            assert_eq!(summary_findings(&text), 0, "{heading}");
        }
    }

    #[test]
    fn complete_summary_without_whole_plan_pass_fails() {
        for rest in [
            "text",
            "## Self-Check (Task 1): PASSED",
            "Self-Check: PASSED",
            "## Self-Check: FAILED",
            "## Self-Check: PASSED\n## Self-Check: FAILED",
        ] {
            let text = format!("---\nstatus: complete\n---\n{rest}\n");
            assert_eq!(summary_findings(&text), 1, "{rest}");
        }
    }

    #[test]
    fn other_summaries_are_not_judged() {
        for text in [
            "---\nstatus: checkpoint\n---\n",
            "---\nphase: 10\n---\n",
            "# Summary\n",
            "---\nphase: 10\n---\nstatus: complete\n",
            "",
        ] {
            assert_eq!(summary_findings(text), 0, "{text:?}");
        }
    }

    /// On a real repo, because `evaluate` alone never sees the diff.
    #[test]
    fn moved_summary_is_judged_only_when_edited() {
        let root =
            std::env::temp_dir().join(format!("xtask-plan-gate-{}-moved", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let phases = root.join(".planning/phases");
        let archive = root.join(".planning/milestones/v1.0-phases");
        std::fs::create_dir_all(phases.join("10-x")).unwrap();
        std::fs::create_dir_all(phases.join("09-y")).unwrap();
        std::fs::create_dir_all(&archive).unwrap();
        // Complete, without a self-check, and different for each plan.
        let text = |id: &str| format!("---\nplan: {id}\nstatus: complete\n---\n\n# Plan {id}\n");
        let commit_all = || {
            git(&root, &["add", "-A"]).unwrap();
            let user = ["-c", "user.email=t@example.invalid", "-c", "user.name=t"];
            git(&root, &[&user[..], &["commit", "-q", "-m", "x"]].concat()).unwrap();
        };

        git(&root, &["init", "-q"]).unwrap();
        for (path, id) in [
            ("10-x/10-11-SUMMARY.md", "10-11"),
            ("10-x/10-12-SUMMARY.md", "10-12"),
            ("09-y/09-01-SUMMARY.md", "09-01"),
        ] {
            std::fs::write(phases.join(path), text(id)).unwrap();
        }
        commit_all();

        std::fs::rename(phases.join("10-x"), archive.join("10-x")).unwrap();
        let edited = text("10-12") + "One more line.\n";
        std::fs::write(archive.join("10-x/10-12-SUMMARY.md"), edited).unwrap();
        std::fs::write(phases.join("09-y/09-02-SUMMARY.md"), text("09-01")).unwrap();
        commit_all();

        let input = collect(&root, "HEAD~1", "HEAD").unwrap();
        let findings = evaluate(&input);
        assert_eq!(findings.len(), 2, "{findings:#?}");
        for id in ["10-12", "09-02"] {
            assert!(findings.iter().any(|f| f.contains(id)), "{id}: {findings:#?}");
        }
    }

    #[test]
    fn usage_errors() {
        let parse = |s: &str| parse_args(&s.split(' ').map(String::from).collect::<Vec<_>>());
        assert_eq!(
            parse("--head b --base a"),
            Ok(("a".to_string(), "b".to_string()))
        );
        for bad in [
            "--base a",
            "--head b",
            "--base a --head",
            "--base a --head b --force",
            "--base a --head --output=x",
            "--base -a --head b",
        ] {
            assert!(parse(bad).is_err(), "{bad}");
        }
    }
}
