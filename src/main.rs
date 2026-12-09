use serde::Deserialize;
use std::collections::HashMap;
use std::env;
use std::fs;
use std::io::{self, Read, Write};
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};
use unicode_width::UnicodeWidthChar;

// Standard ANSI codes (robbyrussell theme for path & git)
const RESET: &str = "\x1b[0m";
const CYAN: &str = "\x1b[36m";
const BOLD_BLUE: &str = "\x1b[1;34m";
const RED: &str = "\x1b[31m";
const BLUE: &str = "\x1b[34m";
const YELLOW: &str = "\x1b[33m";
const GRAY: &str = "\x1b[90m";
const WHITE: &str = "\x1b[37m";

const DOT: &str = "\x1b[90m · \x1b[0m";
const HORIZONTAL_PADDING: usize = 0;

// TrueColor palette
const DEFAULT_MODEL_COLOR: &str = "\x1b[38;2;61;133;252m"; // #3D85FC

const MODEL_COLORS: &[(&str, &str)] = &[
    ("neon", "\x1b[38;2;255;122;89m"),     // #FF7A59
    ("carbon", "\x1b[38;2;184;192;204m"),  // #B8C0CC
    ("hydrogen", "\x1b[38;2;86;182;247m"), // #56B6F7
    ("flash", "\x1b[38;2;219;177;49m"),    // #DBB131
    ("pro", "\x1b[38;2;61;133;252m"),      // #3D85FC
    ("argon", "\x1b[38;2;67;174;171m"),    // #43AEAB
];

const QUOTA_LABEL: &str = "\x1b[38;2;192;199;210m";
const QUOTA_GREEN: &str = "\x1b[38;2;127;217;98m"; // #7FD962
const QUOTA_YELLOW: &str = "\x1b[38;2;219;177;49m"; // #DBB131
const QUOTA_RED: &str = "\x1b[38;2;239;84;66m"; // #EF5442

const SUBAGENT_COLOR: &str = "\x1b[38;2;249;175;79m"; // #F9AF4F

// 10-step context bar gradient sampled from the Antigravity logo:
// dark blue -> blue -> sky blue -> teal -> green -> bright green -> lime -> yellow -> orange -> red
const CTX_GRADIENT: [&str; 10] = [
    "\x1b[38;2;46;107;230m",  // #2E6BE6
    "\x1b[38;2;61;133;252m",  // #3D85FC
    "\x1b[38;2;100;182;246m", // #64B6F6
    "\x1b[38;2;67;174;171m",  // #43AEAB
    "\x1b[38;2;97;195;125m",  // #61C37D
    "\x1b[38;2;128;198;84m",  // #80C654
    "\x1b[38;2;158;195;69m",  // #9EC345
    "\x1b[38;2;219;177;49m",  // #DBB131
    "\x1b[38;2;246;122;52m",  // #F67A34
    "\x1b[38;2;239;84;66m",   // #EF5442
];
const CTX_BAR_WIDTH: usize = CTX_GRADIENT.len();

#[derive(Debug, Default, Deserialize)]
struct Payload {
    cwd: Option<String>,
    workspace: Option<Workspace>,
    vcs: Option<Vcs>,
    model: Option<Model>,
    context_window: Option<ContextWindow>,
    quota: Option<HashMap<String, QuotaBucket>>,
    subagents: Option<Vec<Subagent>>,
    terminal_width: Option<f64>,
}

