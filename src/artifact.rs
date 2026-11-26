use crate::{anyhowless, ApiError};
use std::path::{Component, Path};
use tokio::fs;

pub(crate) fn safe_relative(p: &str) -> bool {
    if p == "." {
        return true;
    }
    let p = Path::new(p);
    !p.as_os_str().is_empty()
        && !p.is_absolute()
        && p.components().all(|c| matches!(c, Component::Normal(_)))
}

pub(crate) async fn collect_files(
    root: &Path,
    dir: &Path,
    out: &mut Vec<String>,
) -> Result<(), ApiError> {
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        let mut rd = match fs::read_dir(&d).await {
            Ok(v) => v,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => return Err(anyhowless::Error::from(e).into()),
        };
        while let Some(e) = rd.next_entry().await? {
            let p = e.path();
            if e.file_type().await?.is_dir() {
                stack.push(p)
            } else if let Ok(r) = p.strip_prefix(root) {
                out.push(r.to_string_lossy().into_owned())
            }
        }
    }
    out.sort();
    Ok(())
}

pub(crate) async fn copy_artifacts(
    repo: &Path,
    dest: &Path,
    paths: &[String],
) -> Result<(), anyhowless::Error> {
    for rel in paths {
        let src = repo.join(rel);
        let meta = match fs::symlink_metadata(&src).await {
            Ok(meta) => meta,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => return Err(e.into()),
        };
        if meta.file_type().is_symlink() {
            return Err(anyhowless::Error(format!(
                "artifact path contains symbolic link: {rel}"
            )));
        }
        let whole_workspace = rel == ".";
        let mut pending = vec![(
            src,
            if whole_workspace {
                dest.to_path_buf()
            } else {
                dest.join(rel)
            },
        )];
        while let Some((src, out)) = pending.pop() {
            let meta = fs::symlink_metadata(&src).await?;
            if meta.file_type().is_symlink() {
                return Err(anyhowless::Error(format!(
                    "artifact path contains symbolic link: {}",
                    src.strip_prefix(repo).unwrap_or(&src).display()
                )));
            }
            if meta.is_dir() {
                fs::create_dir_all(&out).await?;
                let mut entries = fs::read_dir(&src).await?;
                while let Some(entry) = entries.next_entry().await? {
                    if whole_workspace && src == repo && entry.file_name() == ".git" {
                        continue;
                    }
                    pending.push((entry.path(), out.join(entry.file_name())));
                }
            } else if meta.is_file() {
                if let Some(parent) = out.parent() {
                    fs::create_dir_all(parent).await?;
                }
                fs::copy(src, out).await?;
            }
        }
    }
    Ok(())
}
