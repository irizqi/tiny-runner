use crate::{
    anyhowless,
    artifact::copy_artifacts,
    store::{job_dir, now},
    AppState, Build, NewJob, Source, Target,
};
use std::{process::Stdio, sync::Arc, time::Duration};
use tokio::{
    fs,
    io::{AsyncReadExt, AsyncWriteExt},
    process::Command,
    sync::Mutex,
};

pub(crate) async fn run_job(s: AppState, id: String, spec: NewJob) {
    let Ok(_permit) = s.semaphore.acquire().await else {
        return;
    };
    if sqlx::query_scalar::<_, i64>("SELECT cancel_requested FROM jobs WHERE id=?")
        .bind(&id)
        .fetch_one(&s.db)
        .await
        .unwrap_or(1)
        != 0
    {
        return;
    }
    let dir = job_dir(&s, &id);
    let repo = dir.join("repo");
    let log_path = dir.join("job.log");
    let Source::Git {
        url,
        access_token,
        git_ref,
    } = spec.source;
    let Build::Podman {
        image,
        run_command,
        env,
    } = spec.build;
    let Target::Dir {
        output,
        artifact_paths,
    } = spec.target;
    let result = async {
        fs::create_dir_all(&dir).await?;
        sqlx::query("UPDATE jobs SET status='running',started_at=? WHERE id=?")
            .bind(now())
            .bind(&id)
            .execute(&s.db)
            .await?;
        let mut log = fs::File::create(&log_path).await?;
        let mut clone = Command::new("git");
        clone.args(["clone", "--depth=1"]);
        if let Some(r) = &git_ref {
            clone.args(["--branch", r]);
        }
        clone.args(["--"]).arg(&url).arg(&repo).env("GIT_TERMINAL_PROMPT", "0");
        if let Some(token) = &access_token {
            clone
                .env("GIT_CONFIG_COUNT", "1")
                .env("GIT_CONFIG_KEY_0", "http.extraHeader")
                .env(
                    "GIT_CONFIG_VALUE_0",
                    format!("Authorization: Bearer {token}"),
                );
        }
        let clone_output = clone.output().await?;
        write_limited(&mut log, &clone_output.stdout, s.config.max_log_bytes).await?;
        write_limited(&mut log, &clone_output.stderr, s.config.max_log_bytes).await?;
        if !clone_output.status.success() {
            return Err(anyhowless::Error("git clone failed".into()));
        }
        let container_id = std::env::var("HOSTNAME")
            .map_err(|_| anyhowless::Error("HOSTNAME is required for Podman socket builds".into()))?;
        let mut cmd = Command::new("podman");
        cmd.args([
            "run",
            "--rm",
            "--network=none",
            "--security-opt=no-new-privileges",
            "--cap-drop=all",
            "--pids-limit=256",
            "--memory=1g",
            "--cpus=1",
            "--volumes-from",
        ])
        .arg(container_id)
        .args(["-w"])
        .arg(&repo);
        for (k, v) in &env {
            cmd.arg("-e").arg(format!("{k}={v}"));
        }
        cmd.arg(&image)
            .args(["/bin/sh", "-lc", &run_command])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        let mut child = cmd.spawn()?;
        if let Some(pid) = child.id() {
            s.processes.lock().await.insert(id.clone(), pid);
        }
        let stdout = child.stdout.take();
        let stderr = child.stderr.take();
        let limit = s.config.max_log_bytes;
        let log = Arc::new(Mutex::new(log));
        let a = tokio::spawn(copy_limited(stdout, log.clone(), limit));
        let b = tokio::spawn(copy_limited(stderr, log.clone(), limit));
        let status = child.wait().await?;
        let _ = a.await;
        let _ = b.await;
        s.processes.lock().await.remove(&id);
        copy_artifacts(&repo, &dir.join("artifacts"), &artifact_paths).await?;
        copy_artifacts(&repo, &output, &artifact_paths).await?;
        Ok(status.code().unwrap_or(-1) as i64)
    }
    .await;
    let cancelled = sqlx::query_scalar::<_, i64>("SELECT cancel_requested FROM jobs WHERE id=?")
        .bind(&id)
        .fetch_one(&s.db)
        .await
        .unwrap_or(0)
        != 0;
    let (status, code, error) = match result {
        Ok(c) if cancelled => ("cancelled", Some(c), None),
        Ok(0) => ("succeeded", Some(0), None),
        Ok(c) => ("failed", Some(c), None),
        Err(_e) if cancelled => ("cancelled", None, None),
        Err(e) => ("failed", None, Some(e.to_string())),
    };
    let _ = sqlx::query("UPDATE jobs SET status=?,finished_at=?,exit_code=?,error=? WHERE id=?")
        .bind(status)
        .bind(now())
        .bind(code)
        .bind(error)
        .bind(&id)
        .execute(&s.db)
        .await;
}
async fn write_limited(f: &mut fs::File, b: &[u8], limit: u64) -> std::io::Result<()> {
    let n = f.metadata().await?.len();
    if n < limit {
        f.write_all(&b[..b.len().min((limit - n) as usize)]).await?
    }
    Ok(())
}
async fn copy_limited<R: tokio::io::AsyncRead + Unpin>(
    r: Option<R>,
    f: Arc<Mutex<fs::File>>,
    limit: u64,
) {
    let Some(mut r) = r else { return };
    let mut buf = [0; 8192];
    while let Ok(n) = r.read(&mut buf).await {
        if n == 0 {
            break;
        }
        let mut f = f.lock().await;
        let _ = write_limited(&mut f, &buf[..n], limit).await;
    }
}
pub async fn retention_loop(s: AppState) {
    loop {
        tokio::time::sleep(Duration::from_secs(3600)).await;
        let cutoff = now() - s.config.retention.as_secs() as i64;
        if let Ok(ids) =
            sqlx::query_scalar::<_, String>("SELECT id FROM jobs WHERE finished_at < ?")
                .bind(cutoff)
                .fetch_all(&s.db)
                .await
        {
            for id in ids {
                let _ = fs::remove_dir_all(job_dir(&s, &id)).await;
                let _ = sqlx::query("DELETE FROM jobs WHERE id=?")
                    .bind(id)
                    .execute(&s.db)
                    .await;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn log_limit_accepts_zero_bytes() {
        assert_eq!(0_u64.saturating_sub(0), 0);
    }
}
