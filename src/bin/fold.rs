//! fold's two processes (brief item 27), each on 127.0.0.1 for tailscale serve to put at its mount, and neither as root:
//!
//! - `fold serve --root <dir> --mount </fold> --port <n> [--no-store <path prefix>]...`: one directory, read-only (src/serve.rs).
//!   It replaces fold-serve's darkhttpd agents (brief item 24). With `--act-as <login> --act-host <host> --act-key <file> --chitin
//!   <bin> [--act-seat <seat>] [--act-log <file>]`, an act's form may ack, defer or decline a chitin message for that one login
//!   (S2: allie-s2-fold-act-write), or say its one typed line as seat `fold-act` (act.rs `SAY_SEAT`, whatever `--act-seat` says):
//!   the key is made if missing (0600), an ack's seat is `fold-act` unless named, and each act's line goes
//!   to `--act-log`, by default `acts.jsonl` beside the key. With `--needs-as <title>` too, `GET needs.json` lists what waits for
//!   that chitin title's signature, read live (`chitin pending --as <title> --json`): Needs you's Approvals (src/needs.rs). Its
//!   verdicts, approve and decline, are each a passkey the viewer runs against chitin-approve, never this server. With
//!   `--notify-as <seat>` too (BRIEF addendum 2), each new waiting intent becomes one `chitin notify --as <seat>` Needs-you record,
//!   which chitin's notify-sink sends as a Web Push, and `push/key`, `push/subscribe`, `push/unsubscribe` hand a device's
//!   subscription to `chitin push` (src/serve.rs `push`, `watch`). With `--report-config <file>` (src/report.rs), `POST report-token`
//!   gets Clax reporter tokens for the config's one login from the instance beside it, and `GET clax/overlay.js` passes its
//!   overlay through: the queue's grant (token and key) is read at start by the config's `grant_cmd` and `grant_key_cmd` and
//!   kept in memory only, and a config inside `--root` is refused (it would be served). For Basis (queue `basis`, its grant in
//!   the Fleet vault as `basis-clax-queue`, break-glass 4ce29c19), with no secret in it:
//!
//!   ```json
//!   {"login": "<tailnet login>", "host": "phobos.tail556f5b.ts.net", "clax": "<the instance as the page reaches it>",
//!    "upstream": "http://127.0.0.1:7480", "queue": "01M69KNBQYTNYKGAH3W15EGY5J", "owner": "personal-allie-lead",
//!    "source": "fleet-map", "grant_cmd": ["op", "read", "op://Fleet/basis-clax-queue/credential"],
//!    "grant_key_cmd": ["op", "read", "op://Fleet/basis-clax-queue/private key"]}
//!   ```
//!
//!   With `--private <prefix>... --private-as <login> --private-host <host>`, every path under a prefix (`seats/`) is read only by
//!   that login through serve to that host, and anyone else gets 403 (serve.rs `Private`); the rest stays readable by the tailnet.
//! - `fold sink --port <n> --log <signals.jsonl> [--per-minute <n>]`: the pings and reports, append-only (src/sink.rs), put at
//!   `<mount>/_sink`.

use std::net::TcpListener;
use std::path::PathBuf;
use std::process::exit;

use fold_core::{act, check, report, serve, sink};

const USAGE: &str = "usage: fold check <page.html|doc.json>...\n       fold serve --root <dir> --mount </fold> --port <n> [--no-store <prefix>]...\n                  [--act-as <login> --act-host <host> --act-key <file> --chitin <bin> [--act-seat <seat>] [--act-log <file>] [--needs-as <title> [--notify-as <seat>]]]\n                  [--report-config <file>] [--private <prefix>... --private-as <login> --private-host <host>]\n       fold sink --port <n> --log <file> [--per-minute <n>]";

extern "C" {
    fn geteuid() -> u32;
}

fn die(why: &str, code: i32) -> ! {
    eprintln!("{why}");
    exit(code)
}