#[derive(Debug, Default, Deserialize)]
struct Workspace {
    current_dir: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
struct Vcs {
    #[serde(rename = "type")]
    vcs_type: Option<String>,
    branch: Option<String>,
    dirty: Option<bool>,
}

#[derive(Debug, Default, Deserialize)]
struct Model {
    id: Option<String>,
    display_name: Option<String>,
    effort: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
struct ContextWindow {
    used_percentage: Option<f64>,
}

#[derive(Debug, Default, Deserialize)]
struct QuotaBucket {
    disabled: Option<bool>,
    remaining_fraction: Option<f64>,
    reset_in_seconds: Option<f64>,
}

#[derive(Debug, Default, Deserialize)]
struct Subagent {
    status: Option<String>,
}

fn effort_color(effort: &str) -> &'static str {
    match effort {
        "minimal" | "low" => "\x1b[38;2;127;217;98m", // #7FD962
        "medium" => "\x1b[38;2;249;175;79m",          // #F9AF4F
        "high" => "\x1b[38;2;234;108;115m",           // #EA6C73
        "xhigh" | "max" => "\x1b[38;2;205;161;250m",  // #CDA1FA
        _ => WHITE,
    }
}

fn model_color(name: &str, model_id: &str) -> &'static str {
    let haystack = format!("{} {}", name, model_id).to_ascii_lowercase();
    for &(key, color) in MODEL_COLORS {
        if haystack.contains(key) {
            return color;
        }
    }
    DEFAULT_MODEL_COLOR
}

fn color_by_remaining_pct(pct: f64) -> &'static str {
    if pct < 20.0 {
        QUOTA_RED
    } else if pct < 50.0 {
        QUOTA_YELLOW
    } else {
        QUOTA_GREEN
    }
}

fn normalize_path_slashes(raw: &str) -> String {
    let owned;
    let replaced: &str = if cfg!(windows) {
        owned = raw.replace('\\', "/");
        &owned
    } else {
        raw
    };
    let mut parts: Vec<&str> = Vec::new();
    let leading_slash = replaced.starts_with('/');

    for seg in replaced.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                if let Some(&last) = parts.last() {
                    let is_drive = cfg!(windows) && last.ends_with(':');
                    if last != ".." && !is_drive {
                        parts.pop();
                    } else {
                        parts.push("..");
                    }
                } else if !leading_slash {
                    parts.push("..");
                }
            }
            other => parts.push(other),
        }
    }

    if leading_slash {
        format!("/{}", parts.join("/"))
    } else if parts.is_empty() {
        ".".to_string()
    } else {
        parts.join("/")
    }
}

fn home_dir() -> Option<String> {
    env::var("HOME")
        .ok()
        .filter(|s| !s.is_empty())
        .or_else(|| env::var("USERPROFILE").ok().filter(|s| !s.is_empty()))
}

fn short_pwd_with_home(path: &str, home: Option<&str>) -> String {
    if path.is_empty() {
        return String::new();
    }

    let norm_path = normalize_path_slashes(path);
    let p = if let Some(h) = home.filter(|h| !h.is_empty()) {
        let norm_home = normalize_path_slashes(h);
        let norm_home_trimmed = norm_home.trim_end_matches('/');

        if norm_home_trimmed.is_empty() {
            norm_path
        } else {
            let eq = if cfg!(windows) {
                norm_path.eq_ignore_ascii_case(norm_home_trimmed)
            } else {
                norm_path == norm_home_trimmed
            };

            if eq {
                "~".to_string()
            } else {
                let prefix = format!("{}/", norm_home_trimmed);
                let starts = if cfg!(windows) {
                    norm_path.len() >= prefix.len()
                        && norm_path.is_char_boundary(prefix.len())
                        && norm_path[..prefix.len()].eq_ignore_ascii_case(&prefix)
                } else {
                    norm_path.starts_with(&prefix)
                };

                if starts {
                    format!("~/{}", &norm_path[prefix.len()..])
                } else {
                    norm_path
                }
            }
        }
    } else {
        norm_path
    };

    let parts: Vec<&str> = p.split('/').filter(|s| !s.is_empty()).collect();
    if parts.len() > 3 {
        format!(".../{}", parts[parts.len() - 3..].join("/"))
    } else {
        p
    }
}

fn short_pwd(path: &str) -> String {
    let home = home_dir();
    short_pwd_with_home(path, home.as_deref())
}

