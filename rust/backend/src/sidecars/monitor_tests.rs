//! Tests for monitor.rs: ring and sample handling, fixtures, and the roster config.

    use super::*;

    #[cfg(unix)]
    const BOUND: std::time::Duration = std::time::Duration::from_secs(30);

    fn sample(ts: f64, cpu: f32) -> MonitorSample {
        MonitorSample {
            ts,
            cpu_pct: cpu,
            ram_pct: 10.0,
            cpu_cores: None,
            ram_total_gb: None,
            gpus: Vec::new(),
            top_procs: Vec::new(),
        }
    }

    #[test]
    fn raw_sample_parses_top_procs() {
        let line = r#"{"ts":1.0,"cpu":5.0,"ram":10.0,"cc":8,"rt":32,"gpus":[],"top":[{"n":"julia","o":"alice","c":187.5}]}"#;
        let s = serde_json::from_str::<RawSample>(line).unwrap().into_sample();
        assert_eq!(s.top_procs.len(), 1);
        assert_eq!(s.top_procs[0].name, "julia");
        assert_eq!(s.top_procs[0].user, "alice");
        assert!((s.top_procs[0].cpu_pct - 187.5).abs() < 0.01);
    }

    #[test]
    fn downsampled_bucket_drops_top_procs() {
        let mut r = HostRing::new();
        for i in 0..61 {
            let mut s = sample(1020.0 + i as f64, 30.0);
            s.top_procs = vec![sot_protocol::ProcSample {
                name: "julia".into(),
                user: "alice".into(),
                cpu_pct: 99.0,
            }];
            r.push(s);
        }
        assert_eq!(r.tier1.len(), 1);
        assert!(r.tier1[0].top_procs.is_empty(), "instantaneous data must not survive averaging");
        assert!(!r.tier0[0].top_procs.is_empty(), "raw tier keeps procs");
    }

    #[test]
    fn push_finalizes_minute_bucket_with_average() {
        let mut r = HostRing::new();
        // Bucket 17 spans ts 1020..1079; fill it, then cross to 1080 to roll over.
        for i in 0..60 {
            r.push(sample(1020.0 + i as f64, 30.0));
        }
        r.push(sample(1080.0, 30.0)); // crosses the 60 s boundary -> finalize bucket 17
        assert_eq!(r.tier1.len(), 1, "one minute bucket should have finalized");
        assert!((r.tier1[0].cpu_pct - 30.0).abs() < 0.01, "bucket averages cpu");
        assert!(r.tier0.len() >= 60, "tier0 keeps the raw samples");
    }

    #[test]
    fn query_returns_fine_samples_when_window_exceeds_data_span() {
        // Regression for the tier-selection bug: a window far wider than the
        // stored data must still return the fine 1 s samples we have, not a lone
        // coarse minute-bucket. The samples cross a minute boundary so tier1
        // holds a bucket — the exact condition that surfaced the bug on a shared multi-GPU host.
        let mut r = HostRing::new();
        for i in 0..=10 {
            r.push(sample(1075.0 + i as f64, 50.0)); // 1075..1085, crosses 1080
        }
        assert!(!r.tier1.is_empty(), "a minute bucket should have finalized");
        let hs = r.query("h", 120.0, 1085.0, 20); // window 120 s >> ~10 s of data
        assert_eq!(hs.step_s, 1.0, "must pick the 1 s tier, not the coarse bucket");
        assert!(
            hs.samples.len() >= 10,
            "should return the fine samples, got {}",
            hs.samples.len()
        );
    }

    #[test]
    fn query_picks_minute_tier_for_wide_window() {
        let mut r = HostRing::new();
        for i in 0..=10 {
            r.push(sample(1075.0 + i as f64, 50.0));
        }
        // window 3600 s / 20 points -> ideal step 180 s -> the minute tier.
        let hs = r.query("h", 3600.0, 1085.0, 20);
        assert_eq!(hs.step_s, 60.0);
    }

    #[test]
    fn query_strides_down_to_points() {
        let mut r = HostRing::new();
        for i in 0..100 {
            r.push(sample(2000.0 + i as f64, 50.0));
        }
        let hs = r.query("h", 200.0, 2099.0, 10);
        assert!(hs.samples.len() <= 10, "strided to <= points, got {}", hs.samples.len());
        assert!(!hs.samples.is_empty());
    }

    // ─── Target A: unified-memory GPU (GB10) fixture ──────────────────────
    // Captured live over ssh with the *fixed* SAMPLER_SH (host names
    // replaced with a neutral placeholder; nothing else altered).

    #[test]
    fn fixture_unified_memory_gpu_reports_mem_not_applicable() {
        let fixture = include_str!("../../tests/fixtures/monitor/unified_memory_gpu.ndjson");
        for line in fixture.lines() {
            let s = serde_json::from_str::<RawSample>(line).unwrap().into_sample();
            assert_eq!(s.gpus.len(), 1);
            assert_eq!(s.gpus[0].mem_pct, None, "unified memory has no VRAM to report");
            assert_eq!(s.gpus[0].temp_c, Some(40.0), "temperature must survive the N/A memory field");
            assert_eq!(s.gpus[0].util_pct, 0.0);
            assert_eq!(s.cpu_cores, Some(20));
            assert_eq!(s.ram_total_gb, Some(120.0));
        }
    }

    // ─── Target B: many-process host fixture ───────────────────────────────
    // Captured live over ssh with the *fixed* SAMPLER_SH (host names and
    // usernames replaced with neutral placeholders).

    #[test]
    fn fixture_many_process_host_parses() {
        let fixture = include_str!("../../tests/fixtures/monitor/many_process_host.ndjson");
        for line in fixture.lines() {
            let s = serde_json::from_str::<RawSample>(line).unwrap().into_sample();
            assert_eq!(s.cpu_cores, Some(64));
            assert_eq!(s.ram_total_gb, Some(755.0));
            assert_eq!(s.gpus[0].mem_pct, Some(1.0), "a discrete GPU's memory is still reported");
        }
    }

    /// A `null` in any single GPU field (SAMPLER_SH's rendering of an N/A
    /// reading) must not reject the whole line -- before RawGpu's fields were
    /// `Option<f32>`, a null here would fail `RawSample`'s deserialize and
    /// drop CPU/RAM/everything else in the same sample.
    #[test]
    fn raw_gpu_null_in_any_field_keeps_the_rest_of_the_sample() {
        for field in ["u", "m", "t", "p"] {
            let mut gpu = serde_json::json!({"i": 0, "u": 10.0, "m": 20.0, "t": 30.0, "p": 40.0});
            gpu[field] = serde_json::Value::Null;
            let line = format!(r#"{{"ts":1.0,"cpu":5.0,"ram":6.0,"cc":8,"rt":32,"gpus":[{gpu}],"top":[]}}"#);
            let s = serde_json::from_str::<RawSample>(&line)
                .unwrap_or_else(|e| panic!("a null \"{field}\" must not reject the line: {e}"))
                .into_sample();
            assert_eq!(s.cpu_pct, 5.0);
            assert_eq!(s.ram_pct, 6.0);
            assert_eq!(s.gpus.len(), 1);
        }
    }

    /// Runs the REAL, shipped `SAMPLER_SH` (nvidia-smi stubbed on PATH) and
    /// proves every N/A spelling nvidia-smi actually uses -- "[N/A]", bare
    /// "N/A", "Not Supported", and an empty field -- renders as `null` while
    /// a real number on the *same* row survives untouched.
    /// macOS lane disposition: correctly Linux-only, permanently.
    /// `SAMPLER_SH` itself is a `/proc`-reader (`/proc/stat`,
    /// `/proc/meminfo`, `/proc/cpuinfo`) — none of which Darwin has — so
    /// running the REAL shipped script, which is the whole point of this
    /// test, cannot mean anything there. A macOS monitor pane needs a
    /// different sampler, not a widened gate on this one.
    #[cfg(target_os = "linux")]
    #[test]
    fn sampler_script_treats_every_na_spelling_as_not_reported() {
        let dir = std::env::temp_dir().join(format!("sot-sampler-na-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let stub = dir.join("nvidia-smi");
        // The count query (`--query-gpu=index` alone) gets the four indices, the stream one sample of the four.
        sot_platform::test_exec::write_executable(
            &stub,
            "#!/bin/sh\ncase \"$*\" in *'--query-gpu=index '*) printf '0\\n1\\n2\\n3\\n'; exit 0;; esac\ncat <<'EOF'\n0, 11, [N/A], [N/A], 40, 5.0\n1, 22, N/A, N/A, 41, 5.1\n2, 33, Not Supported, Not Supported, 42, 5.2\n3, 44, , , 43, 5.3\nEOF\n",
        );

        let path = format!("{}:{}", dir.display(), std::env::var("PATH").unwrap_or_default());
        let mut child = std::process::Command::new("bash")
            .arg("-s")
            .arg("1")
            .arg("1")
            .env("PATH", path)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn bash");
        {
            use std::io::Write;
            child
                .stdin
                .take()
                .unwrap()
                .write_all(SAMPLER_SH.as_bytes())
                .expect("feed sampler script");
        }
        let (status, stdout, stderr) = sot_platform::test_isolated::drain(child).wait_within(BOUND);
        let _ = std::fs::remove_dir_all(&dir);

        let line = stdout
            .lines()
            .next()
            .unwrap_or_else(|| panic!("no sample line: {status}, stderr: {stderr}"));
        let raw: RawSample = serde_json::from_str(line).unwrap_or_else(|e| {
            panic!("every N/A spelling must still parse: {e}\nline: {line}\n{status}, stderr: {stderr}")
        });
        assert_eq!(raw.gpus.len(), 4, "all four rows survive");
        for g in &raw.gpus {
            assert!(g.m.is_none(), "gpu {} memory must be not-applicable, got {:?}", g.i, g.m);
            assert!(g.u.is_some(), "utilization on the same row must survive");
            assert!(g.t.is_some(), "temperature on the same row must survive");
        }
    }

    /// Runs the real `SAMPLER_SH` as `bash -s <count> 1` with `nvidia-smi` on PATH the given `/bin/sh` body, which
    /// first appends its arguments to `starts`. Returns the exit status, stdout, stderr and the starts.
    #[cfg(target_os = "linux")]
    fn run_sampler_with(nvidia_smi: &str, count: &str) -> (std::process::ExitStatus, String, String, Vec<String>) {
        let dir = tempfile::tempdir().unwrap();
        let starts = dir.path().join("starts");
        sot_platform::test_exec::write_executable(
            &dir.path().join("nvidia-smi"),
            &format!("#!/bin/sh\necho \"$*\" >> '{}'\n{nvidia_smi}", starts.display()),
        );
        let path = format!("{}:{}", dir.path().display(), std::env::var("PATH").unwrap_or_default());
        let mut child = std::process::Command::new("bash")
            .args(["-s", count, "1"])
            .env("PATH", path)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn bash");
        {
            use std::io::Write;
            child.stdin.take().unwrap().write_all(SAMPLER_SH.as_bytes()).expect("feed sampler script");
        }
        let (status, stdout, stderr) = sot_platform::test_isolated::drain(child).wait_within(BOUND);
        let starts = std::fs::read_to_string(&starts).unwrap_or_default().lines().map(String::from).collect();
        (status, stdout, stderr, starts)
    }

    /// A stand-in's answer to the count query: the indices of two GPUs.
    #[cfg(target_os = "linux")]
    const TWO_GPUS: &str = "case \"$*\" in *'--query-gpu=index '*) printf '0\\n1\\n'; exit 0;; esac\n";

    /// Each sample's GPUs, as (index, utilization) pairs.
    #[cfg(target_os = "linux")]
    fn gpus_of(stdout: &str) -> Vec<Vec<(u32, f32)>> {
        stdout
            .lines()
            .map(|line| {
                let raw: RawSample = serde_json::from_str(line).unwrap_or_else(|e| panic!("{e}: {line}"));
                raw.gpus.iter().map(|g| (g.i, g.u.expect("utilization"))).collect()
            })
            .collect()
    }

    /// The real `SAMPLER_SH` starts nvidia-smi twice for its life, the count and one stream, however many samples it
    /// gives, and each sample is the stream's newest: a new nvidia-smi for each sample starts and stops the GPU each
    /// time where nothing holds it open. The stand-in streams two GPUs five samples at a time, in one write, the
    /// utilization rising by one a sample, so a sampler that takes the newest reads multiples of five, rising, some
    /// skipped where a loaded computer makes it fall behind.
    #[cfg(target_os = "linux")]
    #[test]
    fn the_sampler_reads_every_gpu_from_one_nvidia_smi() {
        let stream = "i=0\nwhile :; do\n  awk -v s=$i 'BEGIN { for (j = 1; j <= 5; j++) printf \"0, %d, 1, 100, 30, 5.0\\n1, %d, 1, 100, 31, 5.0\\n\", s + j, s + j }'\n  i=$((i + 5))\n  case \"$*\" in *' -l '*) sleep 0.4;; *) exit 0;; esac\ndone\n";
        let (status, stdout, stderr, starts) = run_sampler_with(&format!("{TWO_GPUS}{stream}"), "4");
        let samples = gpus_of(&stdout);
        assert_eq!(samples.len(), 4, "four samples: {status}, stderr: {stderr}");
        let util: Vec<f32> = samples.iter().map(|gpus| {
            assert_eq!(gpus.iter().map(|g| g.0).collect::<Vec<_>>(), [0, 1], "both GPUs in every sample");
            gpus[0].1
        }).collect();
        assert!(util.iter().all(|u| u % 5.0 == 0.0) && util.windows(2).all(|w| w[0] < w[1]), "each sample the stream's newest: {util:?}");
        assert_eq!(starts.len(), 2, "the count and one stream, not one a sample: {starts:?}");
        assert_eq!(starts.iter().filter(|l| l.contains(" -l ")).count(), 1, "one stream: {starts:?}");
    }

    /// A stream that ends, or that writes another GPU's line where the counted one belongs (a GPU lost), ends the
    /// sampler after the samples it gave, saying why on stderr, so the daemon starts it again and it counts again.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_gpu_stream_that_ends_or_loses_a_gpu_ends_the_sampler() {
        let ends = "printf '0, 7, 1, 100, 30, 5.0\\n1, 7, 1, 100, 31, 5.0\\n'\n";
        let loses = "printf '0, 7, 1, 100, 30, 5.0\\n1, 7, 1, 100, 31, 5.0\\n'\nwhile :; do printf '0, 8, 1, 100, 30, 5.0\\n'; sleep 0.2; done\n";
        for (case, stream) in [("ends", ends), ("loses a GPU", loses)] {
            let (status, stdout, stderr, _) = run_sampler_with(&format!("{TWO_GPUS}{stream}"), "0");
            assert_eq!(gpus_of(&stdout), [[(0, 7.0), (1, 7.0)]], "{case}: the one whole sample, then the end; {stderr}");
            assert!(!status.success(), "{case}: the sampler ends with a failure: {status}");
            assert!(stderr.contains("nvidia-smi gave no sample of its GPUs"), "{case}: it says why: {stderr}");
        }
    }

    /// A count query that prints a driver's error, as nvidia-smi does on stdout when it cannot reach the driver,
    /// counts no GPU: the samples carry none, and no stream is started.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_driver_error_counts_no_gpu() {
        let error = "echo \"NVIDIA-SMI has failed because it couldn't communicate with the NVIDIA driver.\"\nexit 9\n";
        let (status, stdout, stderr, starts) = run_sampler_with(error, "2");
        assert_eq!(gpus_of(&stdout), [Vec::<(u32, f32)>::new(), Vec::new()], "two samples, no GPU: {status}, {stderr}");
        assert_eq!(starts.len(), 1, "the count alone: {starts:?}");
    }

    /// Root cause of target B's degraded top-processes list: a pid
    /// glob-expanded by the shell can have exited by the time `awk` opens
    /// it, and awk -- confirmed on both gawk and mawk -- treats a missing
    /// ARGV file as fatal, aborting *before* its END block ever runs, so the
    /// whole scan silently returns nothing even though every other matched
    /// pid was still readable. SAMPLER_SH's proc-scan now pipes through
    /// `cat` instead, which warns per missing file and keeps reading the
    /// rest -- this is the mechanism that fix relies on.
    #[cfg(unix)]
    #[test]
    fn awk_aborts_on_a_vanished_argv_file_but_cat_piping_survives_it() {
        let dir = std::env::temp_dir().join(format!("sot-monitor-race-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let survivor = dir.join("7.stat");
        std::fs::write(&survivor, "7 (alive) S 1 1\n").expect("write survivor");
        let vanished = dir.join("8.stat"); // never created: a pid that exited between glob and open
        let prog = "{ n++ } END { print n+0 }";

        let old = sot_platform::test_wait::run_within(
            std::process::Command::new("awk").arg(prog).arg(&vanished).arg(&survivor),
            BOUND,
        );
        assert!(!old.status.success(), "awk must fail fatally on a missing ARGV file: {old}");
        assert!(
            old.stdout.is_empty(),
            "END never runs on the fatal path, so the survivor's record is lost too: {old}"
        );

        let piped = sot_platform::test_wait::run_within(
            std::process::Command::new("sh")
                .arg("-c")
                .arg(format!("cat {} {} 2>/dev/null | awk '{}'", vanished.display(), survivor.display(), prog)),
            BOUND,
        )
        .ok();
        assert_eq!(
            piped.stdout.trim(),
            "1",
            "the fix: cat skips the vanished file and awk still counts the survivor: {piped}"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The process names the daemon's real read loop gets from the real `SAMPLER_SH` (under `LC_ALL=C bash -s 2 1`,
    /// as a remote host's non-interactive shell may run it: there awk passes a cut byte raw, where gawk 5.1 in a UTF-8
    /// locale makes it U+FFFD itself) when `/proc` holds one process per name. Each name is a shell `printf` format,
    /// so `\t`, `\n` and octal bytes arrive raw. The script's one `cat` reads `/proc/[0-9]*/stat`; this stub's gives
    /// each process 100 more ticks of CPU time a call. Err when the host goes stale before a sample names them.
    /// macOS lane disposition: Linux-only, as `sampler_script_treats_every_na_spelling_as_not_reported`: the script
    /// reads `/proc`, and BSD `date` prints `%N` as `N`, so every line it writes there is invalid JSON.
    #[cfg(target_os = "linux")]
    async fn sampled_names(host: &str, names: &[&str]) -> Result<Vec<String>, String> {
        let dir = tempfile::tempdir().unwrap();
        let calls = dir.path().join("calls");
        let mut cat = format!("#!/bin/sh\nn=0\n[ -f '{c}' ] && read n < '{c}'\nn=$((n + 100))\necho $n > '{c}'\n", c = calls.display());
        for (i, name) in names.iter().enumerate() {
            cat.push_str(&format!("printf '{} ({name}) S 1 1 1 0 -1 0 0 0 0 0 %d 0\\n' $n\n", 4242 + i));
        }
        sot_platform::test_exec::write_executable(&dir.path().join("cat"), &cat);
        let sampler = dir.path().join("sampler");
        sot_platform::test_exec::write_executable(
            &sampler,
            &format!("#!/bin/sh\nexport LC_ALL=C PATH='{}':\"$PATH\"\nexec bash -s 2 1\n", dir.path().display()),
        );
        STUB_SAMPLER.lock().unwrap().push((host.to_string(), sampler.to_string_lossy().into_owned()));
        let sig: &'static sot_containment::Signal = Box::leak(Box::new(sot_containment::Signal::new()));
        let (tick_tx, mut ticks) = broadcast::channel::<HostLatest>(16);
        let monitored = MonitorHost { name: host.to_string(), ssh_alias: None, local: true };
        let rings = Arc::new(Mutex::new(HashMap::from([(host.to_string(), HostRing::new())])));
        let task = tokio::spawn(supervise(monitored, tick_tx, rings, sig));
        let mut samples = 0;
        let got = loop {
            let tick = tokio::time::timeout(Duration::from_secs(10), ticks.recv())
                .await
                .expect("no tick in 10 s")
                .expect("tick channel");
            match tick.sample {
                Some(s) if !s.top_procs.is_empty() => break Ok(s.top_procs.into_iter().map(|p| p.name).collect::<Vec<_>>()),
                Some(_) => samples += 1,
                None => break Err(format!("the host went stale after {samples} sample(s), before one named both processes")),
            }
        };
        sig.fire().expect("fire");
        let _ = tokio::time::timeout(Duration::from_secs(1), task).await;
        got.map(|mut got| {
            got.sort();
            got
        })
    }

    /// A process name is the bytes `/proc` gives: any byte but `/` and NUL, cut at 15 of them, maybe inside a
    /// character: one named with a tab and a 0x01, one cut inside its fifth character.
    #[cfg(target_os = "linux")]
    #[tokio::test]
    async fn a_process_name_with_any_bytes_keeps_its_host_sampled() {
        let names = sampled_names(
            "stub-bytes",
            &["a\\tb\\001c", "ab\\346\\227\\245\\346\\234\\254\\350\\252\\236\\343\\201\\256\\343"],
        )
        .await;
        assert_eq!(names.unwrap_or_else(|e| panic!("{e}")), ["a b c", "ab日本語の\u{fffd}"]);
    }

    /// A name holding a `\n` splits its stat line in two: the process is still read whole, with a space for the
    /// break, and a name that poses as another process's line (`x\n1 (sshd`) does not become pid 1's.
    #[cfg(target_os = "linux")]
    #[tokio::test]
    async fn a_process_name_with_a_newline_is_read_whole() {
        let names = sampled_names("stub-newline", &["a\\nb", "x\\n1 (sshd"]).await;
        assert_eq!(names.unwrap_or_else(|e| panic!("{e}")), ["a b", "x 1 (sshd"]);
    }

    /// Program override per host name, so no test touches `bash` or `ssh`.
    pub(super) static STUB_SAMPLER: std::sync::Mutex<Vec<(String, String)>> = std::sync::Mutex::new(Vec::new());

    /// A remote sampler's ssh is built from the bridges' option list, so it turns ssh sharing off as they do: no master
    /// forks away from the tree the daemon kills.
    #[test]
    fn a_remote_sampler_turns_ssh_sharing_off() {
        let host = MonitorHost { name: "h-name".to_string(), ssh_alias: Some("h-alias".to_string()), local: false };
        let cmd = sampler_command(&host, "1");
        assert_eq!(cmd.as_std().get_program(), "ssh");
        let args: Vec<String> = cmd.as_std().get_args().map(|a| a.to_string_lossy().into_owned()).collect();
        let want: Vec<String> =
            sot_topology::ssh_bridge::SSH_OPTS.iter().copied().chain(["h-alias", "bash", "-s", "0", "1"]).map(String::from).collect();
        assert_eq!(args, want);
    }

    /// The respawn backoff is a bare sleep: after the shutdown the loop must
    /// return, not wake and start another sampler.
    #[cfg(unix)]
    #[tokio::test]
    async fn monitor_backoff_returns_on_shutdown() {
        let dir = tempfile::tempdir().unwrap();
        let stub = dir.path().join("sampler");
        sot_platform::test_exec::write_executable(&stub, "#!/bin/sh\nexit 1\n");
        STUB_SAMPLER.lock().unwrap().push(("stub-backoff".to_string(), stub.to_string_lossy().into_owned()));
        let sig: &'static sot_containment::Signal = Box::leak(Box::new(sot_containment::Signal::new()));
        let (tick_tx, mut ticks) = broadcast::channel::<HostLatest>(16);
        let host = MonitorHost { name: "stub-backoff".to_string(), ssh_alias: None, local: true };
        let rings = Arc::new(Mutex::new(HashMap::from([(host.name.clone(), HostRing::new())])));
        let task = tokio::spawn(supervise(host, tick_tx, rings, sig));
        loop {
            let tick = tokio::time::timeout(Duration::from_secs(5), ticks.recv())
                .await
                .expect("the stub sampler never died")
                .expect("tick channel");
            if tick.stale {
                break;
            }
        }
        sig.fire().expect("fire");
        tokio::time::timeout(Duration::from_secs(1), task)
            .await
            .expect("the monitor backoff outlived the shutdown")
            .expect("supervise task");
    }

    /// A sampler that has gone silent for `SAMPLER_SILENT` (20 s) is ended and started again, with a stale tick between,
    /// and the silent one's process is gone: `nvidia-smi` or an ssh session can hang with the sampler alive. Each start
    /// appends a line to `starts`; the first writes its pid, which `exec` keeps for the sleep. Returns what was logged.
    #[cfg(unix)]
    async fn a_silent_sampler_is_restarted_after(name: &str, script: &str) -> String {
        let log = sot_platform::test_log::capture();
        let dir = tempfile::tempdir().unwrap();
        let stub = dir.path().join("sampler");
        let starts = dir.path().join("starts");
        let line = r#"{"ts":1,"cpu":1.0,"ram":2.0}"#;
        let body = script.replace("LINE", line);
        let first = dir.path().join("first.pid");
        sot_platform::test_exec::write_executable(
            &stub,
            format!("#!/bin/sh\necho x >> '{}'\n[ -s '{1}' ] || echo $$ > '{1}'\n{body}exec sleep 600\n", starts.display(), first.display()),
        );
        let first = sot_containment::leftover::Leftover::of_file(first);
        STUB_SAMPLER.lock().unwrap().push((name.to_string(), stub.to_string_lossy().into_owned()));
        let sig: &'static sot_containment::Signal = Box::leak(Box::new(sot_containment::Signal::new()));
        let (tick_tx, mut ticks) = broadcast::channel::<HostLatest>(16);
        let host = MonitorHost { name: name.to_string(), ssh_alias: None, local: true };
        let rings = Arc::new(Mutex::new(HashMap::from([(host.name.clone(), HostRing::new())])));
        let task = tokio::spawn(supervise(host, tick_tx, rings, sig));
        let started = || std::fs::read_to_string(&starts).unwrap_or_default().lines().count();
        let began = std::time::Instant::now();
        let mut seen = Vec::new();
        while began.elapsed() < Duration::from_secs(30) && started() < 2 {
            if let Ok(Ok(t)) = tokio::time::timeout(Duration::from_millis(500), ticks.recv()).await {
                seen.push((began.elapsed().as_secs(), t.stale, t.sample.is_some()));
            }
        }
        let n = started();
        // Before the shutdown, which would end it anyway.
        let first_gone = first.gone();
        println!("monitor-silent: ticks {seen:?}; sampler started {n} times; the first gone: {first_gone}");
        sig.fire().expect("fire");
        let _ = tokio::time::timeout(Duration::from_secs(2), task).await;
        assert!(n >= 2, "a sampler silent for 30 s was never started again: started {n} time(s), ticks {seen:?}");
        let stale = seen.iter().find(|(_, stale, _)| *stale).expect("a stale tick marks the gap");
        assert!((19..=25).contains(&stale.0), "the stale tick came after {} s, not at the 20 s bound: {seen:?}", stale.0);
        assert!(first_gone, "the silent sampler's process still runs after the sampler was started again");
        log.text()
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn a_silent_sampler_is_restarted() {
        a_silent_sampler_is_restarted_after("stub-silent", "echo 'LINE'\n").await;
    }

    /// A sampler that never prints at all (an ssh connect that never finishes) is held to the same bound from its
    /// start, and its death is logged at warn with what it last wrote to stderr.
    #[cfg(unix)]
    #[tokio::test]
    async fn a_sampler_that_prints_nothing_is_restarted() {
        let said = "echo 'ssh: still connecting (sampler-stall-red)' >&2\n";
        let logged = a_silent_sampler_is_restarted_after("stub-mute", said).await;
        let died = logged.lines().find(|line| line.contains(" WARN ") && line.contains("sampler died"));
        let named = died.is_some_and(|line| line.contains("sampler-stall-red"));
        assert!(named, "the death names what ssh last said:\n{logged}");
    }

    /// A sampler with no descriptor left still prints a line a second, and none parses: it gives no sample, so it is
    /// restarted at the same bound, and its bad line is logged once, not once a line.
    #[cfg(unix)]
    #[tokio::test]
    async fn a_sampler_whose_lines_do_not_parse_is_restarted() {
        let bad = r#"{"ts":,"cpu":0.0,"ram":,"cc":32,"rt":126,"gpus":[],"top":[]}"#;
        let script = format!("while :; do echo '{bad}'; sleep 0.2; done\n");
        let logged = a_silent_sampler_is_restarted_after("stub-bad", &script).await;
        let warned = logged.lines().filter(|line| line.contains("bad sampler line")).count();
        assert_eq!(warned, 1, "a bad line is logged once per change, not once a line:\n{logged}");
    }

    /// Runs the stand-in sampler `script` as host `name` until its death shows as a stale tick, and returns the line
    /// logged for the death and how long the sampler took to be shown stale.
    #[cfg(unix)]
    async fn the_death_logged_of(name: &str, script: &str) -> (String, Duration) {
        let (died, took, _) = the_death_logged_and_process_of(name, script, None).await;
        (died, took)
    }

    /// [`the_death_logged_of`] that also reports whether `process`, the first start's, was gone within 3 s of the stale
    /// tick: the supervisor ends the tree before it shows the host stale, and the daemon's signal, fired after, would end
    /// it too, so only a look before the signal tells the two apart.
    #[cfg(unix)]
    async fn the_death_logged_and_process_of(name: &str, script: &str, process: Option<&sot_containment::leftover::Leftover>) -> (String, Duration, bool) {
        let log = sot_platform::test_log::capture();
        let dir = tempfile::tempdir().unwrap();
        let stub = dir.path().join("sampler");
        sot_platform::test_exec::write_executable(&stub, script);
        STUB_SAMPLER.lock().unwrap().push((name.to_string(), stub.to_string_lossy().into_owned()));
        let sig: &'static sot_containment::Signal = Box::leak(Box::new(sot_containment::Signal::new()));
        let (tick_tx, mut ticks) = broadcast::channel::<HostLatest>(16);
        let host = MonitorHost { name: name.to_string(), ssh_alias: None, local: true };
        let rings = Arc::new(Mutex::new(HashMap::from([(host.name.clone(), HostRing::new())])));
        let began = std::time::Instant::now();
        let task = tokio::spawn(supervise(host, tick_tx, rings, sig));
        let stale = tokio::time::timeout(Duration::from_secs(15), async {
            while let Ok(tick) = ticks.recv().await {
                if tick.stale {
                    return true;
                }
            }
            false
        })
        .await;
        let took = began.elapsed();
        let mut ended = true;
        if let Some(process) = process {
            let until = std::time::Instant::now() + Duration::from_secs(3);
            while !process.gone() && std::time::Instant::now() < until {
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
            ended = process.gone();
        }
        sig.fire().expect("fire");
        let _ = tokio::time::timeout(Duration::from_secs(2), task).await;
        assert_eq!(stale, Ok(true), "the ended sampler's host shows stale");
        let logged = log.text();
        let died = logged.lines().find(|line| line.contains(" WARN ") && line.contains("sampler died"));
        (died.unwrap_or_else(|| panic!("the death is logged:\n{logged}")).to_string(), took, ended)
    }

    /// A sampler that ends says why on stderr, and the death's log line names it even when its stdout closed first:
    /// the stand-in closes its stdout, then says why a tenth of a second later, then exits.
    #[cfg(unix)]
    #[tokio::test]
    async fn a_sampler_that_ends_is_logged_with_its_last_words() {
        let script = "#!/bin/sh\nexec 1>&-\nsleep 0.1\necho 'sampler-last-words-red' >&2\nexit 1\n";
        let (died, _) = the_death_logged_of("stub-last-words", script).await;
        assert!(died.contains("sampler-last-words-red"), "the death names its last words: {died}");
    }

    /// A sampler that ends before its script is written, as an ssh that is refused at once does, is logged with its own words
    /// and not with the write that failed: the script is held until the stand-in has closed its stdin.
    #[cfg(unix)]
    #[tokio::test]
    async fn a_sampler_that_ends_before_its_script_is_logged_with_its_last_words() {
        let (name, dir) = ("stub-no-script", tempfile::tempdir().unwrap());
        let closed = dir.path().join("closed");
        let script = format!("#!/bin/sh\nexec 0<&-\necho 'sampler-no-script-red' >&2\n: > '{}'\nexit 1\n", closed.display());
        let arm = sot_platform::test_hold::Holds::here().arm("monitor.script").key(name).hold(1);
        let ends_first = async {
            arm.reached_async(0).await;
            while !closed.exists() {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
            arm.release(0);
        };
        let ((died, _), ()) = tokio::join!(the_death_logged_of(name, &script), ends_first);
        assert!(died.contains("sampler-no-script-red"), "the death names its last words: {died}");
    }

    /// The words are read to the end of stderr however long they take: a stand-in that says why 2 s after closing its
    /// stdout (past any fixed wait the read once had) has them logged, and its death is shown at the end of
    /// stderr, not at a bound.
    #[cfg(unix)]
    #[tokio::test]
    async fn last_words_that_come_late_are_logged() {
        let script = "#!/bin/sh\nexec 1>&-\nsleep 2\necho 'sampler-late-words-red' >&2\nexit 1\n";
        let (died, took) = the_death_logged_of("stub-late-words", script).await;
        assert!(died.contains("sampler-late-words-red"), "the death names its late words: {died}");
        assert!(!died.contains("did not end"), "stderr ended, so the death does not say it did not: {died}");
        assert!(took < Duration::from_secs(4), "a sampler that ends adds no wait to its own exit: {took:?}");
    }

    /// A sampler that closes its stdout and keeps its stderr open (a hung one, or a descendant holding the pipe) is
    /// read only to `STDERR_END_GUARD`: its death is logged with what it said and that its stderr did not end, and its
    /// process is gone, ended with its tree.
    #[cfg(unix)]
    #[tokio::test]
    async fn a_stderr_that_never_ends_is_guarded_and_the_sampler_ended() {
        let dir = tempfile::tempdir().unwrap();
        let pid = dir.path().join("pid");
        // The supervisor starts the stand-in again when the guard passes, so only the first start writes the file, whole
        // (written aside and renamed): a second start would empty it, and a kill before it wrote would leave no pid.
        let script = format!(
            "#!/bin/sh\nexec 1>&-\nif [ ! -e '{0}' ]; then echo $$ > '{0}.tmp'; mv '{0}.tmp' '{0}'; fi\necho 'sampler-held-words-red' >&2\nexec sleep 600\n",
            pid.display()
        );
        let pidfile = sot_containment::leftover::Leftover::of_file(pid);
        let (died, took, ended) = the_death_logged_and_process_of("stub-held-stderr", &script, Some(&pidfile)).await;
        assert!(died.contains("sampler-held-words-red"), "the death names what it said: {died}");
        assert!(died.contains("its stderr did not end in 5s"), "the death says its stderr did not end: {died}");
        assert!(took >= STDERR_END_GUARD && took < STDERR_END_GUARD + Duration::from_secs(3), "the read ended at the guard: {took:?}");
        assert!(ended, "the sampler holding stderr was ended when its death was shown, not later by the daemon's signal");
    }

#[cfg(test)]
mod config_tests {
    use super::*;

    /// The roster the retired private parser produced for this file, now
    /// reached through the shared parser: same names, same local/remote
    /// split, same alias fallback.
    #[test]
    fn monitor_targets_match_the_old_parser() {
        let text = "hub = \"alpha\"\n[host.alpha]\ndaemon = true\n[monitor]\nalpha = \"alpha\"\nbeta = \"\"\ngpu = \"someone@gpu\"\n";
        let topo = sot_topology::parse(text).unwrap();
        let hosts = monitor_hosts(topo.monitor_targets(), "alpha");
        assert_eq!(hosts.len(), 3);
        assert!(hosts[0].local && hosts[0].ssh_alias.is_none() && hosts[0].name == "alpha");
        assert!(!hosts[1].local && hosts[1].ssh_alias.as_deref() == Some("beta"));
        assert!(!hosts[2].local && hosts[2].ssh_alias.as_deref() == Some("someone@gpu") && hosts[2].name == "gpu");
        // The alias, not only the label, marks the local box.
        let hosts = monitor_hosts(vec![("lab".into(), "alpha".into())], "alpha");
        assert!(hosts[0].local && hosts[0].name == "lab");
    }

    /// The roster is hub-scoped declaration: only the declared hub executes
    /// it. Every other box samples itself and nothing else, regardless of
    /// what the file declares.
    #[test]
    fn only_a_linux_daemon_samples_itself() {
        let hosts = vec![
            MonitorHost { name: "here".into(), ssh_alias: None, local: true },
            MonitorHost { name: "there".into(), ssh_alias: Some("there".into()), local: false },
        ];
        let linux = without_local_sampler(hosts.clone(), true);
        assert_eq!(linux.len(), 2);
        let other = without_local_sampler(hosts, false);
        assert_eq!(other.len(), 1);
        assert_eq!(other[0].name, "there");
        assert!(without_local_sampler(
            vec![MonitorHost { name: "here".into(), ssh_alias: None, local: true }],
            false
        )
        .is_empty());
    }

    #[test]
    fn only_the_hub_executes_the_monitor_roster() {
        let text = "hub = \"alpha\"\n[host.alpha]\ndaemon = true\n[monitor]\nalpha = \"alpha\"\nbeta = \"\"\ngpu = \"someone@gpu\"\n";
        let topo = sot_topology::parse(text).unwrap();

        let hosts = sampling_roster(&topo, "alpha");
        assert_eq!(hosts.len(), 3);
        assert!(hosts[0].local && hosts[0].ssh_alias.is_none() && hosts[0].name == "alpha");
        assert!(!hosts[1].local && hosts[1].ssh_alias.as_deref() == Some("beta"));
        assert!(!hosts[2].local && hosts[2].ssh_alias.as_deref() == Some("someone@gpu") && hosts[2].name == "gpu");

        let hosts = sampling_roster(&topo, "gamma");
        assert_eq!(hosts.len(), 1);
        assert!(hosts[0].local && hosts[0].ssh_alias.is_none() && hosts[0].name == "gamma");
    }

    /// Pins the pre-existing "no file, no topology at all" fallback: a box
    /// with nothing declared still samples itself, exactly as before this
    /// change — the hub-scoping rule only narrows what a *declared* roster
    /// means, it does not touch the no-declaration case.
    #[test]
    fn a_box_with_no_hub_declaration_samples_itself() {
        let _guard = crate::paths::ENV_TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _restore = crate::paths::EnvGuard::capture("SOT_HOSTS");
        std::env::set_var("SOT_HOSTS", "/nowhere/hosts.toml");
        let hosts = load_hosts();
        if !cfg!(target_os = "linux") {
            // The fallback single-host roster is still local-only, and
            // load_hosts() strips the local sampler off Linux same as any
            // other roster: no declaration means an empty roster there.
            assert!(hosts.is_empty());
        } else {
            assert_eq!(hosts.len(), 1);
            assert!(hosts[0].local && hosts[0].ssh_alias.is_none());
        }
    }

    /// The dedup that keeps a permanently-unreachable target from logging
    /// its reason on every ~5s respawn forever: same reason logs once, a
    /// changed reason logs again, an empty reason never logs.
    #[test]
    fn a_repeated_failure_reason_is_logged_once() {
        assert!(should_log(None, "connection timed out"));
        assert!(!should_log(Some("connection timed out"), "connection timed out"));
        assert!(should_log(Some("connection timed out"), "permission denied"));
        assert!(!should_log(Some("connection timed out"), ""));
        assert!(!should_log(None, ""));
    }
}
