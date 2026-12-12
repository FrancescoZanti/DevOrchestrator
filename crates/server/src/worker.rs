use crate::runs::{Engine, Run};
use std::time::Duration;
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWriteExt},
    sync::watch,
    time::sleep,
};

pub async fn recover(pool: &sqlx::SqlitePool) -> Result<(), sqlx::Error> {
    sqlx::query("UPDATE runs SET state='interrupted',finished_at=CURRENT_TIMESTAMP,detail='Server restarted. Request another review.' WHERE finished_at IS NULL").execute(pool).await?;
    Ok(())
}

pub async fn work(e: Engine, stop: watch::Receiver<bool>) {
    while !*stop.borrow() {
        match claim(&e).await {
            Ok(Some(run)) => {
                let (state, code, detail) = execute(&e, &run, &stop).await;
                let usage = crate::monitor::usage(&e.pool, run.id).await;
                if let Err(err)=sqlx::query("UPDATE runs SET usage_json=?, state=CASE WHEN state='cancelling' THEN 'cancelled' ELSE ? END, exit_code=?, detail=?,finished_at=CURRENT_TIMESTAMP WHERE id=?")
            .bind(usage).bind(state).bind(code).bind(detail).bind(run.id).execute(&e.pool).await{
             tracing::error!(%err,"Could not finalize run");
             return;
          }
                continue;
            }
            Ok(None) => {}
            Err(err) => tracing::error!(%err,"Claim failed"),
        }
        sleep(Duration::from_millis(500)).await;
    }
}

async fn claim(e: &Engine) -> Result<Option<Run>, sqlx::Error> {
    sqlx::query("UPDATE runs SET state='cancelled',finished_at=CURRENT_TIMESTAMP,detail='Prerequisite failed' WHERE state='queued' AND depends_on IN (SELECT id FROM runs WHERE finished_at IS NOT NULL AND state!='succeeded')").execute(&e.pool).await?;

    sqlx::query_as(
        "UPDATE runs SET state='running',started_at=CURRENT_TIMESTAMP WHERE id=(
 SELECT q.id FROM runs q WHERE q.state='queued'
 AND (q.depends_on IS NULL OR EXISTS (SELECT 1 FROM runs parent WHERE parent.id=q.depends_on AND parent.state='succeeded'))
 AND NOT EXISTS(SELECT 1 FROM task_dependencies d JOIN tasks t ON t.id=d.prerequisite WHERE d.task_id=q.task_id AND t.status!='done')
 AND NOT EXISTS(
 SELECT 1 FROM runs r WHERE r.project_id=q.project_id AND r.state IN ('running','cancelling'))
 ORDER BY q.queue_order LIMIT 1) RETURNING *",
    )
    .fetch_optional(&e.pool)
    .await
}

async fn capture(mut pipe: impl AsyncRead + Unpin, pool: sqlx::SqlitePool, id: i64, channel: &str) {
    let mut buf = [0; 4096];
    let mut remaining = 128 * 1024;
    let mut chunks = 0;
    while let Ok(n) = pipe.read(&mut buf).await {
        if n == 0 {
            break;
        }
        if remaining == 0 || chunks >= 512 {
            continue;
        }
        let size = n.min(remaining);
        remaining -= size;
        chunks += 1;
        let mut text = String::from_utf8_lossy(&buf[..size]).into_owned();
        if remaining == 0 || chunks == 512 {
            text.push_str("\n[Log limit reached]\n")
        }
        if let Err(err) = sqlx::query("INSERT INTO run_logs(run_id,channel,content) VALUES (?,?,?)")
            .bind(id)
            .bind(channel)
            .bind(text)
            .execute(&pool)
            .await
        {
            tracing::error!(%err,"Log storage failed");
            break;
        }
    }
}

pub type Outcome = (&'static str, Option<i32>, Option<&'static str>);