fn normalize_pathbuf(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for comp in path.components() {
        match comp {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

fn find_git_dir(cwd: &str) -> Option<PathBuf> {
    let start = Path::new(cwd);
    let mut cur = if start.is_absolute() {
        start.to_path_buf()
    } else {
        env::current_dir().ok()?.join(start)
    };
    cur = normalize_pathbuf(&cur);

    loop {
        let dot_git = cur.join(".git");
        if dot_git.is_dir() {
            return Some(dot_git);
        }
        if dot_git.is_file() {
            if let Ok(content) = fs::read_to_string(&dot_git) {
                let first_line = content.lines().next().unwrap_or("").trim();
                if first_line.len() >= 7 && first_line[..7].eq_ignore_ascii_case("gitdir:") {
                    let target = first_line[7..].trim();
                    let target_path = Path::new(target);
                    return Some(if target_path.is_absolute() {
                        target_path.to_path_buf()
                    } else {
                        normalize_pathbuf(&cur.join(target_path))
                    });
                }
            }
            return None;
        }

        if !cur.pop() {
            return None;
        }
    }
}

fn read_git_branch(git_dir: &Path) -> String {
    let head = match fs::read_to_string(git_dir.join("HEAD")) {
        Ok(s) => s.lines().next().unwrap_or("").trim().to_string(),
        Err(_) => return String::new(),
    };

    if let Some(rest) = head.strip_prefix("ref: ") {
        let r = rest.trim();
        r.strip_prefix("refs/heads/").unwrap_or(r).to_string()
    } else {
        head.chars().take(7).collect()
    }
}

fn check_git_dirty(cwd: &str, timeout: Duration) -> bool {
    let mut child = match Command::new("git")
        .args([
            "-C",
            cwd,
            "--no-optional-locks",
            "status",
            "--porcelain",
            "--untracked-files=no",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    {
        Ok(c) => c,
        Err(_) => return false,
    };

    let reader = child.stdout.take().map(|mut stdout| {
        thread::spawn(move || {
            let mut has_non_ws = false;
            let mut buf = [0u8; 4096];
            while let Ok(n) = stdout.read(&mut buf) {
                if n == 0 {
                    break;
                }
                if !has_non_ws && buf[..n].iter().any(|b| !b.is_ascii_whitespace()) {
                    has_non_ws = true;
                }
            }
            has_non_ws
        })
    });

    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                let has_output = reader.and_then(|h| h.join().ok()).unwrap_or(false);
                return status.success() && has_output;
            }
            Ok(None) => {
                if start.elapsed() >= timeout {
                    let _ = child.kill();
                    let _ = child.wait();
                    if let Some(h) = reader {
                        let _ = h.join();
                    }
                    return false;
                }
                thread::sleep(Duration::from_millis(10));
            }
            Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                if let Some(h) = reader {
                    let _ = h.join();
                }
                return false;
            }
        }
    }
}

fn get_git_info(cwd: &str, vcs: Option<&Vcs>) -> (String, bool) {
    if let Some(v) = vcs {
        if let Some(branch) = v.branch.as_deref().filter(|b| !b.is_empty()) {
            return (branch.to_string(), v.dirty.unwrap_or(false));
        }
        if let Some(t) = v.vcs_type.as_deref().filter(|t| !t.is_empty()) {
            if t != "git" {
                return (String::new(), false);
            }
        }
    }

    if cwd.is_empty() || !Path::new(cwd).is_dir() {
        return (String::new(), false);
    }

    let git_dir = match find_git_dir(cwd) {
        Some(d) => d,
        None => return (String::new(), false),
    };

    let branch = read_git_branch(&git_dir);
    if branch.is_empty() {
        return (String::new(), false);
    }

    let dirty = check_git_dirty(cwd, Duration::from_secs(1));
    (branch, dirty)
}

fn format_git(branch: &str, dirty: bool) -> String {
    if branch.is_empty() {
        return String::new();
    }
    if dirty {
        format!(" {BOLD_BLUE}git:({RED}{branch}{BLUE}) {YELLOW}✗{RESET}")
    } else {
        format!(" {BOLD_BLUE}git:({RED}{branch}{BLUE}){RESET}")
    }
}

fn normalize_effort(effort: &str) -> String {
    let e = effort.trim().to_ascii_lowercase();
    match e.as_str() {
        "x-high" | "extra high" | "extra_high" | "extra-high" => "xhigh".to_string(),
        _ => e,
    }
}

fn is_known_effort_token(token: &str) -> bool {
    let lower = token.trim().to_ascii_lowercase();
    matches!(
        lower.as_str(),
        "minimal"
            | "low"
            | "medium"
            | "high"
            | "xhigh"
            | "x-high"
            | "extra high"
            | "extra_high"
            | "extra-high"
            | "max"
    )
}

fn strip_trailing_paren_effort(name: &str, current_effort: &str) -> (String, String) {
    let trimmed = name.trim();
    if let Some(without_close) = trimmed.strip_suffix(')') {
        if let Some(open_idx) = without_close.rfind('(') {
            let inside = without_close[open_idx + 1..].trim();
            let norm_inside = normalize_effort(inside);
            let matches_known = is_known_effort_token(inside);
            let matches_current = !current_effort.is_empty() && norm_inside == current_effort;

            if matches_known || matches_current {
                let new_name = without_close[..open_idx].trim().to_string();
                let new_effort = if current_effort.is_empty() {
                    norm_inside
                } else {
                    current_effort.to_string()
                };
                return (new_name, new_effort);
            }
        }
    }
    (trimmed.to_string(), current_effort.to_string())
}

fn strip_gemini_prefix(name: &str) -> String {
    let trimmed = name.trim();
    if trimmed.len() > 6 && trimmed[..6].eq_ignore_ascii_case("gemini") {
        let rest = &trimmed[6..];
        if rest.starts_with(char::is_whitespace) {
            return rest.trim().to_string();
        }
    }
    trimmed.to_string()
}

fn format_model(model: Option<&Model>) -> String {
    let m = match model {
        Some(m) => m,
        None => return String::new(),
    };

    let model_id = m.id.as_deref().unwrap_or("").trim();
    let raw_name = m
        .display_name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(model_id);
    if raw_name.is_empty() {
        return String::new();
    }

    let effort = normalize_effort(m.effort.as_deref().unwrap_or(""));
    let (name, effort) = strip_trailing_paren_effort(raw_name, &effort);
    let name = strip_gemini_prefix(&name);

    let mc = model_color(&name, model_id);
    if !effort.is_empty() {
        let ec = effort_color(&effort);
        format!("{mc}{name} {GRAY}◇ {ec}{effort}{RESET}")
    } else {
        format!("{mc}{name}{RESET}")
    }
}

fn format_context(ctx: Option<&ContextWindow>) -> String {
    let used = ctx
        .and_then(|c| c.used_percentage)
        .filter(|v| v.is_finite())
        .unwrap_or(0.0)
        .clamp(0.0, 100.0);

    let half_steps = if used <= 0.0 {
        0usize
    } else {
        (used / 5.0).round().clamp(1.0, (CTX_BAR_WIDTH * 2) as f64) as usize
    };
    let full = half_steps / 2;
    let has_half = half_steps % 2 == 1;
    let empty = CTX_BAR_WIDTH - full - usize::from(has_half);

    let mut bar = String::new();
    for &color in &CTX_GRADIENT[..full] {
        bar.push_str(color);
        bar.push('━');
    }
    if has_half {
        bar.push_str(CTX_GRADIENT[full]);
        bar.push('╾');
    }
    if empty > 0 {
        bar.push_str(GRAY);
        for _ in 0..empty {
            bar.push('─');
        }
    }

    let pct_rounded = used.round() as i64;
    format!("{GRAY}⛶ {bar} {WHITE}{pct_rounded}%{RESET}")
}

fn classify_window(key: &str, info: &QuotaBucket) -> &'static str {
    let k = key.to_ascii_lowercase();
    if [
        "5h", "5-h", "5_h", "5hr", "five", "short", "burst", "hourly",
    ]
    .iter()
    .any(|tok| k.contains(tok))
    {
        return "5h";
    }
    if ["week", "7d", "7-d", "7_d"]
        .iter()
        .any(|tok| k.contains(tok))
    {
        return "7d";
    }
    if let Some(sec) = info.reset_in_seconds.filter(|v| v.is_finite() && *v > 0.0) {
        return if sec <= 21600.0 { "5h" } else { "7d" };
    }
    "other"
}

