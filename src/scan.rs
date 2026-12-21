// Directory scanner: git-tracked files when the target is a checkout,
// otherwise a plain recursive walk. Files are capped for memory and the
// preview is capped for the viewer drawer.
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::model::FileSample;

const MAX_BYTES: u64 = 1_000_000;
const MAX_PREVIEW_LINES: usize = 400;
const MAX_PREVIEW_CHARS: usize = 32_000;
const PREVIEW_TRUNCATED_MARK: &str = "\n… (preview truncated)";

struct Probed {
    lines: usize,
    binary: bool,
    text: String,
}

fn probe_file(abs: &Path) -> Option<Probed> {
    let stat = fs::metadata(abs).ok()?;
    if !stat.is_file() || stat.len() > MAX_BYTES {
        return None;
    }
    let raw = fs::read(abs).ok()?;
    if raw.contains(&0) {
        return Some(Probed {
            lines: 0,
            binary: true,
            text: String::new(),
        });
    }
    let lines = raw.iter().filter(|byte| **byte == 10).count();
    let full = String::from_utf8_lossy(&raw);
    let preview: String = full
        .split('\n')
        .take(MAX_PREVIEW_LINES)
        .collect::<Vec<_>>()
        .join("\n");
    let cut: String = preview.chars().take(MAX_PREVIEW_CHARS).collect();
    let truncated = if cut.chars().count() < full.chars().count() {
        PREVIEW_TRUNCATED_MARK
    } else {
        ""
    };
    Some(Probed {
        lines: if raw.is_empty() { 0 } else { lines + 1 },
        binary: false,
        text: format!("{cut}{truncated}"),
    })
}

fn push_sample(out: &mut Vec<FileSample>, path: String, probed: Probed) {
    out.push(FileSample {
        path,
        lines: probed.lines,
        binary: probed.binary,
        text: probed.text,
    });
}

fn normalize(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

fn collect(dir: &Path, target: &Path, out: &mut Vec<FileSample>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut entries: Vec<PathBuf> = entries
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .collect();
    entries.sort();
    for abs in entries {
        let name = abs.file_name().and_then(|name| name.to_str()).unwrap_or("");
        if name == "node_modules" || name.starts_with('.') {
            continue;
        }
        if abs.is_dir() {
            collect(&abs, target, out);
        } else if let Some(probed) = probe_file(&abs) {
            let relative = abs.strip_prefix(target).unwrap_or(&abs);
            push_sample(out, normalize(relative), probed);
        }
    }
}

pub fn collect_samples(target: &Path) -> Vec<FileSample> {
    let tracked = Command::new("git")
        .args(["ls-files", "-z"])
        .current_dir(target)
        .output()
        .ok()
        .filter(|output| output.status.success())
        .map(|output| output.stdout);

    if let Some(bytes) = tracked {
        let mut samples = Vec::new();
        for raw in bytes.split(|byte| *byte == 0) {
            if raw.is_empty() {
                continue;
            }
            let rel = String::from_utf8_lossy(raw);
            let abs = target.join(rel.as_ref());
            if let Some(probed) = probe_file(&abs) {
                push_sample(&mut samples, rel.replace('\\', "/"), probed);
            }
        }
        if !samples.is_empty() {
            return samples;
        }
    }

    let mut samples = Vec::new();
    collect(target, target, &mut samples);
    samples
}