fn num<T: std::str::FromStr>(cmd: &str, a: &str, v: &str) -> T {
    v.parse().unwrap_or_else(|_| die(&format!("fold {cmd}: {a} {v}: not a number"), 2))
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cmd = args.first().map(String::as_str).unwrap_or("");
    if cmd == "check" {
        exit(run_check(&args[1..]));
    }
    if cmd != "serve" && cmd != "sink" {
        die(USAGE, 2);
    }
    // SAFETY: geteuid takes nothing and cannot fail (POSIX).
    if unsafe { geteuid() } == 0 {
        die(&format!("fold {cmd}: not as root"), 1);
    }
    let (mut root, mut mount, mut port, mut log, mut no_store, mut per_minute) = (None, String::new(), 0u16, None, vec![], 60u32);
    let (mut act_as, mut act_host, mut act_key, mut chitin, mut act_seat, mut act_log) =
        (None, None, None, None, "fold-act".to_string(), None);
    let mut report_config: Option<PathBuf> = None;
    let mut needs_as: Option<String> = None;
    let mut notify_as: Option<String> = None;
    let (mut private, mut private_as, mut private_host): (Vec<String>, Option<String>, Option<String>) = (vec![], None, None);
    let mut it = args[1..].iter();
    while let Some(a) = it.next() {
        let v = it.next().unwrap_or_else(|| die(&format!("fold {cmd}: {a} needs a value"), 2));
        match (cmd, a.as_str()) {
            ("serve", "--root") => root = Some(PathBuf::from(v)),
            ("serve", "--mount") => mount = v.trim_end_matches('/').to_string(),
            ("serve", "--no-store") => no_store.push(v.clone()),
            ("serve", "--act-as") => act_as = Some(v.clone()),
            ("serve", "--act-host") => act_host = Some(v.clone()),
            ("serve", "--act-key") => act_key = Some(PathBuf::from(v)),
            ("serve", "--chitin") => chitin = Some(v.clone()),
            ("serve", "--act-seat") => act_seat = v.clone(),
            ("serve", "--act-log") => act_log = Some(PathBuf::from(v)),
            ("serve", "--needs-as") => needs_as = Some(v.clone()),
            ("serve", "--notify-as") => notify_as = Some(v.clone()),
            ("serve", "--report-config") => report_config = Some(PathBuf::from(v)),
            ("serve", "--private") => private.push(v.clone()),
            ("serve", "--private-as") => private_as = Some(v.clone()),
            ("serve", "--private-host") => private_host = Some(v.clone()),
            ("sink", "--log") => log = Some(PathBuf::from(v)),
            ("sink", "--per-minute") => per_minute = num(cmd, a, v),
            (_, "--port") => port = num(cmd, a, v),
            _ => die(&format!("fold {cmd}: no option {a}\n{USAGE}"), 2),
        }
    }
    let listener = TcpListener::bind(("127.0.0.1", port)).unwrap_or_else(|e| die(&format!("fold {cmd}: 127.0.0.1:{port}: {e}"), 1));
    let at = listener.local_addr().map(|a| a.to_string()).unwrap_or_default();
    let done = if cmd == "serve" {
        let root = root.unwrap_or_else(|| die("fold serve: --root is needed", 2));
        let (acting, log) = match (act_as, act_host, act_key, chitin) {
            _ if notify_as.is_some() && needs_as.is_none() => {
                die("fold serve: --notify-as notifies of what --needs-as reads: give both", 2)
            }
            (None, None, None, None) if needs_as.is_some() => {
                die("fold serve: --needs-as reads for the acting login: give it with --act-as, --act-host, --act-key and --chitin", 2)
            }
            (None, None, None, None) => (None, None),
            (Some(login), Some(host), Some(kf), Some(bin)) => {
                let key = act::key(&kf).unwrap_or_else(|e| die(&format!("fold serve: --act-key: {e}"), 1));
                let log = act_log.unwrap_or_else(|| kf.with_file_name("acts.jsonl"));
                eprintln!(
                    "fold serve: acting for {login} at https://{host}{mount}/act/ as chitin seat {act_seat} (a say as {}), logged to {}",
                    act::SAY_SEAT,
                    log.display()
                );
                if let Some(t) = &needs_as {
                    eprintln!("fold serve: Needs you read live for chitin title {t} at https://{host}{mount}{}", serve::NEEDS);
                }
                if let Some(s) = &notify_as {
                    eprintln!("fold serve: a new waiting intent is a Needs-you record from chitin seat {s}, pushed by chitin's notify-sink; devices subscribe at https://{host}{mount}{}subscribe", serve::PUSH);
                }
                let actor = Box::new(act::Chitin { bin, seat: act_seat });
                (
                    Some(serve::Acting {
                        login,
                        host,
                        key,
                        actor,
                        spent: Default::default(),
                        needs_as,
                        notify_as,
                        pending: Default::default(),
                    }),
                    Some(log),
                )
            }
            _ => die("fold serve: --act-as, --act-host, --act-key and --chitin go together", 2),
        };
        let reporting = report_config.map(|f| {
            if let (Ok(c), Ok(r)) = (f.canonicalize(), root.canonicalize()) {
                if c.starts_with(&r) {
                    die(&format!("fold serve: --report-config {}: inside --root, so it would be served", f.display()), 2);
                }
            }
            let text = std::fs::read_to_string(&f).unwrap_or_else(|e| die(&format!("fold serve: --report-config {}: {e}", f.display()), 1));
            let r = report::Config::parse(&text)
                .and_then(|c| c.with_grant(&report::run_grant))
                .unwrap_or_else(|e| die(&format!("fold serve: {e}"), 1));
            eprintln!(
                "fold serve: reporter tokens for {} at https://{}{mount}{}, to Clax queue {} for {} at {}",
                r.login,
                r.host,
                serve::REPORT_TOKEN,
                r.queue,
                r.owner,
                r.clax
            );
            r
        });
        let private = match (private.is_empty(), private_as, private_host) {
            (true, None, None) => None,
            (false, Some(login), Some(host)) => {
                eprintln!("fold serve: {} readable only by {login} through https://{host}{mount}/", private.join(", "));
                Some(serve::Private { prefixes: private, login, host })
            }
            _ => die("fold serve: --private, --private-as and --private-host go together", 2),
        };
        let how = if acting.is_some() { "acting for one login" } else { "read-only" };
        eprintln!("fold serve: {} at {mount}/ on {at}, {how}", root.display());
        serve::run(listener, serve::Site { root, mount, no_store, acting, reporting, private }, log)
    } else {
        let log = log.unwrap_or_else(|| die("fold sink: --log is needed", 2));
        eprintln!("fold sink: appending to {} on {at}, {per_minute} a minute a viewer", log.display());
        sink::run(listener, per_minute, log)
    };
    if let Err(e) = done {
        die(&format!("fold {cmd}: {e}"), 1);
    }
}

/// `fold check <file>…`: every file against the fold contract (src/check.rs); 0 when all pass, 1 otherwise.
fn run_check(files: &[String]) -> i32 {
    if files.is_empty() {
        die(USAGE, 2);
    }
    let mut bad = 0;
    for f in files {
        let text = std::fs::read_to_string(f).unwrap_or_else(|e| die(&format!("fold check: {f}: {e}"), 2));
        let r = if f.ends_with(".json") {
            serde_json::from_str(&text).map_err(|e| vec![format!("not JSON: {e}")]).and_then(|d| check::doc(&d))
        } else {
            check::page(&text)
        };
        match r {
            Ok(()) => println!("{f}: ok"),
            Err(es) => {
                bad += 1;
                for e in es {
                    println!("{f}: {e}");
                }
            }
        }
    }
    i32::from(bad > 0)
}