fn classify_model_group(key: &str) -> &'static str {
    let k = key.to_ascii_lowercase();
    if k.contains("neon") {
        "neon"
    } else if k.contains("flash") {
        "flash"
    } else if k.contains("pro") {
        "pro"
    } else if k.contains("gemini") {
        "gemini"
    } else {
        "other"
    }
}

fn extract_remaining_pct(info: &QuotaBucket) -> Option<f64> {
    if info.disabled.unwrap_or(false) {
        return None;
    }
    info.remaining_fraction
        .filter(|v| v.is_finite())
        .map(|f| (f * 100.0).clamp(0.0, 100.0))
}

fn format_quota(quota: Option<&HashMap<String, QuotaBucket>>) -> String {
    let quota = match quota {
        Some(q) if !q.is_empty() => q,
        _ => return String::new(),
    };

    let mut grouped: HashMap<&'static str, HashMap<&'static str, f64>> = HashMap::new();
    for (bucket_id, info) in quota {
        let rem = match extract_remaining_pct(info) {
            Some(r) => r,
            None => continue,
        };
        let group = classify_model_group(bucket_id);
        let win = classify_window(bucket_id, info);
        let entry = grouped.entry(group).or_default();
        match entry.get(win) {
            Some(&existing) if rem >= existing => {}
            _ => {
                entry.insert(win, rem);
            }
        }
    }

    if grouped.is_empty() {
        return String::new();
    }

    let mut target_groups: Vec<&'static str> = ["neon", "flash"]
        .into_iter()
        .filter(|g| grouped.contains_key(g))
        .collect();
    if target_groups.is_empty() {
        target_groups = ["gemini", "pro", "other"]
            .into_iter()
            .filter(|g| grouped.contains_key(g))
            .collect();
    }

    let mut parts: Vec<String> = Vec::new();
    let mut shown = 0usize;

    for g in target_groups {
        if shown >= 2 {
            break;
        }
        let windows = match grouped.get(g) {
            Some(w) => w,
            None => continue,
        };
        let mut w_parts: Vec<String> = Vec::new();
        for (win_key, label) in [("5h", "5h"), ("7d", "7d")] {
            if shown < 2 {
                if let Some(&rem) = windows.get(win_key) {
                    let c = color_by_remaining_pct(rem);
                    w_parts.push(format!(
                        "{QUOTA_LABEL}{label}:{c}{}%{RESET}",
                        rem.round() as i64
                    ));
                    shown += 1;
                }
            }
        }
        if w_parts.is_empty() && shown < 2 {
            if let Some(&rem) = windows.get("other") {
                let c = color_by_remaining_pct(rem);
                w_parts.push(format!("{c}{}%{RESET}", rem.round() as i64));
                shown += 1;
            }
        }

        if !w_parts.is_empty() {
            if matches!(g, "neon" | "flash" | "pro") {
                parts.push(format!("{QUOTA_LABEL}{g} {}", w_parts.join(" ")));
            } else {
                parts.push(w_parts.join(" "));
            }
        }
    }

    parts.join(" ")
}

