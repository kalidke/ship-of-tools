//! The page server the helper's tests and the Windows view's desktop tests share: one loopback-and-LAN listener that serves
//! the test pages, keeps every request, and collects what the pages report back.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tokio::io::{AsyncReadExt, AsyncWriteExt};

/// The page every view test loads: green, with a red 8 px square at its top left and a blue one at its bottom right, so
/// the rectangle it fills can be read off the screen to the pixel. It reports to the server what the view lets it see:
/// each key down, its layout size, its fragment and which host channels exist.
pub const PAGE_HTML: &str = "<!doctype html><meta charset=utf-8><style>\
html,body{margin:0;height:100%;background:#00aa00;overflow:hidden}\
#a{position:fixed;left:0;top:0;width:8px;height:8px;background:#f00}\
#b{position:fixed;right:0;bottom:0;width:8px;height:8px;background:#00f}</style>\
<div id=a></div><div id=b></div>\
<script>function rep(k,v){fetch('/rep/'+k+'?v='+encodeURIComponent(v),{cache:'no-store'})}\
addEventListener('keydown',function(e){rep('key',(e.ctrlKey?'C':'')+(e.shiftKey?'S':'')+e.key)});\
var last='';setInterval(function(){var s=innerWidth+'x'+innerHeight+' '+location.hash;if(s!=last){last=s;rep('size',innerWidth+'x'+innerHeight);rep('hash',location.hash)}},50);\
rep('chan',[typeof window.ipc,typeof window.webkit,typeof window.chrome].join('|'));\
rep('store',localStorage.getItem('k')+'|'+document.cookie);\
localStorage.setItem('k','v');document.cookie='c=1; max-age=3600';</script>";

// ---------------------------------------------------------------------------------------------------------------
// The page server

#[derive(Clone, Debug)]
pub struct Req {
    pub host: String,
    pub path: String,
}

pub struct Server {
    pub port: u16,
    log: Arc<Mutex<Vec<Req>>>,
    /// `/held` and `/page?held` are answered while this is set.
    answers_held: Arc<AtomicBool>,
}

