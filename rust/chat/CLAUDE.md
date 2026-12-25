# rust/chat: chat (contract)

The project chat's policy. This stage holds normalization (Slack's raw message JSON into the wire's one record,
`sot_protocol::chat::ChatRecord`), `http`, the one way out of the crate to the network, `api`, the Slack Web API calls
the first stage needs (`auth.test`, `bots.info` for the bot's app, and `identify`, the setup's `auth.test` before a workspace is configured, history and replies, `chat.postMessage`, a file's share (`files.getUploadURLExternal`, the upload, `files.completeUploadExternal`), the fetch of a picture of a channel (`files.info`, one GET of the file's URL), a delete of a post with its own files (`delete_post`: the message's read, a `files.info` and a `files.delete` for each file, then `chat.delete`), `users.info`, `users.list` for a post's mentions, `conversations.info`, the picker's `conversations.list` and `conversations.join`), and `mention`, a post's `@` names made Slack's mentions, and `socket`, the Socket Mode
listener, and `config`, the two configuration files, and `service`, the running listener of one workspace, and `watch`, the model of the watched channels, and `mail`, one record as the body of one mail message and a session's read of its channel as one line a message, and `state`, a delivering channel's boundary file and filed set, and `traverse`, the recovery walk of one channel and its threads, and `delivery`, the filing queue, the schedule of passes and the commit of the boundary, and `count`, the counts of new posts. The crate (`sot-chat`) depends on `sot-protocol`, `sot-platform` (the config folder), `toml`, `serde_json` and the web stack recorded below. `sot-backend` depends on it, and `sotd`'s `rust/backend/src/chat.rs` is the only code that names it (the caller paragraph is guarantee 21's). It owns no runtime state beyond `Http`'s client and admission count, `Api`'s
bot identity, workspace name, read-pacing instant, name cache, member list (guarantee 35), closed flag and the transfer permits it draws on (`Transfers`, `MAX_TRANSFERS`, shared by the services given one, guarantees 32 and 33), a `Socket`'s one task, queue and gap, a `Service`'s workspace lock, phase, the claim that makes `Service::watches` give one `Watches` (three states: free, held until its `Watches` is dropped, and ended by a stop or an end for good) and its end (the first code it ended with on its own, guarantee 22) and the name Slack gave its bot at the start (guarantee 22), and a `Watches`' channels (bounded, guarantee 23), and a `Counter`'s counted channels (guarantee 38, one for each mapped channel), and a `Delivery`'s filing queue (at most `MAX_QUEUED` records), the one filing in flight and each delivering channel's `State` (guarantee 27). `traverse::pass` holds nothing between calls. Its file calls are `config`'s two reads (guarantee 21), the one lock file `service` takes through platform (guarantee 22) and `state`'s one file a channel (guarantee 25); it reads no token from the environment.

## Guarantees
1. **Every message shape gives a result, never a panic or a silent drop.** `normalize(ctx, channel, raw)` returns
   `New` (a message), `Edited` (a changed message under its original identity, so a caller can tell it from new work),
   `Deleted` (the identity to remove), `Unsupported` or `Unrepresentable` (not an object, a bad workspace, channel or
   timestamp, a wrong-typed `subtype` or edit body): the caller treats `Unrepresentable` as a gap. `Unsupported` is neither a gap nor a message: the
   subtype is not on the list of displayed ones (none, `thread_broadcast`, `file_share`, `bot_message`, `me_message`;
   joins, tombstones and any subtype Slack adds later), and the caller skips it and logs the raw subtype. A message with a valid `ts` whose other fields cannot be read becomes
   a record with `omitted` set and no content, not a dropped message; it keeps its author id, its origin (an own post or any message with a `bot_id` key, even an unreadable one, is `Bot`, never
   `Member`) and its thread, each read on its own; an unreadable `thread_ts` falls back to `ts`. `edited` is set when the message, or a `message_changed`'s inner message, has an `edited` object (Slack's form, not yet seen live: look plan premise PC); the key with any other value, and an `omitted` record, are not edited. The flag is in the encoded record the 32 KiB bound of guarantee 3 measures (`normalize_tests::the_edited_flag_counts_inside_the_record_bound`: a record exactly at the bound without the flag is cut with it). Limit: the author's display name is the event's own
   profile name or empty, and `names` is empty; `Api::fill_names` and `Api::cached_names` (guarantee 16) fill them.
2. **Own posts are decided only by the supplied bot identity, and a forged marker never makes one.** Own-app is
   `Context.own_bot_id` or `own_user_id` matching the message; an identity not supplied matches nothing. Only an own
   post has its origin recovered, in order from `metadata`, then the `username` suffix ` (<kind> via Ship of Tools)`,
   giving `Drawer` (person) or `Row`, then, for an own message that shares a file alone (a `file_share`, or any message with a
   `files` entry, whatever its `subtype`; a file share takes no custom author or metadata, guarantee 32), from the row's label its text starts with as `Api::post_file` sent it: the escaped `<name>
   (row via Ship of Tools)`, ended by the first marker (a person's share carries no label and reads as theirs, so a
   person's label on an own share is no label and reads `Bot`), alone or followed by `: `, its name one `post_file` accepts
   and escaped exactly so; the record's text is then what follows the label (the comment, or empty). An own post with
   none of these is `Bot` (display only), its text untouched, even when the text carries a marker. A member who types a
   marker, a forged `username` or `metadata` from anyone else, and another bot stay `Member` and `Bot`. Limits: a
   name that itself holds a marker followed by `: ` reads back cut at that marker (the origin is still the app's own
   kind of post). Measured against Slack on 2026-11-26 (a session's two shares made by `files.completeUploadExternal` under
   the bot token, read by `conversations.history` and `conversations.replies`, identical): the message has **no `subtype`**
   (`type` is `message`), and carries `bot_id`, `user`, `app_id`, `upload: true`, `display_as_bot: false`, one `files` entry
   and `blocks`, with no `username`, `bot_profile` or `metadata`; its text is the label as sent, then `: ` and the comment
   when there is one. So "carries a file" is read from `files` (an entry the record shows, or one it left out, pinned
   separately: `an_own_share_as_slack_lists_it_with_no_subtype_reads_as_the_rows`), or from the `file_share` subtype for an
   event that carries it with no `files`, and not from `upload` (a flag, and a message that has it with no entry shows no
   file); a message with none of these has no label read, so an own post with no file, no metadata and no `username`
   whose text starts with a label stays `Bot` with its text untouched (with metadata or a `username` it is read by those,
   as before). Unmeasured: the `subtype` of the Socket Mode event of a share and whether it carries the `files` entry (the
   one test that sends such an event sends it with `file_share` and with none, both with `files`; an own event with
   neither reads `Bot`, and in a watched channel stays so in the watch model until its next snapshot; delivery never takes
   a `Row` or `Bot` record for mail either way), and a share made under a person's user token (if Slack gave it the app's
   `bot_id`, one whose comment starts with a session's label would read as that session; never mail either way);
   where a share is not read as the row's it reads `Bot` (never mail). A person's post made with their own
   user token is not an own post: it has their `user`, no `bot_id` and none of the app's marks, so it reads `Member` by
   this same rule, and nothing new reads it. Unmeasured, and what the goal rests on: that Slack's message for a post
   made with a user token has no `bot_id` and no `subtype`. Check, at the first real post: a message typed in Slack's
   own app in a channel where the responder answers is answered, then a post from the drawer into the same place; the
   drawer shows it under the person's name with no `APP` badge, and the responder answers it. If Slack gives the post
   a `bot_id`, the responder skips it and `normalize` reads it as `Bot`, and nothing in this tree fixes that
   (`CHAT-PERSON-POST-NOT-ANSWERED`). A `Drawer` record is a post an older daemon made as the app, before a person's
   post went out under their own token; nothing makes one now (`CHAT-DRAWER-ORIGIN-LEGACY`).
3. **A record is bounded, and a cut is marked.** 32 KiB of encoded JSON, 8 KiB of text, eight file summaries (the rest
   counted in `files_omitted`, as is any file entry with no valid id), 64 ASCII-byte ids, 160 / 256 / 128 bytes for an
   author name / filename / MIME. A cut falls on a character boundary and sets `truncated` (which covers text, names,
   filename and MIME); the record's size is held by halving the text until it fits, and once the text is gone the other bounds (ids, names, eight files, three timestamps) keep it near 8 KiB, far under the cap, so nothing else is cut. The halving aims at `MAX_RECORD_BYTES` less `FILL_RESERVE`, the most a fill adds to an encoded record (sixteen `names` entries of a 64-byte id and a 160-byte name escaped to twice its size, with their commas and key, and an author name of 160 bytes escaped the same way), so a filled record is within the 32 KiB too (`normalize_tests::a_filled_record_stays_within_the_record_bound`: a record exactly at the reserved bound is exactly 32 KiB with the worst fill). A record's text is Slack's escaped markup (`&amp;`, `&lt;`, `&gt;` stay as Slack sent them), and the byte cut can split a token. Names, filenames and MIME lose control characters and are trimmed of surrounding whitespace (`clean`), and nothing else is stripped: direction and other format characters stay, for the later display and mail rules. A
   file stub (`file_access: check_file_info`) keeps its id only. A private URL is never copied; a thumbnail is a flag.
   Limit: `truncated` does not say which field was cut.
4. **An attachment-only message is a record with empty text and its files.** Nothing needs a caption.

5. **A request goes only to an HTTPS Slack destination, and the authorization (the bot's token, or a person's user token) rides only on those hops.** The first
   URL and every redirect are checked before any request: scheme `https`, no userinfo, port 443, a domain host that is
   `slack.com` or a dot-boundary subdomain with every label non-empty. `evilslack.com`, `slack.com.evil.example`, an IP
   host, `http`, userinfo (including `host:port@evil`), another port and a scheme-relative redirect to a foreign host are
   `Destination`; an unparseable `Location` is `Redirect`. The authorization header is built anew for each hop and is
   marked sensitive. Only a GET follows redirects, at most three; a POST that is redirected, or a loop, is `Redirect`.
   Automatic redirects and ambient proxies are off. Limit: the one predicate is destination and authorization alike, so
   a request without the authorization goes only to Slack hosts too: a file's upload (guarantee 32) posts its bytes,
   unauthenticated, to the URL Slack answered, and one off Slack is `Destination` before a connection; a fetch
   (guarantee 33) sends the authorization to the file's URL, which is checked the same way, and a redirect of it off
   Slack's hosts is `Destination` before any request there; a non-Slack
   unauthenticated destination (a CDN, an upload host elsewhere) is a later, reviewed addition.
6. **The server is verified, and the product has no way to weaken that.** `Http::new` trusts the bundled web roots
   (`webpki-roots`) through one rustls configuration (ring provider) and checks the certificate chain and the name; either
   failure is `Tls`, before any HTTP byte. There is no endpoint override, insecure mode, test-root setting or plaintext
   path in a shipped build. `Http::for_test`, under `cfg(test)` or the `test-support` feature alone, takes the fixture's
   CA as the only root and a resolver that maps the fixture's logical hosts to loopback and refuses every other name
   (`Connect`, no connection). `Service::start_at` (the fixture's base URL, the product's timing) is gated the same way and held out of shipped builds by the guards below; a base URL given with `Http::new` still reaches only Slack hosts on port 443 (`http_tests.rs`: `the_product_client_builds_and_refuses_off_port_plain_and_ip_destinations`); no test starts a service that way. The feature also builds the fake Slack, whose committed server key (the CA's key was discarded)
   lets anyone impersonate the fixture's Slack hosts to a client that trusts the fixture CA, so it is enabled by
   dev-dependencies only (`sot-backend`'s), and three things hold it out of a shipped binary. First, `lib.rs` is a
   `compile_error!` when the feature is on and `debug_assertions` is off, so any release-profile build with it fails
   whatever the flag or manifest spelling. Second, `scripts/tests/release-features-check.sh` resolves `--workspace` over
   the normal and build edges for the release targets (one resolution covers `-p sot-frontend`, `-p sot-backend -p
   sot-capsule` and the macOS and Windows `--workspace` builds, since resolver 2 gives a package in a subset of the
   workspace a subset of its features) and fails, naming the feature and the crates that enable it, when sot-chat's
   `test-support` (or sot-protocol's, which builds only `ChatRecord::fixture`) is in it, whether set on a normal dependency of any crate (also under a target table), in `default`, or by
   a member only `--workspace` builds; it runs in every gate run with each of those faults put in (`--prove`), and needs the
   release targets' packages in the depot (`cargo fetch --locked` once). Third: `--prove` also runs a release-profile check of `sot-chat` with the feature, which must fail with that compile error; deleting the `compile_error!` turns `--prove` red. Source builds by users (`launch-sot.sh`, `sot-freshness.ps1`) are `--release`, so the compile error covers them; a release-profile test build is refused by design. Limits, resting on review: a debug-profile build with the feature turned on by a command-line flag, a release profile that turns debug assertions on, a
   re-export of `for_test` or the fake outside its cfg, and code written to include the fixture's files from outside the
   gated module.
7. **An operation has one owner-held deadline and bounded admission.** `Request` carries its deadline; `send` runs the
   operation as a task that holds the deadline and the permit, so connection, headers, redirects and body share one
   bound and a caller that stops waiting neither frees the permit nor cancels a mutation already sent. Sixteen
   operations are admitted; the seventeenth is `Busy` at once. Limit: the permit returns only when the task ends
   (the deadline at the latest); a name lookup that outlives it keeps its blocking thread until the resolver returns.
8. **A response body is bounded while it streams.** At most 1 MiB, or the request's own bound where it sets one (a
   scan's is `MAX_SCAN_BODY`, 16 MiB; a page over it is `TooLarge`, and what the walk does then is the traversal's),
   counted as chunks arrive (a fetch's is `MAX_THUMB` or `MAX_CHAT_FILE`, guarantee 33), whatever `Content-Length` claims (a gigabyte claimed over a two MiB body, an endless
   chunkless body and one byte over the bound are `TooLarge`; a body of exactly the bound passes; a short claim ends the
   body at the claim).
9. **One `send` is one request.** The library's retry is set to never, HTTP/1 has no protocol retry, and no idle
   connection is kept, so a request is never re-sent on a stale pooled connection; a mutation the server accepted and
   then dropped is `Protocol`, with the server having seen it once.
10. **Failures are fixed codes and nothing formats a secret or a private URL.** `HttpError` is a code (`busy`, `timeout`,
   `destination`, `redirect`, `tls`, `connect`, `protocol`, `too_large`, `invalid`) with a fixed explanation and no
   payload; library errors are classified and dropped. `Secret` formats as a mask; `Request` and `Response` print no URL,
   header or body. The crate logs nothing. Limit: C2's proof covers errors, `Debug` and `Display` values and the
   request and response types; the mail and wire sinks, and the daemon's log masking, are later landings'.

11. **History pages are exact, complete or an error.** `HistoryQuery` and `Bounds` are validated when built: a bound is
   a wire `Ts` (exactly six fraction digits) or `BadBound`, before anything is sent; `before` and `until` cannot both be
   given; the limit is 1 to 20. Bounds map `after` to `oldest`, `before` to `latest` with `inclusive=false`, `until` to
   `latest` with `inclusive=true`; `include_all_metadata=true` is always sent. **No scan sends a zero lower bound.**
   Slack's `conversations.history` answers `oldest=0.000000` with `ok: false`, `invalid_ts_oldest` (HTTP 200); `oldest=0`,
   `oldest=1.000000` and no `oldest` are accepted, and `conversations.replies` accepts `0.000000` (measured live,
   2026-11-26, on two channels). `ScanQuery::new` refuses a zero `after`, in any spelling, as `BadRequest` before anything
   is sent (`api_tests::a_scan_rechecks_its_bounds_and_refuses_a_limit_over_999`), and `fake_slack::History` (the fake
   that plays a channel's measured pages) answers a history read from `0.000000` as Slack does, and a replies read from it
   as ok (`traverse_tests::the_fake_history_refuses_a_zero_oldest_on_a_channel_and_not_on_a_thread`); the fake's `Teams`
   script and the backend tests' default history page answer any `oldest` with ok. Not covered: `Api::history` sends the
   bound it is given, and a channel whose floor (the later of its mapping's own `mail_after` and the hub's) is `0.000000`
   gets no pass (CHAT-MAIL-AFTER-ZERO-REFUSED). A `Continuation` wraps Slack's cursor with
   its workspace, channel, thread, bounds and limit, is at most 1 KiB (`TooLarge`), and under any other query, or if not
   made by this client, is `Altered`, refused unsent. `has_more` with no cursor is `Missing`, the cursor just sent
   coming back is `Repeated`, a missing `messages` or `has_more`, more than the limit (plus the thread parent: 21), an
   unrepresentable message, or a non-`ok` answer fails the whole page (no partial page); `is_limited` is `Page.limited`.
   The client rechecks every message against the bounds (the parent is exempt). Limit: a continuation is not
   authenticated, only matched to its query; one unrepresentable message fails its page, which the caller treats as a gap.
   **No thread read follows a cursor under a lower bound alone.** `Api::history` refuses a continuation for a replies
   query with `after` and no upper bound (`bad_request`), unsent: in that form Slack's cursor was measured live dropping
   one reply at every page boundary, never returned, with a last page that says it is complete (SlackClaw's facts note,
   "Page order with `oldest` alone, measured"). That form's first page, which loses nothing, and the drawer's reads (no
   bound, or an upper one) are sent as before.
   **`Api::scan` is delivery's one read.** `ScanQuery` needs `after` below `before` (an `until`, a missing bound or an
   empty or inverted window is `bad_request`) and a limit of 1 to 999 (`MAX_SCAN`); the read sends `oldest`, `latest`
   and `inclusive=false`, never a cursor, under its own response bound (guarantee 8). A `ScanPage` gives the records
   inside the bounds (a replies page's parent only when it is inside them; it is always in `threads`), `oldest` and
   `newest` as the raw extremes of the page's `ts` (a replies page's parent apart, whatever order Slack lists them),
   `threads` as every message's `(ts, latest_reply)` as Slack sent it (a deleted parent's, and one above the read's
   `latest`, which Slack was measured to send, included), `has_more`, and `limited` as Slack's flag, reported and never an
   error. A replies page holds its limit plus the parent (1,000 at 999); a page with `has_more` and nothing but the
   parent, or nothing at all, is `Malformed` (no walk can start from it), and a replies page of the parent alone with
   `has_more: false` is a page, the measured end of a walk. A message with no valid `ts`, or a `latest_reply` that is
   not one, fails the page. The walk that uses it, a fresh read per page with `latest` lowered to the page's oldest raw
   `ts`, was measured to return every message exactly once, also while posts arrive (SlackClaw's facts note, "The walk
   back with no cursor, measured" and "Posts arriving during reads and the walk (P-ORDER), measured"); its first read
   must carry `latest`, since `oldest` alone returned only the oldest page and then stopped.
12. **A post is submitted once, and a person's goes out as that person.** `Api::post` of kind row sends one
   `chat.postMessage` with the bot token, the custom `username` (`<name> (row via Ship of Tools)`) and `sot_chat_post`
   metadata (kind, name), so `normalize` recovers the origin the same way over history; there is no text prefix. Of kind
   person it sends one `chat.postMessage` under the person's own user token (`xoxp-`, `Api::with_person`) carrying
   `channel`, the escaped `text` and `thread_ts` when it replies, and nothing else: no `username`, no `metadata`, no icon
   and no label, so Slack and any other responder see an ordinary message from the person. The name is neither checked
   nor sent for a person's post (a row's is checked: `Err` unsent). With no user token held it is
   `Err(ApiError::NoPersonToken)` (code `no_person_token`), unsent, and the bot's token is never used in its place. When
   Slack refuses a person's post with a code of `TOKEN_REFUSALS` or `missing_scope`, the API forgets the token before it
   answers (the next person's post is refused unsent, `NoPersonToken`; the answer is still `Refused(code)`; the file keeps the token, so a
   restart reads it again); any other refusal, `not_in_channel` included, keeps it, and a row's refusal never touches it (a row's refused with a code
   of `TOKEN_REFUSALS` ends the service instead, guarantee 22).
   At a service's start the held user token is checked once (`Api::check_person`, one `auth.test` under it): a
   `team_id` other than the service's workspace, or a code of `TOKEN_REFUSALS`, drops it from the service (a person's
   post is then `NoPersonToken`, unsent) with a fixed code, `Service::person_dropped` (`user_token_other_workspace`,
   `user_token_refused`), which the daemon logs; Slack's own state or the transport keeps it
   (`service_tests::a_user_token_of_another_workspace_is_dropped_at_start`). The same answer's `user_id` is the Slack id
   of the account that holds the token, and it is kept beside the token (`Api::person_id`) for the service's life: the two
   are one value under one lock, so the id is gone whenever the token is (dropped at the start, or forgotten by a refused
   post, above), and is set only when the answer names this service's workspace and a valid id; an answer that names no workspace, another one or no valid id keeps the token and no id, and a client with
   no token has none; channel mail's first line is made from it (guarantee 24;
   `api_tests::the_user_tokens_account_is_kept_with_the_token_and_only_then`).
   Limits, noted and not fixed: a 401 status is `Refused("http_401")` and keeps the token (Slack answers `invalid_auth`
   as a 200 with `ok: false`, as far as is known); a bad `user_token` in the file turns the whole chat off, as a bad
   token of any key does; with the app's mark gone, a post forged by a local process of the account that declares itself
   a window is indistinguishable from the person's own (the same boundary as reading the secrets file). Also not fixed, from
   the review of the whole change: a user token of another person in the same workspace passes the connect (`auth.test`
   cannot say whose it is) and the hub then posts as them; Slack may answer a person not in a private channel
   `channel_not_found` and not `not_in_channel` (then `failed`, "the chat request failed", and not `not_a_member`; check at
   the first real post); a user token of another workspace is `user_token_refused`, whose words say Slack did not accept the
   token; after a connect on a hub whose row was already mapped, Enter on the connected screen opens the picker; a person
   with an old hub must paste all three tokens again to add one; a dev daemon of main before this change ignores
   `user_token`, saves two tokens and answers `{workspace}`, which the window then calls three tokens; and a connect's
   `save_tokens` reads `chat.toml` through `Chat::load`, which logs the no-user-token warning once more for a three-key hub. `Refused` is Slack's definite rejection (a non-5xx status, or `ok: false` with a
   code that is not transient) or a request that never left (`busy`, `invalid`, `destination`); `Limited` is a 429 or
   `ratelimited`; every other case without a valid acknowledgement (transport error, timeout, 5xx, unparsable or `ok`-less
   body, transient code, `ok` with no `ts`) is `Unknown`, and an `Unknown` of a post, a share or a delete carries one fixed
   code for why, never Slack's text: the HTTP core's (`timeout`, `protocol`, `connect`, `tls`, `redirect`, `too_large`),
   `http_<status>` for a 5xx, `not_json` for a body that is not JSON, `no_ok` for one with no `ok`, Slack's transient code
   itself (`internal_error`, `fatal_error`, `request_timeout`, `service_unavailable`), `unknown_error` for an `ok: false`
   with no code in Slack's form, and `no_ts` for a post's `ok` with no valid `ts` (the join's `Unknown` stays a unit, its
   caller settles it by a read). The daemon logs one `warn` line for each post or file post that ended `Unknown`,
   `project chat: a post may exist; Slack's answer did not say`, with `id` (the request's), `op`, `step`
   (`chat.postMessage`, or `files.completeUploadExternal` for a file post, the only step of one that can end unknown),
   `why`, `waited_ms`, `row`, `channel`, `thread` (empty at the top level), `kind` and, for a row's post, `handle`; never
   the text, a comment, a file's name or bytes, a URL or a token
   (`chat_ops_tests::a_post_that_may_exist_is_logged_once_with_why_and_never_its_text`; the codes by `api_tests`,
   `a_post_carries_its_author_and_every_unconfirmed_answer_is_unknown`). Nothing resends, and a caller that stops waiting does not
   cancel or repeat the request. Input a post cannot carry (id, name, text over 8 KiB, thread `ts`) is `Err` unsent. Every message text this crate sends (a post's `text`, a share's `initial_comment`) is plain text made Slack's after `post_text_fits` (wire's): escaped (`escape_text`), and linked through one private path, `Api::linked` over `mention::link`, when there is typed text (a row's file share with no comment sends its escaped label alone); the one exception to the escaping is a mention token that path built itself, guarantee 35's; the 8 KiB bound is on the sent size. The daemon's hello says the text is plain (`HelloRes.posts_plain_text`).
13. **A retry header paces reads, never repeats a mutation.** The `Retry-After` header, in any case, in whole seconds
   (capped at one hour), makes every read refuse as `Limited` without a request until it passes; a missing or invalid
   header is an assumed 30 s (`assumed: true`). A post that is limited is returned with its wait and is not gated by the
   reads' wait.
14. **Every operation has a stated deadline.** Reads 15 s, a post, a join, a file's share and a delete 30 s (none is resent, so an
   early give-up only makes `Unknown`), a file's upload and a fetch's original 60 s (`TRANSFER_DEADLINE`), a file post's read of its share's time one read's 15 s more, a fetch's thumbnail 15 s, all of a page's name lookups together 10 s, a delete of a post all together `DELETE_POST_DEADLINE` (120 s, guarantee 36); each call through `Http`'s owner-held deadline.
15. **Slack's text reaches no caller.** `ApiError` is a fixed code; Slack's `error` is carried only when it is
   `[a-z0-9_.]{1,64}`, else `unknown_error`; bodies and URLs are dropped; `auth.test` for another workspace is
   `WrongWorkspace`; history without the bot identity is `NoIdentity`, unsent.
16. **A name lookup that fails shows the id and is not remembered; the cache is bounded.** `author_name` and
   `fill_names` take `display_name`, then `real_name`, then `name`; only a success is cached, at most 1,024 entries,
   the oldest leaving first. `fill_names` looks up, in one 10 s deadline and through the same cache, each member author
   with no name, then the distinct ids of the `<@U…>` and `<@W…>` tokens in each record's text, then those of its `<#C…>` and `<#G…>` tokens that carry no label (a labeled one is not looked up and shows its label, unless the record holds that id's name from a label-less token of it; together at most `MAX_MENTIONS`,
   16 per record, the people first and then the channels, each in the text's order, so a full text gives up a channel before a person: `people_come_before_channels_under_the_cap_of_names`; a token a byte cut left open has none; the lookups run authors, people, channels, so a deadline that runs out costs a channel's name before a person's and a person's before an author's), and sets each record's `names` (and an author's name) from what its own lookups found, held in the fill and not read back from the cache, which a fill of more than 1,024 lookups would push its first names out of (`api_tests::fill_names_keeps_what_it_found_when_the_cache_cannot`; `fill_names_looks_up_authors_before_mentions` pins the order), in the text's order; a
   failed lookup adds no entry, and a lookup past the deadline is none, so the window shows the token's label or the id.
   `cached_names` does the same from the cache alone, with no request: the daemon calls it on every put of a
   `chat.changed`, so a live record carries any name a history read has looked up, its author's included (empty
   when the cache lacks it, where `fill_names` would show the id). The ids are looked up with `users.info`, a channel's with `conversations.info` (its `channel.name`, cleaned; `channel_name` is the one rule of which channels may be named, reading `conversations.info` through `Api::channel` (guarantee 29): a mapped channel, which the start's lookup asks for through `channel_names`, is named public or private, since the hub's owner mapped it, the bot reads it and the drawer shows its messages, and any other, a mention's, only when its `is_private` is `false`, so a private one's name, or one from a reply that does not say, is not added and the channel shows its label or its id as Slack shows a channel a reader may not be in; a mapped private channel's name is then in the cache, so a mention of it may show the name: `a_mapped_private_channel_is_named_and_an_unmapped_one_is_not`), and cached by id (a person's id and a channel's never collide; `a_channel_mention_without_a_label_is_looked_up_once`). Unmeasured: whether `conversations.info` answers for a channel the bot reads, and which scopes it needs, are Slack's documented reply and errors, not seen live (the look plan's premise PD); a failed lookup adds no entry, so the window shows the label or the id. A fill ends its channel lookups at the first scope or authorization error (`missing_scope`, `not_authed`, `invalid_auth`, `token_revoked`, `account_inactive`, `not_allowed_token_type`) or rate-limited answer, so a missing scope costs one request a fill and channel names never earn a wait (`a_fill_stops_its_channel_lookups_at_a_scope_error_or_a_rate_limit`; the rate-limited case holds without the stop, because a limit already refuses every read until it passes). Limit: a failure is not remembered, so a channel Slack does not name (not found, private, an empty name) is asked again by every fill, up to 16 per record within the 10 s; a success is never refreshed within a process; a lookup that outlives the 10 s
   bound keeps its `Http` permit to that operation's own 15 s deadline.

17. **Each envelope of the bot's own app is acknowledged, by its id, before any event work; one of another app never
   is.** The reader parses the frame and then writes `{"envelope_id": <id>}` as the first thing it does with a frame that
   carries one (an id over 128 bytes is not echoed and is a gap), whatever the frame's type, before normalization or the
   queue; the queue push never waits, so a consumer stalled on a name or file lookup, or a full queue, cannot delay an
   acknowledgement. The one exception is checked first: a frame of any type (a `hello`, an `events_api`,
   `slash_commands` or `interactive` envelope, any other) whose `connection_info.app_id` or `payload.api_app_id` is an id
   other than the bot's app (`Identity.app_id`, guarantee 22) is not
   acknowledged, the socket is retired, no next socket opens, and the listener ends for good as `wrong_app` (its
   service with it). Unacknowledged, the envelope can go to that app's own consumer (Slack's documented redelivery,
   unmeasured here); the hub never takes another app's events. It fails open: a frame without the field, or one whose
   value is no id, and a bot whose app is unknown are no mismatch, as before. The team is not compared: an event of a
   shared channel may name another organization's team, unmeasured. Limit: a write that does not finish in 5 s retires
   the socket.
18. **One socket at a time, and a replacement waits for retirement.** One task owns the listener and its one socket (the
   setup's probe socket, guarantee 28, is no listener's: a connect opens it for one frame and closes it). It
   opens the next socket only after the last is retired: `warning`, `refresh_requested`, any `disconnect`, a peer close, a
   silent close (no close frame), 45 s without a received frame (the clock restarts on a frame received, never on our own ping, every 30 s) and an
   acknowledgement that cannot be written all end the socket the same way. Retirement is a close the peer must answer within
   2 s (Slack's observed behavior: a peer that never answers blocks a read forever), then the connection is dropped. Reconnect
   is paced: 1 s, doubling to 30 s while attempts fail, reset by a `hello`, so a refusing Slack is not hammered and a healthy
   refresh is back in a second. Two ends are for good, with no next socket: a frame of another app (`wrong_app`,
   guarantee 17) and an `apps.connections.open` refused `Rejected` (`app_token_refused`, guarantee 20); each raises the
   service's end, the task ends and its lock goes with it (guarantee 22). `stop` sets the signal, the task retires the socket and ends, and `stop` joins it within 5 s
   (then aborts it); no connect starts after the signal. Limits: a process stalled for about the idle bound retires its link even when frames sit unread (the idle timer is polled ahead of the socket); the `Reconnect` gap and the history pull cover it. Nothing runs after `stop` except one request: a stop
   during `apps.connections.open` drops the waiter, and `Http::send`'s owner-held deadline (guarantee 7) lets that request,
   with its app token and permit, run on for up to 15 s. Slack's `Retry-After` on `apps.connections.open` is not read (the
   backoff paces it). Measured on a live Slack app (2026-11-06): on a quiet socket Slack pings about every 10.2 s (intervals
   10.12 to 10.31 s, a text payload), so no healthy gap between received frames passed 10.3 s; it answered all 19 of our
   pings, median 0.059 s; with nothing sent from our side it dropped the link at 45, 51 and 58 s as a bare end of
   stream, no close and no disconnect frame, and with replies going out the link held 600 s. The 45 s idle bound is
   about four of Slack's intervals and where Slack itself gives up on a silent peer. Every Slack ping is answered with
   a pong carrying its payload: the websocket library sends it at the reader's next poll, which follows any frame at
   once. The queue push never waits, so a stalled consumer or a full queue cannot hold a pong; only a write that cannot
   finish can, for at most its 5 s bound, after which the socket is retired. Not proven: whether answering alone
   keeps the link without our 30 s ping, which stays. A wrong value fails safe, as a reconnect, a `Reconnect` gap and a
   history pull, never a lost event. A `warning` retires the socket at once, by design (one socket, never overlapping).
19. **Nothing lost is silent.** A pending event is dropped, acknowledged, when 256 are pending or their frames pass 8 MiB
   (an event costs its envelope's size); an event that cannot be read or represented (bad JSON, no `payload.event`, an
   `Unrepresentable` result, a binary frame, a message over the bound) and a socket that ends, whether or not it said hello, each latch a `Gap`
   (`Overflow`, `Failed`, `Reconnect`); every `hello`, the first included, latches `Reconnect` too, so events Slack sent
   before a socket was live are never covered by a reconciliation that began before it. `Unsupported` subtypes and non-message events are neither. A frame of another app is not acknowledged and latches no
   gap: the listener ends, which its caller reads (`Service::ended`). A gap stays until
   `Socket::reconciled(gap)` is given the value read before a complete reconciliation began; it clears only when nothing
   was lost since (every latch is a new sequence number, process-wide), so a loss during a reconciliation survives it, whether it is an overflow,
   a failed event or a lost socket.