fn format_subagents(subagents: Option<&[Subagent]>) -> String {
    let list = match subagents {
        Some(s) => s,
        None => return String::new(),
    };
    let running_count = list
        .iter()
        .filter(|s| {
            s.status
                .as_deref()
                .map(|st| st.trim().eq_ignore_ascii_case("running"))
                .unwrap_or(false)
        })
        .count();
    if running_count == 0 {
        return String::new();
    }
    format!("{SUBAGENT_COLOR}⌬ {running_count}{RESET}")
}

fn strip_ansi(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\x1b' && chars.peek() == Some(&'[') {
            chars.next();
            while let Some(&c) = chars.peek() {
                chars.next();
                if c == 'm' {
                    break;
                }
            }
        } else {
            out.push(ch);
        }
    }
    out
}

fn visible_width(text: &str) -> usize {
    strip_ansi(text)
        .chars()
        .map(|ch| ch.width().unwrap_or(0))
        .sum()
}

fn resolve_target_width(data: &Payload) -> usize {
    if let Some(tw) = data.terminal_width.filter(|v| v.is_finite() && *v > 0.0) {
        return (tw as usize).saturating_sub(HORIZONTAL_PADDING);
    }
    if let Ok(cols_str) = env::var("COLUMNS") {
        if let Ok(cols) = cols_str.trim().parse::<usize>() {
            if cols > 0 {
                return cols.saturating_sub(HORIZONTAL_PADDING);
            }
        }
    }
    0
}