impl Server {
    /// On every IPv4 address of this computer, so a request that left the loopback would arrive.
    /// Serves `/page` (PAGE_HTML), the pages the guards tests load, `/download`, `/redirect?to=`, `/link?to=` and
    /// `/frames?to=`, `/close`, `/hang` (never answered while a test runs), `/held` and `/page?held` (answered once `answer_held` is called), and `/rep/<name>?v=<value>` and `/probe?via=<name>` for what pages report.
    pub fn start() -> Server {
        let listener = std::net::TcpListener::bind("0.0.0.0:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let port = listener.local_addr().unwrap().port();
        let log = Arc::new(Mutex::new(Vec::new()));
        let kept = log.clone();
        let answers_held = Arc::new(AtomicBool::new(false));
        let answers = answers_held.clone();
        std::thread::spawn(move || {
            let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
            runtime.block_on(async move {
                let listener = tokio::net::TcpListener::from_std(listener).unwrap();
                sot_platform::identity::peer_owner::serve_own(listener, "webview-helper-test", move |mut stream| {
                    let kept = kept.clone();
                    let answers = answers.clone();
                    async move {
                        let mut head = [0u8; 4096];
                        let n = stream.read(&mut head).await.unwrap_or(0);
                        let head = String::from_utf8_lossy(&head[..n]).to_string();
                        let path = head.split(' ').nth(1).unwrap_or("/").to_string();
                        let host = head.lines().find_map(|l| l.strip_prefix("Host: ")).unwrap_or("").trim().to_string();
                        kept.lock().unwrap().push(Req { host, path: path.clone() });
                        if path.starts_with("/hang") {
                            tokio::time::sleep(Duration::from_secs(120)).await;
                        }
                        while (path.starts_with("/held") || path == "/page?held") && !answers.load(Ordering::SeqCst) {
                            tokio::time::sleep(Duration::from_millis(5)).await;
                        }
                        let reply = page_for(&path, lan_address().as_deref());
                        let _ = stream.write_all(reply.as_bytes()).await;
                        let _ = stream.shutdown().await;
                    }
                })
                .await;
            });
        });
        Server { port, log, answers_held }
    }

    /// Answers each `/held` and `/page?held` asked so far, and those asked while `on`.
    pub fn answer_held(&self, on: bool) {
        self.answers_held.store(on, Ordering::SeqCst);
    }

    pub fn requests(&self) -> Vec<Req> {
        self.log.lock().unwrap().clone()
    }

    /// What pages reported under `name`, oldest first.
    pub fn reports(&self, name: &str) -> Vec<String> {
        let prefix = format!("/rep/{name}?");
        self.requests()
            .iter()
            .filter(|r| r.path.starts_with(&prefix))
            .filter_map(|r| url::Url::parse(&format!("http://x{}", r.path)).ok())
            .map(|u| u.query_pairs().find(|(k, _)| k == "v").map(|(_, v)| v.to_string()).unwrap_or_default())
            .collect()
    }

    /// The latest report under `name`, waiting up to `secs` for one that satisfies `want`.
    pub fn wait_report(&self, name: &str, want: impl Fn(&str) -> bool, secs: f64) -> String {
        let end = Instant::now() + Duration::from_secs_f64(secs);
        loop {
            if let Some(v) = self.reports(name).iter().rev().find(|v| want(v)) {
                return v.clone();
            }
            assert!(Instant::now() < end, "no report {name:?} that fits; the reports are {:?}", self.reports(name));
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    pub fn saw(&self, path_start: &str) -> bool {
        self.requests().iter().any(|r| r.path.starts_with(path_start))
    }
}

/// The value of `name` in the query of `path`.
fn query(path: &str, name: &str) -> String {
    let parsed = url::Url::parse(&format!("http://x{path}"));
    parsed.ok().and_then(|u| u.query_pairs().find(|(k, _)| k == name).map(|(_, v)| v.to_string())).unwrap_or_default()
}

fn page_for(path: &str, lan: Option<&str>) -> String {
    if path.starts_with("/redirect") {
        return format!("HTTP/1.1 302 Found\r\nLocation: {}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n", query(path, "to"));
    }
    let (kind, extra, body) = if path.starts_with("/page5") {
        // the same server by three names: loopback, localhost (not exempt from the proxy) and this computer's own address
        let lan = lan.unwrap_or("127.0.0.1");
        let body = format!(
            "<!doctype html><script>var port=location.port;\
             ['127.0.0.1','localhost','{lan}'].forEach(function(h,i){{\
             fetch('http://'+h+':'+port+'/probe?via='+['loopback','localhost','lan'][i],{{mode:'no-cors',cache:'no-store'}}).catch(function(){{}})}})</script>"
        );
        ("text/html", "", body)
    } else if path.starts_with("/linklocal") {
        // a link-local address nothing answers at: a view that keeps its page on this computer fails at once, since the
        // dead proxy refuses; one that sends it direct waits for a reply that does not come
        let body = "<!doctype html><script>fetch('/rep/llstart?v=1');var t=Date.now();fetch('http://169.254.1.1:80/',{mode:'no-cors',cache:'no-store'}).then(\
             function(){fetch('/rep/ll?v=ok')},function(){fetch('/rep/ll?v=failed+'+(Date.now()-t))})</script>";
        ("text/html", "", body.to_string())
    } else if path.starts_with("/leave") {
        ("text/html", "", "<!doctype html><script>location.href=new URLSearchParams(location.search).get('to')</script>".to_string())
    } else if path.starts_with("/link") {
        // a link over the whole page, to be clicked
        let body = format!("<!doctype html><a href='{}' style='position:fixed;left:0;top:0;right:0;bottom:0'>x</a>", query(path, "to"));
        ("text/html", "", body)
    } else if path.starts_with("/frames") {
        // a page's own frames: two with no address of their own (the second runs a script that reports), a data address, a
        // frame of another origin (`?to=`) and one of its own; it reports when it has loaded
        let body = format!(
            "<!doctype html><iframe src='about:blank'></iframe>\
             <iframe srcdoc=\"&lt;script&gt;fetch('/rep/srcdoc?v=1')&lt;/script&gt;\"></iframe>\
             <iframe src='data:text/html,x'></iframe><iframe src='{}'></iframe><iframe src='/framed'></iframe>\
             <script>addEventListener('load',function(){{fetch('/rep/frames?v=loaded')}})</script>",
            query(path, "to")
        );
        ("text/html", "", body)
    } else if path.starts_with("/close") {
        ("text/html", "", "<!doctype html><script>window.close()</script>".to_string())
    } else if path.starts_with("/popup") {
        ("text/html", "", "<!doctype html><a href='/elsewhere' target=_blank style='position:fixed;left:0;top:0;right:0;bottom:0'>x</a>".to_string())
    } else if let Some(name) = path.strip_prefix("/example/") {
        // a file of the repository's example pages (`examples/preview`), text only; the page itself carries one more
        // script, which reports how many elements of KaTeX's output the finished document holds
        let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/preview").join(name.split('?').next().unwrap_or(""));
        match std::fs::read_to_string(&file) {
            Ok(text) if name.starts_with("sample.html") => {
                let probe = "<script>addEventListener('load',function(){fetch('/rep/katex?v='+document.querySelectorAll('.katex').length)})</script></body>";
                ("text/html", "", text.replace("</body>", probe))
            }
            Ok(text) => (if name.ends_with(".css") { "text/css" } else { "text/javascript" }, "", text),
            Err(_) => ("text/plain", "", String::new()),
        }
    } else if path.starts_with("/get") {
        ("text/html", "", "<!doctype html><script>location.href='/download'</script>".to_string())
    } else if path.starts_with("/download") {
        ("application/octet-stream", "Content-Disposition: attachment; filename=x.bin\r\n", "x".to_string())
    } else if path.starts_with("/ticker") {
        // a page that goes on by itself, as a page with a timer, a poll or a sound does
        ("text/html", "", "<!doctype html><script>setInterval(function(){fetch('/rep/tick?v=1',{cache:'no-store'})},100)</script>".to_string())
    } else if path.starts_with("/focus") {
        // a page that reports each `focus` and `blur` its document hears, with what `document.hasFocus()` says then; as
        // `/focus?slow` it holds an image that is never answered, so its load does not finish
        let body = "<!doctype html><meta charset=utf-8><style>html,body{margin:0;height:100%;background:#00aa00}</style><script>\
             function rep(k){fetch('/rep/'+k+'?v='+document.hasFocus(),{cache:'no-store'})}rep('focusload');\
             addEventListener('focus',function(){rep('focus')});addEventListener('blur',function(){rep('blur')})</script>";
        let image = if path.ends_with("?slow") { "<img src='/hang' width=1 height=1>" } else { "" };
        ("text/html", "", format!("{body}{image}"))
    } else if path.starts_with("/measure") {
        // a page that sizes itself once, as a figure sizes its canvas: it reads the view's size from a script in its head, the
        // earliest a script runs, and again when it has loaded
        let body = "<!doctype html><meta charset=utf-8><script>function m(){return innerWidth+'x'+innerHeight}\
             fetch('/rep/head?v='+m(),{cache:'no-store'});addEventListener('load',function(){fetch('/rep/load?v='+m(),{cache:'no-store'})})</script>";
        ("text/html", "", body.to_string())
    } else if path.starts_with("/frag") {
        // a page that follows its address's fragment as an overview does: it reports each load and each move of the fragment
        // (with whether a variable set at load is still set and whether the document is the same one)
        let body = "<!doctype html><meta charset=utf-8><style>html,body{margin:0;height:100%;background:#00aa00}</style><script>\
             function rep(k,v){fetch('/rep/'+k+'?v='+encodeURIComponent(v),{cache:'no-store'})}\
             var kept='set',origin=performance.timeOrigin;rep('fragload',location.hash);\
             addEventListener('hashchange',function(){rep('moved',location.hash+' '+kept+' '+(performance.timeOrigin===origin))})</script>";
        ("text/html", "", body.to_string())
    } else if path.starts_with("/slowkeys") {
        // PAGE_HTML, busy with each press of Control from its ask of `/held` until that is answered: the engine has the page's
        // answer for that key only then, and `answered` is reported after it. Each key reports as `typed` all the page got so far, in
        // its order, which the arrival of two reports does not tell
        let busy = "<script>var typed=[];addEventListener('keydown',function(e){typed.push(e.key);rep('typed',typed.join(' '));if(e.key!='Control')return;\
             var x=new XMLHttpRequest();x.open('GET','/held',false);x.send();setTimeout(function(){rep('answered',1)},0)})</script>";
        // `?paged` has a title that leaves Escape to the page, which has no use for it; `?reply` has it too, with the caret in a text box, as the
        // Queue's page has beside a decision page: the first Escape shuts that and takes the names out of the title, and a later one leaves
        // the box. After each key it says whether the caret is in the box and what the box holds
        let title = |names| format!("document.title='Projects (keys: {names})';");
        let more = match path.split_once('?') {
            Some((_, "paged")) => format!("<script>{}</script>", title("queue queue.page")),
            Some((_, "reply")) => format!("<input id=i><script>{}var i=document.getElementById('i'),open=true;i.focus();addEventListener('keydown',function(e){{\
                 if(e.key=='Escape'){{if(open){{open=false;e.preventDefault();{}}}else i.blur()}}\
                 setTimeout(function(){{rep('reply',(document.activeElement==i?'in ':'out ')+i.value)}},0)}})</script>", title("queue queue.page"), title("queue")),
            _ => String::new(),
        };
        ("text/html", "", format!("{PAGE_HTML}{busy}{more}"))
    } else if path.starts_with("/lists") {
        // PAGE_HTML with a select box and a date's box, each of which reports what is picked in it, a form whose box is to be filled in,
        // and room for a right click
        let select = "<select id=s style='position:fixed;left:20px;top:20px;width:300px;height:60px'>\
             <option>one<option>two<option>three<option>four</select>\
             <script>var s=document.getElementById('s');s.addEventListener('change',function(){rep('picked',s.value);s.blur()})</script>\
             <input id=d type=date value='2026-01-10' style='position:fixed;left:360px;top:20px;width:300px;height:60px'>\
             <script>var d=document.getElementById('d');d.addEventListener('input',function(){rep('picked',d.value)})</script>\
             <form onsubmit='return false' style='position:fixed;left:20px;top:400px'><input required style='width:200px;height:30px'><button style='width:80px;height:34px'>Go</button></form>";
        // `/lists?busy` is busy with each press of the mouse from its ask of `/held` until that is answered, and reports `answered` after it:
        // what the press opens, it opens then
        let busy = if path.ends_with("?busy") {
            "<script>addEventListener('mousedown',function(){var x=new XMLHttpRequest();x.open('GET','/held',false);x.send();\
             setTimeout(function(){rep('answered',1)},0)},true)</script>"
        } else {
            ""
        };
        ("text/html", "", format!("{PAGE_HTML}{select}{busy}"))
    } else if path.starts_with("/around") {
        // A page all of which is a frame of `/page`, titled as its query says (`t`); after a press in the frame it says `inside`. One whose
        // fragment is `loop` begins a script that does not end
        let around = "<!doctype html><style>html,body,iframe{margin:0;border:0;width:100%;height:100%;display:block}</style><iframe src='/page?inside'></iframe>\
             <script>document.title=new URLSearchParams(location.search).get('t');\
             addEventListener('blur',function(){fetch('/rep/inside?v=1')});addEventListener('hashchange',function(){if(location.hash=='#loop')for(;;);})</script>";
        ("text/html", "", around.to_string())
    } else if path.starts_with("/titled") {
        // PAGE_HTML under the title its query gives (`t`), and then under the one its fragment names, reported as `titled`; with
        // `drop` in its query the page takes the arrows out of its title at the Left it is given, and does not take the key
        let titled = "<script>var q=new URLSearchParams(location.search);function T(t){document.title=t;rep('titled',t)}T(q.get('t'));\
             addEventListener('hashchange',function(){T(decodeURIComponent(location.hash.slice(1)))});\
             addEventListener('keydown',function(e){if(q.has('drop')&&e.key=='ArrowLeft')T('Projects')})</script>";
        ("text/html", "", format!("{PAGE_HTML}{titled}"))
    } else if path.starts_with("/page") {
        ("text/html", "", PAGE_HTML.to_string())
    } else if path.starts_with("/other") {
        ("text/html", "", "<!doctype html><body style='background:#00aa00'>".to_string())
    } else {
        ("text/plain", "Access-Control-Allow-Origin: *\r\n", "ok".to_string())
    };
    format!(
        "HTTP/1.1 200 OK\r\nContent-Type: {kind}\r\n{extra}Content-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
}

/// This computer's address on its network, found by asking the kernel which one a route to an outside address would use
/// (a UDP socket connected to it sends nothing).
pub fn lan_address() -> Option<String> {
    let s = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect("192.0.2.1:9").ok()?;
    let a = s.local_addr().ok()?.ip().to_string();
    (!a.starts_with("127.")).then_some(a)
}