20. **A websocket obeys the request rules and its own bounds.** The URL from `apps.connections.open` passes the guarantee-5
   predicate with scheme `wss` (userinfo, another port, an IP, a foreign or lookalike host, `ws` and `https` are
   `destination`, before any dial), connects directly (no proxy) and runs through `Http`'s one rustls configuration. A
   message is at most 1 MiB, by the library's frame and message limits (a larger one is `Capacity`, a gap and a new socket,
   never read whole). The connection and handshake share a 15 s deadline. The app token rides only the
   `apps.connections.open` request, which is a request under guarantees 5 to 10; the private URL and the ticket reach no
   error, status or format value (`SocketError` is a fixed code: `Http(code)`, `Rejected`, `Unavailable`, `Malformed`, `BadRequest`;
   Slack's text is dropped). A failed open is `Status.error`; one whose answer's body carries Slack's own code naming the
   token (`ok: false` with a code of `api::TOKEN_REFUSALS` or `missing_scope`, at 200, 401 or 403) ends the listener for
   good as `app_token_refused` (premise PS11), and every other is paced and retried: a bare 401 or 403 with no such code
   (`Rejected` in the status, which a proxy or an edge can answer), `Unavailable` (Slack's own state) and the
   transport's failures. The setup's check (guarantee 28) still reads a bare 401 or 403 as `rejected`. **PS11, Slack's
   token codes are definitive** (unmeasured): Slack answers those codes only for a token that is bad, never for a passing
   state; if it is false, one stray answer ends the chat until the next connect or daemon restart. Limit: C14's lock and second service
   are guarantee 22; its load half is guarantee 21.

21. **The configuration is read one way, refused with a stated reason, and shows no token.** `chat.toml` (the file's
   workspace id, its default, `Config::workspace`; `channels`, `[[mapping]]` entries of `folder` and `channel`, an optional `mail_after` that is a `Ts`) and
   the secrets, one file per workspace, each `workspace`, `bot_token`, `app_token`, and an optional `user_token`, are at the top of platform's config folder (`config_dir`):
   `chat-secrets.toml` holds `chat.toml`'s workspace, in the one form an older daemon reads, and any other workspace W is
   `chat-secrets-<W>.toml`, in the same form (a subfolder is never used, since a row's file post refuses only the folder's
   top entries); only the named keys are accepted. **The secrets' load (`Secrets::read`, C2).** One call lists the config
   folder once and opens, each through the one `Reader`: `chat-secrets.toml`, which must hold `chat.toml`'s workspace
   (`SecondWorkspace`); and, in name order (the listing's own order is none), each entry named `chat-secrets-<id>.toml`
   whose `<id>` is a Slack id (an editor's `chat-secrets.toml~`, a `.bak`, a lower-case id, a name past the id grammar, a
   name that is not UTF-8, which cannot match the grammar, and a file in a subfolder are never opened), which must
   hold its `<id>` (`NameNotWorkspace`, which is also the code of a named file of `chat.toml`'s own id, never opened). The
   load opens at most `MAX_WORKSPACES` (8, wire's) files, `chat-secrets.toml` counted and every refused file counted; a
   named file past them is `TooManyWorkspaces`, unopened. A listed name that reads as absent (a dangling link) is
   `Unreadable`, never the chat's `Missing`. Each file is admitted or refused on its own, so one never turns another workspace off:
   `Secrets` answers the admitted workspaces with their file and `Credentials` in workspace order, each workspace whose own file was refused
   (`refusals(default)`: `chat-secrets.toml`'s under `chat.toml`'s workspace, not when it is absent, each named file's under
   its name's id), each named file refused or not opened by its name and code, and the named files listed (`named(default)`,
   computed from what was admitted and refused, the default's id left out); a listing that fails lists no named file. `Credentials::parse(text)` answers a file's workspace and tokens; which workspace a file may
   hold is the load's rule. `Config::mappings()` yields each mapping's folder, workspace and channel (a mapping's `workspace` key names
   any id, absent meaning the file's), and each request reaches only the service of its mapping's workspace (guarantee 21). Each file is read by `read_file` alone, which reads through platform's `read_regular`: a regular file (checked on the open handle; on Unix the open is non-blocking, so a planted FIFO returns at once, and a device or
   directory is refused; Windows applies no such flag and has no such test) of at most 64 KiB (`MAX_FILE`), text,
   read to at most one byte over the cap. The cap's job is to end a stall and bound the work a planted file causes (the
   channel check is quadratic and each mapping asks the filesystem), not to be large. A list or a table for `chat.toml`'s
   `workspace`, a `chat-secrets.toml` naming another workspace than it (`SecondWorkspace`) and a repeated channel are
   refused at load; a mapping may name its own `workspace` (any Slack id; without the key it is in the file's, and
   `Config::mappings` and `resolve` answer the mapping's), and a channel id is mapped once in the file whatever its
   workspace (`ChannelRepeated`; `config_tests::a_mapping_names_its_own_workspace_and_without_the_key_is_the_files`,
   `a_channel_id_is_mapped_once_whatever_its_workspace`). The bot token starts `xoxb-`, the app
   token `xapp-` and the optional user token `xoxp-` (`Credentials.user`, `None` when the key is absent, so a three-key file
   written before it still loads: rows post and mail runs, and a person's post waits for a connect; `config::user_token` is
   the pasted grammar), then letters, digits and hyphens, 512 bytes at most (a character platform's masker ends a token at, such as a quote or a parenthesis, is refused, so no tail of an admitted token prints in clear): a swap or equal tokens are refused, and every admitted token
   is a form platform's log masker knows. Mappings are admitted against the disk through a supplied canonicalizer (`Canon`: a folder's canonical
   spelling, or `None` for a folder that does not exist or is not absolute; chat resolves no row, and a mapping needs none at
   the start): a channel not listed, two entries for one canonical folder (an alias, or the same pair twice) and one
   channel for two folders are refused (M1). A mapping whose folder does not canonicalize is ignored, never refused:
   `Config::ignored()` names its ordinal (from 1), the daemon logs one warning per ignored mapping with the ordinal alone
   (no path), one warning per admitted secrets file that holds no user token (the file's name and fixed words, no data; `chat_tests.rs`:
   `a_load_whose_secrets_hold_no_user_token_warns_once_in_fixed_words`), one per secrets file refused or not opened (its
   name and its code) and one per admitted file of another workspace than the file's, which is not served
   (`a_hub_with_secrets_for_two_workspaces_serves_the_files_default_and_logs_the_other`); the ignored mapping's channel and written folder still count in the repeat checks and toward `MAX_DELIVERING`, so a file
   admitted today is not refused when a missing folder returns. The inert anchor is no load rule: it is refused per
   action, by `admit` and `resolve` (`Unmapped`). A `mail_after` on the hub or on a mapping that is not a `Ts` is `BadMailAfter`, which carries the mapping's
   ordinal for a mapping's. A hub `mail_after` makes the file delivering, and then more than 32 mappings (`MAX_DELIVERING`,
   the watch model's `MAX_CHANNELS`) is `TooManyDelivering` and a mapping without its own `mail_after` is
   `MappingWithoutFloor` with its ordinal. `Config::floor(channel)` is the later of the mapping's value and the hub's,
   and `None` while the hub's is unset, however many mappings carry a value; `Resolution::Mapped` carries that floor.
   The limit: the load checks that a floor is present, not that it is recent, so a mapping copied with another's
   `mail_after` line passes and its channel delivers from that time or the hub's, whichever is later. `resolve(config, folder)` matches the canonical folder exactly and answers `Mapped` (delivering only
   with a `mail_after`), `Unmapped` or `Invalid(code)` (missing or malformed), each with a fixed `explain()`, and the
   daemon's own `NotHub` (M2: the daemon decided it is not the hub before any load, because another daemon on a shared
   home has other rows and would read every mapping as unknown). A refusal is a `ConfigError` code: a
   mapping refusal carries the mapping's ordinal and a parse failure its line, and no value from any file is
   quoted. A key the file does not take is `UnknownKey`, which names the key only when a table of these files accepts it (the
   lists `CONFIG_KEYS`, `MAPPING_KEYS` and `SECRETS_KEYS` that `only` checks are the only source), so a key chat.toml
   takes found in the secrets file is named, and any other key, a token-shaped one included, is not; the library's parse errors, which
   quote the source, are never formatted. The code does not know its file: the daemon's `Status` display starts a
   refusal with the file it came from (`chat.toml: ...`, `chat-secrets.toml: ...`; a named file's refusal is its own
   line, `file=` its name), the one text the log line carries
   (`chat.status` and `chat.resolve` carry no words). Every secrets file has one form, the top-level keys, never a
   `[[workspace]]` table (`a_secrets_file_has_one_form`); the
   reference's two samples are parsed by `the_reference_samples_are_accepted_by_the_parsers`. Tokens are `Secret`s
   (guarantee 10's mask). `Config::load` opens `chat.toml` only; `Secrets::read` is the one call in the crate that lists the config folder or opens a secrets file (the daemon's `is_configuration` lists it too, for a row's file post). **The writes.** The daemon's setup is
   their one caller; each text is one the load admits. `fresh(workspace)` is a `chat.toml` of the workspace and
   `channels = []`. `secrets(workspace, bot, app)` checks each token against the load's grammar before any text is
   made (`BadToken`), parses the text back with `Credentials::parse`, and returns it as a `Secret`, so it formats as a
   mask. `pair(text, folder, channel, floor, canon, by)` edits the parsed table of the current text: a text the load refuses
   is refused as it stands (`PairError::Config(code)`), never rewritten; a channel that is not a Slack id is `BadId`;
   the folder's own mapping (matched by its canonical spelling) is dropped; for a channel, a mapping of it whose folder
   does not canonicalize is dropped (taken over), one to another existing folder is `ChannelTaken`, and `{folder,
   channel}` is appended (for a session's pairing, `Pairer::Session`, the folder's own mapping is never replaced by another
   pairing, `FolderPaired`, and a channel any other mapping holds, a gone folder's included, is `ChannelTaken`, the first
   refusal met in the file's order the answer; `a_sessions_pairing_never_moves_a_folder_or_takes_a_held_channel`), with `mail_after = floor` only when the file is delivering (no floor there is the load's
   `MappingWithoutFloor`), its channel listed; a channel whose mapping the edit dropped and that no mapping holds after
   it leaves `channels`; ignored mappings and every other key stay, comments and key order do not; a pairing that changes
   nothing is `None`; the result must pass `Config::parse` and fit `MAX_FILE`, or the edit is refused with that code.
   `Secrets::file_of(workspace, default)` is the one file a workspace's tokens are written to (C11): `chat-secrets.toml`
   for `default`, `chat.toml`'s workspace, `chat-secrets-<workspace>.toml` for any other, `BadId` for a workspace that is not a Slack id;
   a `SecretsFile` is one of the two shapes, so each workspace has exactly one file a connect can write.
   `write_config(dir, text, writers)` and `write_secrets(dir, file, secret, writers)` make a missing `dir` and write the file
   whole through an injected `Writers` pair, as `Reader` is the one read: `chat.toml` through `config`, the secrets
   through `secrets` alone; `Writers::platform()` is platform's `write_durable` and `write_durable_private` (owner-only
   from the temporary file's creation). They are the crate's only file writes outside `state.rs`. `Secret::expose`
   (crate-private) hands a value whole to the secrets write, its one product caller.
   **The caller (`rust/backend/src/chat.rs`, `Chat::load` and `Chat::begin`, C1).** One load, `Chat::load`, the boot's
   and each reload's, in order, and only as the hub: this computer has a name
   (`SOT_SELF_HOST` or its host name) and topology's current `sot_topology::load_in` either finds no `hosts.toml`, so a
   lone computer is its own hub, or parses and names this computer as its hub (messaging's `comm_topology_hub` with the
   name required); an invalid topology, a computer with no name and another hub are all `NotHub`
   (`a_computer_with_no_hosts_toml_runs_its_own_chat_and_a_broken_one_does_not`; `TopologyStore::refresh` keeps an
   earlier parse and is not used). The limit: on a shared home with no `hosts.toml` every daemon counts as the hub; the
   comm folder's lock (guarantee 22) still admits one listener and the others wait `held`; then `Config::load` against the
   daemon's rows through one canonicalizer (an absolute folder, resolved through symlinks, `.`, `..` and a trailing
   slash, de-verbatimed and in the system's letter case on Windows; a relative spelling or a folder that does not exist
   is unknown); then `Secrets::read`, each admitted workspace a unit of its own (C5: today's phase machine and launch, per workspace, so one workspace's failed, held, ended or stopped listener stops no other: `every_connected_workspace_starts_its_own_listener`, `a_workspace_whose_start_fails_leaves_the_others_running`, `a_held_workspace_waits_alone`); a workspace with no admitted file is `Secrets(code)` of its own file's refusal (`Secrets::refusals`; `chat-secrets.toml`'s for the default), `Secrets(Missing)` when it has none, never another's (`a_named_files_refusal_is_not_the_defaults`, `a_workspace_with_no_file_is_not_connected_and_its_refused_file_is_its_own`). `Chat::status_of(W)` is the file-level status first (`NotHub`, `Refused`, `Failed("lock")`), else W's unit's, else that; `Chat::status()` is the default workspace's, so a one-workspace hub reads as it did; then the lock folder (messaging's `chat_dir`: the comm folder made whole, then its `chat/` private; never made by chat itself). Then `begin`'s registration with
   lifecycle's `retire::participants()`, made by a hub whatever its load gave (an off chat too, so a start a reload makes
   later retires with the daemon; `a_hub_with_missing_or_refused_files_is_off_and_writes_nothing`,
   `a_lock_folder_that_cannot_be_made_leaves_the_chat_off_and_registered`), made with the units lock already held and kept until every unit's start task is in
   place (lock order: the units lock, then a unit's phase lock, never the reverse; a start's completion takes its phase
   lock alone; `closed` is the chat's, set and read under the units lock), so a retirement that reaches `request_stop`
   after the registration finds every start and aborts it (pinned by
   `a_retirement_reaching_request_stop_between_register_and_starting_finds_the_start` and, with two workspaces,
   `a_retirement_between_register_and_starting_finds_every_workspaces_start`, through a test-only hook in
   lifecycle's `Registry`, which pins the lock order; the refusal of a registration once retirement began, and then no
   start, is pinned by `retirement_that_began_first_refuses_the_start`); then the start on a task, so boot never waits on Slack. A non-hub opens no chat file and
   registers nothing; a hub with no `chat.toml` is off (`Refused(Missing)`) and writes nothing; a malformed one opens no
   secret file. Every open at the boot goes through the one `Reader` passed to `begin` (a reload's through
   `config::read_file`), and `Chat::load` is the only caller of `Config::load` and `Secrets::read`: the status, its
   words, `resolve`, a stop and a wait read memory. **The reload (`Chat::reload_for`; `chat.pair`, `chat.row_pair` and `chat.connect` call it with their workspace, guarantees 30 and 31), per workspace (C6).** One at a time: a reload takes the held setup lock (`Chat::setup` gives the guard, `Setup`), so a holder
   edits the files and reloads under one lock with nothing to deadlock on
   (`a_holder_of_the_setup_lock_edits_the_files_and_reloads`). It loads both files again first, through `Chat::load` on
   the blocking pool (it canonicalizes on the shared home; the boot's load runs inline, before the daemon serves). Each
   unit runs from its `Plan` (`config::Plan`: its credentials, compared by their bytes and never formatted, and its
   mappings with their floors), fixed for the unit's life. A unit goes when its plan changed, its workspace has no file
   now, or its listener is neither running nor starting (so any reload starts again a workspace whose start failed), or
   its service has ended on its own while its owner has not yet turned the unit off (the unit still reads running then:
   its stop waits for the filing in flight and the workspace starts again,
   `server/chat_mail_tests::a_reload_before_the_owner_sees_its_services_end_waits_for_the_filing_and_starts_it_again`,
   the owner held at the hold point `chat.owner.end`); every other unit is kept, the same `Arc`, its listener, owner,
   watches and mail untouched
   (`a_reload_restarts_only_the_workspaces_whose_plan_changed`, which counts the starts per workspace and keeps the
   kept unit's service object; `a_reload_starts_again_a_workspace_that_is_not_running`;
   `server/chat_mail_tests::a_kept_workspaces_delivery_files_through_anothers_reload`; the done test's step 9). In one
   step under the units lock, only while the chat is not closed, the units that go stop as a retirement stops one (a start
   aborted, or the delivery ended and the service stopped), the configuration and the units are swapped, and each new
   workspace is launched as the boot does. A unit that goes stays in the units, stopping or off, until its own wait ends,
   so admission hands it to no one and a retirement still waits for it, even once its file is gone
   (`a_removed_workspaces_stuck_stop_is_still_reported_at_retirement`). Each is then waited for alone, on a task of its
   own, one already stopping too (a service whose owner is turning its unit off after it ended on its own, or a stop an
   earlier reload gave up on): `Off` and its old owner ended (the new service's `ensure_owner` would otherwise find the
   old owner running and start none: `chat_watch_tests::a_reload_starts_its_service_only_after_the_old_owner_ended`,
   through the hold point `chat.owner.end` between the old service's stop and its owner's end), within `SETUP_WAIT`
   (30 s); then, while the chat is not closed and the units still hold it (two reloads' waits for one stop start the
   workspace once: `two_reloads_waiting_on_one_stop_start_the_workspace_once_from_the_last_plan`), it is replaced by a
   unit for the last load's plan of its workspace and launched, or removed when its file is gone, so the workspace reads
   its missing file (`a_workspace_whose_file_is_gone_reads_missing_once_its_stop_ends`). A unit whose stop outlasts the
   wait is left stopping and is not started again, logged with its workspace and fixed words, and its wait holds no
   other workspace's reload, start or reply (`a_stuck_stop_in_one_workspace_holds_no_others_reload`, the other workspace's reply well within the wait;
   `a_workspace_left_stopping_holds_no_later_reload_of_another`;
   `a_reload_whose_stop_outlasts_setup_wait_starts_nothing_and_says_so`). A load with no lock folder stops every unit,
   its plan unchanged (`a_reload_with_no_lock_folder_stops_every_workspace`). Each launched workspace's owner is started
   alone (`start_owner`, with its name lookups), and no kept workspace's owner is started again (the done test reads the
   owners' log lines of step 9). An owner reads the plan of the unit whose running service it holds (`Chat::plan_of`: the
   delivery's mappings and floors, the names to look up), never the swapped configuration, and a service a reload
   stopped or replaced reads none (`an_owner_reads_the_plan_of_its_own_services_unit_alone`). No test reaches the
   owner's own read: a running unit's plan and the swapped configuration's mappings for its workspace are equal, and
   they differ only while an owner's start races the reload that stops its unit. The reply waits only for its own
   workspace: within `SETUP_WAIT` for its wait, when the reload stopped it, then within `SETUP_WAIT` for its start, when
   it was launched; every other wait and start goes on (`a_reloads_answer_waits_only_for_its_own_workspace`), and a start
   that outlasts it goes on and the caller reads `Starting`
   (`a_reload_whose_start_outlasts_setup_wait_answers_starting_and_says_so`). Limit: the reply waits under the setup
   lock, so a pairing or a connect that comes while another's reply waits for its own workspace waits for the lock: up to
   `SETUP_WAIT` when that workspace's stop never ends (that reply then gives up and waits for no start), and up to twice
   `SETUP_WAIT` when its stop ends just inside the wait and its next start then outlasts the second wait. Neither bound
   counts the first request's write and load of the files, which nothing bounds (no test).
   Nothing retries a reload that gave up: the chat stays as the stop or the start leaves it until the next reload or a
   restart (`a_reload_applies_new_tokens_and_a_new_mapping_with_no_daemon_restart`, against the fake Slack: the second
   token's `auth.test`, the first service stopped and its lock taken at the second start's first try;
   `a_hub_booted_without_chat_toml_starts_at_its_first_reload_and_retires_with_the_daemon`;
   `two_reloads_at_once_run_one_after_the_other`). A reload that changes nothing starts nothing. Each launch is numbered, and its start task completes only against
   its own `Starting`, so a late completion of an earlier launch never overwrites a later one (no test: the window is
   a log call wide). Nothing starts after retirement began: `request_stop` marks the chat closed under the units lock,
   and the launch, the swap and a stopped unit's replacement check the mark under the same lock, so a start a reload
   launched first is ended by the stop, and nothing is swapped, replaced or started after
   (`a_reload_after_retirement_began_starts_nothing`, `a_retirement_during_a_reload_stops_what_it_started`,
   `a_retirement_while_a_reload_waits_for_the_stop_starts_nothing`). A chat that never registered (not the
   hub at its boot, or a registration refused) is closed from the start, so a reload on it stops, reads and swaps
   nothing and starts nothing, even once the topology names it the hub (its configuration stays `None` and no load makes
   the lock folder); a computer that becomes the hub starts its chat at its daemon's next start. A hub that stepped
   down is not closed: its next reload reads both files again and starts if the topology names it the hub. Limit: the
   owner is idle again only when its task's loop ends; an owner task that panicked (no input is known to cause one)
   would leave it running for the daemon's life, and its workspace would not start again: each later reload's wait for
   it gives up at `SETUP_WAIT`. A workspace's restart costs each window watching it a resync, as any stop does
   (`chat_watch_tests::a_watch_through_a_reload_is_told_and_its_next_watch_is_served_by_the_new_service`). The hub fact
   is read at the start and once a minute after (`HUB_CHECK`). A running chat steps down when a readable topology names
   another computer as the hub: every workspace's service stops, which frees each lock, and each status is `NotHub` (`names_another_hub`
   is true only for a topology that parses and a self-name that is not empty: a missing or unparsable topology and an
   unreadable or empty self-name never count as another computer naming the hub, and a chat running through one runs on;
   `a_chat_whose_topology_names_another_hub_steps_down_and_a_broken_topology_changes_nothing`). One watch on the hub fact
   runs per chat, not per workspace, whatever the reloads: it asks only while a workspace runs or starts, stops every
   unit when another computer is named the hub, holds the chat weakly between asks and ends with its retirement
   (`one_hub_fact_watch_steps_every_workspace_down`). A step-down opens no file. A start refused `held` is not final: it is tried again
   each minute, logged once, the phase staying `Starting` so the owner's wait holds and the owner starts when the lock
   comes (`a_held_start_starts_once_the_holder_lets_go`). The tries end at a retirement, or when a readable topology names
   another computer as the hub (logged: the chat is off, status `NotHub`); a missing or unparsable topology or an
   unreadable self-name ends nothing, so a `hosts.toml` edit in progress cannot leave the chat down until a restart
   (`a_held_start_survives_a_topology_that_does_not_parse`). A held start holds its chat: the registry owns the chat until
   retirement, and the retirement's abort ends the tries; dropping the chat's handles does not. Any other failed start is final until a reload or a daemon restart. **The owner.** The daemon's boot is `Chat::boot` (begin, the boot's log line, and `Chat::start_owner`, called while the chat is still `Starting`; the tests' rig is built by the same function): one task per workspace waits for its start to end and, when its service runs, logs `the chat service is running` once with the workspace (and `Service::person_dropped`'s code when the start dropped the user token), keeps the workspace's name (`Chat.names`, the last name Slack gave this daemon for each admitted workspace, kept past its service's end and pruned at each load, which `chat.workspaces` reads, with each running workspace's `Service::app_name`: `chat_setup_tests::the_workspaces_read_names_the_connected_slack_app`), and calls `Hub::ensure_owner`, so the socket is served with no window open; `ensure_owner` stays the one start, and a first watch that comes earlier starts it too. The wait ends with the chat when it is retired while starting. An owner ends with its service (every watch told to resync) and the hub's owner is idle again, so a reload's service gets one of its own; **a service that ended on its own** (`Service::ended`, guarantee 22) ends its owner the same way, and the owner, as its tail, begins the chat's stop (`Chat::service_ended`: the phase is `Stopping` and the unit logs `project chat: a workspace's chat service ended` with the workspace and the code alone, at most once: a stop, a step-down or a reload that began first logs nothing of it), returns the delivery's filing in flight (no stop asked it to; `chat_mail_tests::a_filing_in_flight_at_an_end_returns_before_a_reload_starts_the_next_service`), drops its receiver of the stop's request, waits until the chat is `Off(Failed(code))` and only then tells its watchers, so a window that resolves again at that event reads `unconfigured`. The wait is bounded, counted from its own beginning: the sum of the stop's bounds and `STOP_WITHIN` more (`MAIL_END + 2 * STOP_WITHIN`, about 16 s: `MAIL_END` is the most the delivery's end may take, though here the receiver is gone and it returns without waiting; then the listener's join within `STOP_WITHIN`). Limits: when the wait runs out (a stop that overran its bounds, or one the runtime ran that late) the owner logs it and tells its watchers although the chat still reads `Stopping`, so a window that resolves at that event reads the mapping until a later watch is refused; while a stop hangs, the watchers hear nothing for up to that wait, where they heard after 1 s before; and the test holds the stop past the earlier bound of `2 * STOP_WITHIN` only, so the bound's exact value rests on reading (`chat_watch_tests::the_chat_is_off_with_its_code_before_a_watcher_is_told_the_service_ended`, with the unit's turn off held at the hold point `chat.unit.off`; the earlier bound was outlasted once, in one round of sixty on a hosted macOS runner, by how much was not measured). `Hub::ensure_owner` does the same turn-off when the ended service gives no `Watches` (the end came before any owner took them, so no owner would see it; `an_ended_service_no_owner_saw_is_turned_off_when_an_owner_is_started`); its caller's watch is refused at once, without waiting for the stop, so a window that resolves on that refusal can read `Stopping` for the stop's length (the listener's join, `STOP_WITHIN` at most) and reads `unconfigured` at its next retry. `service_ended` acts only on the service the chat runs. The status stays off until a reload starts the next service, a connect or a daemon restart (`an_ended_service_turns_the_chat_off_with_its_code_and_frees_its_lock`). Limit: the stop's order (the listener's lock outlives the last filing) is a stop's; an end frees the lock first, with the listener's task, and the filing in flight returns after it (up to `MAIL_END`), so a second daemon's start on the same comm folder can overlap that filing, and until the filing returns the chat reads `Stopping` (`chat.resolve` the mapping, not delivering). The boot's task logs `bots.info`'s failure once, with `Service::app_unchecked`'s code, when the service runs; a reload starts its service only after the old owner ended, or `ensure_owner` would find it running and start none (`chat_mail_tests::the_owner_runs_after_a_reload_with_no_watch`: a delivering file files a live post after the reload with no watch). An owner with nothing watched applies nothing and reads no history (`the_owner_runs_from_the_services_start_with_no_watch` with a fake Slack that counts history reads, `the_running_state_is_logged_once` through `test_log`, `the_boots_wait_ends_when_the_chat_is_retired_while_starting`). The rig's tests run with the boot's task, and either start may come first (`ensure_owner` holds the owner's lock); the tests built with `begin_unowned` (`many()`'s: `a_watch_is_admitted_and_bounded_per_connection`, `a_closed_connections_channels_leave_the_model`) have no boot task, so a first watch starts the owner there. `begin` is private to the daemon's chat module, so `server::run` can build a chat only through `boot`. **The names of the mapped channels.** When the service runs, `start_owner` also spawns one task, detached, that calls `Api::channel_names` on the configuration's channels, so `chat.resolve` can carry each mapped channel's name, public or private, from the cache alone (`Api::cached_name`, whose names all went through `clean`, so none is empty or past `MAX_NAME`; a resolve makes no Slack call and answers at once). The lookup is held to what a fill's is: the distinct channel ids among the mappings, at most `MAX_CHANNELS` (a user or direct-message id is not asked for), one after another inside one `NAMES_DEADLINE`, ended at the first answer no other channel escapes (`gives_up`: a missing scope or a rate limit); a name already cached is not asked for again. `channel_names` returns each channel it tried that got no name, and each the deadline cut off, with a fixed code (`ApiError::code`, so `slack` for a missing scope and `malformed` for a reply with no usable name, or `timeout`); the channels a stop at `gives_up` or the cap left untried are not returned. The daemon logs each as a warning, the code and the channel, never Slack's words, and no test reads the line. Limits: it runs once per service start (the boot's and each reload's), so a failure or a rename shows after the next start; the names are the oldest entries of the 1,024-entry name cache, so a busy hub can push them out, and a window's title then shows the id after its next resolve; a resolve that comes before the lookup ends carries no name, and the window asks again on a short schedule (the fe-ui charter's `RowChannel`). The lookup never holds the start of the owner, the first watch or mail delivery back (`chat_watch_tests::a_name_lookup_that_never_answers_delays_neither_the_owner_nor_the_first_watch`). **The delivery's owner (`rust/backend/src/chat/watch.rs`; built).** On a hub whose `chat.toml` sets `mail_after`, each workspace's owner opens a `Delivery` at its start for every mapping of its workspace with a floor: each channel's `State` is loaded from `<daemon state>/chat/delivery-<workspace>-<channel>` (a file that cannot be read stops that channel, logged as `a delivering channel's state is unreadable` with the `StateError` code), and `Watches::deliver` makes the model hand its records over. The start's read of the inboxes (`read_filings`) runs on the blocking pool and is tried again on the backoff while it fails; `Delivery` files and passes nothing before it succeeds (`an_unreadable_inbox_at_start_files_nothing_until_it_reads`). Each handover of a pump or a `begin` goes to `Delivery::hand_over`; the owner asks `poll` after every wake and runs a `File` as a task (the author named by `fill_names`, then `mail::file`), one filing in flight, and gives its verdict back. Every workspace's filings take the daemon's one filing slot (`FilingSlot`, C8: one filing at a time, `FILE_GAP` after the daemon's last filing returned, so a registry writer of another process meets free polls after every filing's hold whatever the number of workspaces; a filing still waiting for the slot when its delivery ends has filed nothing and is dropped at once, so `MAIL_END` is never spent behind another workspace's filings; `chat/watch_tests.rs`: `the_daemons_filings_take_one_slot_file_gap_apart`, `a_dropped_filing_waiting_at_the_slot_files_nothing`; `chat_mail_tests::two_workspaces_file_their_own_mail_one_filing_at_a_time`, `a_filing_waiting_behind_another_workspaces_ends_at_once_with_its_delivery`; a filing's name lookup, a Slack call of its own workspace's, runs before the slot is taken, so a slow Slack in one workspace never holds another's mail). One log line per filing carries the channel, the `ts`, its source (`live` or `pass`) and the refusal's code alone, never its sentence or any text; the start's read logs the filings it found per channel. A post filed live is not filed again after a restart, a moved hub or an emptied state folder, since every start reads the inboxes (`a_restart_after_live_filings_files_nothing_again`). A file without `mail_after` opens no delivery, reads no inbox and files nothing (`a_file_without_mail_after_reads_no_inbox_and_files_nothing`). A filing job that panics or is cancelled answers `job_failed` (logged), so the one filing in flight always returns (`a_filing_job_that_panics_still_answers_and_the_next_post_is_filed`). **Passes and the commit.** A `Pass` the delivery asks for runs as a job: the recipient is resolved first on the blocking pool (an absent one answers `Skipped` with its code, `no_row`, `ambiguous_row` or `no_live_session`, and costs no read, so the delivery owes the pass again on its backoff), then the job reads the clock for the pass's upper bound U (after the recipient's hop, not before) and calls `traverse::pass` with U and the pace; the `Passed` it returns goes to `Delivery::passed`, and one log line carries the channel, the outcome, the reads, the number of mail records, whether Slack limited the channel and the threads it called not found. A job that panics or is cancelled answers `Skipped("job_failed")` the same way a filing's answers `job_failed`, so a pass in flight always returns (`run_job`; `a_pass_job_that_panics_answers_skipped_and_the_next_pass_runs`). An absent recipient costs no read, and a live post it refused is found once by the next pass (`a_pass_with_no_recipient_reads_nothing_and_a_refused_post_is_found_once_the_row_returns`). A pass that fails keeps and hands over what it read, oldest first as a complete one does (`incomplete_recovery_keeps_its_candidates_and_reports_it`); it read the newest pages, so a later pass can file older mail after it. The pass does not ask `names_another_hub`, by decision: a deposed hub steps down within `HUB_CHECK` (a minute), which ends its delivery and its passes, a pass writes nothing, and each filing asks the hub fact first and files nothing (`other_hub`), so a second check would add a topology read per pass for a rule the step-down already gives. A wake's characterization (`comm_wake::a_chat_line_wakes_a_free_claude_row_with_the_fixed_line_alone`) proves a `#chat` line, filed through `comm.file`, wakes a free Claude row with the fixed line alone and nothing of its hostile body. A post made while the socket was down, a live post whose filing was refused, and a post another connection on the app's token took (D8's second socket) are found by the first pass after the next hello, a refusal or the 6 h sweep (`an_empty_state_folder_after_live_filings_files_nothing_twice` and its siblings run the passes against the fake's measured history). **The commit is not answered:** `Delivery` has already moved the boundary in memory, a write that fails leaves the old file, which only costs the next start reads (a stale file is safe), and nothing waits on the write, so the blocking task that calls `mail::commit` logs its failure and returns no arm to the owner; two commits of one channel are two tasks that write one temp name, so one that lands late can leave a lower boundary on disk and one can fail (a logged warning), the same stale file; commits of a channel are at least a pass's pace apart, so it takes a stalled disk. The passes are proved with the fake Slack's `History` (the pages as SlackClaw measured them): a pass over a channel of 50,000 roots reads it in at most 53 reads, moves the boundary and files a reply under a thread begun at the floor's end (`a_channel_of_50000_roots_completes_its_passes_moves_the_boundary_and_files_an_old_threads_reply`), and the start's read of the inboxes is what keeps a pass from filing again what an emptied or older state folder forgot (`a_state_file_older_than_the_inboxes_files_nothing_twice`; the unreadable-inbox case files and passes nothing until the read succeeds, then the first pass files nothing the inbox holds). **The end order.** `Chat::stop_unit` (a step-down to `NotHub` or a retirement to `Stopped`, every unit's begun at once so lifecycle's bound holds for all: `retirement_stops_every_workspace_within_its_bound`) calls its workspace's `Hub::end_mail` before `Service::stop`: the owner takes its delivery out of use, waits for the filing in flight to return (at most `MAIL_END`, 15 s: a name lookup, bounded at 10 s, the guarded append, bounded at about 3 s, and the recipient and topology reads, which have no bound of their own, so `MAIL_END` is the only bound that holds), ends its pass and the start's read (`run_job` ends its job when its task is dropped: `a_pass_in_flight_at_a_step_down_ends_with_the_delivery`; the read ends itself at its next turn once the owner's receiver is gone, which no test can tell from the abort) and answers the stop's request on a channel of its own, so an owner that is gone, or dies unanswering, ends the wait at once (`ending_a_delivery_whose_owner_is_gone_returns_at_once`), so the listener's lock, which keeps a second computer's daemon from filing, outlives the last filing (`a_step_down_returns_the_filing_in_flight_before_the_service_stops`). A daemon with no delivering channel answers at once. The retirement's bound, `RETIRE_WAIT` (1 s), is shorter than `MAIL_END`: a filing in flight that outlasts it is reported honestly, `chat` among the retirement's `incomplete`, the daemon ends regardless, the process exits at that bound and its death frees the lock (the service stops later only in a test, where the process goes on) (`a_retirement_waits_for_the_filing_in_flight_and_reports_itself_incomplete_when_that_outlasts_its_bound`). While the stop waits the phase is `Stopping`, so chat requests answer `unavailable` and the owner, parked in the wait, drains neither the socket nor the windows' snapshots; they are told when the service stops. A filing killed by the daemon's own exit is in no inbox, so the next start's read does not see it, and the first pass after that start finds and files it. `Chat::boot` takes the delivery's `Timing`; the daemon passes `Timing::PRODUCT`. **The mail jobs (`rust/backend/src/chat/mail.rs`).** Each is blocking work the owner runs off its loop, and answers what `Delivery` asks for. `recipient(rows, folder, env, now)`: of the rows whose canonical folder is the mapping's folder and whose `bound_handle` is not empty, the one Claude row, else the one Codex row (the inert anchor runs no agent, so it is neither); absent, with a fixed code, as `no_row`, `ambiguous_row` (two of the kind chosen) or `no_live_session` (the filing's own admission, `filer::admit_entry`, refuses the handle: not listed with a host, bound to another row, or a heartbeat 600 s old or more; so the recipient and the guard share one predicate); a Claude row whose session is gone is absent, never replaced by a live Codex row (`a_handle_with_no_live_session_is_absent`). `file(env, rows, folder, record)` asks `names_another_hub` first and, when it is true, does nothing else (`other_hub`: the window of the hub's move); then the recipient; then `append`, the one filing through `file_comm` from `#chat`, which names the row it expects, so a handle moved since the recipient was read is refused (`not_here`) under the registry lock and nothing is appended. `Ok` is `Verdict::Filed`; an `Err` is `Verdict::Refused`, its text what the owner logs: a fixed code, or the filing's own `code: sentence` (`file_failed` alone would not say a held lock from an unreadable registry); a Codex row gets mail and no wake. A const assertion holds `FILE_GAP` at four registry-lock polls or more. `commit(dir, workspace, channel, boundary)` makes the state folder private and writes the boundary durably; a failed write returns its code, which the owner logs before going on, and the old file stays, which is safe (it costs the next start reads). `read_filings(env)` is the start's read (D10): every inbox's `#chat` lines through messaging's `lines_from`, read back by `mail::filed_of` into one flat list, which `Delivery::start` hands to each channel's `State::merge`, which keeps its own workspace's and channel's; any fault is the `Err`, never no filings, so the owner tries again and files and passes nothing until it succeeds. **M3, `Chat::admit`, `Chat::admit_unwatch` and
   `Chat::resolve`.** `Chat::service` is private, so a call that reaches Slack or a file gets the service only from
   `admit`, which reads the registry's current entry for the row id at that moment (an exact id, never a slug) and
   refuses: no running service of the target's workspace (not the hub, no or refused `chat.toml`, no secrets, a failed, starting, stopping or
   stopped service) as `unavailable`; a removed row, a row replaced under a new id, an id that never existed, an empty
   one and a folder that no longer exists as `stale_row`; the inert anchor, and a folder the file does not map, as
   `unmapped`; a folder mapped to another workspace or channel than the request expects, or an expected channel the
   file does not hold, as `stale_mapping`. A new row in the same folder does not inherit a request that named the old
   id, and a request naming the new id works. `admit_unwatch` hands out no service and needs only the target's workspace's running one: an
   unwatch calls nothing, and refusing it for a stale row would leave the watch holding one of the bounded slots. The
   mapping is the configuration of the last load (the boot's or a reload's). Tests: `stale_row_or_mapping_cannot_post_or_fetch` and
   `no_action_is_admitted_unless_the_service_runs` prove a refusal by no service being handed out, and the backend's `server/chat_ops_tests.rs` proves it through a connection by the fake's record holding no history, replies, `chat.postMessage` or `users.info` request (the listener's own `auth.test` and `apps.connections.open` are in the record and are not counted); that `service` is private rests on its visibility and review, no test can see it (they are a
   child module). `resolve` asks the hub fact first, then the row, then the file: `NotHub` for a non-hub whatever the
   id, `stale_row` for a row that is gone, `Unmapped` for the anchor; otherwise the file's mapping in every service
   status, with `delivers` only while the mapping's workspace's service runs (starting, failed, secrets missing, stopping and stopped show
   the mapping and do not deliver) and `Invalid` for a refused or missing `chat.toml`
   (`resolve_joins_the_mapping_with_the_row_and_the_service_status`,
   `resolve_asks_the_hub_fact_first_and_the_row_before_the_file`). The op `chat.resolve` (`chat/ops.rs`) answers from
   `Chat::resolve` with one more state, after the hub fact and the row: `unconfigured` when the chat a connect would fix
   is off, judged for a mapped row by its own workspace's status and for an unmapped row only when no workspace's
   listener runs (C4, so one workspace whose tokens failed never keeps a person from pairing in another;
   `chat_setup_tests::resolve_judges_a_row_by_its_own_workspace_and_an_unmapped_row_by_whether_any_runs`); a mapped
   row's `unconfigured` names its workspace, the one whose connection failed, so the window says which and offers the
   others (`two_workspaces_from_nothing_each_project_reads_and_posts_in_its_own`); a mapped answer carries `workspace_tag` (`Api::workspace_tag`: the first label of the `auth.test` address when its host is directly under `slack.com` and the label is letters, digits and hyphen within the name's bound, else the name; kept by `Chat::tags` beside `Chat::names`, pruned with it and past its service's end, so sent on a hub of one too and while the service is not running, `chat_setup_tests::a_resolve_says_the_short_name_always_and_the_name_only_while_the_hub_serves_two`, `a_resolve_after_the_service_stopped_still_says_the_short_name`, `api_tests::the_workspace_tag_is_the_first_label_of_its_slack_address`) and `workspace_name`, its own workspace's last name from the cache `Chat::names`, only while more than one workspace is admitted, and none for a workspace admitted without a name (`chat_setup_tests::a_resolve_says_the_short_name_always_and_the_name_only_while_the_hub_serves_two`)
   (`setup::unconfigured` of the status: no `chat.toml` or no
   secrets `not_connected`, secrets the load refused `tokens_refused`, a failed start `start_failed`, a service that ended on its own `wrong_app` for an app token of another app and `tokens_refused` for a token Slack refused, `app_token_refused` or `bot_token_refused`); a refused
   `chat.toml` stays `invalid`, since a connect never rewrites it
   (`server/chat_setup_tests::resolve_says_unconfigured_for_each_reason_a_connect_fixes`, `resolve_says_why_a_service_ended`, guarantee 31). Limit: the check is at admission and holds no rows
   lock across a Slack call, so a call already made, a history page's name lookups included, is not recalled when its
   row is removed afterwards. The request ops (`chat/ops.rs`) call `admit` on the blocking pool, since it canonicalizes on the shared home (rests on review: no test can make a folder lookup slow). `chat.watch` (`chat/ops.rs`) and each snapshot attempt the watch owner makes (`chat/watch.rs`) are admitted again through `admit` when made, so a watch whose row went away is refused and its slot released; `chat.unwatch` calls `admit_unwatch`.
   **Who posts as whom (D13).** After admission, `chat.post` and `chat.post_file` (one function, `ops::may_post`) refuse two more things as `bad_request`, before any Slack call and with no wire change: a `person` post from a connection that is not a window's (`Shared.window`: the hello's role `fe` with a name), which keeps a row from posting a `Drawer` post, which is mail, to itself; and a `row` post whose `name` is not the target row's bound handle (`bound_handle`, rows', compared exactly). A refused post's code is by its kind: a person's `not_in_channel` is `not_a_member` (the token is kept) and a code that names the token (`api::refuses_the_token`: `TOKEN_REFUSALS` or `missing_scope`), which the API has already forgotten the person's token for, is `no_user_token`, as is a person's post with none held (`NoPersonToken`, unsent); a row's `not_in_channel` stays `failed`, since there it means the app is not in the channel. `chat.resolve` says nothing of the user token (a row's `sot-fe chat post` resolves its pair first and posts only when it is mapped, and a row needs only the bot token), so a hub that holds none answers every caller as it always did, and it is a person's refused post, `no_user_token`, that brings the window's Connect step (`server/chat_setup_tests::a_hub_whose_secrets_hold_no_user_token_says_so_and_posts_nothing_for_a_person`, which resolves and posts as a row's connection does). A person's `chat.post_file` from a window reads its file under the rule a row's does and is shared under the person's own user token (`chat_ops_tests::a_persons_file_post_from_a_window_goes_under_their_token_once`). The role is the client's own declaration, so any local process of the account can pass both: attribution among one account's programs, not a security boundary (channel members cannot forge `Drawer` or `Row`, guarantee 2). A row replies through `sot-fe chat post` (`agents/CLAUDE.md`). Tests: `chat_ops_tests::row_verbs_target_current_thread_and_submit_once`, and step 6 of the stage test `chat_mail_tests::with_the_window_closed_a_channel_post_becomes_marked_mail_and_the_rows_reply_reaches_its_thread`, which runs the whole path with the window closed.
   **A row's file (`chat.post_file`).** After those two refusals the daemon takes a transfer permit (`Api::transfer`, guarantee 32; `busy` at once while `MAX_TRANSFERS` are held), so no file is read into memory without one, then reads the file itself, once, on the blocking pool, before the one `Api::post_file`: the node id composed beneath the row's root by the files read resolver (`FilesMode::node_id_to_path`: `..` and absolute parts refused, links followed, so a `data/results` link to another disk posts) and opened as a regular file only (`open_regular`); then the opened file is judged, never a name: on Unix it is refused when its (device, inode) is the configuration folder's (`config_dir`) or any of its entries' (the secrets file above all), so a link, a hard link, a bind mount, a swap of a folder before the open and any spelling of the name fail alike, and a folder that exists but cannot be listed refuses every file; only the size the opened file states is read, into a buffer of that size: 0 (an empty file, or a kernel file such as `/proc/self/environ`, whose stated size is 0) is `not_a_file`, more than `MAX_CHAT_FILE` `too_large`, and a file that gives fewer bytes than it stated `not_a_file`. Not a readable regular file is `not_a_file`; each refusal is an error reply before any Slack call. The share's title and filename are the node's own base name (a link's name, not its target's). The outcome maps as a post's: `posted {file, ts?}`, `refused` (`busy` from the HTTP core, `bad_request`, `unavailable` for a client closed, or `failed`), `limited`, `unknown`, never resent. Limits: on Windows, where std has no stable file id, the opened name's canonical path is compared with the folder instead, so a hard link or a swap there reaches the secrets; entries in a subfolder of the configuration folder are not compared (the chat's files are at its top); a file on a hung network mount holds its blocking thread with no deadline of the daemon's, and the tool gives up at 120 s with exit 3 though nothing was sent (the post happens when the read returns). Rows share the daemon's account, so the rule is attribution and accident, not a security boundary: a row can read the file itself. Tests: `chat_ops_tests::a_row_posts_a_file_of_its_folder_under_its_own_handle_once` (D4's refusals, the stale row and mapping, once, `unknown` never resent, a refused first step `refused` with steps 2 and 3 never sent, a limited share `limited`), `a_file_outside_the_folder_or_of_the_config_folder_is_refused_before_slack` (the spellings, a hard link, a folder swapped for a link to the configuration folder just before the open through the test seam `ops::BEFORE_OPEN`, `/proc/self/environ` on Linux, the bound; a link to a file of another name posted under the link's name), `a_third_file_post_at_once_is_busy_before_its_file_is_read`, and goal 1's `chat_mail_tests::a_rows_figure_reaches_its_thread_once` (the three steps once, the bytes unauthorized, the share read back as the row's and not mail). The link, hard-link, swap and FIFO cases run on Unix only. `chat.file` is admitted the same way and calls `Api::fetch_file` once, which takes its own transfer permit (guarantee 33), so the daemon takes none; the picture's bytes are the reply's blob (`server::chat_ops_tests::a_file_reply_carries_its_bytes_as_its_blob`).
   The listener's own calls (`auth.test` at start, `apps.connections.open` for each socket) are Slack traffic made with no admission: they name no row and act for no request, so M3 governs only what a request names; the listener makes no name lookups. A row made after the start in a mapped folder is admitted at its first action (`admit` and `resolve` read the registry's current
   entry), and a mapping to a folder no row holds refuses nothing (`a_mapped_folder_with_no_row_at_start_leaves_the_other_projects_mapped`,
   `a_row_made_after_the_start_in_a_mapped_folder_is_admitted`). A second daemon of the account
   on a home that names the same hub reads the files like the first and is `Held` by C14's lock. Retirement: lifecycle
   closes admission (the chat has none yet: a handler's `admit` is `unavailable` once the stop begins), then
   `request_stop` spawns `Service::stop(500 ms)` on the daemon's runtime (a start still under way is aborted;
   `retiring_a_start_under_way_drops_its_future`, and `a_start_that_finishes_as_retirement_arrives_is_stopped_at_once`
   for a service made as retirement arrives, each failing at a 10 s bound with a message naming the rule), and
   `wait_retired` waits for the stopped state; lifecycle's 1 s bound cancels no future, so a stop that outlasts it is
   reported incomplete and the daemon ends regardless. Limits: the Windows spellings (drive-letter case, separators)
   rest on canonicalization and are compiled, not run, here; the running-listener paths are proved with a test
   listener, since `Service::start` reaches Slack only (the backend's connection tests reach the fake through `Service::start_at`; the service's own stop is
   guarantee 22's); a file's permissions are not checked here; the attachment bound is B4's.
22. **One workspace has one listener, and its lock lives exactly as long as the listener.** `Service::start(workspace,
   credentials, http, dir, transfers)` takes the workspace's lock first, then reads `auth.test` (its `team` kept as the
   workspace's name, `Service::workspace_name`), then asks `bots.info` for the bot's app (its
   `bot_id`; the answer's `bot.app_id`, an id, is `Identity.app_id`, which the listener holds every frame to, guarantee
   17, and with its `bot.name`, read as the workspace's name is, it is `Service::app`, which the daemon's `chat.workspaces`
   carries as `app_id` and `app_name` so a window can open that Slack app's own page and name it:
   `api_tests::the_bots_app_is_read_at_start_and_a_failure_leaves_it_unknown`; unmeasured whether Slack's name for the
   bot is the name its messages show or the app's name in the person's list of apps, which an app made from the setup's
   manifest gives alike), then opens the socket. `bots.info`'s failure, whatever its
   code, ends nothing and leaves the app and its name unknown, so no frame's app is checked for that service's life. `Service::learn_app()` asks
   again while the app is unknown (one `Api::bot_app`, a read under the service's own bot token and the read rules,
   so within `READ_DEADLINE`; a refusal that names the token ends the service as any bot-token call's does) and keeps an
   answer for `Service::app` from then on, asking nothing once it is known; a failure keeps nothing, so the next call
   asks again; the listener's check stays off, as the start left it
   (`service_tests::a_bot_token_refusal_ends_the_service_and_a_missing_scope_does_not`: an app the start told is not
   asked for again, and one Slack does not tell is asked for at each call, nothing kept). The daemon's connect calls it
   under the setup lock (guarantee 31). After `bots.info` and before the socket opens, the start checks the person's user
   token once and keeps the account it names (guarantee 12). `Service::app_unchecked()` says why the start's ask failed with the failure's `ApiError::code` (`no_identity` when
   `auth.test` named no bot, asked nothing) for the daemon to log (PS8: a wrong premise costs the check, never a
   working chat); a second service for the
   workspace is `ServiceError::Held` before any socket opens or any call is made. The lock is platform's `lock_supervisor`
   (a kernel `flock`, close-on-exec) on `<dir>/chat-<workspace>.lock`, a name built from the validated workspace id alone,
   holding no secret; `dir` is a private folder the caller supplies and owns (not checked here); the daemon's is the comm folder's `chat/`, so
   every daemon that files into those inboxes takes the same lock and one listener runs per comm folder
   (`two_daemons_on_one_comm_folder_run_one_listener`). The lock is moved into the
   listener's task (`Socket::launch`'s `held` argument), so it is released when the task's future is dropped, after its last poll: at a
   normal end, at a `stop` that timed out and aborted (the abort is awaited first), and at a drop without `stop` (the
   abort, not an await). A killed holder releases it with its descriptor, a child born later does not inherit it, and
   `start` after `stop` in one process is admitted. **A service ends on its own, for good**, at the first of: its
   listener's `wrong_app` (guarantee 17) or `app_token_refused` (guarantee 20), or a bot-token call (a read, a row's post,
   a join, a delete, a row's file step) Slack answers with a code of `api::TOKEN_REFUSALS` in its body (`bot_token_refused`, premise
   PS11, guarantee 20; `missing_scope`, every other code, a bare HTTP status such as 401 or 403, a person's token refused
   (guarantee 12) and `bots.info` end nothing). `Service::ended()` is that
   first code. An ended service answers as a stopped one: `api()` is `Stopped`, every handle `Closed`, its `Watches`
   reads every channel `Needed`, `wait` answers `Stopped` (one in flight is woken), `take` gives nothing and `watches`
   none; its status is `Stopping` until the listener's task is gone and `Stopped` after, and the lock is released with
   the task, so a second service of the workspace starts. A client closed by a stop answers `Closed`, which is no end.
   The claim is the one arbiter: a stop marks it first, under the phase lock, and an end sets its code only when its
   swap of the claim is the first to end it, so a stop begun first leaves `ended()` `None` and a second end never
   replaces the first. The crate logs nothing: the codes are values the daemon logs (the owner's end and `ensure_owner` read `ended()`, the boot's task `app_unchecked()`, guarantee 21). Notes, not fixed:
   `app_unchecked`'s code is `ApiError::code`, so every Slack refusal of `bots.info` reads `slack` and the daemon's log
   cannot tell `missing_scope` (no `users:read`) from another; and `End` and the codes live in `service.rs`, which
   `api.rs` and `socket.rs` now import while `service.rs` imports them, a module cycle where `service` was the top (an
   `end.rs` would undo it). A token whose `auth.test` names another workspace is
   `Api(wrong_workspace)` before serving, and the lock is released. `stop(within)` is bounded and final: the signal, a join
   within `within`, then abort and await; a second call returns at once, and `api()` is `Stopped` and every handle already taken answers `Closed` (the API itself is closed, before the socket is
   signaled) from the moment a stop begins; only the call that began the stop waits for the listener, any other returns at once;
   a request already in flight (including `apps.connections.open`, whose ticket nobody connects with) runs to its own deadline. `status()` is `Running { socket, gap }` (the socket's `Status`; `gap` is true after any hello until `Watches::reconcile` clears it through `Service::reconciled`; `Service::gap` is a status read; `Watches` takes the events, answers `loaded`, clears through `reconcile` and waits, and all of them answer nothing once a stop has begun; a `wait` already in flight is woken by the stop and answers `Stopped`),
   `Stopping` or `Stopped`. A service holds four things: the workspace lock, its phase, the API's closed state (set when a stop begins, never cleared, seen by every handle), and the claim that makes `Service::watches` give one `Watches`: free, held while that `Watches` lives, and ended when a stop begins (or the service is dropped), which is never undone, so a stopped service gives none and its `Watches` reads it. A stop whose caller stops waiting (its future is dropped, as lifecycle's 1 s retirement bound does) leaves that service at `Stopping` for good, not `Stopped`: every handle answers `Closed` and the task is aborted, so the lock frees when the runtime drops the task and a `start` right after may wait platform's short retry; nothing may poll for `Stopped` after cancelling. A service refused or never started has no value, its state is `start`'s error. The error codes are
   the existing ones plus `held`, `lock`, `stopped`, and `closed`, which a handle answers once its service has begun to stop. Limits: a second computer sharing the home over NFSv4.2, where `flock` is
   a byte-range lock on the server: measured, a lock held on one computer refused `flock -n` on another, and a holder
   killed with `kill -9` freed it for a second computer on its first try, 0.23 s after the kill; a lost computer is not
   measured and rests on the NFS lease (120 s on the lab's mounts), so its lock should free within about two minutes; a
   holder cut off but still running does not learn its lock was lost, so a hub moved during a cut longer than the lease may
   file one more message from the one filing it had in flight, and every filing
   reads the moved topology first and files nothing. A mount that does not support locks is not measured, and Windows is `LockFileEx` with no cross-computer
   claim. A comm folder outside the shared home gives per-computer exclusion only. A duplicate app id across different
   workspace ids is not detected; an app token of another app than the bot token's is refused at a window's
   connect when Slack tells both apps (guarantee 34), and otherwise detected by the listener at the first `hello` or
   envelope that names its app (guarantee 17), not at the start. A
   mutation or name lookup begun before `stop` runs to its own deadline (guarantees 7, 12, 16). The service's `stop` bound
   is the caller's; the daemon's retirement of in-process services allows 1 s (`lifecycle`), and a `within` over that is
   reported incomplete there, with the lock released by the process's end.

23. **Watching cannot lose the snapshot/event overlap silently (M5).** `Watches` is a model with no task and no call,
   one per `Service`, made by `Service::watches`, which gives none while another is alive (a second would find the events already taken by the first and hold stale content as `Complete`), and a `Watches` reads only the events of the service that made it; its caller
   (the wire and daemon landings; until then the tests) feeds it the socket's events (`pump(&service)`, which takes
   and applies them) and each snapshot's answer. A channel is registered (`watch`) before its snapshot is begun (`begin`,
   which returns a ticket), so no event falls between them. While the snapshot is pending, live changes go into an
   overlay of at most 128, applied after the snapshot in order: an edit or delete seen live wins over the snapshot's
   older content, a message the snapshot lacks is kept, and a new message never replaces one held. An edit of a message
   not held is never added (it rests on the socket delivering a message's new event before its edits, which B2e
   checks against Slack; it is older than the page; a newer one missed would have been a gap), and a delete of one
   never held is a no-op. An overlay past its bound is dropped and its snapshot refused (`Resync`, the channel `Needed`,
   nothing kept from it). Every gap, every hello included, makes every complete watch `Needed`, and a snapshot is
   accepted only when no gap newer than the one known when it began has been seen, so a gap latched while one is
   pending, or a second during a resync, refuses it. A gap's identity is a process-wide sequence number (`Socket`),
   so no two gaps are equal and the model's order by number is total. A snapshot that
   fails or whose service stopped (`failed`) leaves a new one owed. An answer whose ticket is not the channel's pending
   one (unwatched, watched again, begun again) is `Stale` and changes nothing. The socket's gap is cleared
   (`reconcile(&service)`) only when every watch that exists is `Complete`, hence resynced from a
   snapshot begun after that gap was read, and the socket refuses it when anything was lost since; with nothing watched
   it clears at once. Every event taken from the socket is handed back whole by the `pump` or `begin` that took it (`Arrived`, `#[must_use]`: a new
   record of any channel, root or reply, any origin, an edit, a delete), once for each time the socket gives it, in take order
   (not `ts` order), with the highest gap number seen, which only rises. The model keeps no list of channels for the
   handover and no copy of it, so none outgrows one take (the socket's own 256 events), and each receiver skips what is not
   its own (`Delivery` the channels it does not deliver, the counter those it does not count); a stopped service hands
   nothing over because `Service::take` returns nothing once a stop has begun. The delivering channels' 32 is the
   configuration's refusal alone (`TooManyDelivering`). One total order on timestamps
   (`normalize::ts_key`, also `Bounds`'): numeric on the validated form, so `9.000000` precedes `10.000000` and
   `007.000000` is `7.000000`, one message. Bounds: 32 channels, 100 messages a channel (the oldest leave), 128 overlay
   changes, a channel id of at most 64 characters; the worst case is 32 x (100 + 128) x 32 KiB, about 228 MiB. Limits:
   "complete" is the latest page of history (at most 20 messages, `Page`) plus every change since, never older
   messages; the model holds top-level messages of its channel only, so a thread reply, a thread broadcast included, is
   neither kept from a snapshot nor applied live (a parent's reply count is not tracked); a snapshot nobody answers
   leaves its channel `Pending`, so the caller answers every ticket with `loaded` or `failed`; one watch that can never
   complete (a channel the bot cannot read) keeps the gap, so the caller unwatches it; a gap newer than the model's,
   not yet synced, is seen at the next pump, which the gap's own wake calls.
   **A snapshot's order is not the caller's.** `Watches::begin(channel, &service)` takes the events pending in the
   socket and the gap in force under one lock (`Socket::take`), syncs the gap, applies the events to the channels and
   only then marks the channel pending, so an event queued before the snapshot never wins over it (applied after
   `begin` it would, and the model cannot tell a queued old event from a live one). `loaded(.., &service)` reads
   the service's gap as the answer arrives and syncs it, so a loss after the take, a burst included, refuses the snapshot (`Resync`) and
   the gap does not clear; the loss is one before the answer arrives, and a later one is seen at the next pump (the wake
   it owes) and leaves `reconcile` refused. The model's gap moves forward only, by the process-wide number: a value read
   before a newer one was seen, handed in after, is ignored, so no ordering of tasks on one `Watches` rolls it back. `take` is the one way events leave the socket in the product (`Socket::next` is
   test-only), and it is crate-private with `Taken`, taking the `Watches` that asks: the callers are `Watches::pump` and `begin`, which take and apply
   in one call under the `Watches`' exclusive borrow, so a `Taken` is never held across a lock or an await, and no two
   readers can apply an older event after a newer one. `Watches::wait(&service, within)` is the pump's wake: `Wake::Look` (an event queued or a gap latched, or anything still queued; may be spurious; nothing leaves) means pump, `Idle` a bound with nothing to take, and `Stopped` that the service is no longer running (a wait in flight included, and every wait after) or is not this `Watches`' own, so a loop ends there and never spins. It takes `&mut self`, so with one `Watches` per service one wait is ever in flight and no second waiter can take the wake; a daemon that shares the `Watches` behind a lock must not hold it across the wait, so one task owns it (`sotd`'s is `chat/watch.rs`'s owner) and `select!`s the wait against its commands (cancelling a wait loses no wake). A stop is read from the claim, not from a call: once the service's stop has begun, `state` reports every channel `Needed` whatever the `Watches` is called against or never called against, `begin` gives no ticket, `loaded` is `Stale` and `reconcile` false, so a kept `Watches` never serves a stopped service's content as complete (`messages` still shows what was held). `loaded` and `reconcile` take the service, so a `Watches` answers with and clears only its own service's gap (`loaded` on another's is `Stale`; gap numbers are process-wide, so another's is never cleared). The design rests on Slack's history, read after the take, already holding every event the socket delivered
   before it (B2e checks this against Slack): a queued event is discarded for the snapshot, and a lagging history would
   drop an edit.

24. **A channel's message becomes one bounded, marked mail body, read back by one reader, and only people's posts are
   mail.** `mail::body(record, owner)` is pure and returns at most `MAX_MAIL` (12,000) bytes for every record this crate builds, which is
   within the record's own limits (a hand-built record with fields past them can exceed it). What a poll prints of a body, and why one chat mail is always printed whole, is messaging's
   contract (its "Reading", which holds the arithmetic; the worst case is pinned by
   `poll_tests::a_chat_mail_at_its_worst_is_printed_whole_and_none_is_starved`). Its first line starts `[chat] `, names the role first (`a channel member`, or `the
   chat drawer` for a `Drawer` post, which only an older daemon made, as the app, for a window) and then the author's id and quoted name, the channel (`#<name> (<id>)` when the filing holds the channel's name, else its
   id alone: `mail::body(record, owner, name)`; the daemon's filing job passes `Api::cached_name` of the channel, a read of
   the name cache that holds every mapped channel's name once the service's start has looked them up (guarantee 21), so a
   filing makes no call for it, and the name passes the quoted escape, `"`, `(`, `)`, `,` and every `unsafe_char` hidden, so it
   cannot close its place in the line; a body within `MAX_MAIL` is still within it, the fit measuring the name) and
   `at the top level` or `in the thread of <ts>`, and says that lines starting `| ` are the channel's words, not the
   user's. **A member's post whose author id is `owner`, the Slack id of the user token this chat holds
   (guarantee 12), reads instead `[chat] From your user's Slack account (id U…, shown as "…") in channel C…, at the top
   level.` (or `in the thread of <ts>`) `Lines starting "| " are your user's words, posted in Slack.`; the words are fixed
   text of the code and every field still passes through the escape.** The mark is decided by the author's id alone,
   compared exactly with `owner`: a shown name, a name or a text that holds the mark's words, an empty or absent `owner`
   and an author with no id mark nothing, and a post of any other origin is never marked (a `Drawer` post keeps its
   role). Every other post reads byte for byte as it did before the mark, a post whose channel name is not held included. `filed_of` reads both forms (it reads
   the second line and the `[chat] ` start only), so the start's read of the inboxes knows every filing, older ones
   included (`mail_tests::a_post_is_the_users_by_its_authors_slack_id_alone`,
   `only_a_members_post_is_marked_and_a_bot_is_never_mail`, `filed_of_reads_a_marked_body_and_the_bound_holds_for_it`).
   The daemon passes `Api::person_id` as it is when the filing is made, inside the filing slot (`backend/src/chat/watch.rs`,
   `file_job`), so a post filed after a restart, a recovered post of a pass included, is marked by the id the restarted
   service holds (`chat_mail_tests::a_post_a_pass_recovers_is_marked_by_the_account_the_service_holds`), and a filing
   already made keeps the words it was made with; a token forgotten while a filing waited marks nothing
   (`chat_mail_tests::a_token_forgotten_while_a_filing_waited_marks_nothing`), and a live post by the account is marked
   (`chat_mail_tests::a_post_by_the_user_tokens_account_is_filed_as_the_users_own`). **The mark is only words in an
   inbox.** Against channel members and against mail sent through the commands or the op it holds because no such mail
   can carry them: the op `comm.file`, a linked daemon's offer and `sotd comm send` refuse a sender that is no handle, so
   `#chat` is the chat's own in-process filing alone, and a poll prints the sender in a start line as the filing's, with every
   later line of a text behind `> ` (messaging's contract, "Sending" and "Reading", which also say that a sender's first
   line can hold text shaped like a header after its own sender); the session skills honor the mark only on a poll start
   line `[<ts>] [#chat:daemon] [chat] From your user's Slack account`, treat it as the person's own request and act on it as
   on the same words typed in their pane, with four exceptions that still take their word in the pane and never a post:
   anything that cannot be undone, reading a token or credential file, changing settings or permissions, and reopening an
   action they refused in the pane. A process of
   the account that writes the comm folder (appends an inbox line by hand, or makes a registry key and a self file)
   can write any line, as it can post as the person (guarantee 12); nothing here defends against it. Limits: the mark
   says which Slack account posted, not who held the phone and not which program: any post made under the user token
   that carries no `bot_id` is marked, the hub's own person posts (guarantee 12's same-account boundary) and any other
   app the person let post as them included (`normalize` reads `bot_id`, never `app_id`; whether Slack sets `bot_id` on
   a post made with a user token is the open premise of `CHAT-OWNER-MARK-NOT-SEEN-LIVE`); with several workspaces on one
   hub each workspace's mark follows the account whose user token that workspace holds; a user token of another person
   pasted at the connect marks that person (guarantee 12 notes that such a token passes the connect); a start whose
   `auth.test` under the user token did not answer (the transport, or Slack's own state) marks nobody until that
   workspace's service starts again, which a reload that keeps the plan does not do, and nothing is logged, so an
   owner's post filed in that time stays unmarked for good (each post is filed once); a filing in flight when its
   service ends on its own (`wrong_app`, `bot_token_refused`) reads the service as stopped and goes unmarked; a user
   token the hub does not hold marks nobody; a daemon not yet restarted after an install, or an older one on a computer
   of the shared home that appends to the folder itself, still accepts the old sender through the op, while the skills
   already honor the mark. The start's and the filing's own limits above fail to unmarked mail, never to a mark that was not earned. Its second line is `ts=<ts> thread=<ts> channel=<id> workspace=<id>`, ending ` cut` when the record's
   `truncated`, `omitted` or `files_omitted` is set or the mail dropped any text or file, so ` cut` says that
   something is missing, whatever the reason. Then each line of the text, an empty one included, behind `| `, then
   one `file:` line a file (name, MIME type, size, `not fetched`; a file's bytes are never fetched here) and
   `and <n> more files` for the files the record itself left out (past the eighth, or an entry that could not be
   summarized) and any that did not fit. The text is read once through wire's
   `text_segments` (tokens and words decoded, a token shown as Slack sent it, `\r\n` as `\n`). **Every field taken from
   the record passes through one escape**: each character wire's `unsafe_char` lists (every control, so a lone CR and
   what a terminal acts on, and the format characters it names: U+2028 and U+2029, direction marks and the zero-width
   and joiner marks) is shown as `<U+XXXX>`, and in the quoted name, a file name and a MIME
   type so are `"`, `(`, `)` and `,`; so no post can forge a poll line, a header, a file line, a ts line or a wake line,
   close its quote, pose as a role, or reach a terminal as a control character. Over the bound the files that cannot fit
   beside the header become the count (each file count is measured with the mark it will carry, so a body that fits
   shows every file and none passes the bound), then the text is cut once, after escaping, to the longest prefix that
   fits (never inside a character or an escape). Files come before text because a file line is bounded and the only
   place an attachment's name, type and size appear, while a cut text keeps its first part. Limit: tag characters (the U+E0000 block), U+00AD and U+180E are not in
   `unsafe_char` and pass through, so a body can carry text a person reading it does not see
   (`PAGE-REPLY-UNSAFE-CHAR-PARTIAL`, wire's). `mail::filed_of(body)` reads the workspace, channel and `ts` of a body from its first
   two lines alone, in exactly the form `body` writes, each id as `config` reads one (`config::is_slack_id`: a capital letter, then capitals
   and digits, at most 32, so a record whose ids are not Slack's is never read back); a line of the text is behind
   `| ` and is never the second line, so a post cannot forge a filing. `mail::is_mail(record, mail_after)` is true for
   origin `Member` or `Drawer` with both `ts` and `thread_ts` after `mail_after` (`ts_key` order); a row's own post, a
   bot's and another app's are never mail, and a reply in a thread begun at or before `mail_after` is not. Limits: an
   edit or a delete is not told by the record, so the caller (the watch model) hands over new records only; a name,
   a file name or a MIME type is shown as the escape leaves it, so a hostile name is readable only as `<U+XXXX>` marks
   inside its quotes; nothing here logs, files, or reads a clock.
   **A session's read of its channel is one line a message, built by the same escape** (`mail::read_lines(page, thread)`,
   pure, over a `ScanPage`; the op that calls it is guarantee 37's). A line is
   `<ts> <where> <who> "<name>" files=<files> | <first words>`, oldest first by `ts_key`. `where` is `top` (then
   ` replies=<n>` when the record counts replies) or `reply thread=<ts>`. `who` is read from the record's origin alone, never
   from its text or name: `session` (`Row`), `person` (`Member`), `app` (`Bot`: this project's app with no session's name
   on it, or another app, which a read cannot tell apart), `drawer` and `other`. The name is cut at 40 characters, each file
   is `<id>:"<name>"` with the id cut at 32 and the name at 40, at most four are named and the rest counted as `+<n>` (the
   record's own `files_omitted` included), and `none` stands for no file; the words are the text through wire's
   `text_segments` (as the mail body's are) with every run of whitespace, line breaks and U+2028, U+2029 and NEL included,
   made one space, cut at 100 characters; every cut is marked `...` (a record that cut its own text is marked too). A record
   that is `omitted` ends ` unreadable` in place of `| ` and its words, and a text with no words ends `|`. Every field
   passes the one `esc` (names, ids and file names quoted, so `"`, `(`, `)` and `,` are hidden too, and `|`, which the mail body leaves, so the first ` | ` of a line is its bar and never inside a name), so a line is one
   line, starts with its own `ts`, holds no character `unsafe_char` lists, and holds no word of the channel before its
   `| `; a text that is itself a whole line of the read survives only after that `| `
   (`mail_tests::no_channel_text_or_name_poses_as_a_line_of_the_read`,
   `a_read_line_names_the_message_its_author_and_its_files_then_its_first_words`). A line is under 3.6 KB at its worst
   (`the_worst_read_line_fits_its_bound`, against wire's `MAX_READ_LINE`, 4096). A channel read (`thread` false) also lists,
   in its place by `ts`, one `<ts> top not-shown newest-reply=<ts>` line for each message Slack listed with replies that is
   no record of the page, most often a deleted parent whose thread still has replies; a thread read lists none
   (`a_read_lists_a_hidden_thread_parent_in_its_place_and_a_thread_read_lists_none`). Limit: the words after `| ` can
   look like fields of a line (`1700000000.000100 session "x"`), and never stand at a line's start.

25. **A delivering channel's boundary is one small file, its filed set is in memory, and the boundary is never taken from a
   filing.** `state::path(dir, workspace, channel)` names `delivery-<workspace>-<channel>` in the caller's folder from two
   `is_slack_id` ids alone (any other id is `BadId`, so no raw configuration string reaches a path). The file is one `Ts`
   and its line end, exactly (`encode`, `decode`: a missing line end, a second line, an empty or non-`Ts` line is
   `Unreadable`), written whole by `state::write` through platform's `write_durable` (no temporary file of this crate's)
   and read by `State::load` through `read_regular` at no more than 4 KiB. `load` answers the later of the file's boundary
   and the channel's `floor` (passed in; `ts_key` order), a missing file is the floor, and any other failure to read (a
   refused file, a directory, a FIFO, over 4 KiB, not UTF-8, not one `Ts`) is `Unreadable`, never read as missing, so the
   caller stops that channel. `State::commit(to)` never lowers the boundary and drops every filing at or below it. The
   filed set is held in memory only: `merge` takes the filings the caller read back from the inboxes (`filed_of`) that
   name this workspace and channel and lie above the boundary, `insert` takes one that returned `filed`, and
   `contains(ts)` is true for every `ts` at or below the boundary (below it every post was filed or passed) and, above
   it, for every one held, so a caller has one check. **The bound is soft:** `MAX_FILED` (100,000) never drops a
   filing above the boundary, because a dropped filing would be filed again by the next pass and the start's read holds
   those lines in memory already; `merge` and `insert` return true once, when a call takes the set past it, so the caller
   logs it. No filing moves the boundary. Limits: `load`, `write`, `merge` and `insert` do no logging, and the folder, the
   inbox reads and the clock are the caller's; a link at the file's name is followed on read, as `read_regular` does (a
   link to nothing reads as missing, and a link to another file gives that file's boundary), which takes this account's
   own hand in a private folder; a write that fails leaves the in-memory boundary where `commit` put it, so the caller
   writes `boundary()` again; `read_regular` ends a FIFO's wait only, as its guarantee says.
26. **A pass walks one channel back from its upper bound to its floor, and each thread with a reply after the
   boundary back to the boundary, in fresh reads, and files and commits nothing.**
   `traverse::pass(api, order, upper, pace)` takes an `Order` (a snapshot of the channel's `State`, its floor, and the
   greatest `ts` the delivery was handed for it before the first read), the pass's upper bound U (the caller's clock,
   passed in) and the pace between reads, and returns `Passed { horizon, mail, outcome, reads, limited, skipped }`. Every read is
   `Api::scan` at 999 with `oldest` = the floor, and `latest` = U on the first read and the oldest raw `ts` of the page
   before on each next one (the walk guarantee 11 records with its measurements), so a page of joins or tombstones moves it
   too. It ends at the first page that says `has_more: false`, full or not, never at an empty read after it, and reads on
   past a short page that says more is behind it (`has_more` decides, not the count). A page that does not lower `latest`
   ends the pass `ReadFailed` instead of reading it again. After each channel page, every parent on it (whatever its
   subtype, a tombstone included) whose `latest_reply` is after the boundary has its thread read, when the boundary is
   below U: `Api::scan` of the thread at 999 with `oldest` = the boundary and `latest` = U on the first read and the
   oldest raw `ts` of the page's replies on each next one, the parent, which a replies page holds on top of its limit and
   alone on the otherwise empty last one, never the next `latest` (the walk guarantee 11 records, measured at limits 2
   and 999 and with posts arriving). A thread ends at its first page with `has_more: false`, as the channel does, and a
   thread page that says more and lowers nothing is `ReadFailed`. A thread read is a read of the pass in every rule here:
   paced by `pace`, counted by `MAX_PASS_READS`, halved and made again when too large or slow, a 429 or `ratelimited`
   ending the pass `RateLimited`, any other failure `ReadFailed`, `is_limited` ending nothing. One answer is no failure on
   a thread read: Slack's `thread_not_found` reads as an empty thread, the walk goes on to the next parent, the pass can
   still end `Complete`, and `skipped` counts each such read. A channel read's `thread_not_found` is no special case (it
   ends the pass `ReadFailed`). A reply under a thread Slack calls not found is never read, which loses nothing that
   could be read; whether Slack serves a deleted parent's thread is unmeasured, so the rule's firing is not shown
   (docs/defects.md: CHAT-DELETED-PARENT-THREAD-UNSERVED, closed). The records of a thread join the one candidate set,
   one record a `ts`: a broadcast reply, which the channel and its thread both list, is one candidate.
   `is_limited` is information only (`Passed.limited`): it ends
   nothing and fails nothing, so Slack's plan horizon is the walk's own bound. A page that passes its response bound
   (`TooLarge`) or the read deadline (`Timeout`) halves the limit, down to 1, and is read again for the rest of the pass;
   at 1 it is `ReadFailed`. Reads are at least `pace` apart, the halved ones included, and no read waits out a
   `Retry-After`: a 429 or `ratelimited` ends the pass `RateLimited` with the wait. `mail` is every record `mail::is_mail`
   accepts against the floor, above the boundary and not `State::contains`, deduplicated by `ts`, oldest first, bounded
   while it streams at `MAX_PASS_MAIL` (200) after the filed set has removed what it holds; one more than that ends
   `Truncated` instead of `Complete`. `horizon` is the lesser of U and (the greatest of `Order.seen` and the first page's
   `ts` and `latest_reply` values, less `MARGIN`, 2 s), and never below the boundary, which wins when it is above U. It
   is fixed from the first page alone, so a later page's `latest_reply` never raises it: a clock running ahead of Slack's
   is safe, since a post made during the walk below U, which no later (older) read can reach, is then never passed by
   the commit. It is the most the boundary may move to; the newest posts lie above it unless U caps it, and are returned
   as `mail` either way. A parent's `latest_reply` was measured above the read's own `latest` (by a fraction of a second),
   which the margin covers and the cap at U covers beyond it. `MAX_PASS_READS` (10,000) ends a runaway pass `TooLong`; a
   closed client is `Stopped`. Every outcome but `Complete` and `Truncated` commits nothing, and keeps the mail already
   read, the threads read so far included. **A `Complete` pass has read the channel from its floor to U and the thread of
   every parent in it whose `latest_reply` is after the boundary, so a caller may commit the boundary to `horizon` from
   it; from a `Truncated` pass, only as far as the mail it handed over was filed.** `Truncated` hands over the oldest
   `MAX_PASS_MAIL` records, so mail past the cap at or below `horizon` is not in `mail`, and a commit to `horizon`
   would put it at or below the boundary for good (the caller's rule, delivery's). What a `Complete` pass can miss, and
   what the horizon can then rise over, is a reply under a parent Slack's plan hides: no page returns that parent, so
   its thread is never read (whether such a thread can be replied in, or its replies read, was not measured). A reply
   under a parent at or below the floor is not a miss: it is not mail (`mail::is_mail` needs the thread's parent after
   the floor). A reply above `horizon` is not passed by a commit, so one made after its thread was read, or above U,
   is left to a later pass or the live event; and a parent whose newest reply is at or below the boundary has no reply
   to read. A read the pass cannot make ends it incomplete rather than passing over a reply.
   Limits: a full page of 999 with more behind it, of history or of a thread (no measured channel held more than 999, no
   measured thread held more than a few replies), is inferred to be the newest 999; a daemon clock behind Slack's by d
   leaves a post made while the socket was down in the last d before the pass to the next pass; a visibility window
   shorter than the gap between a post's `ts` and the next read was not resolved by the measurement (the margin is its
   reserve); a limit halved by one slow read stays halved for the pass, and a path that accepts requests and never
   answers costs about ten deadlines before `ReadFailed`, on every pass; each parent with a new reply costs a read at
   least, which `MAX_PASS_READS` bounds (`TooLong`); the first read of a pass is not paced against the pass before,
   which is the caller's.
27. **A post is filed once, by one queue, one filing at a time; a pass is owed on a schedule; and the boundary moves only as
   far as filings returned.** `Delivery` is pure: `now` is passed in, and it reads no clock, calls no file and owns no
   thread or channel; the daemon's owner asks `poll(now)`, runs what it answers and gives the result back (`filed`,
   `passed`, `pass_skipped`). `Delivery::new(timing, now, channels)` takes each delivering channel's `State` and floor and
   a `Timing` (`read_pace`, `sweep`, `backoff_first`, `backoff_max`; `Timing::PRODUCT` is 1.5 s, 6 h, 30 s, 10 min, and a
   test shortens them); `start(filings)` takes the filings the start's read of the inboxes found (merged into each set,
   `State::merge`), and until it is called `poll` answers `Idle`, so nothing is filed or passed first. `hand_over(Arrived)`
   takes each new record and the gap number (which only rises): a channel that is not delivering is ignored, the greatest
   `ts` taken for a channel, of any origin and in any order, is kept for its pass (`Order.seen`), and anything
   `mail::is_mail` refuses against the channel's floor goes no further. A mail record enters the one queue, keyed by
   channel and `ts`, only when it is not settled (`State::contains`: at or below the boundary, or held in the set), not
   queued and not in flight, so a post taken twice, live or from a pass, in either order or out of `ts` order, is queued
   once. The queue is first in, first out and holds at most `MAX_QUEUED` (512) records of all channels; a live record is
   also not queued while its channel's set holds `MAX_FILED` filings, whereas a pass's candidates are queued whatever the
   set holds (their commit prunes it, so a full set is drained by its owed pass). A live record that is not queued for
   either reason, and one with `omitted` set (its content was not read: its copy from history is the one to file; owes
   nothing if it is already settled), is not filed and owes its channel a pass (the owner sees it as `poll` answering `Pass`). `poll` answers, in this
   order: `Commit` when a returned pass has settled; `File` for the oldest queued record that is still not settled (the
   check runs again as it is issued, so a filing the start's read settled after it entered is dropped unissued), only while
   none is in flight and `FILE_GAP` (200 ms) has passed since the last filing returned, whatever its verdict; `Pass` for
   the channel whose pass is due, when none is running; otherwise `Idle`, with the instant to ask again. A pass is due
   when a gap number above the one the channel's last completed pass began at has been seen (the first hello owes each
   channel its start's pass, and one gap owes one pass), when a filing was refused, a live record dropped or omitted, or
   a `Truncated` pass completed, or by the sweep, `Timing.sweep` after the channel's last completed pass whatever
   happened, and never before the channel's own backoff has run or before `read_pace` after the last pass's result, whichever
   channel's (the first read of a pass is not paced against the pass before, which is this). A `Pass` carries the channel's `Order` and the pace; the
   caller resolves the recipient first and reads the clock for the pass's upper bound, and an absent recipient is
   `pass_skipped`, which reads nothing and owes that channel's pass again on its backoff. A `ts` joins the set only when its
   filing returns `Verdict::Filed`; `Refused` (any reason it was not appended: no row, an ambiguous one, a moved handle, a
   topology that names another computer) owes the channel a pass, leaves the rest of the queue and does not retry the
   post (it is out of the queue, so only a pass or another event finds it). `filed` and `start` return true when a set
   went past `MAX_FILED`, so the caller logs it. **A pass's result** (`passed`): its mail joins the queue whatever the
   outcome. A `Complete` or `Truncated` one is completed (the channel's gap number and sweep clock move, and the backoff
   resets once its commit is clean); any other outcome (`ReadFailed`, `RateLimited`, `TooLong`, `Stopped`) commits nothing
   and owes the channel another pass after its own backoff, which starts at `backoff_first`, doubles with each failure
   (a failed pass, a skipped one, a pass whose commit left a candidate unfiled) to `backoff_max`, and is at least a
   `RateLimited` pass's `Retry-After`; it is the channel's alone, so a channel whose passes always fail or are
   skipped (no row, a thread Slack will not serve) delays none other. **The commit** is one rule, made once every queued or in-flight record of the channel at or below
   the limit, the pass's candidates among them, has returned (a candidate already filed counts as filed; one queued or in flight counts only
   when its filing returns `Filed`, and the boundary never reaches a `ts` still pending, which the recheck at issue would
   drop): the limit is the pass's `horizon`, or for a `Truncated` pass the lesser of `horizon` and its last candidate,
   since it handed over only its oldest; then, among the candidates at or below the limit, all filed moves the boundary to the limit, the oldest not filed leaves it where it was,
   and otherwise it moves to the last one filed before the first that was not. A candidate above the limit is not judged.
   The commit is `Action::Commit { channel, boundary }`: `State::commit` has moved the in-memory boundary, which drops
   the set's filings at or below it, and the owner writes the boundary durably (`state::write`); nothing comes back, since
   a stale file only costs reads. A `Truncated` pass owes the channel another at once; among ready channels the least recently passed goes first, so a
   channel truncated at every pass does not hold another's owed pass. Limits: an absent recipient
   refuses each queued filing in turn, one per `FILE_GAP`, up to 512 records in about 100 s, each owing the same pass,
   and since the one queue is first in, first out, every other channel's filings wait behind that backlog for the same
   time (a pass's 200 candidates take about 40 s); a record that is in the queue when the start's read settles it is
   dropped at issue and owes nothing; a live record that no pass found (a reply under a parent
   Slack's plan hides, which guarantee 26 says recovery does not find, or a post Slack was not yet showing to the pass,
   not observed in the measurements guarantee 26 cites) is filed only by its own event: if that filing is refused, or
   the event arrives after a commit has passed its `ts` (it is then settled and queues nothing), nothing finds it, since
   a refused filing is not retried and no later pass reads it; instants are `std::time::Instant`, and a test supplies
   offsets from one start.
28. **The setup's checks verify the tokens before anything is saved, under the rules every call keeps.**
   `api::identify(http, token)` (the bot's, and the user token's too: `auth.test` answers a user token's `team_id` and `user_id` and no `bot_id`) is one `auth.test` with no expected workspace, under the read rules (guarantees 5 to 10
   and 13 to 15; its pacing instant is its own, so a rate limit answers `Limited` and refuses nothing after it); it
   answers the token's `team_id` as `Identified.workspace`, its `user_id` and `bot_id` as `Identified.own`, and its `team`
   as `Identified.name` (the workspace's name: control characters dropped and trimmed, and none when absent, not a
   string, empty or past `MAX_NAME`; words only; `api_tests::the_workspaces_name_comes_from_auth_test_and_a_bad_one_is_none`); a reply
   without a valid `team_id` or `user_id` is `Malformed`, Slack's refusal is `Slack(code)`, and `bot_id` is kept only
   when valid. The service's `Api::auth_test` keeps its workspace check (`WrongWorkspace`), and both read the answer
   through the same two private functions. `socket::check_app_token(http, app)` is one `apps.connections.open`, built by
   the private `connection_url` that the listener's open also calls (one request, two callers); the URL it answers
   must pass guarantee 20's predicate with scheme `wss` (`Http::check_websocket`, the first step of `Http::websocket`)
   before anything is dialed. Its codes are the socket's (`rejected` only for 401, 403 or `ok: false` with a code of `api::TOKEN_REFUSALS`, the
   codes that name the token, or `missing_scope`; `unavailable` for any other status or code, Slack's own state;
   `malformed`, `Http(code)` with `destination` for a foreign URL); no error carries the token, the URL or the ticket. A URL that
   passes is then dialed once, through `Http::websocket` (the chat's one door to a socket), to learn the Slack app the
   token belongs to (`probed_app`): the socket is read to its first text frame, which from Slack is its `hello`, and the
   app is the one that frame names by the listener's own reading (`named_app`: a `hello`'s `connection_info.app_id`, or
   the `payload.api_app_id` of an envelope that came first); then the socket is retired as the listener retires one (the
   one `retire`: a close the peer must answer, then the drop), so it is gone when the check answers. Its waits are
   `Probe::PRODUCT`: the dial, the handshake and that first frame within 13 s together, and the close within 2 s, held
   to one read's deadline (`READ_DEADLINE`, 15 s) in all by a const assertion. The answer is `Ok(Some(app))`, or
   `Ok(None)` for an app not told (a socket that does not open, says nothing in time or ends first, a first text frame
   that names no app or is no JSON), never an error: only the open's own answer judges the token. **A probe socket never
   acknowledges.** Nothing is written to it but its close, so an envelope Slack hands it in the moment it is open (for
   tokens of the app that runs, it is a second connection of that app beside the listener's) is left unacknowledged,
   for Slack to send again to a connection of its app (guarantee 17's premise), and no frame after the first is read.
   Tests, `socket_tests.rs`: `an_app_token_check_tells_the_app_by_one_socket_and_refuses_a_foreign_url` (one POST and one
   upgrade for a good token, the app its `hello` names, the socket gone after; no refused answer dialed),
   `a_probe_socket_acknowledges_no_envelope_and_an_untold_app_is_none_within_its_waits` (an envelope before the `hello`
   and one after it: no text frame written back; a `hello` naming no app followed by an envelope that names one, and a
   frame that is no JSON followed by a `hello` that names one, each tell no app at once, the later frame never read; a
   silent peer that answers no close and a refused dial each tell no app within the two waits; never two probe sockets
   at once). Limits:
   that Slack sends an envelope left unacknowledged by a connection that then closed again to another connection of the
   app is its documented redelivery, not measured here, so a message that arrives in a probe's moment may reach the
   chat late or, if Slack does not send it again, only when its channel is next reconciled (a reconnect's gap, guarantee 18); that Slack's `hello`
   names the app is its documented shape, which the listener's own check (guarantee 17) already rests on, not measured
   here, and a `hello` without it leaves the app untold; a dialed URL is used up, and the app has one
   connection more for that moment. `api::bot_app_of(http, token, bot)` is one `bots.info` for the bot id
   `identify` gave, under that token and the read rules, answered as the service's own `Api::bot_app` is (one private
   reading of the answer: the app's id, required and an id, else `Malformed`, and the bot's name; a `bot` that is no id is
   `BadRequest`, unsent; `api_tests::a_connects_bot_token_is_asked_its_app_once_under_its_own_token`), which every connect
   asks, to compare the bot token's app with the app-level token's (guarantee 34) and with the one connected (guarantee 31). Their caller is the daemon's
   `chat.connect` (`rust/backend/src/chat/setup.rs`, through its `Verifier`); `identify_for_test`, `bot_app_of_for_test` and
   `check_app_token_for_test` take the fake's base and exist only under `cfg(test)` or `test-support`, as
   `Service::start_at` does.
29. **The picker's three calls are bounded, whole, and send a join once.** `Api::channels` is `conversations.list` with
   `types=public_channel,private_channel`, `exclude_archived=true` and `limit=200`, following Slack's cursor inside the
   one call: at most five pages (wire's `MAX_LISTED`, 1,000 channels, held equal to the page size times the pages by a const assertion), each page one read under guarantees 13 to 15 (its own
   deadline, the retry header, the body bound), a page of more than 200 entries or with no `channels` array `Malformed`,
   a cursor over `MAX_CURSOR` (1 KiB) `TooLarge`, the cursor just sent coming back `Repeated`; a failure on any page is
   the call's, so the list is whole or an error, and `more` is true when a cursor remained after the fifth page. An entry
   with no valid channel id (`C…` or `G…`; a direct message or a bare token is skipped), or with no name left after
   `clean` at `MAX_NAME`, is skipped. Each entry is a `Channel`: `private` is true unless Slack says `is_private` is
   `false`, and `member` false unless it says `is_member` is `true`, so a reply that does not say never offers more. The
   private channels listed are those the bot is in (Slack's rule as its documentation gives it; not yet seen live, so the
   fallback holds: an absent `is_member` reads false). `api::given(s)` tells a channel a session gives (`Given::Id` for a Slack id beginning `C` or `G`, else `Given::Name`) and `api::named(list, name)` the listed channels of a name (one leading `#` dropped, ASCII case ignored). `Api::channel(id)` is one `conversations.info` answering the same
   `Channel` (`Malformed` for no name; an id that is no channel's is `BadRequest`, unsent), and it is the one function that
   reads `conversations.info`: `channel_name`, guarantee 16's rule, reads through it (a channel is named when it is not
   private or the caller maps it). `Api::join(id)` sends one `conversations.join` (POST, bearer, 30 s as a post, never
   resent, no cancellation repeats it): an `ok`, or the code `already_in_channel`, is `Joined`; Slack's definite refusal
   (`missing_scope`, `method_not_supported_for_channel_type`, `channel_not_found`, `is_archived`, any other
   non-transient code, a non-5xx status as `http_<code>`, or a request that never left) is `Refused(code)`; anything
   without a valid acknowledgement, a rate limit included, is `Unknown`, which the caller settles by reading
   `Api::channel`'s `member`. A join and a post share one reading of an answer (`acknowledgement`). Limits: the list shows
   a private channel only after the app is invited (a person's step); a workspace of over 1,000 channels lists the first
   1,000 Slack returns and says `more`; the join's success path needs the `channels:join` scope, seen only in a person's
   use of an app made from the setup manifest, so the tests script its answers.
30. **A window's or a session's pairing is edited, written and reloaded under one lock; a window's is admitted and joined, refused the window's way, a session's never moves a project or takes a channel another project holds, and a session may list the channels it could pair.**
   The daemon's `chat.pair` (`rust/backend/src/chat/setup.rs`, a job) takes a window's connection only (`bad_request` from any other, before the
   payload is read), so no row's agent pairs a window's way; a session's own way is `chat.row_pair`, below. `chat.channels` (a job) answers a window and a session that names itself: the
   request's `by {row, name}` is checked as `chat.row_pair`'s is (`is_bound`: the handle is the row's, else `bad_request`, before any Slack call), and a connection that is no window's and
   sends no `by` is `bad_request` (the payload read first), so a daemon older than this answers any session's request that way.
   `chat.channels {workspace?, by?}` lists the request's workspace, absent `chat.toml`'s, for a session too, the workspace a pairing with none named goes to, so a session's
   list and its pairing look in one workspace (C4, fixed whatever runs, so an older window lists the default's as before), and needs that workspace's running service (`unavailable`), and answers `Api::channels` (guarantee 29) as the wire's list:
   the id, the cleaned name, `private` and `member`, `more` as the call says; a failure is `code_of`'s code and the list
   is never partial. A session's reply also carries the `workspace` it is of and `taken` on each channel any mapping of `chat.toml`, read as it stands now, holds (`config::held_channels`: every mapping's channel, which a session's pairing is refused `channel_taken` by when another project's, a gone folder's and another workspace's included; the asking project's own is `taken` too, and a pairing of it is answered `unchanged`), both
   absent from a window's reply, so a window's wire is as it was; the file is read before Slack is asked, and one that cannot be read or is no TOML is `failed` (logged by its kind, no page of Slack's list read); the list calls only Slack's list and writes, joins and reloads nothing. It shows a session the private channels the app is in, as the window's picker shows them (CHAT-LIST-SHOWS-PRIVATE-CHANNELS-TO-SESSIONS, `docs/defects.md`).
   Tests: `chat_setup_tests::a_session_lists_the_channels_with_the_taken_one_marked_and_nothing_is_changed`, `a_session_listing_is_refused_for_a_handle_not_its_rows_a_stopped_chat_or_a_workspace_not_connected` and `a_session_listing_with_no_workspace_is_of_the_default_even_when_its_project_is_paired_elsewhere` and `a_listing_marks_a_channel_taken_as_a_pairing_refuses_it_gone_folders_and_other_workspaces_included`, `a_session_listing_is_failed_before_slack_when_chat_toml_is_no_toml`, `config_tests::held_channels_are_every_mappings_whatever_its_folder_or_workspace`. `chat.pair {row, channel?, workspace?}` pairs in the request's workspace, absent `chat.toml`'s, and runs in this order: the row is admitted as an action is, against that workspace's running service, with no mapping
   needed since it may map to nothing yet (`Chat::admit_row`: `unavailable`, `stale_row`, the inert anchor `unmapped`);
   for a channel, that workspace's `Api::channel` gives its facts (one read; Slack's `channel_not_found` is `no_such_channel`, PS9: the channel is another workspace's, `chat_setup_tests::a_channel_of_another_workspace_is_no_such_channel`, or a private channel the app is not in, which Slack answers alike, so the code's text says both: `a_new_slack_app_outside_a_mapped_channel_is_told_not_in_channel_until_it_is_invited`), a member passes, a private channel the app is not in is
   `not_in_channel` unjoined, a public one is joined once (`Api::join`: a refusal, whose Slack code is logged, is
   `not_in_channel`; no acknowledgement is settled by one more read of the channel and never by a second join); then
   the setup lock is taken (`Chat::setup`), after the Slack calls, so a slow call holds no other window's setup, and
   under it, on the blocking pool, the hub fact is asked again (`unavailable`, so a hub deposed since its boot writes
   nothing in the minute before it steps down), `chat.toml` is read through `config::read_file` (the reload's own read,
   not the boot's injected `Reader`, which stays the boot's alone: the text edited is the text the reload will load, a
   hand edit made since the start included), and `config::pair` edits it with the clock's now as the floor of a new
   mapping in a delivering file. `channel_taken` is the edit's refusal; `not_saved` is a text the load refuses (never
   rewritten), a missing file, a missing config folder or a failed write, each logged with a code or an error kind and
   no text; an edit that changes nothing writes nothing and does not reload; a changed file is written whole through
   `config::write_config` and reloaded under the same guard, and the reply is the reload's, after its `SETUP_WAIT`
   (a reload that ended in another state than running is still a saved pairing: the window resolves again). Limits: the
   row's folder is the one the admission read, so a row removed while the pairing waits for the lock still gets its
   folder's mapping (a mapping needs no row); a join is a Slack side effect that stays when a later step refuses; the
   reload costs every watching window a resync (guarantee 21). The edit, write and reload are one core
   (`setup::edit_and_reload`: the setup lock, `save` on the blocking pool, and, only when the file changed, one info line and
   the reload), which logs every changed pairing with who made it (`by="window"`, or a session's, below), the row, workspace, channel and outcome
   (`paired` or `unpaired`), never a folder path or a channel name; every field is a quoted, escaped string, so text a client
   chose (a handle, a row as typed) never ends or forges a line, and `chat.delete_post`'s log line is written the same way
   (`a_log_line_never_carries_a_clients_text_as_structure`); the window's reply waits on its request's workspace
   (CHAT-WINDOW-UNPAIR-WAITS-ON-ITS-REQUEST). The log shows one line for a pairing that also takes over a missing folder's
   channel, not the two mappings it changed. Tests, in `rust/backend/src/server/chat_setup_tests.rs`:
   see the table. `chat.connect` is guarantee 31.
   **A session's `chat.row_pair`** (`setup::row_pair`, a job of any connection's, the role not read; the wire is protocol's
   guarantee 12) shares that core, the reply waiting for the workspace the caller names (a window's pairing the request's, as
   before; a session's pairing the target's; a session's unpairing the workspace the removed mapping named, which the core
   finds in the text it edited). In order, each refusal before anything is read past it and with its code: `by` (`bad_request`: the asker's
   `row` a current row and its `name`, which the wire requires non-empty, that row's bound handle, the check a row's post
   makes, `ops::is_bound`; attribution among one account's programs, not a security boundary), the target row by id or slug (`stale_row`; a slug is
   mapped to the row's id first, since `current_row` takes an id only), a daemon that is not the hub, or holds no `chat.toml` (`unavailable`: nothing is read or written), the
   inert anchor (`unmapped`). **A session's pairing** (a `channel` given) takes the request's workspace, absent `chat.toml`'s, whose
   service must run (`unavailable`), and a channel given as an id (a Slack id beginning `C` or `G`) or a name (`api::given`).
   A name is looked up once, through `Api::channels` (the picker's call, guarantee 29), among the channels whose name is it
   with one leading `#` dropped, ASCII case ignored (`api::named`): none is `no_such_channel` (which also covers a private
   channel the app is not in, which Slack does not list to it, and a channel past the list's 1,000), two or more are
   `several_channels` with their ids in the body (at most four). Then a dry run of the edit with no lock and no write (`edit`, as `Pairer::Session`)
   refuses before any join: `already_paired` for a folder that has another channel, its body the mapping the refusing text
   holds (`PairError::FolderPaired` carries it, so a mapping written by hand and not yet loaded is named too), with the
   workspace's short name and the channel's cached name, and `channel_taken` for a
   channel any other mapping holds, so a refused pairing joins nothing; a pairing that changes nothing is answered `unchanged`
   with that pairing (its name the lookup's, else the cache's), with no Slack call past the name's lookup (a name costs one list
   call, an id none) and no join, though the app has left the channel since. Only then `in_channel` as the window's pairing makes it (a member passes, a
   private channel the app is not in is `not_in_channel` unjoined, a public one is joined once, Slack's `channel_not_found`
   is `no_such_channel`), the core with the target and `wait_on` the target's workspace, a new mapping in a delivering file
   floored at the clock, and the reply `paired`, built from what the edit wrote and no second read, so a pairing that was written is
   never answered `failed` (the row removed since, an unpairing of the folder by another asker, a retirement): the
   target's workspace and its short name, the channel and its name (the lookup's, else the channel's facts', before any cache), and `delivers` from whether the file
   the edit wrote delivers (`Edit::delivering`) and the workspace running. A refusal that comes after the app is in the
   channel (a window's pairing or a hand edit landed between the join and the lock, held in the tests at the
   `chat.pair.joined` hold point) says so in its body, `joined: true`, and the verb's words say the app is now in the channel
   and nothing was paired. An unpairing needs no service, since it calls no Slack. The reply to an unpairing is `unpaired` with the
   removed pairing (its workspace's short name, and its channel's name from the running service's cache, read before the
   reload stops it, as `chat.resolve` reads them; `delivers` as `chat.resolve` judges it) or `unchanged` with none, writing
   and reloading nothing. The reply's `folder` is the hub's canonical spelling of the project's folder, for the asking
   session alone. The daemon logs one info line for every changed pairing, a window's included, with `by` (`window`, or
   `session <handle> (row <id>)`), the row, workspace, channel and outcome, and one for every refused `chat.row_pair` with
   `by`, the row as typed, the workspace and the code; no folder path and no channel name. Limits: each changed pairing
   restarts its workspace, so a session that pairs or unpairs in a loop restarts it each time (unbounded; `docs/defects.md`,
   CHAT-SESSION-PAIRING-CHURN); the window's own unpairing waits on its request's workspace, not the workspace whose plan
   changed (CHAT-WINDOW-UNPAIR-WAITS-ON-ITS-REQUEST, left as it is); a hand edit of `chat.toml` is read by a pairing that
   changes the file, and an unpairing that changes nothing reloads nothing, so it leaves one unloaded; a reload restarts
   every unit whose plan changed and also every one that is off (a failed start, a token Slack refused), so a changed
   unpairing retries Slack in an off workspace too, and "an unpairing calls no Slack" is the handler's, not the reload's; the
   removed pairing is read from a second parse of the mappings, which also costs time under the lock (the window's pairing
   builds it too and drops it), so a folder that stops canonicalizing between the two reads is `unpaired` with no pairing, the
   verb prints the folder alone and the log line's workspace and channel are empty; an unpairing during the daemon's
   retirement writes the file and reloads nothing (the next boot loads it), where a window's pairing is refused at
   admission once the service has stopped; the log names the asker's row as the request spelled it (the verb sends the
   id), and the refusal for a request that does not decode has no test, nor has the verb's 150 s wait; unmeasured against a real Slack: that channel names are unique and lowercase in a workspace (a second match is
   `several_channels`, never a guess), that `conversations.list` lists every private channel the app is in and no other (else a
   private channel the app is in may read as not found by name, and by id it still pairs), and that a join shows in the
   channel as the app joining it; a join stays when
   a later step refuses, and a pairing refused only at the lock (a race with another pairing) keeps its join, as the window's
   does; `unchanged` is judged from the file's text, not from what runs, so a hand edit not yet loaded answers `unchanged`
   while that project's `chat post` is refused `unmapped` until a reload, and a session's `unchanged` calls no Slack where a
   window's re-pick would join an app that had left the channel; a refusal's words name the workspace by `chat.workspaces`'
   name where a pairing's line names it by its short name; a delivering file already holding 32 mappings refuses at the dry
   run as `not_saved`, whose words do not say why (the log does); the `bad_request` words for a pairing name a control
   character in the session, which the wire checks for the channel only; a landing-1 daemon, which serves only an
   unpairing, answers this verb's pairing `bad_request`; the refusal log line carries no channel, so a channel given by name
   is never logged; a name costs its channel list (up to five `conversations.list` pages) before `already_paired` can refuse, and `api::named` ignores the list's `more`, so past 1,000 channels one match may be one of two, an archived channel is not listed (by id it still pairs) and the verb's `no_such_channel` words mention the 1,000 whether or not the list was cut; that a name is looked up once, in the named workspace, and past 1,000 channels is not pinned by a test; and the dry run and the locked edit each parse the file and canonicalize every mapping's folder.
   Tests: `a_session_pairs_another_project_by_name_and_never_moves_or_takes_a_channel` (by a name with capitals and a hash: one join,
   the mapping, one start; again `unchanged` with no join or start; `already_paired` with its body and `channel_taken`, for a channel an existing
   folder holds and for one a missing folder holds, each with no join, the app not being in those channels),
   `a_session_names_a_channel_that_is_missing_twice_or_private_and_nothing_is_joined` (no channel of the name, a private one
   by name and by id, two and five of one name, an id no channel has: none joins or writes),
   `a_session_pairs_another_project_by_id_and_never_moves_or_takes_a_channel`,
   `a_session_pairs_by_an_id_only_a_channel_the_app_can_be_in_and_a_refusal_joins_nothing`,
   `a_session_pairs_in_the_workspace_it_names_and_waits_for_that_workspaces_restart` (a hub of two workspaces, the second's
   stop held), `a_session_pairing_in_a_delivering_file_floors_at_the_clock_and_says_mail_follows`,
   `a_pairing_that_was_written_is_answered_paired_whatever_became_of_its_row` (the reload held, the row removed),
   `an_already_paired_refusal_names_the_mapping_the_file_holds_though_it_is_not_loaded`,
   `the_edit_under_the_lock_keeps_the_sessions_rules_against_what_lands_after_the_join` (a window's pairing, then a hand
   edit, land at the hold point after the join),
   `an_unchanged_pairing_joins_nothing_though_the_app_has_left_the_channel`,
   `a_session_unpairs_another_projects_folder_by_slug_and_again_changes_nothing`,
   `a_session_unpair_waits_for_the_restart_of_the_workspace_it_removed_the_mapping_from`,
   `a_session_unpairing_is_refused_for_a_handle_not_its_rows_an_unknown_row_or_the_anchor`,
   `a_daemon_with_no_chat_configuration_refuses_an_unpairing_before_reading_or_writing`,
   `a_pairing_is_logged_with_who_made_it`.
31. **A window's connect checks the three tokens before anything is written, saves them owner-only and reloads, and no token
   byte leaves the secrets file and its owner-only temporary file.** The daemon's `chat.connect` (`rust/backend/src/chat/setup.rs`, a job). A window's alone: any other connection is `bad_request` before anything is read (M3 for the setup ops; the role is the client's own declaration, as D13's is). Then, in order: a chat that never registered (not the hub at its boot) or whose retirement began, and a hub the topology no longer names (`is_hub`, asked at the op on the blocking pool), are `unavailable`; a request with no `user_token` (an older window's) is `bad_request` before anything else is checked; each token in the load's own grammar (`config::bot_token`, `config::user_token`, `config::app_token`, each a `Secret` from there on), else `bot_token_refused`, `user_token_refused` or `app_token_refused`; the bot token's `identify` (guarantee 28), the user token's `identify` (its `Slack(code)` of `api::TOKEN_REFUSALS`, or a `team_id` other than the bot token's, is `user_token_refused`; Slack's state or the transport is `failed`), then the app token's `check_app_token` (its `apps.connections.open`, then its one probe socket). Only Slack's answers that name the token refuse it: `identify`'s `Slack(code)` with a code of `api::TOKEN_REFUSALS` is `bot_token_refused`, `check_app_token`'s `Rejected` (401, 403, or a code of `TOKEN_REFUSALS` or `missing_scope`) is `app_token_refused`; Slack's own state (a 5xx, a 429, `ratelimited`, `internal_error`, `service_unavailable`, any other code) and a transport failure are `failed`, logged by the fixed code, so a person with good tokens is never told during an outage that Slack refused them. Beside the app token's check, on every connect, with `replace_app` or without, the bot token's app is asked: one `api::bot_app_of` for the bot id `identify` gave (guarantee 28), bounded as every read is (`READ_DEADLINE`, 15 s). The two run at once (`tokio::join!`), so the question is asked even for an app token Slack then refuses. A bot that names no `bot_id`, any failure of the call (a rate limit, an outage, a refusal, its deadline, an answer that names no app) and a probe socket that tells no app leave that side untold, the call's failure logged by the fixed code. Two apps told and not the same one are a mixed set, refused `mixed_apps` there, before the lock, whatever the request says and whatever runs (guarantee 34). The tokens' one app is told only when both sides told it. Only then, under the setup lock (`Chat::setup`), whether to ask the person is decided, from what is known there. A request that says `replace_app` (the person's key on the window's question screen) goes on as below. For any other, what the connect would replace is read (`Chat::app_at_stake`): nothing, when the workspace has no unit that runs or starts (a first connect, a chat that is off, one that ended on its own, also in the moment before its owner turned the unit off); else the Slack app of its running service. A unit still starting is waited for first, within `SETUP_WAIT` (30 s); one that outlasts the wait is at stake with its app not told. A running service whose start's `bots.info` failed is asked for its app once there, under the lock (`Service::learn_app`, guarantee 22: one read under the service's own token, within `READ_DEADLINE`), and an answer is kept for the service, so later connects and `chat.workspaces` have it and a start's one failed call does not leave every later connect asked about; only when that ask tells nothing too is the running app not told, and the next connect asks again. A service that ask ended (Slack refused its token) is nothing at stake. Then the closed mark is read again, so a retirement that began while Slack was asked or a start waited for writes nothing (`unavailable`). **A connect without `replace_app` writes only when nothing is at stake, or the running app is told and is the tokens' app** (new tokens of the connected app, the repair of tokens Slack stopped accepting). Any other is refused `other_app` (CHAT-CONNECT-MAKES-A-NEW-APP): nothing is written and nothing restarts, and the refusal's body (wire's `ChatOtherApp`) names the workspace and its name, the app connected now by its id and its bot's name when it is told, whether the tokens were told to be another app's (`new_app_known`: both apps told, and not the same) and, only then, the new app's bot's name, so a window asks the person before a new Slack app, in no channel, replaces one that is, and offers to ask Slack again when the daemon could not tell. The rule for an app that cannot be told (a failed or stalled call, on either side or of the running chat): with a chat that runs or starts, tokens not told to be its app's are never written unasked; on the person's word to replace, or with no chat to replace, they are written as before, and for a set of two apps that Slack did not tell the listener's `wrong_app` (guarantee 17) is the backstop. Tests: `another_apps_tokens_change_nothing_until_the_window_says_to_replace_the_connected_app` (every file of the config folder byte for byte, no start under either app's tokens, the body, one `bots.info` under the new token; then with `replace_app`, replaced), `a_connect_whose_tokens_app_slack_does_not_tell_is_asked_about_and_writes_nothing` (the connect's `bots.info` rate-limited, refused, a 500, a dropped connection, an answer naming no app: each refused, nothing written or restarted, no token byte in the log; then with `replace_app`, replaced), `tokens_whose_apps_are_not_both_told_are_asked_about_only_while_a_chat_runs` (the running app's own bot token beside an app-level token whose probe tells no app is asked about; both told to be the running app, saved unasked; a first connect whose apps are not told, saved), `a_connect_is_asked_about_while_a_chat_runs_untold_and_never_once_it_has_ended` (a start whose `bots.info` failed, and Slack still not telling the app at the connect: asked about, no app named; and a chat that ended because Slack refused its bot token, also before its owner turned the unit off, held at `chat.owner.end`: saved), `a_running_chat_whose_app_its_start_could_not_tell_is_asked_for_it_at_a_connect` (while Slack does not tell the running app, each connect asks for it once and is asked about, not told; once Slack answers, another app's tokens get the told question naming the running app after one ask, `chat.workspaces` names it, the same connect again asks nothing more, and the running app's own new tokens are saved unasked, at a first ask too), `a_connect_during_a_start_waits_for_it_and_is_asked_about` (the start held: the connect holds the setup lock and writes nothing; the start let go: asked about against the app it told), `an_app_known_only_once_the_lock_is_taken_is_asked_about` (the checks run while the app is not known, and a reload under the lock the connect waits for learns it), `stalled_questions_hold_the_reply_one_reads_deadline_each_and_a_start_the_setups_wait`, `the_connected_apps_new_tokens_are_never_asked_about`, `one_slack_apps_three_tokens_connect_a_first_time_and_again`, `a_workspaces_first_connect_is_never_asked_about`, `a_connect_while_running_replaces_the_tokens_and_restarts`. Limits: new tokens of the app connected now are asked about too while Slack does not tell one of the three apps at that connect (the tokens' two, or the running chat's when its start could not tell it: a rate limit, an outage, a `hello` that names no app, a bot with no `bot_id`), and the person asks again, which asks Slack each of them again, or connects them anyway; a set whose apps Slack did not tell is written on the person's word to replace, and with no chat at stake, so such a set of two apps still ends the chat `wrong_app`; the user token's app is told by nothing Slack answers for it (`auth.test` names none), so a user token of another Slack app of the same workspace beside one app's other two is saved, and a person's post goes out under it as that person; a unit that a reload of another workspace's is stopping to start again (a hand edit of its files) reads as nothing at stake until its new start begins. Then `chat.toml` is read as it is now through `Chat::load`, the one load (on the blocking pool; a topology that no longer names this computer is `unavailable` there too): one the load refuses is `not_saved` and is never rewritten, a missing one is to be written fresh (`config::fresh`, the connecting workspace then the file's); a workspace with no secrets file yet is `too_many_workspaces`, nothing written, when the folder already lists `MAX_WORKSPACES - 1` named files beside the default's, admitted, refused or past the bound alike (`Secrets::named`: a new name sorting before a served one would push that one past the load's bound; `a_connect_that_would_push_a_served_workspace_past_the_bound_is_refused`); the secrets text (`config::secrets`, the four keys `workspace`, `bot_token`, `user_token` and `app_token`) through `write_secrets` with `Writers::platform()` (owner-only from its creation) to the workspace's one file, `Secrets::file_of` against `chat.toml`'s workspace (`chat-secrets.toml` for it, `chat-secrets-<id>.toml` for any other: a connect adds a workspace or gives one new tokens, and never touches another's file; `a_connect_of_another_workspace_adds_it`), then the fresh `chat.toml` through `write_config`, a failed write `not_saved`; then `Chat::reload` under the same guard, the bot token's name kept (`Chat.names`), and the reply `{workspace, name}` (the name as `auth.test` gave it, absent when it gave none), which waits on no Slack read of the mapped channels: after the guard is released the connect starts a task of its own (`setup::find_unread`, holding the chat and the service only weakly) that finds which of the workspace's mapped channels the app now running cannot read, so a person who connected a new Slack app is told which channels it must be invited to (`chat.workspaces`' `unread`). Its reads: one `Api::channel` each, in order, within `UNREAD_WAIT` (10 s) in all, ending once `MAX_WATCHED` are found; a channel Slack says the app is not in or answers `channel_not_found` is one, named with the name the app running before the reload had cached, else Slack's (each within `MAX_NAME`, as `channel_facts` cuts it); a `conversations.info` that does not say `is_member` reads as an app not in the channel, guarantee 29's fallback, so such an answer names the channel though the app may be in it. What it found is kept against the service it read through (`Chat::keep_unread`), only while that service is the workspace's running one (a task of an older connect, ending after a newer connect's, keeps nothing and never replaces the newer list with "not known"), and told only while that service runs; it is known when Slack answered every channel in time, and a read the bound cut off or answered any other way (a rate limit, an outage) leaves it known only when it names a channel, so an empty list always means every mapped channel was read and is readable. A stopped service refuses the task's next read at once, and a read already sent runs to `UNREAD_WAIT`. Tests: `a_connect_replies_before_its_mapped_channels_are_read` (the new app's `conversations.info` never answered: the reply within 3 s, where it waited 10.3 s when the reply held the reads, and `unread` absent), `the_reads_of_the_channels_an_app_cannot_read_end_at_their_bound` (a stalled read cut at a shortened bound, by the `chat.unread.found` hold point; what was found told, nothing found not known; and a first read Slack refused with a 429, which holds the second, found none and leaves it not known), `an_older_connects_task_never_replaces_a_newer_connects_list` (two connects in a row, the older task held between its reads and its keeping by the `chat.unread.read` hold point until the newer's list is kept), `the_channels_an_app_cannot_read_are_at_most_max_watched_with_bounded_names`, `what_a_connects_task_found_goes_with_the_service_it_read_through` and `a_new_slack_app_outside_a_mapped_channel_is_told_not_in_channel_until_it_is_invited`; unpinned: that a task whose chat is dropped during its reads keeps nothing (it holds the chat weakly). `other_workspace` is no longer sent (an older daemon's code). Nothing is written before all three tokens pass, and an admitted `chat.toml` is left byte for byte. The writes on the blocking pool log nothing: they answer their reason (the load's refusal or the error's kind, never a value of the files) and the connect's task logs it, so a test's capture of every thread of its runtime sees each line the connect makes. The checks reach Slack through the `Verifier` `Chat::boot` takes beside the starter (`Verifier::product`: one client, made at the first check, so every connect's calls share its bound of `MAX_OPERATIONS`; a test's reaches the fake Slack), so no test reaches Slack. No log line, reply or error carries a byte of a token, and the request payload is never logged: a refusal is the fixed code and text. Tests, in `rust/backend/src/server/chat_setup_tests.rs`: see the table; `logged` runs a test on a runtime whose every thread, the blocking pool's included, logs into one capture. Limits: the reply means the tokens were saved and the reload's wait ended, not that the chat runs: a start that failed still replies `{workspace}` and `chat.resolve` then says `unconfigured` (`start_failed`), and a start still waiting (held by another daemon past `SETUP_WAIT`) replies after that wait and resolves by the file; the window resolves again after every reply. A connect whose window closes runs to its end (the job outlives its connection); its reply can take five Slack calls (three checks, the question of the bot token's app and, for a running chat whose app is not known, the ask for it), one probe socket and a reload (`SETUP_WAIT` at most for each wait). The worst case: each check is one call that ends the connect `failed` at its own deadline (`READ_DEADLINE`, 15 s), so the three take 45 s at most; the two questions of the tokens' apps run at once, each within one `READ_DEADLINE` (the probe socket's 13 s and 2 s, guarantee 28), so questions Slack never answers hold the reply 15 s past the checks and no longer; then the setup lock, which a reload may hold; under it, for a chat still starting, its start, `SETUP_WAIT` (30 s) at most, and, for a running chat whose app is not known, the ask for it, one `READ_DEADLINE` more. So with every call at its bound a connect that is asked about is answered 105 s after it came (45 s, 15 s, 30 s and 15 s: a start that ends at its bound with its app untold, then the ask), beside the lock's wait, and one that writes adds its reload. With the checks answered at once, stalled questions answer at 15 s, stalled questions and a stalled ask for the running app at 30 s, and stalled questions and a start that never ends at 45 s (`stalled_questions_hold_the_reply_one_reads_deadline_each_and_a_start_the_setups_wait`, on a paused clock, the probe's bound stood for by a check that holds one `READ_DEADLINE`; no one run holds the start's wait and the ask together); a connect asked about waits for no reload of its own. The window sets no timer on a connect's reply: its connecting step waits until the reply or the end of its link (fe-net's `ConnectUnknown`, `rust/frontend/src/net/transport/reply.rs`), so no bound here outlasts the window's wait. A list of the channels an app cannot read is not read again after a later start (a pairing's reload, a restart) until another connect, and the daemon tells it only on asking. An app token of another Slack app than the bot token's is refused when Slack tells both apps (guarantee 34); untold, it is saved as guarantee 31's rule says, with no way back but another connect. Two daemons on a shared home with no `hosts.toml` each count as the hub and their edits are not serialized across computers (decision D1).

32. **A file is shared once, and only its share can post.** `Api::post_file(transfer, channel, thread, kind, name,
   file_name, bytes, comment)` makes Slack's three upload steps under one of `MAX_TRANSFERS` (2) transfer permits (a `Transfers`, which clones share: the daemon gives one to every
   workspace's service, C9, so it holds at most two files whatever the number of workspaces, and one workspace's two long
   transfers make another's `busy`, each bounded by its deadline; `service_tests::two_services_share_the_transfer_permits_they_are_given`), which
   the caller takes first with `Api::transfer` (`try_acquire_owned`, so a third at once is `Err(Http(Busy))` at once and
   a closed client's is `Err(Closed)`) before it reads the file, so no file is read into memory without a permit; the
   call holds it across all three steps, and it is freed on every path, a caller that drops the call included.
   A window asks at most one thumbnail at a time per host (fe-ui's pictures owner), so one window loading pictures leaves
   the other permit for a row's file post; two windows loading pictures from one hub at once can hold both, and a row's
   post is then `busy` (exit 2).
   Input it cannot carry is `Err` unsent: a closed client, a channel that is no id, a thread that is no `Ts`, a post's
   author name (`clean`ed, within `MAX_NAME`), a file name that is empty, over `MAX_FILENAME` (256 bytes) or holds a
   control character, `/` or `\`, bytes empty or over `MAX_CHAT_FILE` (16 MiB, wire's, re-exported), an empty comment, or a label and comment
   escaped past `MAX_TEXT`. Step 1 is a read (`files.getUploadURLExternal` with `filename` and `length`, guarantees 13 to
   15: a read's deadline, a retry header in force refusing it `Limited` unsent, a 429 or `ratelimited` setting the wait);
   its answer's `file_id` must be an id and its `upload_url` at most 2 KiB, else `Refused("malformed")`. Step 2 posts the
   bytes (`application/octet-stream`, `TRANSFER_DEADLINE`, 60 s) to that URL with no authorization (guarantee 5 refuses a
   host off Slack, `destination`, before a connection). Any failure at step 1 or 2, a timeout included, is
   `Refused(code)` (the HTTP core's code, Slack's, `http_<status>` or the call's own) and step 3 is never sent, so
   nothing is shared; the client closed between the upload and the share is `Refused("closed")`. Step 3,
   `files.completeUploadExternal` (JSON, the bearer, `POST_DEADLINE`), is the share, the only mutation: `files` (the
   file id and its name as `title`), `channel_id`, `thread_ts` when given, and `initial_comment`, the label `<name>
   (<kind> via Ship of Tools)`, then `: ` and the comment when there is one, made Slack's by the one private escape
   (guarantee 12), the bound on the escaped whole; a file share takes no custom author or metadata. A person's share makes
   steps 1 and 3 under the person's own user token (guarantee 12's), never the bot's: with none held it is
   `Err(NoPersonToken)` unsent, its `initial_comment` is the escaped comment alone and absent without one, `name` is
   neither checked nor sent, and a refusal of either step whose code names the token (`refuses_the_token`) forgets it
   before the answer, as a text post's does (unmeasured: `files:write` on a user token, the upload and share made under
   it). Its answer is read by
   the one `acknowledgement` a post's is: `ok` with an id at `files[0].id` is `Posted { file, ts }`, `ts` the share's in
   the channel (`shares.public` or `shares.private`) when Slack names it, else `None`; `ok` without the id is `Unknown`
   (`no_file_id`). **The read-back.** A share Slack acknowledged with no time makes one more call: the transfer permit is
   freed first, then one `files.info` read of the file (the call `fetch_file` makes, the bot's token, a read's deadline and
   rules: a retry header in force refuses it unsent), and the share's time in the channel is taken from the answer's `file`
   by the one private function that reads the share's own answer; a read that fails, is limited or names no share leaves
   `Posted { file, ts: None }`, never anything else, with no wait and no retry, for a row's file post and a person's alike.
   **A thread's own time is never a share's:** in a thread, an entry counts only when its `ts` is not the thread's own
   `ts` and, if it names a `thread_ts`, that is the thread's (a parent's time printed as the post's would delete the
   parent), in the share's own answer too; at the top level the channel's first entry as before
   (`api_tests::a_share_with_no_time_asks_files_info_once_and_never_takes_a_threads_own_time`: the read made once, and not
   at all when the answer names the time; a failed, limited or empty read; the thread cases; no permit held during the
   read). Unmeasured, two premises: that a bot token's `files.info` lists the share (the fake's `Files` infers it), and that
   Slack lists it by the moment of the read; where neither answer names the time, `sot-fe chat read` finds the post
   (guarantee 37). Limits, not fixed: a 429 on the read-back sets the workspace's read pause as any read does (guarantee 13), so one
   file post can hold the window's history reads and delivery's passes for Slack's wait; and this daemon's worst case for a
   file post is now 130 s (names 10 s, upload URL 15 s, upload 60 s, share 30 s, read 15 s) where an older `sot-fe` waits 130 s,
   so against this daemon, while a hub's comm layer lags its daemon, it can say `no answer` (exit 3) for a share that
   succeeded and is still reading back; the new `sot-fe` waits 145 s. Slack's definite refusal is `Refused`, a 429 `Limited`, anything else `Unknown`; nothing resends. The upload URL and
   the file id are held inside the call and never formatted; `FileOutcome` carries fixed codes, the file id and the
   `ts`. Limits: Slack keeps a PNG's pixels and not its text chunks, so the bytes read back are not the bytes sent; the
   bytes are held twice while step 2 runs (the caller's and `Http`'s clone for its one hop), so two callers waiting hold
   at most 64 MiB of files; a caller that drops the call frees its permit while `Http` runs the step it had sent to that
   step's deadline (guarantee 7), so what is held is bounded by `Http`'s sixteen operations, not by the two permits,
   and the daemon never drops a file call while its connection ends. Seen in a session's use of the second 0.7.4 candidate
   against real Slack (2026-11-26, two posts): the upload went to the URL Slack answered, which the door admits only on a
   Slack host, and a share sent with `thread_ts` was listed in that thread. Unmeasured still (built to fail closed, pinned
   against the fake): where step 3's answer puts the share's `ts`; both posts printed a time, and whether step 3's answer or
   the one `files.info` read gave it was not recorded. Tests: see the table.


33. **A picture is fetched only from a channel it is shared in, bounded before and while it streams, and only a body
   served as one of four picture types is returned.** `Api::fetch_file(channel, file, variant)` (`FileVariant::Thumb` or `Original`) is a read under one of
   the same `MAX_TRANSFERS` permits (guarantee 32), taken through `Api::transfer` before anything is sent, so a third
   transfer at once, an upload included, is `Err(Http(Busy))` at once, and the permit is freed on every path. A closed
   client, a channel or file that is no id, and (after one `files.info`, a read under guarantees 13 to 15) a file that is
   not shared in `channel` (the channel is one of its `channels` or `groups`, or a key of `shares.public` or
   `shares.private`) are `Err` with nothing downloaded; an `info` that is not the file asked for is `Malformed`. A file
   whose `mimetype` is not one of wire's `PICTURE_MIMES` (`image/png`, `image/jpeg`, `image/gif`, `image/webp`) is `Ok(NotAnImage)`, unfetched. A
   thumbnail is the first of `thumb_360`, `thumb_480` and `thumb_160` that Slack names, whatever the size of the
   original; with none, the original stands in only when `files.info`'s `size` is at most `MAX_THUMB` (256 KiB), else
   `Ok(NoThumbnail)` unfetched, which is not final (Slack can make a thumbnail after an upload), where `TooLarge` is. An original (`url_private_download`, else `url_private`) is fetched only when its `size`
   is at most `MAX_CHAT_FILE` (16 MiB), else `Ok(TooLarge)` unfetched; a missing `size` is `Malformed`. A URL is at
   most 2 KiB. The one GET carries the bearer to a Slack host (guarantee 5), under the variant's deadline (a
   thumbnail's is a read's 15 s, an original's `TRANSFER_DEADLINE`) and the variant's bound counted as the body
   streams (guarantee 8), whatever `size` claimed: one byte over is `Ok(TooLarge)`. A 429 sets the reads' wait as any
   read's does, so a throttled files host also holds every read, and is `Err(Limited)`; another status is
   `Err(Status)`; an answer whose `Content-Type` (parameters dropped, lower case) is not one of the four `mimetype`s is
   `Ok(NotAnImage)`, so Slack's sign-in page and an SVG are never a picture; the type is Slack's word and the bytes are
   not looked at (the window's bounded decode is their gate); a picture with no bytes is `Malformed`. The call
   rechecks that the client is open after `files.info` and before the GET, so a retired service sends nothing more.
   The result is `Image { mime, bytes }`, `mime` the served type; its `Debug` prints the byte count, not the bytes. The file's URLs are held inside the call and never formatted; `ApiError` is a fixed code. Limits: a
   fetch is never resent by the call; while its caller waits it holds the answer's body and a copy (at most 32 MiB for
   an original, 64 MiB with two permits), and a call dropped before its GET ends leaves that GET to `Http` (guarantee 7),
   at most sixteen at once, each to its bound and deadline, so the daemon never drops a fetch while its connection
   ends; `files.info` listing a bot's channels, `thumb_*` for every image type and the
   served `Content-Type` are unmeasured until a person's first use (each built to fail closed against the fake: a fetch
   that finds no channel is `BadRequest`, no thumbnail falls back to a small original or `NoThumbnail`). Tests: see the
   table.
34. **No set of tokens that Slack tells to be two Slack apps' is ever written.** Before the daemon's `chat.connect`
   writes anything (guarantee 31), with `replace_app` or without, on a workspace's first connect as on any other, the
   app-level token's app (the first frame of its one probe socket, guarantee 28) is compared with the bot token's (its
   `bots.info`). Both told and not the same one, the connect is refused `mixed_apps`, wire's code, whose words name the
   App-Level Token as the odd code and say that all three codes must come from one Slack app: nothing is written, nothing
   restarts, a chat that runs goes on with its app, and the log line holds fixed words and the workspace. The rule is
   the daemon's because only the daemon sees every connect: a window's memory of codes it was asked about ends with its
   step, and a second window, an older one and a new code of the same app never pass through it, so the window keeps no
   such memory and sends what the person pasted. A chat is therefore never ended `wrong_app` for every project of its
   workspace by a connect whose two apps Slack told. Tests, `server/chat_setup_tests.rs`:
   `a_set_of_two_slack_apps_tokens_is_never_written` (beside a running chat: the connected app's two codes and the new
   app's App-Level Token, which is what a paste over the window's question screen, one after its Enter, and one in a
   step opened again after Escape, a change of session or a lost link each send; the connected app's bot code and the
   new app's other two, as after the person chose the new app and Slack refused its bot code; the new app's two and the
   connected app's App-Level Token; each with and without `replace_app`: `mixed_apps` with no body, every file of the
   config folder byte for byte, no start, the old chat running with its app, no probe socket left open, no token byte in
   a reply or a log line of any thread; and a first connect of such a set, nothing written),
   `tokens_whose_apps_are_not_both_told_are_asked_about_only_while_a_chat_runs` (the running app's bot token beside a
   probe that names another app). Limits: an app Slack does not tell on either side is no mixed set, and guarantee 31's
   rule decides it (asked about while a chat runs or starts; written on the person's word to replace, or with no chat
   to replace); the user token's app is never told (guarantee 31's limit).

35. **An `@` name in a post becomes a mention of the one member it names, and nothing typed reaches Slack unescaped.**
   `Api::post_linked` and `Api::post_file_linked` (a comment; a row's label is escaped and never linked) send the text of
   `mention::link`: each `@` at the text's start or after a space or one of `([{"'*_~`, outside a span between two
   backquotes on one line, a block between two fences, a line that starts with `>` and anything after a line that starts
   with `>>>`, is read against the member list, the first `MAX_READ` (50) of them in a post. A member can be mentioned by
   three names: the display name whole, the real name whole, and the real name's first word (when the real name has more
   than one). A name is spelled at an `@` when the text after it equals it, ignoring case (character by character,
   Unicode lowercase), followed by the end, or a character that is not a letter, a digit or a combining mark, or a `-`,
   `.` or `_` not followed by one (so `@Ada,`, `@Ada.`, `@Ada-`, `@Ada's`, `_@Ada_`, `*@Ada*` and `~@Ada~` spell Ada, and
   `@Adam`, `@ada_x`, `@ada.example`, `@Ada-Lee` and `@Ada` with a decomposed accent do not). Let W be the members one of
   whose whole names is spelled there, at any length, and F the members spelled there only by their first word. If W is
   not empty only W counts, since a whole name is exactly what Slack shows for someone: the longest run any member of W
   is spelled by links, as `<@id>` with the id `is_id` from the list, when exactly one member of W is spelled at that
   length and every other member of W is spelled only by runs the longest one continues with an ordinary space
   (U+0020; a no-break space does not continue a name) (the longer name is
   the shorter plus further words: with `Ben` and `Ben Sample`, `@Ben Sample` mentions Ben Sample and `@Ben hi` mentions
   Ben); anything else in W is `several_members`, named by the longest run (a member named `Ada,`, `Ada.`, `Ada>` or
   `Ada-` beside an `Ada` makes `@Ada, thanks` ambiguous rather than take it). If W is empty, the one member of F links,
   and two or more are `several_members`. First names link because people type them (`@ada`): a rule that linked whole
   names alone would leave most people unmentionable by the name used for them. A `several_members` entry names the
   members it could be by the name Slack shows for them (`candidates`, at most `MAX_CANDIDATES`, 4, then an empty name
   for more). Every mention made is told: the reply's `mentioned` lists the members mentioned, in the text's order, each entry
   the display name (else the real name) in double quotes, then, when the real name exists and differs ignoring case,
   a space and the real name in double quotes inside parentheses, then, always, a space and `@` and the account's
   handle (`"Ada" ("Ann Dee") @ann.dee`). The handle is the `users.list` `name`, which Slack keeps unique per
   workspace, kept to letters, digits, `.`, `_` and `-` (else the member's id) and cut to 40 bytes with no mark, so no
   two entries are alike whatever names a member copies. Every name part is made by `plain`: no control or invisible
   formatting character (`Cc`, `Cf`: zero-width characters, direction marks, overrides and isolates, the word joiner,
   the soft hyphen, tags), no `"` and none of the common marks drawn like one (`is_quote`, a list: the double quotation
   marks of `Pi` and `Pf`, `U+FF02`, `U+02BA`, `U+02DD`, `U+02EE`, `U+05F4`, `U+201C` to `U+201F`, `U+2033`, `U+2034`,
   `U+2036`, `U+2057`, `U+275D`, `U+275E`, `U+3003`, `U+301D` to `U+301F`, `U+1F676` to `U+1F678`; single-quote
   look-alikes stay, an apostrophe being part of many names), no `\`, whitespace runs one space, trimmed, a part past 55
   bytes cut and ended with `…`; an empty part shows as `""`. An entry is therefore at most `ENTRY` = 159 bytes, the one
   bound, within wire's `MAX_NAME` (160) that the window's lenient reader keeps (`every_entry_ends_with_the_handle_and_fits_its_bound`
   pins an entry at it with the longest handle and the longest id). A double quote in a report is always structure,
   never data: no name a member chooses can make one entry parse as two or change another's, and the common marks drawn
   like a double quote are removed, while the count before each list says how many people it names, whatever a mark the
   list misses looks like (`no_member_name_can_forge_the_report`, the reviewer's forged pair, each removed mark and a
   table of hostile names, split back into exactly the entries sent). The same entries name a `several_members` entry's candidates, and
   the typed name a `ChatUnlinked` echoes is `"@name"` by the same function. The report's words are wire's one form,
   `told_words`, which the window prints and `sot-fe chat post` copies: `; mentioned <n>: <entries>` and `; not
   linked: <name> (<reason>)`, a several entry `(several members, <n>: <entries>)`, the count the number of people a
   list names (`<n> and more` with a last `, and more` past `MAX_MENTIONS` or `MAX_CANDIDATES`), so a person or an
   agent reading it back reads as many people as the count says. Every report line the manual, the skill and this page
   show is that function's output for the members beside it (`the_documented_report_lines_are_the_functions_output`),
   so a poster sees at once whom a post reached; that is the remedy for what the rule cannot prevent (the limits below).
   `@channel`, `@here` and `@everyone` (with a boundary) are never a member's name and win over one that begins with
   them: a person's post sends `<!channel>`, `<!here>` or `<!everyone>`, since it is their own account as in Slack; a row's post never does and leaves the word as text. The
   kind is the request's, and a person's post is admitted by the connection's own declaration (`may_post` in
   `rust/backend/src/chat/ops.rs`, not a security boundary), so a program that declares itself a window posts as the
   person, `@channel` included. Everything else, a typed `<@U…>`, `<!channel>`, `<https://…|x>`, `&`, and the characters
   of a matched name (which are replaced by the id, never sent), goes through `escape_text`. When the linked text would
   pass its room (`MAX_TEXT`, less a row's escaped label in a comment) the text is sent as typed and every link is named
   `too_long`, ahead of the other names. Each name left as text is returned once per name and reason, as wire's
   `ChatUnlinked` (`no_member`, `several_members`, `members_unread`, `too_many_members`, `channel_wide`, `too_long`), at
   most `MAX_MENTIONS`: past that, or when a post has more names than `MAX_READ`, the last entry is `more` (its name
   empty), never silence. The daemon puts them on the `posted` reply. The member list is `users.list` under the bot's
   token (`users:read`, already in the manifest), read only when a name needs it, through the walk the picker's list
   uses (`Api::list`: pages of 200 with Slack's cursor, a repeated or oversized cursor or a page that is not one fails
   it, `MEMBERS_BODY`, 4 MiB, a page), at most ten pages (`MAX_MEMBERS`, about 2,000 accounts: a walk that still has a
   cursor is `TooMany`, and then no name links, since a match among part of the list may not be unique); bots,
   deactivated accounts and Slackbot are not members. It is indexed once per walk by each name's lowercased leading
   letters and digits (`Index`), so a candidate reads only the names that begin as it does; measured optimized against
   2,000 members whose real names all begin `Person`, a full 8 KiB text of `@Person ` takes about 19 ms
   (`cost_of_a_full_text_against_2000_members`, run by hand). It is kept per `Api` (so per workspace) for
   `MEMBERS_FRESH`, 10 minutes, one walk at a time (a tokio lock held across it), and the walk and the wait for another's
   together end at `NAMES_DEADLINE`, 10 s; a walk that fails (Slack's refusal, a transport error), is rate limited (and
   then every read waits out the retry, guarantee 13, so later posts' names are unread at once) or runs out of time is
   `members_unread`, not remembered, and the post goes out once with the names as text: no path fails or resends a post
   for its names. A member linked is put in the name cache under `users.info`'s rule (display name, real name, handle), so
   the post read back shows the name at once. The text is escaped, and linked through `Api::linked` when there is typed
   text; a row's file share with no comment sends its escaped label alone. Tests: `mention_tests.rs`, the rule against
   invented members and, through `Api` against the fake's `Members`, each kind and place, the list's pages, bound,
   expiry, cache, failure and hang, and two workspaces (`Teams`). Limits: a post may wait up to 10 s for the list before
   its own 30 s, so `sot-fe chat post` waits 50 s for a text and 145 s for a file, which adds the read of the share's time (agents' contract; pinned by
   `test-sot-fe-chat.sh`, `case_each_wait_is_past_the_daemons_own_bounds`); a walk that outlives the deadline is
   dropped with its post's wait and keeps its `Http` permit to its read deadline, so in a workspace whose walk takes more
   than 10 s no walk completes and every post that names someone waits 10 s (CHAT-MEMBER-WALK-NEVER-COMPLETES); a member
   who joined within the last 10 minutes is `no_member`, and one who renamed within them is matched by the old name (and a
   name taken in them still links the member who had it alone). What the rule cannot prevent, each told by `mentioned`: a
   first name typed for someone outside the workspace, or for a member whose first name is only in their display name,
   mentions the one member whose real name begins with it (`@Ada Lovelace` with one Ada:
   `mentioned 1: "Ada Example" @ada.example`); a
   member whose whole name is another member's name and further words takes a mention typed with those words (`Ada
   please`), and so does a member whose name continues another's after a space with anything (`Ada ,` takes `@Ada ,
   thanks`); a following word that completes a longer member's name does too (`@Ben sample size` with a `Ben Sample`);
   and a member whose whole name is another member's first name takes a mention typed with that first name (a display
   name `Ada` beside an `Ada Example` with none: `@Ada` mentions the first, and `mentioned` shows
   `"Ada" ("Ann Dee") @ann.dee`, whose real name and handle tell them apart; a member who copies the other's real name
   too is still told apart by the handle). A post whose answer was lost (`unknown`, "may exist") reports no `mentioned`
   or `unlinked` (CHAT-MAY-EXIST-NAMES-NO-MENTIONS); the poster is sent to the channel, where the mentions show. A large workspace's walk is ten reads of
   Slack's tier-2 `users.list`; a name is not matched by the account's handle (`name`); that Slack notifies on `<@U…>`
   and `<!here>` in a post sent with no `parse` or `link_names`, under a user token and under the bot's, is Slack's
   documented behavior, not yet seen in this product.
36. **A session deletes a post of the app's own: its files, then the message, each step once.** `Api::delete_message(channel, ts)`
   is one `chat.delete` under the bot's token alone (never the person's), a mutation sent once and never again, and, like every
   call of this client, never sent once a stop has begun (`mutate` refuses a closed client `Closed`, guarantee 22:
   `a_delete_is_made_once_under_the_bots_token_and_each_answer_has_its_outcome`). A delete Slack refuses with a code of
   `TOKEN_REFUSALS` ends the workspace's service, as every bot-token call does (`mutate`'s `refused`, guarantee 22:
   `a_delete_the_bot_token_refuses_ends_the_service`). Its outcome is `Deleted`, `Gone` (`message_not_found`), `Refused(code)`
   (`cant_delete_message` is Slack's refusal of a message the app may not delete), `Limited` (a 429 or `ratelimited`, with
   Slack's wait or a guess flagged `assumed`, as a post's) or `Unknown`; input it cannot carry (a channel that is no id, a
   `ts` that is not wire's form) is `Err` unsent. It is the last step of the delete below and no longer a command of its
   own: the daemon serves no delete of a message alone. The message's `ts` to delete can come from guarantee 37's read, a
   file post's included: a file post's own answer names no time when Slack's share names none, and the read names it beside
   the file's id (`chat_mail_tests::a_file_post_that_names_no_time_is_found_by_a_read_and_deleted`).
   **A delete that takes the post's own files with it** (`api/delete.rs`, `Api::delete_post(channel, thread?, ts, recheck)`,
   the daemon's `chat.delete_post` runs it). One delete is one sequence, every call
   of it under the bot's token, and it ends at the first thing that is not going on as planned:
   1. *The read* (`Api::find_post`), before any other call and made once: one page of the measured read (guarantees 13 to
      15), both bounds exclusive a second either side of `ts`, limit `POST_READ_LIMIT` (100), no cursor,
      `conversations.history` without a thread and `conversations.replies` of that thread with one. The message is the
      entry whose `ts` is `ts` exactly, so Slack's treatment of a bound is never relied on. A complete page that lacks it,
      a thread Slack answers `thread_not_found`, and an entry of subtype `tombstone` (the placeholder Slack is said to keep
      for a deleted parent with replies; its shape is unmeasured, so another shape falls to rule 2) are `Gone`, and nothing
      is sent after them; a page with more behind it that lacks it is `Incomplete`, a refusal with nothing known. A reply
      asked for with no thread is `Gone`, since a reply is not in the channel's history. No `chat.delete` is ever sent for a
      message the read did not return.
   2. *Whose message* (`Api::is_apps_message`): normalize's one rule for an own post (`is_own`: the bot's `bot_id` or user
      id). Any other message is `NotOwnMessage` with only the read sent. Files are deleted before Slack's own check on
      `chat.delete` would run, so that check cannot be the first.
   3. *The files, from that message alone* (`own_post_files`): none for a missing or null `files`, each id once in the
      message's order, and `UnclearFile` for anything else (not an array, an entry that is no object or has no valid id,
      more than `MAX_FILES`). A caller never names a file.
   4. *Each file's verdict, before any mutation* (`file_verdict`, from one `files.info` a file, in order): `Kept(NotTheApps)`
      for a file whose `user` is not the bot's, whatever else it says. Of the bot's files three cases: this message is among
      the file's shares (`shares.public` and `shares.private`; a share listed twice for it is still this message) and nothing
      else is listed, in a share or in `channels`, `groups` or `ims`: `Delete`; this message is among them and something else
      is too (another channel or direct message, or this channel at another time): `Kept(SharedElsewhere)`; this message is
      not among them: `Unclear`. `AlreadyDeleted` is Slack's `file_deleted`; a read that fails ends the delete (a limit as
      `Limited`); and `Unclear` is also every other shape: `file_not_found` (a made-up id's answer and possibly "not visible
      to the app", never "deleted"), a file no share lists, a share in this channel at another time only, a `shares` kind
      other than `public` or `private`, a part of another type, since keeping such a file would orphan it once its message
      goes. An unclear file ends the delete as `UnclearFile` with no mutation sent, for any file.
   5. *The order*: one `files.delete` for each file judged `Delete`, in the message's order, then one `chat.delete`, only
      when every one of them is gone. A file deleted counts, and so does `file_deleted`. The measured reason: a message
      deleted alone leaves its file alive and shared nowhere, and nothing then names it, while a file deleted alone leaves
      the message listed with a tombstone entry, so a stopped delete asked again finds every state it can leave. The first
      answer that is not an acknowledgement ends the delete and nothing is resent: a 429 or `ratelimited` is `Limited`
      (a mutation never waits inside the call); Slack's refusal is `Refused` (`cant_delete_message` on the message is
      `NotOwnMessage`); a request that never left is `Refused` with its code; a lost answer is `Unknown`. A refusal with
      a code of `TOKEN_REFUSALS` ends the service, as for every bot-token call (guarantee 22). Asked again, a delete finds:
      files deleted and the message standing (their entries are tombstones and `files.info` says `file_deleted`, so they
      count and it goes on); a `files.delete` whose answer was lost (a tombstone or a whole file, and `files.info` says
      which); a `chat.delete` whose answer was lost and that Slack performed (the read finds nothing, `Gone`, which is true
      and complete since every own file went first, though that ask reports no files).
   6. *A fresh admission before each later call*: `delete_post` calls `recheck` before every call after the first and a
      refusal ends the delete before that call (`Refusal::Recheck`, with the files deleted so far reported). One `Api` serves
      the whole delete; a restart of the workspace's service closes it, and the next call is `Closed`, unsent (guarantee 22).
   7. *One deadline*: `DELETE_POST_DEADLINE`, 120 s from the delete's start; a call begins only when its own deadline (a
      read's 15 s, a mutation's 30 s) fits in what is left, checked before the call's admission and again after it, so a
      slow admission cannot let a call begin past the deadline, else the delete ends before it as `Refusal::Deadline`. A post of
      one file needs at most 15 + 15 + 30 + 30 s.
   8. *The report* (`PostDelete`): how it ended, the post's files that are deleted now, whichever ask deleted them, and the
      files kept with why, the Slack method it ended at (`step`, or `recheck`, or `deadline`) and the file that step was
      about. A file the delete had not reached when it stopped is in neither list.
   At most 18 Slack calls (the read, eight `files.info`, eight `files.delete`, the `chat.delete`), one after another.
   Limits, noted and not fixed: a share Slack does not list to the app is not seen, so such a file is deleted with the post;
   a share a person makes between a file's `files.info` and its `files.delete` (seconds apart) is deleted with it; a
   post's files that an earlier delete of the message alone left unshared are not found (nothing names them). Measured live on 2026-11-26 (a throwaway
   public channel, the bot token): a reply's share is listed once, under `shares.public`, at the reply's own `ts` with
   `thread_ts` the parent's, so the match by `ts` holds for a reply; an image is listed as a text file is; a share entry's other
   keys (`is_silent_share`, `reply_users`, `share_user_id`, `source`, `team_id` and more) are ignored by the rule;
   `files.delete` and `chat.delete` take a JSON body; and the read's one-second window lists a share. Unmeasured: a private
   channel's shape (any other shape than the one assumed is `UnclearFile`, so nothing is deleted), a person's file, several
   files in one message, `files.delete`'s rate limits and what Slack answers `files.delete` for a file the bot does not own
   (never sent).
   **The daemon's `chat.delete_post`** (`rust/backend/src/chat/ops.rs`, `delete_post`; wire guarantee 12 has the request and
   the reply): after decoding, `Chat::admit` (the row, its mapping and the channel as they are now, in the workspace that
   mapping names) and `may_post` for kind row, a window's connection and any name but the row's bound handle `bad_request`,
   all before any Slack call, and no channel but the row's mapped one; it then runs `Api::delete_post` with a `recheck` that
   is the same admission and `is_bound` of the name again, so a row replaced or remapped or a handle changed during the
   delete stops it before its next call (`stale_row`, `stale_mapping`, `bad_request`) with the files deleted so far told and
   the message kept. The codes: `NotOwnMessage` and `UnclearFile` as they are; a read that was one page of several is `failed`
   (log `why=read_incomplete`); a deadline that did not fit is `busy` (log `why=deadline`); a refused read is `read_code`'s
   (`not_in_channel`, else `failed`); a mutation Slack refused, or that never left, is `post_refusal_code`'s; a closed
   client is `unavailable`. What it checks of the asker is the row's id and the handle bound to that row, which any program
   of the same account can read: attribution and accident-proofing among one account's programs, not a security boundary
   (as for posts, `may_post`). One `info` line a delete, `project chat: a session's delete`: `channel`, `ts`, `thread`
   (empty for none), `handle`, `row`, `outcome` (the outcome, with the code of a refusal), `step` (the Slack method that
   ended it, or `recheck` or `deadline`), `file` (the file id at that step, or empty), `why` (Slack's code held to
   `[a-z0-9_.]{1,64}`, else the fixed code), `deleted` (the ids deleted, joined by `,`) and `kept` (`id:why` pairs, joined
   by `,`), never a message's text, a file's name, a URL or a token; a refusal before Slack keeps the line with its code.
   Tests (`chat_ops_tests.rs`): `a_row_deletes_a_post_only_in_its_own_channel_under_its_own_handle_and_never_from_a_window`,
   `a_post_delete_is_told_as_it_ended_and_each_mutation_is_made_once`,
   `a_row_replaced_during_a_delete_stops_it_before_its_next_call`,
   `a_handle_rebound_during_a_delete_stops_it_before_its_next_call`,
   `a_delete_is_logged_once_with_where_it_stopped_and_only_ids_and_codes`; and the done test, `chat_mail_tests.rs`:
   `a_sessions_post_is_deleted_with_its_own_files_and_a_second_ask_finishes_a_half_done_one` (a file post deleted with its
   file, `files.info`, `files.delete` and `chat.delete` in that order; a `files.delete` Slack performed whose answer was lost
   is `unknown` and the same ask again is `deleted` with the same files; a file also shared in another channel is kept and
   stays), and `a_replys_file_post_is_deleted_whole_with_the_share_slack_lists_for_it` (a reply's file post as Slack was measured
   to list it: with no thread nothing is found and only the read is sent, with its thread the reply and its file go and the
   parent stays).
   Tests (`delete_tests.rs`): `the_read_finds_the_message_by_its_exact_time_or_ends_the_delete`,
   `a_message_that_is_not_the_apps_is_refused_after_the_read_alone`, `a_posts_files_are_read_from_the_message_alone`,
   `a_files_verdict_is_delete_only_for_the_apps_file_shared_in_this_one_message`,
   `an_unclear_file_stops_the_delete_before_any_mutation`,
   `the_files_go_before_the_message_and_each_stop_leaves_a_state_the_next_ask_finishes` (each mutation under each fault, and
   the same ask again), `a_post_with_several_files_judges_them_all_first_and_deletes_only_the_apps`,
   `the_delete_ends_at_the_read_when_the_message_is_not_to_be_deleted`,
   `a_recheck_that_fails_stops_the_delete_before_its_next_call`, `a_call_whose_deadline_does_not_fit_is_never_sent`,
   `a_slow_recheck_does_not_let_a_call_start_past_the_deadline`, `a_failed_files_info_ends_the_delete_before_any_mutation` (a
   dropped read, a 429 with and without a wait, two refusals, an answer that is no JSON and one that never comes each end the
   delete with nothing deleted, and the same ask again finishes it).

37. **A session reads its own channel back in one read, and a text of the channel never poses as a line of it.** The daemon's
   `chat.read {target, name, thread?, before?}` (`rust/backend/src/chat/ops.rs`, `read`) answers one line a message of the
   session's own project channel, or of one thread of it, built by `mail::read_lines` (guarantee 24: the line, its fields, its
   cuts and its one escape). It admits a read exactly as a delete: decode, then `Chat::admit` (so the channel is the one the
   registry's current row maps to now, in the workspace that mapping names: `stale_row`, `stale_mapping`, `unmapped`,
   `unavailable`), then the name must be that row's bound handle (`bad_request`), then the service's API; every refusal is
   before any Slack call. The role is not read, so a window that knew a row's handle could read too: attribution among one
   account's programs, not a security boundary, as for a delete and as `chat.history` already is for any connection. **One
   Slack call:** `Api::scan` of `ScanQuery::new(channel, thread, Bounds::new(Some("1.000000"), Some(before), None), 50)`, the
   read delivery's recovery already makes (both bounds, no cursor; the lower bound is the first second, since history refuses
   a zero one, guarantee 11, `chat_mail_tests::a_channel_read_never_sends_slack_a_zero_lower_bound`), `before` being the request's or the daemon's clock now
   (`setup::now`, the one clock-to-`Ts` rule), then one `Api::fill_names` over its records inside `NAMES_DEADLINE`, the scan
   within `READ_DEADLINE` under the read rules (a retry header in force refuses it `limited`). The reply is the lines
   (a channel read at most 50, a thread read at most 51 with the thread's first message on top), `more` (the page's oldest
   raw `ts`, only when Slack says older ones remain: the next read's `before`, which reads on with none twice and none
   missing, `a_session_reads_its_own_channel_in_one_scan_and_is_told_where_older_ones_begin`; a thread read follows its
   `more` the same way, with the thread's first message listed again at the head of every page so that a page reads alone, the
   one message that is listed twice, `a_thread_followed_through_its_more_time_lists_each_reply_once_and_its_first_message_on_every_page`) and `limited` (Slack's plan hides
   older messages). A message Slack lists with replies that is no record of the page is one `not-shown` line in a channel
   read (most often a deleted parent whose thread still has replies, which `chat.history` and the Chat drawer cannot show:
   a tombstone is `Unsupported`, never a record); the thread under it is read with `thread`. A thread Slack answers
   `thread_not_found` reads as no message, with no refusal, as the recovery pass reads it
   (`a_session_reads_a_thread_and_one_slack_does_not_find_is_empty`); any other error is `read_code`'s, and a read refused
   after admission (by Slack, or by the client's own checks of the query) logs one `warn` line, `a session's read was
   refused`, with the request's id, the op, the row, the channel, the thread (empty for a channel read) and `why`: Slack's
   own code for a refusal by Slack (held to `[a-z0-9_.]{1,64}`), else the error's fixed code, never a message's text, a
   name, a URL or a token (`chat_mail_tests::a_refused_read_is_logged_once_with_slacks_code_and_never_a_message`). The read marks no
   post as the user's own (only mail does, guarantee 24), and no line of it is a request to the session. Wire: `ChatReadReq`
   and `ChatReadRes`, additive, in the one op table; an older daemon answers `unknown op: chat.read`
   (`rust/protocol/CLAUDE.md`, guarantee 12). The read is bounded at 50 messages a call and nothing but the session's skill
   bounds how often a session reads, and a rate limit on a read pauses every read of that workspace, the window's and
   delivery's included (guarantee 13). Limits, not fixed: a post whose `ts` is ahead of the daemon's clock (a daemon clock
   behind Slack's) is not listed until the clock passes it, which is delivery's own limit (guarantee 26); `app` cannot tell
   this project's unmarked post from another app's; whether Slack lists a deleted parent with `latest_reply`, serves the
   replies of one, puts a row's file share into a thread as the fake plays it, and when its share reaches the channel's
   history, are unmeasured against Slack (`docs/defects.md`, CHAT-READ-UNMEASURED). Tests
   (`rust/backend/src/server/chat_mail_tests.rs`): `a_session_reads_its_own_channel_in_one_scan_and_is_told_where_older_ones_begin`,
   `a_session_reads_a_thread_and_one_slack_does_not_find_is_empty`,
   `a_read_under_another_name_or_of_another_projects_channel_reaches_no_slack_call`,
   `a_file_post_that_names_no_time_is_found_by_a_read_and_deleted`; the op's place: `dispatch_place_tests.rs`, and
   `chat_ops_tests::every_chat_op_name_has_a_handler_or_a_stated_answer`.

38. **Every new post in a channel but the person's own is counted, once each, until the person has read it.** `count::Counter`
   is a pure model, one per workspace, built from the workspace's person (the Slack id the start's `auth.test` under the
   user token named) and fed by its caller: each event the socket hands over (`event`: a new record, `record`, or a delete, `deleted`;
   an edit changes nothing), the records a delivering channel's pass hands over (`record`) and the window's record of the
   newest post a drawer showed (`seen`). A record counts when it is not the person's own and is after the mark of its place,
   whatever its origin: a session's post, which can be a periodic update, and another app's as a member's (the maintainer's
   decision of 2026-12-24; `every_top_level_post_but_the_persons_own_counts`). A record's place is the
   channel's top level or, for a reply, its thread, and a thread is a place only when, since the service started, the person
   started it, replied in it or was mentioned in it by a reply; any other reply never counts
   (`a_reply_counts_only_in_a_thread_the_person_posted_in`). A thread a mention makes theirs is read up to just before that
   reply, so the reply counts and one before it does not; a top-level post that mentions the person makes its thread nobody's
   (`a_reply_that_mentions_the_person_makes_its_thread_theirs`). At most `MAX_THREADS`, 64, threads a channel are kept, whichever
   way each came in; past it the one read longest ago leaves with its replies
   (`the_threads_and_their_replies_stop_at_their_bounds`). `Count.posts` and `Count.mentions` are the top level's,
   `Count.replies` and `Count.reply_mentions` the threads' together, at most `MAX_POSTS`. Beside the sums, `Counter::unread` says
   where the counted posts are: the oldest of the top level's, and each thread that has one, by its first message's time, with its
   oldest, their number and the mentions among them (`the_oldest_counted_post_and_each_threads_replies_are_told`); past
   `MAX_POSTS` the oldest is the oldest kept. `MAX_THREADS` is the wire's bound of the threads a channel's count names, so none is left out. Whether a post is the person's own is `mail::by_owner`, the one function the mail's first line
   uses too. A place's mark moves only forward: by the person's own post in that place to that post's `ts`, and by a `seen` of it to
   its `ts`, since every post at or before the newest one a drawer shows is one it showed or an older one; a reply moves
   its thread's mark alone and a top-level post the channel's alone, since a person can answer in a thread without having
   read the channel (`an_own_reply_clears_its_thread_and_not_the_channel`, `a_threads_seen_clears_its_replies`). A place holds its counted posts in one set of `ts`, and a delete
   removes its post from it (a delete names no thread, so it is looked for in every place), so a delete never takes an unread post's place; the channel also remembers the last `MAX_POSTS` deleted `ts`,
   and a record of one of them that comes later (a pass's, the socket's late copy, or a catch-up page asked before
   the delete) counts nothing, so a delete is not undone in whatever order it comes. Counting is idempotent by `ts` (a post
   received twice, by the socket and by a pass, counts once; one at or before the mark never counts), a later catch-up read
   may hand over what is counted already, and a `seen` reads every post at or before its time whatever order the post, its
   delete and the `seen` come in
   (all 120 orders of five events, a `seen` before a post it covers included). A place holds at most `MAX_POSTS` (the wire's 100) posts, the oldest leave first,
   and `Count.more` is true while a counted post dropped for it is after the mark. Each counted post also
   says whether it mentions the person, and `Count.mentions` is how many of the counted posts do: a post mentions the
   person when wire's `text_segments` reads a mention token in its text, `<@id>` or `<@id|label>`, of the person's own
   id, so a literal token the poster typed (sent escaped, and read as text), another id, `<!here>`, `<!channel>`, a user
   group and an id as plain words do not (`count_tests::a_mention_is_the_persons_id_in_a_mention_token_alone`); a post
   handed over twice keeps what it was first, and a mention leaves with its post. The mention is read from the text
   the record holds, which is cut at 8 KiB, so a token past the cut is lost. A
   workspace with no person (no user token, or the start's check unanswered) counts nothing and moves no mark, since
   its person's own posts cannot be told from another's. `Counter::counted` names the channels that have a count.
   **The daemon's half** (`rust/backend/src/chat/watch.rs`, `chat/counts.rs`): each workspace's owner makes its counter
   when it starts, before the socket is first taken, from the person's id as the start's check read it and the channels of
   its unit's plan (so every new and deleted record of those channels is counted whether or not any connection watches or
   the channel delivers); it feeds the counter from each take of the socket (`Own::hand_over`: every message event, the hub's own app's posts among them,
   a file's share in either form guarantee 2 names; a `file_shared` event is no message) and from the mail a delivering channel's pass recovers, and drops it when it ends,
   so a stopped service takes its counts with it and a reload that changes the plan starts them from zero. One task
   (`Chat::start_counts`, started by the daemon's boot with the workspace bus) makes the latest state, `ChatCounts`, from
   every counter and the sessions whose folder maps to each counted channel now (`Chat::resolve` on the blocking pool, which
   canonicalizes each folder, never in an owner's loop or a connection's), and stores it in the hub's one `watch` value only
   when it differs: a channel with no session is left out, so the total a window draws is the sum of what some session
   shows; at most 64 channels (the first 64 of the workspaces' counted channels in workspace and channel order; the event
   says nothing of the others, so a window's total may be short) and 16 sessions each, in the registry's order; again at each change of a counter and at each bus event but a row's
   work state, since only the bus tells that a session was made or removed (each event the socket hands over while any count
   stands resolves every session's folder again, a disk call each on the blocking pool; that is kept, since a session's folder
   can change under the task). Limits: a thread the person posted in before the service started is not known until they reply
   in it again or a reply in it mentions them, except one they started whose first post a catch-up read finds; a reply made while the socket was down is not
   counted, nor a post made while the daemon was down, though Slack's marker could now tell which are unread, nor one made since the
   service started and before its first hello, except a member's in a channel that delivers mail, whose pass recovers all three;
   `by_owner` takes a `Member` record alone, so if Slack gives a post made under the person's user token a `bot_id` (not measured,
   guarantee 2), the person's own post from the Chat drawer reads as an app's and counts until it is seen; a mention is a mention
   token in the post's text wherever it is, so one inside a code span or block counts (not measured against Slack's own notice),
   and an edit changes no post's mention; a
   post that has replies and was deleted, which Slack may tell as a change to a tombstone that normalization skips, leaves
   its post counted; a pairing or an unpairing of any project of
   the workspace restarts its service and so every count and every `seen` of it, which a delivering channel's pass
   then partly recovers; a person the start's check did not learn is learned only at the service's next start, until
   which the workspace counts nothing; and a reply that was also sent to the channel counts as the reply it is, and never as a top-level post.
   **The catch-up read** (`Own::catch_up` and `Own::caught`, `Counter::catch_up`): each socket hello after the owner's first
   take is a gap (guarantee 23), and the owner reads the newest page of top-level messages (`MAX_PAGE`, 20) of every mapped
   channel, each once, one at a time, the delivery's `read_pace` (1.5 s in the product, `Timing`) apart, on a task of its own, so
   the reads are never sent at once and no drawer's read waits behind them (the drawer's reads share only Slack's own rate
   limit, which refuses every read of the workspace for the retry header's wait, up to `MAX_RETRY_SECS`); a read still going when
   the next gap comes is dropped for it, and a read that fails, a rate limit's refusal included, is skipped with one debug line
   and not tried again before the next gap. The read starts at any rise of the socket's gap number the owner takes, a hello
   after a loss being the usual one. Each page goes
   to the counter whole: a post not the person's newer than the instant the owner started and than the channel's mark joins
   the count once however often it is read (so a post the socket already gave is not counted twice, and one from before
   the start never is, since with no mark known nothing older than the start may count); a counted post inside the page's
   range that the page lacks was deleted where no event told, and leaves; a post older or newer than the page is not the
   page's to say; the person's own post in the page reads what came before it. The first take of an owner reads nothing:
   with no mark known nothing before the start may count, so the start's read could count only the few seconds between
   the owner's start and its first hello, a post of which is lost. Limits:
   a gap that ends before the owner takes it is not read for, a page of 20 does not reach a post pushed past it by 20
   newer ones while the socket was down (nor a delete of a post older than the page, which stays counted), the instant the owner started is the daemon's clock set against Slack's `ts`
   (a clock behind Slack's counts a post from just before the start, one ahead of it drops a post from just after it), and
   a service a pairing restarts begins its counts and its start instant again. Tests: `count_tests.rs`:
   `a_catch_up_counts_a_new_post_once_and_none_from_before_the_start`,
   `a_counted_post_the_page_lacks_leaves_the_count_and_the_ones_outside_it_stay`,
   `the_persons_own_post_in_a_catch_up_page_reads_what_came_before_it`; the daemon's `server/chat_counts_tests.rs`
   `a_post_made_while_the_socket_was_down_is_counted_once`
   (the first hello reads nothing; the page's old post is not counted; a second read counts nothing again),
   `a_post_deleted_while_the_socket_was_down_leaves_the_count`, `the_catch_up_reads_one_channel_at_a_time_a_read_pace_apart` and
   `a_sessions_post_made_while_the_socket_was_down_is_counted_whether_or_not_the_channel_delivers`. A delivering channel is read
   too: the counter learns what its pass recovers through `record` (`Done::Passed`), but a pass hands over mail alone, which a
   session's or an app's post never is, and no deletes. The cost is one `conversations.history` for each such channel at each
   gap, beside its pass's own reads.
   **Reading in Slack clears.** The person's read marker of a place (`Api::last_read`, one call under the person's own token)
   moves that place's mark, never back, and no other place's (`slacks_marker_clears_top_level_posts_and_no_reply`,
   `slacks_marker_of_a_thread_clears_its_replies_alone`). A channel's is `conversations.info`'s `last_read`; a thread's is the
   `last_read` on its first message, which `conversations.replies` gives alone at a limit of one, taken only where that message is
   the thread's and says the person follows it (`subscribed`). Slack tells nobody that a person has read, so the
   workspace's owner asks (`Own::ask_marker`), only for a place with counted posts (`Counter::next_ask`), at once for one never
   asked for, 30 s after its last answer, 3 s at least after the workspace's last, the first due first and of those due at one
   instant the one whose last answer is oldest, one ask in
   flight (`AskPace`, in the delivery's `Timing`). `Counter::answered` takes each answer. Without the permissions an ask needs,
   `channels:read` and `groups:read` for a channel's and `channels:history` and `groups:history` for a thread's, Slack says
   `missing_scope`, which is the login's: it holds back every place of that kind, one counted later too, and none of the other
   (`Counter::no_scope`), and the token is kept, where a post refused with that code drops it (T1: a poll must never cost the
   person their posts). `Count.marks` says `no_scope` on every channel for the first and `no_thread_scope` for the second,
   where the channel's own ask does not say `no_scope` or `no_marker`. No `last_read` in the answer, `channel_not_found` or
   `thread_not_found` is no marker for that place, which `Count.marks` says of a channel (`no_marker`) and not of a thread. All
   are asked again after 10 minutes, never latched, since a person who adds the permissions may keep the same token and a connect
   with the same tokens restarts nothing. Any other failure leaves the marks and is asked again at the usual pace. The daemon
   logs one line with the answer's fixed code (`slack`, `no_marker`, `channel_not_found`, `thread_not_found`, `missing_scope`, or
   the failure's) and whether it is a thread's when a place's answer is another than its last. Tests: `api_tests.rs`:
   `the_read_marker_is_asked_under_the_persons_token`, `the_read_marker_of_a_thread_is_on_its_first_message`,
   `a_read_marker_refused_for_its_scope_keeps_the_persons_token`; `count_tests.rs`:
   `a_channel_is_asked_only_while_it_has_a_count_at_its_pace`, `a_thread_is_asked_for_only_while_it_has_counted_replies`,
   `a_channel_without_a_marker_is_asked_again_after_ten_minutes`, `a_thread_without_a_marker_is_asked_again_after_ten_minutes`,
   `a_permission_missing_for_threads_holds_back_no_channel_and_the_reverse`, `a_place_slack_refuses_keeps_no_other_from_its_turn`;
   `chat_counts_tests.rs`: `reading_in_slack_clears_the_count_at_the_next_ask`,
   `reading_a_thread_in_slack_clears_its_replies_at_the_next_ask`,
   `a_login_without_the_read_scopes_keeps_posting_and_clears_by_the_window_alone`,
   `a_login_without_the_history_scopes_still_clears_top_level_posts`,
   `no_slack_call_is_made_for_a_channel_with_no_count`. Measured of Slack on 2026-12-25, on one private channel under the person's
   token with `groups:history`: the first message of each of ten threads carried `subscribed` and `last_read`, and in two of them
   `last_read` had moved past the person's last reply by reading alone. Limits: not measured are a channel's own marker where it is private or the person is not in it, a public channel's
   threads, a thread the person does not follow and one whose first message was deleted (the log's line is the check at the first
   use); whether one of the ten was a thread the person started and never replied in, or one where they were only named, was not
   recorded, and a thread is asked for within seconds of its first counted reply, so one Slack has no marker of yet waits the 10
   minutes; a thread with no marker says so
   nowhere, and its replies stay counted until the thread is shown here or answered; a login with one of the two permissions of a
   kind, a private channel's or a public one's, has its places asked in turn, and each it may not ask for holds the kind back for 10
   minutes, so with r of those counted every place of the kind is asked about once in 10r minutes; at 3 s apart ten
   places are asked within 30 s, so with n of them counted, more than ten, each is asked every 3n s or a little more (64 threads of
   one channel: 192 s); a rate limit an ask meets holds every read of the
   workspace, as any read's does; a mail pass makes the call of a thread's ask too, up to 40 a minute, so with the asks' 20 a pass over about 40
   threads or more could go past the 50 or so a minute that Slack allows, which would hold the workspace's reads for Slack's wait and
   have the pass made again (read from the code, not seen); and a channel or thread marked unread in Slack stays read here.
   **A window is told, and clears** (`rust/backend/src/server/`, guarantee 16 there): a connection whose hello says
   `reads_chat_counts` is written the state in one `chat.counts` frame right after its hello's reply and one frame with
   the latest state for each change after it, and no other connection any; `chat.seen {target, thread?, ts}` is admitted as every chat
   action (`Chat::admit`: the service runs, the row is current, its folder maps to the target's channel; else the refusal
   is the usual `stale_row`, `stale_mapping` or `unmapped` and nothing changes) and moves that channel's mark, or with `thread`
   that thread's alone, to `ts`, so every reading connection is told. The hub reads no clock: a `seen` names a time and
   the mark moves to it, so a client admitted for the channel that names a time ahead of every post, a future one
   included, hides the posts made up to that time, and only the service's restart, which forgets every mark, undoes it. The window
   sends only the time of a post it drew. Limits: the first window to show a channel clears it for every window, and any
   client admitted for the channel, not only a window, may clear its count or hide later posts as told; a delete the socket lost in a reconnect leaves its post
   counted until the person reads the channel when the post is older than the 20-post page (more than 20 newer posts were made); a post Slack lists before an older one reaches the hub can be marked read
   with it.

The timestamp rule (exactly `<seconds>.<six digits>`) is wire's `Ts`; this crate builds only `Ts` values, so a record
never holds another form.

## Owns
`normalize.rs`: `normalize`, `Context`, `Normalized`, `Unrepresentable`, `ts_key`; it re-exports wire's record bounds (`MAX_RECORD_BYTES`, `MAX_TEXT`, `MAX_FILES`, `MAX_ID`, `MAX_NAME`, `MAX_FILENAME`, `MAX_MIME`) and the id grammar `is_id` (as `valid_id`), which wire owns. `http.rs`: `Http`,
`Request`, `Response`, `Secret`, `HttpError`, `is_slack_host` and the bound constants (`MAX_OPERATIONS`, `MAX_BODY`,
`MAX_SCAN_BODY`, `MAX_REDIRECTS`). `api.rs`: `Api`, `HistoryQuery`, `ScanQuery`, `Bounds`, `Upper`, `Continuation`,
`Page`, `ScanPage`, `MAX_SCAN`, `PostKind`, `PostOutcome`, `FileOutcome`, `Transfer`, `Transfers`, `Api::with_person`, `ApiError::NoPersonToken`, `FileVariant`, `FileFetch`, `MAX_TRANSFERS`, `Channel`, `ChannelList`, `JoinOutcome`, `Identity`, `identify`, `Identified` (and, under `cfg(test)` or `test-support`, `identify_for_test`), `ApiError` and the deadline constants and `MAX_NAMES`, `MAX_MEMBERS`, `MEMBERS_FRESH`, `Api::post_linked`, `Api::post_file_linked`, `Told`, `ASSUMED_RETRY`; `MAX_PAGE`, `MAX_CURSOR`, `MAX_LISTED`, `MAX_CHAT_FILE` (the largest file a post or a fetched original carries, 16 MiB), `MAX_THUMB` (the largest thumbnail, 256 KiB) and `MAX_RETRY` (wire's `MAX_RETRY_SECS`) are wire's, re-exported. `socket.rs`: `Socket`,
`Gap`, `GapCause`, `Taken`, `Status`, `SocketError`, `check_app_token` (and, under `cfg(test)` or `test-support`, `check_app_token_for_test`) and the bound constants (`MAX_PENDING`, `MAX_PENDING_BYTES`, `MAX_MESSAGE`);
`http.rs` also holds `Http::websocket`, the one way to a websocket, and `Http::check_websocket`, its destination check alone. `service.rs`: `Service`, `Status`, `ServiceError`, the end codes (`WRONG_APP`, `APP_TOKEN_REFUSED`, `BOT_TOKEN_REFUSED`) and the crate-private `End`. `watch.rs`: `Watches`, `Arrived`, `State`, `Loaded`, `Wake`, `WatchError` and the bound constants (`MAX_CHANNELS`, which wire's `MAX_WATCHED` repeats and `chat_and_wire_agree_on_the_numbers_they_share` holds equal, `MAX_KEPT`, `MAX_OVERLAY`). `count.rs`: `Counter`, `Count`, `MAX_POSTS`; the daemon's half, one counter for each running workspace and the one `ChatCounts` value, are `Hub`'s. `mail.rs`: `SENDER`, `MAX_MAIL`, `Filed`, `is_mail`, `by_owner`, `body`, `filed_of`, `read_lines`. `state.rs`: `State`, `StateError`, `MAX_FILED`, `encode`, `decode`, `path`, `write`. `traverse.rs`: `Order`, `Passed`, `Outcome`, `pass`, `MARGIN`, `MAX_PASS_READS`, `MAX_PASS_MAIL`. `delivery.rs`: `Delivery`, `Action`, `Filing`, `Verdict`, `Timing`, `FILE_GAP`, `MAX_QUEUED`. `config.rs`: `Config`, `Credentials`, `Secrets`, `SecretsFile`, `SECRETS_FILE`, `Resolution`, `ConfigError`, `resolve`, `MAX_WORKSPACES` (wire's, re-exported), the token grammar for a pasted token (`bot_token`, `app_token`, `user_token`), the writes (`fresh`, `secrets`, `pair`, `PairError`, `Write`, `Writers`, `write_config`, `write_secrets`), `read_file`, `MAX_FILE`, `config_dir`, and the crate-private `is_slack_id`, the one grammar of a Slack id. `fake_slack/` (under `cfg(test)` or `test-support`): the scripted fake Slack,
its websocket peer (`ws.rs`), a channel that answers history as measured (`history.rs`, which states what it infers) and
Slack's three upload steps (`upload.rs`, `Upload`) and one file's `files.info` and URLs (`files.rs`, `Files`), and
several workspaces in one fake (`teams.rs`, `Teams`), and a workspace's member list (`members.rs`, `Members`), and a
channel set's messages and files under a delete (`posts.rs`, `Posts`, `Fault`).
`mention.rs`: `link`, `Linked`, `Member`, `Index`, `Roster`, `MAX_READ` (crate-private), the rule of guarantee 35.

## Calls in
`sot_protocol::chat::{ChatRecord, ChatAuthor, ChatFile, Origin, Ts, is_id, escape_text, post_text_fits, MAX_*}` (and `text_segments`, `TextSegment`; `page_reply::unsafe_char`), `sot_protocol::ops::{MAX_PAGE, MAX_CURSOR, MAX_LISTED, MAX_RETRY_SECS, MAX_WORKSPACES, ChatUnlinked, ChatUnlinkedWhy}` (and, in a test, `MAX_WATCHED`), `serde_json::Value`; reqwest, rustls and
webpki-roots and tokio-tungstenite inside `http.rs` (`socket.rs` uses the library's `Message` and `Error` types; `api.rs` uses
`reqwest::Url` to build query strings). Dev only: `sot_platform::test_isolated` (`sot-platform` with `test-support`).

## Does not
Open a socket except through `Http::websocket`, call a file method outside `config.rs` and `state.rs`, write a credential anywhere but the secrets file `Secrets::file_of` names, through platform's private write, read a token from the environment, file mail, write a boundary (`delivery` decides each commit and the caller writes it), or resolve a row (it maps folders to channels from supplied facts). Define the
record's representation (wire's). Offer another way to the network, a retry helper or a generic outbound HTTP type.

## Dependencies (the web stack)
Pinned as measured on the branch `stack/web-tls`: `reqwest =0.13.5` (no default features; `rustls-no-provider`, `json`,
`stream`), `rustls =0.23.46` (no default features; `ring`, `std`, `tls12`), `webpki-roots =1.0.11`, all in the workspace
table; `tokio` from the workspace; `tokio-tungstenite =0.30.0` (no default features; `connect`, `rustls-tls-webpki-roots`, the
pin measured on that branch) and `futures-util 0.3` for the socket; dev, and optional under `test-support`: `tokio-rustls 0.26` (no default
features; `ring`, `tls12`) and `sot-platform` with `test-support`. The HTTP change added 37 `[[package]]` entries to
`Cargo.lock`, the socket 14 (`tungstenite`, `tokio-tungstenite`, `sha1` and its digest family, `data-encoding`, `rand`
0.10 and `webpki-roots` 0.26, which the websocket feature brings beside 1.0.11; its roots are never used, because
`Http::websocket` passes `Connector::Rustls` the one finished configuration). `sot-chat`'s own tree
(`cargo tree -p sot-chat --target all -e all`) holds no aws-lc, openssl-sys, cmake, pkg-config, vcpkg, bindgen or
native-tls (`wasm-bindgen` and `wit-bindgen`, on wasm targets, are other crates); of those crates the workspace lock
holds only pkg-config, through the frontend. The tree does hold reqwest's `rustls-platform-verifier` and its per-OS
readers (`rustls-native-certs`, `openssl-probe`, `schannel`, `security-framework`), compiled and never used, because
`http.rs` hands reqwest a finished rustls configuration. The one native build is `ring` through `cc` (a C compiler for the
target; the gate's `darwin-check`, on a Linux host with no Apple clang, gives `ring`'s build script the stand-in
compiler `scripts/tests/cc-stub.sh`, which writes empty objects because the check links nothing; hosted macOS builds
it for real). 
## The fake Slack
`fake_slack/mod.rs` (under `cfg(test)` or the `test-support` feature, which another crate's tests enable as a dev-dependency; guarantee 6 says what holds it out of a shipped binary) is an HTTPS server on loopback over real TLS (`tokio-rustls`), hand-written, scripted per
test (`Reply`: a status, raw bytes, a hang, a stall after bytes, an endless body, a dropped connection), recording each
request (with its path, query parameters, `Authorization` header and raw or JSON body), connection and handshake failure.
`Teams` answers several workspaces at once by the request's bearer, the fixture of every two-workspace test: each
workspace's own bot, user and app tokens (built at run time from its id), its channels, `auth.test` naming its id and
name, `bots.info` its app, `apps.connections.open` a URL whose ticket picks that workspace's socket, whose hello and
envelopes name its app, `users.list` the people a test gives it (`Teams::members`), and `revoke`, from which its bot
token is refused `token_revoked`. `Members` answers `users.list` from a list of entries (`Members::person`), in pages of
the request's `limit`, its cursor the next index; its keys are Slack's documented ones, not measured.
`Posts` answers `conversations.history`, `conversations.replies`, `files.info`, `files.delete` and `chat.delete` from one state of messages and files, so each call changes what the others say, as Slack was measured to on 2026-11-26: a share's message (no `subtype`, `upload: true`, one `files` entry), its file's `files.info` (the bot's `user`, `channels` or `groups`, `ims`, and `shares.public` or `shares.private` with one `{channel_name, reply_count, ts}` entry), a message deleted alone (gone with no tombstone, its file alive and shared nowhere), a file deleted alone (the message listed, its entry `{id, mode: "tombstone"}`), and the repeats (`file_deleted`, `file_not_found`, `message_not_found`). A thread share's entry (its `ts` the reply's own, with `thread_ts` and `latest_reply`), an image's, the entry's other keys (`is_silent_share`, `reply_users`, `share_user_id`, `source`, `team_id` and more) and the JSON bodies of `files.delete` and `chat.delete` were measured on 2026-11-26. Inferred, not measured, and stated in its docs: a private channel's shape, a placeholder for a deleted parent, and the codes `cant_delete_file` and `cant_delete_message`. A test makes one call of a method fail once with `Fault` (a dropped answer before or after Slack acts, a 429 with or without a wait, an error code, a hang) and moves the world during a call with `before`; `api_tests::the_fake_plays_a_shares_deletes_as_slack_was_measured` pins each measured fact, and `the_fake_posts_fail_once_and_a_dropped_answer_may_follow_a_change` the faults.
`Upload` answers the three file upload steps as SlackClaw measured them, an upload URL on `files.slack.com` (or a host a
test names) at the fixture's port, and a share with or without its `ts`. `Files` (a struct of public fields a test changes with struct update) answers one file's `files.info` (its
channels as `shares` or as the older `channels` and `groups`, its `thumb_*` and original URLs on `files.slack.com`) and
those URLs' bytes with a `Content-Type` a test sets, or a redirect; that a bot token's `files.info` lists the channels is inferred, not measured. It flushes after every
write and its listener has a 4 KiB send buffer, so output left unflushed in the TLS session hangs on Linux as it did on
Windows (`chat_operations_keep_bounds_after_caller_drop`, `/exact`, red until the flush). Its listener and connection tasks belong to the `FakeSlack`: `shutdown`
joins them within five seconds and a drop aborts them. Its fixed certificates (a CA valid to 2126 whose key was discarded,
a CA-signed server certificate, a self-signed one, each back-dated to 2025-01-01 so a host with a slow clock accepts them)
and their generation are described in its header; `.gitleaks.toml`
allows its two `.key` files by exact path and no other file.

A request that asks to upgrade is answered with `Reply::socket`: the fake runs the selected library's server
handshake (`accept_async`) over its TLS, then a script drives the connection through a `WsPeer` (`send`, `recv`, `drain`,
which lets the library answer a close, and `ignore_until_gone`, which never reads a frame, so never answers a close). It
counts sockets open now, the most open at once and all accepted: a socket is open until its script ends. The logical
host `wss-primary.slack.com` is in the certificate and the resolver, like the others.

## Tests
Paths are under `rust/chat/src/`.

| # | guarantee | test |
|---|---|---|
| 1 | result for every shape | `normalize_tests.rs`: `normalize_members_bots_edits_deletes_and_file_stubs`, `hostile_json_gives_an_explicit_result` |
| 2 | own posts by supplied identity only | `normalize_tests.rs`: `a_post_made_with_a_persons_token_reads_as_theirs` (pins the existing rule, green before the person's post changed), `normalize_members_bots_edits_deletes_and_file_stubs` (member prefix, member username, other bot), `with_no_identity_supplied_a_member_with_a_forged_prefix_is_a_member`, `a_prefix_in_an_own_posts_text_is_only_text`, `an_unreadable_own_post_keeps_its_origin_and_an_unreadable_reply_its_thread`, `an_own_share_as_slack_lists_it_with_no_subtype_reads_as_the_rows` (the measured shape with a comment and with the label alone is the row's, the same from another app's `bot_id` and from a member is theirs, an own message with the label and no file, `upload` set or not, is `Bot`, a file with no label is `Bot`), `an_own_file_share_takes_its_origin_from_its_label_and_a_members_does_not` (a row's label, a person's read as no label, an escaped name, a label with no comment, a comment holding a marker, five texts that are no label as sent, a member's and another bot's labeled share, metadata first, an own text post's label left to its metadata, an edit); `api_tests.rs`: `a_file_share_read_back_through_history_keeps_its_origin` (`post_file`'s shares answered by the fake's history as `fake_slack::listed_share` lists one, with no `subtype`) |
| 3 | bounds | `normalize_tests.rs`: `text_is_cut_on_a_character_boundary_and_marked`, `names_filenames_and_mime_are_cut_and_marked`, `only_eight_files_are_summarized_and_the_rest_counted`, `an_id_over_64_bytes_or_not_ascii_is_not_carried`, `a_record_never_exceeds_32_kib_of_json`, `names_lose_control_characters`, `a_normalized_record_round_trips_through_the_wire`, `a_filled_record_stays_within_the_record_bound` |
| 4 | attachment only | `normalize_tests.rs`: `an_attachment_only_message_keeps_its_files_and_has_no_text` |
| 5 | Slack destinations and authorization | `http_tests.rs`: `private_redirect_keeps_slack_auth_and_refuses_foreign_destinations` (the bot's token and a person's user token), `slack_hosts_are_slack_com_and_its_dot_boundary_subdomains`, `a_mutation_is_sent_once_and_never_followed_to_a_redirect`, `an_ambient_proxy_variable_is_ignored` (the test re-runs itself through `sot_platform::test_isolated` as a child with every proxy variable naming a dead address and expects a direct request; the helper fails the parent when the body was not entered exactly once or exited non-zero), `the_product_client_builds_and_refuses_off_port_plain_and_ip_destinations` (no network) |
| 6 | verified server, and no test root in a shipped binary | `scripts/tests/release-features-check.sh --prove` (the gate runs it: green for the real tree and for the feature on a dev-dependency alone; red with the feature on a normal dependency, in `default`, on the frontend, in a target table, or on a member only `--workspace` builds); the compile error is shown by a release build of `sot-chat` with the feature failing and a test build passing, and `sot-backend`'s `the_exported_fake_slack_answers_one_scripted_reply` (the export works); `http_tests.rs`: `an_untrusted_certificate_fails_before_any_http`, `a_name_the_certificate_does_not_cover_fails_before_any_http` (each with a passing control; the second also the resolver's refusal) |
| 7, 8 | deadline, admission, body bound | `http_tests.rs`: `chat_operations_keep_bounds_after_caller_drop`, `a_requests_own_body_bound_replaces_the_default_and_still_counts_the_stream` |
| 9 | one send, one request | `http_tests.rs`: `one_send_is_one_request_even_when_the_server_closes_mid_response` |
| 10 | no secret in a formatted value | `http_tests.rs`: `chat_secrets_stay_inside_daemon_boundaries` |
| 11 | exact history pages | `api_tests.rs`: `history_pages_exact_query_without_silent_completion`, `a_bound_without_exactly_six_fraction_digits_is_refused_before_sending`, `a_thread_continuation_under_a_lower_bound_alone_is_refused_unsent`, `a_scan_reads_999_and_its_bound_is_its_own`, `a_scan_page_names_its_raw_extremes_and_every_parents_latest_reply`, `a_limited_page_is_a_page_with_its_flag`, `a_replies_scan_at_999_may_hold_1000_with_its_parent`, `a_replies_page_holding_only_its_parent_with_no_more_is_an_end`, `a_scan_rechecks_its_bounds_and_refuses_a_limit_over_999`; `traverse_tests.rs`: `the_fake_history_refuses_a_zero_oldest_on_a_channel_and_not_on_a_thread` |
| 12 | one post, origin kept; a person's own token, nothing of the app | `api_tests.rs`: `a_persons_post_goes_with_their_token_and_names_nothing_of_the_app`, `with_no_person_token_a_persons_post_is_refused_unsent_and_a_refused_token_is_forgotten`, `lost_post_answer_is_unknown_and_never_resent`, `a_post_carries_its_author_and_every_unconfirmed_answer_is_unknown`, `a_post_read_back_through_history_keeps_its_origin`, `a_message_text_is_sent_escaped_and_bounded_escaped`, `the_read_marker_is_asked_under_the_persons_token`, `a_read_marker_refused_for_its_scope_keeps_the_persons_token`; `rust/backend/src/server/chat_ops_tests.rs`: `a_post_that_may_exist_is_logged_once_with_why_and_never_its_text` |
| 13 | retry header | `api_tests.rs`: `retry_header_paces_reads_and_preserves_mutation_draft` |
| 14 | deadlines | `api_tests.rs`: `every_operation_ends_at_its_deadline`, `name_lookups_together_end_at_the_names_deadline` |
| 15 | no raw Slack text | `api_tests.rs`: `slack_text_and_identity_failures_reach_no_caller_raw` |
| 16 | names | `api_tests.rs`: `names_fall_back_to_ids_without_unbounded_cache`, `fill_names_resolves_mentions_within_the_deadline_and_the_cache`, `a_cached_channel_name_is_read_with_no_request` (`Api::cached_name`, which the daemon's `chat.resolve` reply reads for a mapped channel's `name`: the cache alone, never a request), `the_configured_channels_names_are_looked_up_once` and `the_lookup_stops_at_a_scope_error_and_at_the_deadline` (`Api::channel_names`), `a_mapped_private_channel_is_named_and_an_unmapped_one_is_not` (the one rule: mapped, public or private; a mention of an unmapped private channel gets none); the daemon's `chat_watch_tests.rs`: `a_change_event_carries_the_names_the_cache_holds`; `chat_ops_tests.rs`: `a_resolve_carries_the_name_the_start_found_and_none_before_it` (the owner paragraph's lookup: a resolve never waits for it), `a_resolve_carries_a_mapped_private_channels_name` |
| 17 | ack first (C11) | `socket_tests.rs`: `socket_ack_precedes_slow_api_and_dispatch` (the fake sends each envelope only after the previous one's acknowledgement while the dispatcher is stalled on a lookup that never answers), `a_write_that_cannot_finish_retires_the_socket_within_the_write_bound` (a peer that never reads fills the buffers; the socket is dropped, not held, with idle far past the test), `an_envelope_of_another_app_is_not_acknowledged_and_ends_the_listener` (envelopes naming no app and the bot's own acknowledged, another app's not, the socket closed, one socket accepted and one open asked, `wrong_app`; a bot whose app is unknown acknowledges all), `a_hello_naming_another_app_ends_the_listener_before_any_envelope` (never live, nothing acknowledged; a hello naming no app, an empty one or a number is live) |
| 18 | one socket (C12) | `socket_tests.rs`: `disconnect_refresh_and_silent_close_keep_one_socket` (warning, refresh, silent close, a peer that ignores close, endless refreshes; peak open 1; stop bounded and final), `a_peer_that_ignores_close_is_forced_down_within_the_bound`, `the_product_numbers_are_the_measured_ones` (all eight product timings), `a_silent_socket_is_replaced_after_the_idle_bound` (ping shorter than idle, as in the product; replaced no sooner than idle and within a stated bound), `a_link_that_answers_is_kept_past_the_idle_bound`, `a_chatty_peer_that_never_answers_keeps_its_link`, `a_peer_that_only_pings_keeps_its_link` (a peer ping alone resets the idle clock), `every_slack_ping_is_answered_with_its_payload_while_the_consumer_stalls_and_the_queue_is_full` (a pong frame with the payload, in both states), `a_bare_end_of_stream_is_replaced_within_the_pacing_and_latches_a_gap`, `reconnects_are_paced_after_a_refusal_and_after_a_hello`, `stop_during_the_reconnect_pause_does_not_wait_for_it` (every test here that holds a link or a measured duration against a bound runs under `steady`: an attempt that fails beside a ticker that saw a pause of that bound's margin is run again, up to five times; a failure on an unpaused host fails the test and names the longest tick) |
| 19 | gaps (C13) | `socket_tests.rs`: `a_gap_opened_by_an_outage_survives_a_reconciliation_made_during_it`, `a_failed_event_or_a_lost_socket_during_a_reconciliation_keeps_the_gap`, `a_reconciliation_begun_before_a_hello_is_refused_by_it`, `overflow_latches_gap_without_blocking_ack` (a failed event; 300 envelopes over the count with every one acknowledged; a loss during a reconciliation survives it; ten 900,000-byte events over the byte budget), `an_events_message_keeps_its_origin_through_the_socket` |
| 20 | websocket bounds and destinations | `socket_tests.rs`: `a_message_over_one_mib_is_refused_before_it_is_read_whole` (one byte over is not delivered, exactly the bound is), `a_foreign_websocket_url_fails_visibly_and_leaks_nothing` (also eight spellings refused by `Http::websocket`), `a_rejected_open_ends_the_listener_and_an_unavailable_one_is_retried` (`invalid_auth` and `missing_scope` at 200, `token_revoked` at 403 and `not_authed` at 401 each one open and `app_token_refused`; a bare 403, a bare 401 and `internal_error` retried), `an_envelope_of_any_type_naming_another_app_ends_the_listener` (`slash_commands` and `interactive`) |
| 21 | configuration (M1, M2, C14's load half) | `config_tests.rs`: `a_user_token_is_optional_of_its_own_form_and_formats_as_a_mask`, `mapping_refuses_aliases_and_duplicates`, `a_mapping_whose_folder_does_not_exist_is_ignored_and_keeps_its_channel`, `resolve_explains_unmapped_invalid_and_disabled_delivery`, `a_second_workspace_as_the_files_own_is_refused_at_load`, `a_mapping_names_its_own_workspace_and_without_the_key_is_the_files`, `a_channel_id_is_mapped_once_whatever_its_workspace`, `pairing_in_another_workspace_writes_its_workspace_key_and_in_the_files_none`, `every_refusal_has_an_input_a_code_a_place_and_its_own_explanation` (a row per `ConfigError` variant, the boundaries, the two file names), `a_token_prints_no_bytes_and_a_load_error_quotes_no_secret_value`, `a_secrets_refusal_names_the_key_the_file_must_not_hold_and_never_a_value`, `the_reference_samples_are_accepted_by_the_parsers`, `loading_the_configuration_opens_no_secret_file` (an observing reader), `the_real_read_takes_a_regular_file_up_to_the_cap_and_nothing_else`, `a_planted_fifo_or_device_is_refused_without_a_wait` (the read runs on a thread with a 10 s guard that only a failing read reaches), `the_files_are_named_in_platforms_config_folder`, `a_delivering_file_has_at_most_32_mappings_and_a_file_not_delivering_has_no_bound`, `a_delivering_file_refuses_a_mapping_without_its_own_floor`, `a_mappings_own_mail_after_raises_only_its_channels_floor` (numeric order, no floor without the hub's value, the resolution's floor); the writes: `a_fresh_file_and_a_secrets_text_parse_back_and_format_no_token`, `pairing_edits_one_mapping_keeps_what_it_ignores_and_returns_only_what_loads`, `a_sessions_pairing_never_moves_a_folder_or_takes_a_held_channel` (the toml writer's text loads back; the read's cap), `a_refused_file_is_never_rewritten`, `a_delivering_files_new_mapping_carries_the_floor_it_is_given`, `the_secrets_go_through_the_private_writer_alone` (an observing writer pair, then platform's: the folder made, the secrets 0600 on Unix); the secrets files: `the_secrets_files_are_listed_by_their_two_names_alone` (decoy names, a subfolder), `each_secrets_file_is_admitted_or_refused_alone` (a dangling link on Unix is `Unreadable`), `a_named_file_must_hold_its_workspace_and_the_defaults_is_chat_secrets`, `a_folder_of_many_secrets_files_opens_at_most_the_bound` (refused files counted), `each_workspace_has_one_file_a_connect_writes`, `a_secrets_file_has_one_form`; `chat_tests.rs`: `every_connected_workspace_starts_its_own_listener` (the no-user-token line per file), `a_named_files_refusal_is_not_the_defaults`; `server/chat_ops_tests.rs`: the file post's refusals include a named secrets file at the config folder's top |
| 21 (the caller, M3) | every chat action rechecks the row and the expected pair; `resolve` joins the status | `rust/backend/src/chat_tests.rs`: `stale_row_or_mapping_cannot_post_or_fetch`, `no_action_is_admitted_unless_the_service_runs`, `resolve_joins_the_mapping_with_the_row_and_the_service_status`, `resolve_asks_the_hub_fact_first_and_the_row_before_the_file` |
| 21 (the caller, C1, M2's non-hub answer) | only the hub opens a chat file; folders through the real canonicalizer; retirement | `rust/backend/src/chat_tests.rs`: `only_hub_reads_chat_credentials_from_platform_config` (a non-hub of three kinds and a hub that stops being the hub, through an observing reader), `a_hub_with_missing_or_refused_files_is_off_and_writes_nothing`, `a_refusal_names_the_file_it_came_from`, `a_non_hub_in_a_shared_home_answers_not_hub_where_a_hub_maps_the_folder`, `mappings_are_admitted_against_the_canonical_folders_on_disk`, `a_mapped_folder_with_no_row_at_start_leaves_the_other_projects_mapped`, `a_row_made_after_the_start_in_a_mapped_folder_is_admitted`, `lifecycles_retirement_stops_the_running_service_within_its_bound`, `a_stop_that_does_not_finish_is_reported_incomplete_and_final`, `a_start_under_way_when_retirement_comes_is_ended_with_it`, `retirement_that_began_first_refuses_the_start`, `a_start_that_fails_leaves_the_chat_off_with_its_code_and_a_private_lock_folder_is_given`, `a_dropped_chat_lets_its_listener_go_and_a_start_after_a_stop_is_a_new_chat`, `a_lock_folder_that_cannot_be_made_leaves_the_chat_off_and_registered` |
| 21 (the caller: the reload) | one load path; a reload under the setup lock loads off the runtime first, then in one step stops only the units whose plan changed, whose file is gone or whose listener is not running or starting or has ended on its own (every unit when no lock folder), swaps (a kept unit the same `Arc`, a stopped one kept until its wait ends) and starts the new ones; each stopped unit and its old owner waited for alone on a task of its own, then replaced and started only while the units still hold it, or removed when its file is gone, so no workspace's stop holds another's reload, start or reply; its reply waiting only for its own workspace's stop and start; only the launched workspaces' owners started; an owner reads the plan of its own service's unit; nothing starts, is swapped or replaced after retirement began; each `SETUP_WAIT` give-up logged; the owner back to idle; one hub fact watch per chat, whatever its units and reloads | `rust/backend/src/chat_tests.rs`: `a_reload_applies_new_tokens_and_a_new_mapping_with_no_daemon_restart`, `a_hub_booted_without_chat_toml_starts_at_its_first_reload_and_retires_with_the_daemon`, `a_reload_after_retirement_began_starts_nothing`, `a_retirement_during_a_reload_stops_what_it_started`, `a_retirement_while_a_reload_waits_for_the_stop_starts_nothing`, `a_holder_of_the_setup_lock_edits_the_files_and_reloads`, `a_reload_whose_stop_outlasts_setup_wait_starts_nothing_and_says_so`, `a_reload_whose_start_outlasts_setup_wait_answers_starting_and_says_so`, `two_reloads_at_once_run_one_after_the_other`, `a_reload_restarts_only_the_workspaces_whose_plan_changed`, `a_reload_starts_again_a_workspace_that_is_not_running`, `a_stuck_stop_in_one_workspace_holds_no_others_reload`, `a_workspace_left_stopping_holds_no_later_reload_of_another`, `a_removed_workspaces_stuck_stop_is_still_reported_at_retirement`, `a_workspace_whose_file_is_gone_reads_missing_once_its_stop_ends`, `two_reloads_waiting_on_one_stop_start_the_workspace_once_from_the_last_plan`, `a_reload_with_no_lock_folder_stops_every_workspace`, `an_owner_reads_the_plan_of_its_own_services_unit_alone`, `a_reloads_answer_waits_only_for_its_own_workspace`, `one_hub_fact_watch_steps_every_workspace_down` (every workspace steps down after two reloads; the count of watches is review's, as no test reads it); `server/chat_watch_tests.rs`: `a_watch_through_a_reload_is_told_and_its_next_watch_is_served_by_the_new_service`, `a_reload_starts_its_service_only_after_the_old_owner_ended`, `an_ended_service_turns_the_chat_off_with_its_code_and_frees_its_lock`; `server/chat_mail_tests.rs`: `the_owner_runs_after_a_reload_with_no_watch`, `a_kept_workspaces_delivery_files_through_anothers_reload`, `a_reload_before_the_owner_sees_its_services_end_waits_for_the_filing_and_starts_it_again`; `server/chat_setup_tests.rs`: the done test's step 9 (a pairing in one workspace starts its listener and its owner again and leaves the other's running, its owner not started again and its watch told nothing) |
| 21 (the caller, B3i1: the mail jobs) | the recipient is the folder's one Claude row else its one Codex row and is absent without a live session; a filing names its row and files nothing after the hub moved; the start's read is every inbox's filings or a failure; the commit makes its folder | `rust/backend/src/chat/mail_tests.rs`: `the_mail_goes_to_the_folders_one_claude_row_else_its_one_codex_row`, `a_handle_moved_before_the_append_is_not_filed`, `a_handle_with_no_live_session_is_absent`, `a_filing_job_files_nothing_once_the_topology_names_another_hub`, `the_starts_read_gives_each_channels_filings_from_every_inbox`, `the_commit_writes_the_boundary_into_a_private_folder_it_makes` |
| 21 (several workspaces) | a unit, an owner and a delivery per workspace; one filing slot, one hub-fact watch, one set of transfer permits per daemon; admission by the target's workspace and the mapping's, so no request reaches Slack under one workspace's token for another's channel or user; each owner delivers, passes over and publishes its own workspace's channels alone; a filing's names looked up before the slot; a refused watch leaves no desk | `rust/chat/src/fake_slack/teams.rs`: the `Teams` fake records every request whose bearer is one workspace's and whose channel or user is another's (`crossed`) and fails the test that drops it holding one, so every two-workspace test below is also a test of no crossing (`a_channel_of_another_workspace_is_no_such_channel` alone crosses on purpose); `rust/backend/src/server/chat_setup_tests.rs`: `two_workspaces_from_nothing_each_project_reads_and_posts_in_its_own` (the plan's done test, the daemon's half; one workspace's publish keeps the other's states), `a_target_naming_another_running_workspace_for_the_rows_channel_is_stale_mapping` (history, post, file, watch and a row's file post, none reaching Slack), `a_channel_of_another_workspace_is_no_such_channel`, `the_workspaces_op_keeps_a_failed_workspaces_name`, `resolve_judges_a_row_by_its_own_workspace_and_an_unmapped_row_by_whether_any_runs`, `a_connect_that_would_push_a_served_workspace_past_the_bound_is_refused`; `server/chat_mail_tests.rs`: `two_workspaces_file_their_own_mail_one_filing_at_a_time` (each post to its own row; the second workspace's filing lands no sooner than `FILE_GAP` after the first's held filing is released, its names looked up while the first held the slot), `a_filing_waiting_behind_another_workspaces_ends_at_once_with_its_delivery`; `server/chat_watch_tests.rs`: `a_refused_watch_of_an_unknown_workspace_leaves_no_desk`; `rust/backend/src/chat_tests.rs`: `a_workspace_whose_start_fails_leaves_the_others_running`, `a_held_workspace_waits_alone`, `retirement_stops_every_workspace_within_its_bound`, `a_retirement_between_register_and_starting_finds_every_workspaces_start`, `a_reload_after_retirement_began_starts_no_workspace`, `a_workspace_with_no_file_is_not_connected_and_its_refused_file_is_its_own`, `one_hub_fact_watch_steps_every_workspace_down`; `rust/backend/src/chat/watch_tests.rs`: `one_channel_id_in_two_workspaces_is_two_slots`, `the_watch_bound_counts_every_workspace`, `an_end_tells_and_clears_only_its_workspaces_slots`, `a_workspaces_status_names_only_its_own_connections_and_channels`, `the_daemons_filings_take_one_slot_file_gap_apart`, `a_dropped_filing_waiting_at_the_slot_files_nothing`; `service_tests.rs`: `two_services_share_the_transfer_permits_they_are_given` |
| 22 | one listener (C14's running half) | `service_tests.rs`: `the_service_api_holds_the_credentials_user_token`, `duplicate_workspace_or_app_has_one_listener` (a second service in this process: `Held`, no call, no socket; start after stop), `a_token_for_another_workspace_is_refused_before_serving`, `stop_is_bounded_final_and_repeatable_and_the_lock_waits_for_the_listener` (a peer that ignores close; the lock held while stopping, free after), `a_handle_kept_across_stop_is_refused_by_every_call`, `the_lock_is_dropped_with_the_task_before_stop_returns` (the abort is awaited), `a_lock_that_cannot_be_made_is_not_held_and_the_codes_are_fixed`, `a_second_concurrent_stop_returns_at_once_and_the_status_reaches_stopped`, `a_stop_before_the_socket_connected_returns`, `a_dropped_service_releases_the_lock_only_with_its_listener`, `a_killed_holder_leaves_the_workspace_free` (a second process; SIGKILL), `a_child_started_by_the_daemon_does_not_keep_the_lock` (Unix only; relies on platform's close-on-exec, which no chat mutation reaches), `a_bot_token_refusal_ends_the_service_and_a_missing_scope_does_not` (a row's post and a read refused by a token code end it `bot_token_refused`; `missing_scope`, a person's refusal, a bare 403 to a read and a post, and a stop do not; the app read at the start, unknown with its code when `bots.info` fails), `an_ended_service_ends_its_watches_wait_and_frees_its_lock` (a hello of another app: the wait in flight `Stopped`, every channel `Needed`, nothing taken, no new `Watches`, `Stopped`, a second service started), `a_refused_join_or_file_step_ends_the_service`, `an_end_after_the_claim_ended_is_no_end_and_the_first_end_stays`; `api_tests.rs`: `the_bots_app_is_read_at_start_and_a_failure_leaves_it_unknown` (one `bots.info` under the bot's bearer for its `bot_id`; a refusal, no app, an app that is no id and a dropped connection each an error that ends nothing; no bot id, nothing asked) |
| 23 | watching (M5) | `watch_tests.rs`: `the_events_taken_are_handed_over_whole_in_take_order_and_once`, `the_gap_number_only_rises_and_a_cleared_gap_does_not_lower_it`, `watch_snapshot_overlap_and_lag_resynchronize` (live edit, delete and add during a snapshot; a new message never replaces; the overlay at its bound and one past it), `a_gap_makes_every_watch_incomplete_until_a_later_snapshot_and_clears_only_then` (a gap pending, a second gap during a resync, a refused clear, the value given), `a_gap_with_nothing_watched_clears_and_a_watch_begun_after_it_needs_no_resync`, `events_nobody_keeps_and_answers_nobody_wants` (an unwatched channel, replies, an unwatch and a re-watch during a snapshot, a failed snapshot, an old page's edit and an unheld delete), `syncing_a_gap_already_known_keeps_a_complete_watch`, `a_snapshot_replaces_what_is_held_and_a_queued_event_never_wins_over_it`, `a_burst_after_the_events_were_taken_refuses_the_snapshot`, `a_gap_read_before_a_newer_one_was_seen_cannot_roll_the_model_back`, `no_interleaving_of_a_snapshot_a_pump_and_the_source_ends_complete_over_a_lost_event` (all 4,200 orders of a snapshot task (begin, fetch, read the gap, answer), a pump task (two pumps, a reconcile, then one more pump when `wait` says look) and the source, two starts, delivered or lost third edit, so 16,800 runs, each through a `Service` over a socket with no task, so the product's own take and wake run: a complete channel is never stale, a gap is never cleared over a stale model), `begin_applies_the_events_it_is_given_to_every_channel_whether_or_not_it_begins`, `a_snapshot_keeps_only_this_channels_top_level_messages`, `timestamps_order_numerically_on_validated_values`, `the_watch_is_bounded_in_channels_ids_and_messages`; `socket_tests.rs`: `take_hands_over_every_pending_event_and_the_gap_and_frees_the_budget`, `wait_wakes_on_a_gap_and_on_an_event_and_takes_nothing` (the event arrives while the wait waits); `service_tests.rs`: `the_watch_clears_the_services_gap_and_a_stopped_service_clears_nothing`, `a_stop_makes_every_watch_owed_a_snapshot_and_a_stranger_clears_nothing`, `a_wait_woken_while_the_stop_is_under_way_answers_false`, `a_dropped_service_ends_its_watch`, `a_stop_under_way_already_ends_the_watch` (a cancelled stop leaves `Stopping`), `loaded_reads_its_own_services_gap_and_a_stop_ends_what_was_pending_and_the_claim`, `a_pump_loop_beside_a_latched_gap_sees_it`, `wait_wakes_for_a_gap_and_an_event_sees_what_is_queued_and_ends_with_the_stop`, `a_wait_in_flight_ends_at_the_stop`; `watch_tests.rs` also: `pump_and_begin_apply_the_services_events_in_the_call_that_takes_them`, `a_service_has_one_watches_and_no_other_reads_its_events` (a stranger's take, answer and wait), `many_threads_asking_at_once_get_one_watches` (8 threads, 3,000 rounds) |
| 24 | mail body, reader, origin | `mail_tests.rs`: `hostile_chat_is_one_marked_mail_record`, `a_mail_body_is_bounded_and_says_it_was_cut`, `an_omitted_record_is_its_header_and_a_cut_ts_line`, `filed_of_reads_only_what_body_writes`, `origin_filter_delivers_people_without_row_loops` ; `a_mail_names_its_channel_by_name_when_the_name_is_given`; `rust/backend/src/server/chat_mail_tests.rs`: `a_filed_mail_names_its_channel_when_the_name_cache_holds_it`; `a_read_line_names_the_message_its_author_and_its_files_then_its_first_words`, `a_read_lists_a_hidden_thread_parent_in_its_place_and_a_thread_read_lists_none`, `no_channel_text_or_name_poses_as_a_line_of_the_read`, `the_worst_read_line_fits_its_bound` |
| 25 | boundary file, filed set | `state_tests.rs`: `the_boundary_is_the_later_of_the_file_and_the_floor_and_a_commit_never_lowers_it`, `an_unreadable_state_file_stops_its_channel` (not a `Ts`, no line end, a second line, over 4 KiB, not UTF-8, a directory, on Unix a FIFO), `a_missing_file_is_the_floor` (no filing moves it; the encoded line end), `the_merge_takes_only_this_channels_filings_above_the_boundary`, `a_set_over_the_bound_keeps_every_filing_above_the_boundary_and_says_so`, `a_ts_at_or_below_the_boundary_is_settled_and_one_above_it_only_when_held`, `the_file_is_named_from_validated_ids_alone` |
| 27 | one queue, filed once, paced, after the start's read; passes owed, the backoff, the commit | `delivery_tests.rs`: `a_post_seen_live_and_by_a_pass_is_filed_once` (taken twice, in flight, out of `ts` order, the same `ts` in two channels, a live event then the pass's result and the reverse, each with a refusal that must not be retried), `live_mail_is_filed_once_and_a_refusal_owes_a_pass`, `an_omitted_live_record_owes_a_pass_and_is_not_filed`, `filings_are_at_least_file_gap_apart_from_a_return`, `nothing_is_filed_or_passed_before_the_starts_read_is_in`, `the_queue_and_a_channels_filed_set_are_bounded_and_a_dropped_post_owes_a_pass`, `a_post_at_or_below_the_boundary_is_never_queued_and_owes_nothing`, `a_returns_report_is_true_once_when_it_takes_the_set_past_its_bound`, `a_pass_is_owed_after_every_newer_gap_a_held_or_dropped_filing_and_by_the_sweep` (the sweep with nothing filed, one pass for one gap, `read_pace`, `Order.seen`), `the_commit_moves_the_boundary_to_h_or_to_the_last_filing_before_the_first_that_was_not` (the four cases, the `Truncated` limit and its owed pass), `a_commit_never_reaches_a_post_still_pending`, `a_commit_that_leaves_a_candidate_unfiled_backs_off`, `pass_candidates_never_take_the_queue_past_its_bound`, `a_live_filing_says_it_is_live`, `a_full_filed_set_is_drained_by_its_owed_pass`, `a_channels_failing_passes_never_starve_another` (a channel skipped or failing every time, another passed once), `a_gap_during_a_pass_owes_another`, `the_sweep_runs_from_the_last_completed_pass`, `a_pass_owed_by_a_refusal_is_not_owed_again_once_it_has_completed`, `backoff_doubles_to_its_cap_and_a_complete_pass_resets_it` (also a rate limit and a skipped pass) |
| 28 | the setup's checks | `api_tests.rs`: `identify_answers_the_tokens_workspace_and_no_error_carries_a_token` (another workspace answered, `bot_id` dropped when invalid, one bearer request with no workspace sent, each `Malformed` case, Slack's code, an echoed token, 500, a 429 that refuses no later call, a dropped connection; no error shows the token or a URL); `socket_tests.rs`: `an_app_token_check_tells_the_app_by_one_socket_and_refuses_a_foreign_url` (one POST under the app token per check, a Slack URL dialed once and its `hello`'s app answered with the socket gone, a foreign or `ws` URL `destination`, a URL over 2 KiB, no URL and HTML `malformed`, `ok: false` `invalid_auth` and 401 `rejected`, `ratelimited` and 503 `unavailable`; no refused answer dialed; no error shows the token, the ticket or a host), `a_probe_socket_acknowledges_no_envelope_and_an_untold_app_is_none_within_its_waits` |
| 29 | the picker's calls | `api_tests.rs`: `a_channel_is_given_by_its_id_or_its_name_without_case_or_one_hash` (a given channel is an id only when it is a Slack id beginning `C` or `G`, and a name matches the listed channels of that name, one hash and case ignored), `the_channel_list_follows_the_cursor_to_its_bound_and_fails_whole` (the request's parameters and cursor, skipped entries, the five-page cap and `more`, a repeated or oversized cursor, a failure or a rate limit on a later page, a page of the wrong shape), `a_channels_facts_come_from_one_read_and_the_naming_rule_reads_them` (the facts, the defaults for what Slack leaves out, a refused id unsent, and `author_name` and `channel_names` agreeing with them), `a_join_is_sent_once_and_already_in_channel_is_joined` (each refusal, each unconfirmed answer, none resent, a bad id and a closed client unsent) |
| 30 | the window's pairing, and a session's unpairing | `server/chat_setup_tests.rs`: `a_window_pairs_a_row_with_a_public_channel_the_app_joins_and_watches_it_at_once`, `a_private_channel_the_app_is_not_in_is_refused_unjoined`, `a_join_without_the_scope_is_not_in_channel` (a refused join and an unacknowledged one, each sent once), `unpairing_removes_the_mapping_and_the_channel_and_the_row_reads_unmapped`, `a_channel_of_another_existing_folder_is_taken_and_one_of_a_missing_folder_is_taken_over`, `a_pair_that_changes_nothing_writes_and_reloads_nothing` (a hand comment survives), `a_delivering_files_new_mapping_floors_at_the_clock`, `a_hand_edited_file_the_load_refuses_is_never_rewritten`, `a_hub_deposed_since_its_boot_writes_nothing`, `the_channel_list_needs_a_running_service_and_a_window`, `a_session_pairs_another_project_by_name_and_never_moves_or_takes_a_channel`, `a_session_names_a_channel_that_is_missing_twice_or_private_and_nothing_is_joined`, `a_session_pairs_another_project_by_id_and_never_moves_or_takes_a_channel`, `a_session_pairs_by_an_id_only_a_channel_the_app_can_be_in_and_a_refusal_joins_nothing`, `a_session_pairs_in_the_workspace_it_names_and_waits_for_that_workspaces_restart`, `a_session_pairing_in_a_delivering_file_floors_at_the_clock_and_says_mail_follows`, `a_pairing_that_was_written_is_answered_paired_whatever_became_of_its_row`, `an_already_paired_refusal_names_the_mapping_the_file_holds_though_it_is_not_loaded`, `the_edit_under_the_lock_keeps_the_sessions_rules_against_what_lands_after_the_join`, `an_unchanged_pairing_joins_nothing_though_the_app_has_left_the_channel`, `a_session_unpairs_another_projects_folder_by_slug_and_again_changes_nothing`, `a_session_unpair_waits_for_the_restart_of_the_workspace_it_removed_the_mapping_from`, `a_session_unpairing_is_refused_for_a_handle_not_its_rows_an_unknown_row_or_the_anchor`, `a_daemon_with_no_chat_configuration_refuses_an_unpairing_before_reading_or_writing`, `a_pairing_is_logged_with_who_made_it`, `a_log_line_never_carries_a_clients_text_as_structure`; `dispatch_place_tests.rs`: the ops are jobs |
| 32 | a file shared once | `api_tests.rs`: `with_no_person_token_a_persons_post_is_refused_unsent_and_a_refused_token_is_forgotten` (a person's share with no token refused, nothing sent), `a_persons_file_share_uses_their_token_and_carries_the_comment_alone` (steps 1 and 3 under the person's bearer, step 2 under none, the escaped comment alone or no `initial_comment`; a token refused at step 1 or 3 forgotten, the next share unsent), `a_file_is_uploaded_unauthorized_and_shared_once_with_its_label` (three requests in order, step 1's name and length, the bytes equal and step 2 without authorization, step 3's file, channel, thread and escaped label; the label alone with no comment; every input refused unsent, the bounds themselves carried, a closed client), `only_the_share_can_be_unknown` (a drop or a timeout at step 1 or 2 refused with no share sent; a drop, a timeout, a 503 or an `ok` without the file at step 3 unknown, each sent once), `a_share_with_no_ts_is_posted_with_its_file` (and a private channel's share), `a_foreign_upload_url_is_refused_before_any_byte_and_nothing_is_shared` (`other.example`, two lookalikes, a URL over 2 KiB; one connection), `a_third_transfer_is_busy_at_once_and_a_dropped_one_frees_its_permit`, `a_file_post_shows_no_token_or_private_url_in_any_error` (sentinels in the upload URL and the token, echoed by each step), `a_rate_limit_refuses_a_file_post_unsent` (at step 1, and the wait refusing the next unsent; at step 3, sent once) ; `a_share_with_no_time_asks_files_info_once_and_never_takes_a_threads_own_time` |
| 31 (another app) | without `replace_app`, a connect writes only when no chat of its workspace runs or starts, or the running app is told and is the tokens' app; any other is refused `other_app`, nothing written or restarted, with the body; decided under the setup lock, a start waited for first and a running chat's unknown app asked for once and kept; an app Slack still does not tell, on either side or of the running chat, is asked about; stalled questions hold the reply one `READ_DEADLINE`, a stalled ask for the running app one more, and a start `SETUP_WAIT`; `replace_app` replaces; the same app's tokens, an ended chat and a first connect never asked about; the bot's app is one `bots.info` on every connect | `server/chat_setup_tests.rs`: `another_apps_tokens_change_nothing_until_the_window_says_to_replace_the_connected_app`, `a_connect_whose_tokens_app_slack_does_not_tell_is_asked_about_and_writes_nothing`, `tokens_whose_apps_are_not_both_told_are_asked_about_only_while_a_chat_runs`, `a_connect_is_asked_about_while_a_chat_runs_untold_and_never_once_it_has_ended`, `a_connect_during_a_start_waits_for_it_and_is_asked_about`, `a_running_chat_whose_app_its_start_could_not_tell_is_asked_for_it_at_a_connect`, `an_app_known_only_once_the_lock_is_taken_is_asked_about`, `stalled_questions_hold_the_reply_one_reads_deadline_each_and_a_start_the_setups_wait`, `the_connected_apps_new_tokens_are_never_asked_about`, `one_slack_apps_three_tokens_connect_a_first_time_and_again`, `a_workspaces_first_connect_is_never_asked_about`; `api_tests.rs`: `a_connects_bot_token_is_asked_its_app_once_under_its_own_token` |
| 34 | no set of tokens told to be two Slack apps' is written: `mixed_apps`, with `replace_app` or without, beside a running chat and on a first connect; nothing written or restarted, no probe socket left open, no token byte in a reply or a log line | `server/chat_setup_tests.rs`: `a_set_of_two_slack_apps_tokens_is_never_written`, `tokens_whose_apps_are_not_both_told_are_asked_about_only_while_a_chat_runs`; `socket_tests.rs`: the probe's two tests (row 28) |
| 31 (the user token) | the user token's absence, form, refusals, other workspace and transport; nothing written; the done test of a person's post | `server/chat_setup_tests.rs`: `each_answer_of_the_user_tokens_check_has_its_code_and_writes_nothing`, `a_hub_whose_secrets_hold_no_user_token_says_so_and_posts_nothing_for_a_person`, `a_window_connects_three_tokens_and_its_post_goes_out_as_the_person`; `server/chat_ops_tests.rs`: `a_persons_post_slack_refuses_is_not_a_member_or_forgets_the_token`, and the extended `each_api_error_has_its_stated_code`; `config_tests.rs`: `a_secrets_text_holds_the_three_tokens_and_parses_back` |
| 31 | a window's only; the hub fact at the op; the three tokens checked, nothing written before; only Slack's answers that name the token refuse it, its state and the transport are `failed`; the closed mark read again under the lock; another workspace and a refused `chat.toml` refused and left as they are; the secrets owner-only and whole, a fresh `chat.toml` only when missing; a failed write `not_saved`; the reload; no token byte in a log line of any thread or a reply; the reply after a failed start; `resolve`'s `unconfigured` | `rust/backend/src/server/chat_setup_tests.rs`: the plan's done test `from_nothing_a_window_connects_pairs_and_reads_its_channel` (from no chat file a window connects, `chat.toml` is the fresh one, lists, pairs, watches and gets a socket post as `chat.changed`; the secrets owner-only and the four keys, `chat.toml` loads with the mapping, no token byte in a reply, an event or a log line of any thread), `each_answer_of_the_two_checks_has_its_code_and_writes_nothing` (the forms, the token refusals and Slack's state and the transport on each check), `a_connect_from_a_row_or_on_a_computer_that_is_not_the_hub_writes_nothing`, `a_retirement_that_begins_while_slack_is_asked_writes_nothing`, `a_write_that_fails_is_not_saved`, `a_connect_whose_start_fails_is_saved_and_resolve_says_start_failed`, `resolve_says_why_a_service_ended` (`wrong_app`, `tokens_refused` for each refused token), `a_connect_of_another_workspace_adds_it`, `a_connect_that_would_push_a_served_workspace_past_the_bound_is_refused`, `resolve_says_unconfigured_for_each_reason_a_connect_fixes`, `a_connect_while_running_replaces_the_tokens_and_restarts` (asked about first: its running app is not told), `a_new_slack_app_outside_a_mapped_channel_is_told_not_in_channel_until_it_is_invited` (the workspace's `unread`, with two apps in one workspace), `a_connect_replies_before_its_mapped_channels_are_read`, `the_reads_of_the_channels_an_app_cannot_read_end_at_their_bound`, `the_channels_an_app_cannot_read_are_at_most_max_watched_with_bounded_names`, `what_a_connects_task_found_goes_with_the_service_it_read_through`, `an_older_connects_task_never_replaces_a_newer_connects_list`; `socket_tests.rs`: `an_app_token_check_tells_the_app_by_one_socket_and_refuses_a_foreign_url` (a 503 and `ratelimited` are `unavailable`); `dispatch_place_tests.rs`: `the_lists_are_disjoint_and_reasoned` (the setup ops are jobs) |
| 35 | an `@` name a mention of one member; nothing typed unescaped; the member list paged, bounded, kept, never waited past its deadline | `mention_tests.rs`: `a_unique_name_becomes_a_mention_by_any_of_its_names`, `the_rule_whole_names_first_then_a_first_name`, `mentioned_shows_the_real_name_beside_a_display_name_that_differs`, `no_member_name_can_forge_the_report`, `every_entry_ends_with_the_handle_and_fits_its_bound`, `the_documented_report_lines_are_the_functions_output`, `a_name_that_extends_another_by_punctuation_never_takes_the_mention`, `every_mention_made_is_to_a_member_one_of_whose_names_is_spelled_there` (every text of up to four tokens over thirteen, about 30,000, for a person and a row: each mention is to a member one of whose names is spelled at its `@`, and `mentioned` is exactly the members sent), `a_combining_mark_after_a_name_is_part_of_the_word`, `a_member_whose_id_is_not_an_id_is_no_member`, `a_post_reads_at_most_max_read_names`, `a_reverted_link_is_named_first_even_past_the_cap`, `an_expired_member_list_is_read_again`, `case_punctuation_a_possessive_two_mentions_and_both_ends`, `no_member_stays_text_and_is_named`, `nothing_typed_reaches_slack_unescaped`, `a_persons_channel_wide_words_notify_and_a_rows_never_do`, `inside_code_a_quote_an_address_or_a_word_nothing_is_linked`, `a_list_not_read_or_too_large_links_no_name_and_says_why`, `a_text_that_linking_would_push_past_its_room_goes_as_typed`, `the_names_left_as_text_are_at_most_max_mentions_and_each_once`, `a_person_and_a_row_mention_in_a_channel_and_a_thread`, `a_file_comment_mentions_and_a_rows_label_never_does`, `the_member_list_is_read_only_for_a_name_paged_and_kept`, `a_workspace_over_the_bound_links_no_name_and_says_so`, `a_failed_or_slow_member_list_posts_the_text_once_and_says_so`, `a_name_resolves_only_among_its_own_workspaces_members`; the daemon's replies: `rust/backend/src/server/chat_setup_tests.rs`: `two_workspaces_from_nothing_each_project_reads_and_posts_in_its_own` (step 8), `chat_ops_tests.rs`: `row_verbs_target_current_thread_and_submit_once`, `a_row_posts_a_file_of_its_folder_under_its_own_handle_once` |
| 33 | a picture of the channel, bounded | `api_tests.rs`: `a_fetch_reads_only_a_picture_shared_in_its_channel` (the thumbnail and the original with the bearer, to the file's host; another channel's file, a file shared nowhere, a PDF, an SVG, a direct message's share and an original over the bound each with no GET; a JPEG, a GIF and a WebP; a thumbnail of a large original or with no `size`, an original with no `size` `Malformed`; both membership forms and a private share; `url_private` without a download URL; a file Slack does not know, an `info` for another file, a bad id, a closed client and one closed while `files.info` was answered, which sends no GET; the `Debug` of a result), `a_thumbnail_falls_back_to_a_small_original_and_never_to_a_large_one` (the three keys' order; a small original at exactly `MAX_THUMB`; one byte over `NoThumbnail` with no GET), `an_answer_that_is_not_an_image_is_refused` (HTML, octet-stream, `image/` alone, SVG, icon, `image/jpg` and no type refused; a type in capitals with parameters, JPEG, GIF and WebP accepted; no bytes), `each_variant_is_read_under_its_own_deadline` (a stalled thumbnail times out at a read's deadline and a stalled original at the transfer's), `a_fetch_is_bounded_while_it_streams` (a false `size`; one byte over and exactly the bound, both variants), `a_fetch_redirected_off_slack_sends_nothing_there` (two foreign hosts, no request reaches them; a redirect within Slack keeps the bearer), `a_fetch_shares_the_transfer_permits_and_a_rate_limit_waits_the_next_read` (two stalled originals make a fetch and a post `busy` at once; a dropped one frees its permit; a 429 on the URL), and the token test `a_file_post_shows_no_token_or_private_url_in_any_error` (extended: a fetch's errors) |
| 36 | a delete of a post: the read first, the app's own message only, each file judged before any is deleted, files then message, each stop finished by the same ask, a fresh admission before each later call, one deadline, the daemon's admission, outcomes and log line | `delete_tests.rs`: the twelve named in guarantee 36 (`a_files_verdict_is_delete_only_for_the_apps_file_shared_in_this_one_message` is a table over `files.info` as the fake plays it from Slack's measured answers and the variants of each part); `api_tests.rs`: `the_fake_plays_a_shares_deletes_as_slack_was_measured` (the fake they run on); the daemon's: the six named in guarantee 36 under "The daemon's `chat.delete_post`" |
| 37 | a session's read of its channel: admission as a delete's, one scan, `not-shown`, a thread Slack does not find, a file post found by its id | `rust/backend/src/server/chat_mail_tests.rs`: `a_session_reads_its_own_channel_in_one_scan_and_is_told_where_older_ones_begin`, `a_session_reads_a_thread_and_one_slack_does_not_find_is_empty`, `a_read_under_another_name_or_of_another_projects_channel_reaches_no_slack_call`, `a_file_post_that_names_no_time_is_found_by_a_read_and_deleted`; the lines: `mail_tests.rs` (guarantee 24) |
| 38 | a post counts once, anyone's but the person's own, at the top level or in a thread the person posted in or was mentioned in by a reply, after that place's mark; the mark moves forward only (own post, `seen`, Slack's read marker, a channel's or a thread's, asked for only while the place has a count, and a missing permission of one kind of ask holds back none of the other); a delete leaves the count and no later record of the post brings it back; the bound and `more`; no person, no count; every event is handed over whole; the catch-up counts a new post once, drops a deleted one, reads one channel at a time a read pace apart, one that delivers mail too | `rust/chat/src/count_tests.rs`: `every_top_level_post_but_the_persons_own_counts`, `the_persons_own_post_clears_what_came_before_it`, `a_seen_moves_the_mark_forward_and_never_back`, `a_seen_ahead_of_every_post_moves_the_mark_to_it`, `a_seen_reads_what_it_covers_in_any_order`, `a_deleted_post_leaves_the_count`, `a_post_handed_over_after_its_delete_never_counts`, `a_delete_told_while_a_catch_up_read_was_in_flight_is_not_undone_by_its_page`, `deletes_never_take_the_place_of_an_unread_post`, `past_a_hundred_the_oldest_leave_and_the_count_says_more`, `a_workspace_with_no_person_counts_nothing`, `a_post_received_twice_is_counted_once`, `a_mention_is_the_persons_id_in_a_mention_token_alone`, `an_event_is_a_record_or_a_delete_and_nothing_else_is`, `counted_names_only_the_channels_that_have_a_count`, `a_catch_up_counts_a_new_post_once_and_none_from_before_the_start`, `a_counted_post_the_page_lacks_leaves_the_count_and_the_ones_outside_it_stay`, `the_persons_own_post_in_a_catch_up_page_reads_what_came_before_it`, `a_reply_counts_only_in_a_thread_the_person_posted_in`, `a_reply_that_mentions_the_person_makes_its_thread_theirs`, `an_own_reply_clears_its_thread_and_not_the_channel`, `a_threads_seen_clears_its_replies`, `the_threads_and_their_replies_stop_at_their_bounds`, `a_channel_is_asked_only_while_it_has_a_count_at_its_pace`, `slacks_marker_clears_top_level_posts_and_no_reply`, `a_channel_without_a_marker_is_asked_again_after_ten_minutes`, `a_thread_is_asked_for_only_while_it_has_counted_replies`, `slacks_marker_of_a_thread_clears_its_replies_alone`, `a_thread_without_a_marker_is_asked_again_after_ten_minutes`, `a_permission_missing_for_threads_holds_back_no_channel_and_the_reverse`, `a_place_slack_refuses_keeps_no_other_from_its_turn`; `rust/backend/src/server/chat_counts_tests.rs`: `a_member_post_in_a_paired_channel_that_neither_delivers_nor_is_watched_is_counted`, `the_counts_name_every_session_of_the_folder_and_no_channel_without_one`, `a_session_made_in_a_counted_folder_is_named_at_once`, `a_stopped_service_takes_its_counts_with_it`, `a_window_that_reads_counts_is_told_each_change_and_a_shell_client_nothing`, `a_seen_from_one_window_clears_the_count_in_every_window`, `a_reply_in_the_persons_thread_is_counted_until_the_thread_is_seen`, `the_persons_own_post_clears_what_came_before_it`, `a_sessions_posts_are_counted_and_its_reply_naming_the_person_is_a_mention`, `a_post_that_mentions_the_person_counts_as_a_mention`, `a_seen_for_a_stale_row_changes_nothing`, `reading_in_slack_clears_the_count_at_the_next_ask`, `reading_a_thread_in_slack_clears_its_replies_at_the_next_ask`, `a_login_without_the_read_scopes_keeps_posting_and_clears_by_the_window_alone`, `a_login_without_the_history_scopes_still_clears_top_level_posts`, `no_slack_call_is_made_for_a_channel_with_no_count`, `a_post_made_while_the_socket_was_down_is_counted_once`, `a_post_deleted_while_the_socket_was_down_leaves_the_count`, `the_catch_up_reads_one_channel_at_a_time_a_read_pace_apart`, `a_sessions_post_made_while_the_socket_was_down_is_counted_whether_or_not_the_channel_delivers`; `rust/backend/src/server/chat_mail_tests.rs`: `a_post_a_pass_recovers_is_counted_once` |

## Files
- `Cargo.toml`: the manifest; the dependencies are listed at the head of this page.
- `src/lib.rs`: the modules and re-exports.
- `src/normalize.rs`: the normalization. `src/config.rs`: the configuration; `src/config_tests.rs`: its tests.
- `src/http.rs`: the HTTP core and `Http::websocket`. `src/api.rs`: the Slack calls; `src/api_tests.rs`: their tests.
- `src/delete.rs` (a module of `api`): the read and the verdicts of a delete of a post; `src/delete_tests.rs`: their tests.
- `src/socket.rs`: the Socket Mode listener; `src/socket_tests.rs`: its tests.
- `src/service.rs`: the service; `src/service_tests.rs`: its tests.
- `src/watch.rs`: the watch model; `src/watch_tests.rs`: its tests.
- `src/count.rs`: the counts of new posts; `src/count_tests.rs`: its tests.
- `src/mail.rs`: the mail body, its reader, what is mail and the read's lines; `src/mail_tests.rs`: its tests.
- `src/state.rs`: a delivering channel's boundary file and filed set; `src/state_tests.rs`: its tests.
- `src/delivery.rs`: the filing queue, the passes' schedule and the commit; `src/delivery_tests.rs`: its tests.
- `src/mention.rs`: a post's `@` names linked; `src/mention_tests.rs`: its tests and the member list's through `Api`.
- `src/fake_slack/`: the fake (tests and the `test-support` feature), its websocket peer, its history, upload, file and post scripts and its certificates. `src/http_tests.rs`: the HTTP tests.

## Start here
`src/normalize.rs`, `normalize`; `src/http.rs`, `Http::send`; `src/api.rs`, `Api::history` and `Api::post_linked`; `src/mention.rs`, `link`; `src/socket.rs`, `Worker::run` and `Worker::handle`.