fn render(data: &Payload) -> String {
    let cwd = data
        .workspace
        .as_ref()
        .and_then(|w| w.current_dir.as_deref())
        .filter(|s| !s.is_empty())
        .or_else(|| data.cwd.as_deref().filter(|s| !s.is_empty()))
        .unwrap_or("");

    let path_str = format!("{CYAN}{}{RESET}", short_pwd(cwd));
    let (branch, dirty) = get_git_info(cwd, data.vcs.as_ref());
    let git_str = format_git(&branch, dirty);
    let left = format!("{path_str}{git_str}");

    let mut right_sections: Vec<String> = Vec::new();

    let subagents_str = format_subagents(data.subagents.as_deref());
    if !subagents_str.is_empty() {
        right_sections.push(subagents_str);
    }

    let model_str = format_model(data.model.as_ref());
    if !model_str.is_empty() {
        right_sections.push(model_str);
    }

    right_sections.push(format_context(data.context_window.as_ref()));

    let quota_str = format_quota(data.quota.as_ref());
    if !quota_str.is_empty() {
        right_sections.push(quota_str);
    }

    let right = right_sections.join(DOT);
    let target_width = resolve_target_width(data);

    if target_width > 0 && !right.is_empty() {
        let used_w = visible_width(&left) + visible_width(&right);
        if target_width >= used_w + 2 {
            let gap = target_width - used_w;
            return format!("{left}{}{right}", " ".repeat(gap));
        }
    }

    if !right.is_empty() {
        format!("{left}{DOT}{right}")
    } else {
        left
    }
}

