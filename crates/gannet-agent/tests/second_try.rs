//! Files that are damaged on the way: tried once more at the end of the copy,
//! and told apart from those that fail again.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use gannet_agent::AgentService;
use gannet_agent::settings::Settings;
use gannet_api::Endpoint;
use gannet_api::v1::{JobFilesRequest, JobRef, JobState, JobStatus, SubmitJobRequest};
use gannet_core::sender::{Sender, SenderConfig};

type Client = gannet_api::v1::agent_client::AgentClient<gannet_api::tonic::transport::Channel>;

fn endpoint(dir: &Path) -> Endpoint {
    if cfg!(windows) {
        let name = dir.file_name().unwrap().to_string_lossy();
        let id = std::process::id();
        Endpoint(format!(r"\\.\pipe\gannet-second-try-{id}-{name}").into())
    } else {
        Endpoint(dir.join("api.sock"))
    }
}

/// A sender of `src` whose data arrives damaged: what `ONCE` stands in the
/// first time, what `EVER` stands in each time.
fn damaging_sender(src: &Path) -> String {
    let mut cfg = SenderConfig::default();
    cfg.exports.insert("src".into(), src.to_path_buf());
    let sender = Sender::new(cfg);
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let direct = listener.local_addr().unwrap();
    std::thread::spawn(move || sender.listen(listener));

    let proxy = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = proxy.local_addr().unwrap().to_string();
    let once = Arc::new(AtomicBool::new(false));
    std::thread::spawn(move || {
        for near in proxy.incoming() {
            let (near, far) = (near.unwrap(), TcpStream::connect(direct).unwrap());
            let (mut up, mut to) = (near.try_clone().unwrap(), far.try_clone().unwrap());
            std::thread::spawn(move || {
                let _ = std::io::copy(&mut up, &mut to);
                let _ = to.shutdown(std::net::Shutdown::Both);
            });
            let once = Arc::clone(&once);
            std::thread::spawn(move || {
                let (mut near, mut far) = (near, far);
                let mut buf = vec![0; 1 << 20];
                while let Ok(n @ 1..) = far.read(&mut buf) {
                    let data = &mut buf[..n];
                    damage(data, b"EVER");
                    if !once.load(Ordering::Relaxed) && damage(data, b"ONCE") {
                        once.store(true, Ordering::Relaxed);
                    }
                    if near.write_all(data).is_err() {
                        break;
                    }
                }
                let _ = near.shutdown(std::net::Shutdown::Both);
            });
        }
    });
    addr
}

fn damage(data: &mut [u8], what: &[u8]) -> bool {
    match data.windows(what.len()).position(|w| w == what) {
        Some(at) => {
            data[at] ^= 1;
            true
        }
        None => false,
    }
}

async fn client(ep: &Endpoint) -> Client {
    for _ in 0..200 {
        if let Ok(c) = gannet_api::connect(ep).await {
            return c;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    panic!("the agent is not reachable");
}

async fn to_end(client: &mut Client, id: u64) -> JobStatus {
    let mut watch = client.watch_job(JobRef { id }).await.unwrap().into_inner();
    let mut last = None;
    while let Some(s) = watch.message().await.unwrap() {
        last = Some(s);
    }
    last.unwrap()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn files_damaged_on_the_way_get_a_second_try() {
    let tmp = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR")).unwrap();
    let (src, dst) = (tmp.path().join("src"), tmp.path().join("dst"));
    std::fs::create_dir_all(&src).unwrap();
    for i in 0..20 {
        std::fs::write(src.join(format!("{i:02}.dpx")), vec![i; 5_000]).unwrap();
    }
    std::fs::write(src.join("05.dpx"), "this is damaged ONCE").unwrap();
    std::fs::write(src.join("07.dpx"), "this is damaged EVERy time").unwrap();
    let ep = endpoint(tmp.path());
    // Encrypted data that was damaged ends the connection instead.
    let plain = Settings {
        encrypt: Some(false),
        ..Default::default()
    };
    let state = tmp.path().join("state");
    let svc = AgentService::builder(&state)
        .settings(state.join("settings.toml"), plain)
        .build();
    let serving = ep.clone();
    tokio::spawn(async move { gannet_api::serve(&serving, svc, std::future::pending()).await });
    let mut client = client(&ep).await;
    let request = SubmitJobRequest {
        from: damaging_sender(&src),
        root: "src".into(),
        dest: dst.display().to_string(),
        ..Default::default()
    };
    let id = client.submit_job(request).await.unwrap().into_inner().id;
    let s = to_end(&mut client, id).await;
    assert_eq!(s.state, JobState::Done as i32, "{s:?}");
    assert_eq!(
        (s.verified, s.files_done, s.files_failed),
        (19, 19, 1),
        "{s:?}"
    );
    let named = |files: &[gannet_api::v1::FailedFile]| -> Vec<(String, String)> {
        files
            .iter()
            .map(|f| (f.path.clone(), f.reason.clone()))
            .collect()
    };
    let why = || "hash mismatch".to_owned();
    assert_eq!(named(&s.second_try), [("05.dpx".to_owned(), why())]);
    assert_eq!(named(&s.failed), [("07.dpx".to_owned(), why())]);
    assert_eq!(
        std::fs::read(dst.join("05.dpx")).unwrap(),
        b"this is damaged ONCE"
    );
    assert!(!dst.join("07.dpx").exists() && !dst.join("07.dpx.partial").exists());

    // The log tells it as it happens.
    let at = |text: &str| {
        let found = s.log.iter().position(|l| l.text.starts_with(text));
        found.unwrap_or_else(|| panic!("no {text:?} in {:?}", s.log))
    };
    assert!(at("05.dpx failed and is tried again") < at("05.dpx was copied on the second try"));
    assert!(at("07.dpx failed and is tried again") < at("07.dpx failed: hash"));

    let files = client
        .list_job_files(JobFilesRequest {
            job: id,
            limit: 100,
            ..Default::default()
        })
        .await
        .unwrap()
        .into_inner()
        .files;
    let file = |path: &str| files.iter().find(|f| f.path == path).unwrap();
    assert_eq!(file("05.dpx").state, "done");
    assert!(file("05.dpx").note.contains("hash mismatch"));
    assert_eq!(
        (file("06.dpx").state.as_str(), file("06.dpx").note.as_str()),
        ("done", "")
    );
    assert_eq!(file("07.dpx").state, "failed");

    // Also for an agent started later.
    let later = tempfile::tempdir_in(env!("CARGO_MANIFEST_DIR")).unwrap();
    let ep = endpoint(later.path());
    let svc = AgentService::new(state);
    let serving = ep.clone();
    tokio::spawn(async move { gannet_api::serve(&serving, svc, std::future::pending()).await });
    let mut client = self::client(&ep).await;
    let jobs = client
        .list_jobs(gannet_api::v1::ListJobsRequest::default())
        .await;
    let jobs = jobs.unwrap().into_inner().jobs;
    assert_eq!(jobs[0].second_try, s.second_try);
}