async fn execute(e: &Engine, run: &Run, stop: &watch::Receiver<bool>) -> Outcome {
    let valid=sqlx::query_scalar::<_,bool>("SELECT EXISTS(SELECT 1 FROM runs r JOIN tasks t ON t.id=r.task_id JOIN projects p ON t.project_id=p.id WHERE r.id=? AND r.state='running' AND r.path=p.path AND t.title||char(10)||char(10)||t.description=r.prompt)").bind(run.id).fetch_one(&e.pool).await;
    if *stop.borrow() || !matches!(valid, Ok(true)) || !e.allowed(&run.path) {
        return (
            "failed",
            None,
            Some("Project, task or configuration changed."),
        );
    }
    let Some(provider) = e.providers.iter().find(|p| p.name() == run.provider) else {
        return ("failed", None, Some("Provider unavailable."));
    };
    if run.kind == "change" {
        return crate::delivery::pipeline(e, run, stop).await;
    }
    let prompt = if run.kind == "plan" {
        format!(
            "Break this goal into 2 to 10 ordered actionable steps. Return ONLY a JSON array of strings without Markdown.\n{}",
            run.prompt
        )
    } else {
        run.prompt.clone()
    };
    let result = process(e, run, stop, provider.command(run.path.as_ref()), prompt).await;
    if run.kind == "plan" && result.0 == "succeeded" && crate::delivery::plan(e, run).await.is_err()
    {
        return (
            "failed",
            None,
            Some("Invalid plan or task no longer available."),
        );
    }
    result
}

pub async fn process(
    e: &Engine,
    run: &Run,
    stop: &watch::Receiver<bool>,
    mut command: tokio::process::Command,
    prompt: String,
) -> Outcome {
    let Ok(mut child) = command.spawn() else {
        return ("failed", None, Some("Provider failed to start."));
    };
    let pid = child.id().expect("new child") as i32;
    let mut stdin = child.stdin.take().expect("piped stdin");
    let out = tokio::spawn(capture(
        child.stdout.take().unwrap(),
        e.pool.clone(),
        run.id,
        "stdout",
    ));
    let err = tokio::spawn(capture(
        child.stderr.take().unwrap(),
        e.pool.clone(),
        run.id,
        "stderr",
    ));

    let mut writer = tokio::spawn(async move { stdin.write_all(prompt.as_bytes()).await });
    let mut written = false;
    let deadline = sleep(e.timeout);
    tokio::pin!(deadline);
    let mut interval = tokio::time::interval(Duration::from_millis(250));
    let result = loop {
        tokio::select! {
           biased;
           _=&mut deadline=>break ("timed_out",None,Some("Time limit reached.")),
           result=&mut writer,if !written=>{
               if !matches!(result,Ok(Ok(()))){break ("failed",None,Some("Prompt delivery failed."))}
               written=true;
           }
           status=child.wait()=>break match status{
              Ok(exit) if exit.success() && written=>("succeeded",exit.code(),None),
              Ok(exit)=>("failed",exit.code(),Some("Provider exited unsuccessfully.")),
              Err(_)=>("failed",None,Some("Provider wait failed.")),
           },
           _=interval.tick()=>{
              if *stop.borrow(){break ("interrupted",None,Some("Server stopping."))}
              match sqlx::query_scalar::<_,String>("SELECT state FROM runs WHERE id=?").bind(run.id).fetch_one(&e.pool).await{
                Ok(value) if value=="running"=>{},
                Ok(_)=>break ("cancelled",None,None),
                Err(_)=>break ("failed",None,Some("Run state unavailable.")),
              }
           }
        }
    };
    // SAFETY: the child starts in its own process group. Never target group 0 or 1.
    if pid > 1 {
        unsafe {
            libc::kill(-pid, libc::SIGKILL);
        }
    }
    let _ = child.wait().await;
    writer.abort();
    for mut reader in [out, err] {
        if tokio::time::timeout(Duration::from_secs(2), &mut reader)
            .await
            .is_err()
        {
            reader.abort();
        }
    }
    result
}