fn main() {
    let mut raw = String::new();
    if io::stdin().read_to_string(&mut raw).is_err() {
        return;
    }
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return;
    }
    let data: Payload = match serde_json::from_str(trimmed) {
        Ok(d) => d,
        Err(_) => return,
    };

    let line = render(&data);
    let mut out = io::stdout().lock();
    let _ = writeln!(out, "{line}");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_short_pwd_unix_paths() {
        assert_eq!(short_pwd_with_home("/home/user", Some("/home/user")), "~");
        assert_eq!(
            short_pwd_with_home("/home/user/projects/app", Some("/home/user")),
            "~/projects/app"
        );
        assert_eq!(
            short_pwd_with_home("/home/user/a/b/c", Some("/home/user")),
            ".../a/b/c"
        );
        assert_eq!(
            short_pwd_with_home("/var/log/nginx/access", Some("/home/user")),
            ".../log/nginx/access"
        );
        assert_eq!(
            short_pwd_with_home("/var/log", Some("/home/user")),
            "/var/log"
        );
        assert_eq!(short_pwd_with_home("/", Some("/home/user")), "/");
        assert_eq!(short_pwd_with_home("/var/log", Some("/")), "/var/log");
        assert_eq!(
            short_pwd_with_home("/tmp/dir:1/..", Some("/home/user")),
            "/tmp"
        );
    }

    #[test]
    fn test_unicode_glyph_widths() {
        for ch in ['·', '◇', '⛶', '━', '╾', '─', '✗', '⌬'] {
            assert_eq!(ch.width(), Some(1), "unexpected width for {:?}", ch);
        }
    }

    #[test]
    fn test_model_and_effort_colors() {
        let m = Model {
            id: None,
            display_name: Some("Gemini 4 Neon (High)".into()),
            effort: Some("high".into()),
        };
        let out = format_model(Some(&m));
        assert!(out.contains("\x1b[38;2;255;122;89m4 Neon"));
        assert!(out.contains("\x1b[38;2;234;108;115mhigh"));
        assert_eq!(strip_ansi(&out), "4 Neon ◇ high");

        let m2 = Model {
            id: None,
            display_name: Some("Gemini 4 Hydrogen (Extra High)".into()),
            effort: None,
        };
        let out2 = format_model(Some(&m2));
        assert!(out2.contains("\x1b[38;2;86;182;247m4 Hydrogen"));
        assert!(out2.contains("\x1b[38;2;205;161;250mxhigh"));
        assert_eq!(strip_ansi(&out2), "4 Hydrogen ◇ xhigh");
    }

    #[test]
    fn test_context_bar_half_steps() {
        assert_eq!(
            strip_ansi(&format_context(Some(&ContextWindow {
                used_percentage: Some(0.0)
            }))),
            "⛶ ────────── 0%"
        );
        assert_eq!(
            strip_ansi(&format_context(Some(&ContextWindow {
                used_percentage: Some(25.0)
            }))),
            "⛶ ━━╾─────── 25%"
        );
        assert_eq!(
            strip_ansi(&format_context(Some(&ContextWindow {
                used_percentage: Some(33.0)
            }))),
            "⛶ ━━━╾────── 33%"
        );
        assert_eq!(
            strip_ansi(&format_context(Some(&ContextWindow {
                used_percentage: Some(80.0)
            }))),
            "⛶ ━━━━━━━━── 80%"
        );
        assert_eq!(
            strip_ansi(&format_context(Some(&ContextWindow {
                used_percentage: Some(100.0)
            }))),
            "⛶ ━━━━━━━━━━ 100%"
        );
    }

    #[test]
    fn test_full_alignment_and_subagents() {
        let json = r#"{
            "cwd": "/home/user/Downloads/money",
            "vcs": {"branch": "main", "dirty": true},
            "model": {"display_name": "Gemini 4 Neon (Medium)", "effort": "medium"},
            "context_window": {"used_percentage": 33},
            "quota": {
                "gemini-5h": {"remaining_fraction": 0.98},
                "gemini-weekly": {"remaining_fraction": 0.95}
            },
            "subagents": [
                {"status": "running"},
                {"status": "running"},
                {"status": "completed"}
            ],
            "terminal_width": 110
        }"#;
        let payload: Payload = serde_json::from_str(json).unwrap();
        let line = render(&payload);
        let plain = strip_ansi(&line);
        assert_eq!(visible_width(&line), 110, "plain={plain}");
        assert!(plain.contains("git:(main) ✗"));
        assert!(plain.contains("⌬ 2 · 4 Neon ◇ medium · ⛶ ━━━╾────── 33% · 5h:98% 7d:95%"));
    }
}
