use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;

struct Job {
    id: String,
    label: String,
    log: Arc<Mutex<Vec<String>>>,
    done: Arc<AtomicBool>,
    success: Arc<AtomicBool>,
    progress: Arc<AtomicU64>,
}

static JOBS: OnceLock<Mutex<HashMap<String, Job>>> = OnceLock::new();
static SEQ: AtomicU64 = AtomicU64::new(1);

fn jobs() -> &'static Mutex<HashMap<String, Job>> {
    JOBS.get_or_init(|| Mutex::new(HashMap::new()))
}

fn push_line(log: &Arc<Mutex<Vec<String>>>, line: String) {
    if let Ok(mut v) = log.lock() {
        if v.len() >= 400 {
            v.drain(0..100);
        }
        v.push(line);
    }
}

/// Пытается извлечь целое число процентов (0–100) из строки вывода.
/// Работает для шаблонов вида "45%", "45 %", "[=====>   ] 45%" и т.п.
fn parse_percent(line: &str) -> Option<u64> {
    let bytes = line.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i].is_ascii_digit() {
            let start = i;
            while i < bytes.len() && bytes[i].is_ascii_digit() {
                i += 1;
            }
            let mut j = i;
            while j < bytes.len() && bytes[j] == b' ' {
                j += 1;
            }
            if j < bytes.len() && bytes[j] == b'%' {
                let n: u64 = line[start..i].parse().ok()?;
                if n <= 100 {
                    return Some(n);
                }
            }
            i = j;
        } else {
            i += 1;
        }
    }
    None
}

fn spawn_reader<R: Read + Send + 'static>(
    reader: R,
    log: Arc<Mutex<Vec<String>>>,
    progress: Arc<AtomicU64>,
) -> thread::JoinHandle<()> {
    thread::spawn(move || {
        for line in BufReader::new(reader).lines() {
            match line {
                Ok(l) => {
                    let l = l.trim_end().to_string();
                    if !l.trim().is_empty() {
                        push_line(&log, l.clone());
                        if let Some(p) = parse_percent(&l) {
                            progress.store(p, Ordering::SeqCst);
                        }
                    }
                }
                Err(_) => break,
            }
        }
    })
}

/// Запускает команду в фоне и возвращает id задачи для опроса лога.
pub fn start(label: String, source: &str, program: &str, args: Vec<String>) -> String {
    let id = format!("job{}", SEQ.fetch_add(1, Ordering::SeqCst));
    let log = Arc::new(Mutex::new(Vec::new()));
    let done = Arc::new(AtomicBool::new(false));
    let success = Arc::new(AtomicBool::new(false));
    let progress = Arc::new(AtomicU64::new(0));

    {
        if let Ok(mut map) = jobs().lock() {
            if map.len() > 64 {
                map.retain(|_, j| !j.done.load(Ordering::SeqCst));
            }
            map.insert(
                id.clone(),
                Job {
                    id: id.clone(),
                    label: label.clone(),
                    log: log.clone(),
                    done: done.clone(),
                    success: success.clone(),
                    progress: progress.clone(),
                },
            );
        }
    }

    push_line(&log, format!("$ {} {}", program, args.join(" ")));

    let source_owned = source.to_string();
    let program_owned = program.to_string();
    let progress_reader = progress.clone();
    thread::spawn(move || {
        let spawned = Command::new(&program_owned)
            .args(&args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn();

        match spawned {
            Err(e) => {
                push_line(&log, format!("Ошибка запуска: {}", e));
                success.store(false, Ordering::SeqCst);
            }
            Ok(mut child) => {
                let out_reader = child.stdout.take().map(|s| {
                    spawn_reader(s, log.clone(), progress_reader.clone())
                });
                let err_reader = child.stderr.take().map(|s| {
                    spawn_reader(s, log.clone(), progress_reader.clone())
                });
                let status = child.wait();
                if let Some(h) = out_reader {
                    let _ = h.join();
                }
                if let Some(h) = err_reader {
                    let _ = h.join();
                }
                let ok = matches!(&status, Ok(st) if st.success());
                let msg = match &status {
                    Ok(st) if st.success() => "✓ Готово".to_string(),
                    Ok(st) => format!(
                        "✗ Команда завершилась с ошибкой (код {})",
                        st.code().unwrap_or(-1)
                    ),
                    Err(e) => format!("✗ Ошибка ожидания процесса: {}", e),
                };
                push_line(&log, msg);
                success.store(ok, Ordering::SeqCst);
            }
        }
        // Списки установленных изменились — сбрасываем кэш источника.
        crate::sources::invalidate_installed(&source_owned);
        done.store(true, Ordering::SeqCst);
    });

    id
}

pub fn get(id: &str) -> Option<Value> {
    let map = jobs().lock().ok()?;
    let job = map.get(id)?;
    let log = job
        .log
        .lock()
        .map(|v| v.clone())
        .unwrap_or_default();
    Some(json!({
        "id": job.id,
        "label": job.label,
        "done": job.done.load(Ordering::SeqCst),
        "success": job.success.load(Ordering::SeqCst),
        "progress": job.progress.load(Ordering::SeqCst),
        "log": log,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_command_and_collects_output() {
        let id = start(
            "test".into(),
            "apt",
            "sh",
            vec!["-c".into(), "echo out-line; echo err-line >&2".into()],
        );
        let mut last = None;
        for _ in 0..100 {
            let j = get(&id).expect("job exists");
            if j["done"].as_bool() == Some(true) {
                last = Some(j);
                break;
            }
            thread::sleep(std::time::Duration::from_millis(50));
        }
        let j = last.expect("job must finish");
        assert_eq!(j["success"].as_bool(), Some(true));
        let log = j["log"].to_string();
        assert!(log.contains("out-line"), "log: {}", log);
        assert!(log.contains("err-line"), "log: {}", log);
    }

    #[test]
    fn reports_failed_command() {
        let id = start("test".into(), "apt", "sh", vec!["-c".into(), "exit 3".into()]);
        let mut last = None;
        for _ in 0..100 {
            let j = get(&id).expect("job exists");
            if j["done"].as_bool() == Some(true) {
                last = Some(j);
                break;
            }
            thread::sleep(std::time::Duration::from_millis(50));
        }
        let j = last.expect("job must finish");
        assert_eq!(j["success"].as_bool(), Some(false));
    }
}
