# rust/shared: shared (contract)

The client of the workspace protocol: the people of a lab share a workspace (nodes, tasks, rights) through a protocol of
its own, with its own server in a separate repository, and Ship of Tools is its first client. A person's daemon (their
hub) joins a workspace with an invitation, signs each request with its own Ed25519 key and talks to the server over
HTTPS, trusting exactly the server certificate the invitation names. The crate (`sot-shared`) depends on `sot-platform`
of ours, and on `ring`, `rustls`, `reqwest`, `sha2`, `base64`, `serde`, `serde_json` and `tokio`; the daemon uses it (the daemon's half, below) and no window code does yet. It holds seven parts: the key, the pinned connection, the protocol's text forms, the signature on a
request, the messages of the join, the read, the change and the log with the invitation, the store, and the link. The protocol is the specification's
version 1, kept in its own repository, at its revision 10, a draft that adds `revision`, the revision the server follows, to every read's answer, to revision 9's record `link`, which joins two nodes, and revision 8's goals, notes, four fields of a task, its state
`ready`, the `path` and `state` fields of a pointer and one form for a pointer's address; revision 9 also changed who a member is told is present (the hub sends no list of open nodes, so it is unaffected); `src/fixtures/vectors.json` is that revision's worked
examples, copied unchanged (it carries `"revision": 10`; the file's SHA-256 is
`77563f5d40006801d1826b295f566ca57ebf71e9760ad52060e52b0e0ecba0a6`). A server of an older revision refuses a kind, a field or a
value it does not know as `bad_request`, so what revision 8 or 9 added works only against a server that has it; a server of revision 10 or later says its revision in every read's answer (`ReadAnswer::revision`, none when the answer leaves it out or it is not a non-negative integer), and a server of 9 or earlier does not, so its revision is unknown. The hub takes one field of revision 11 and nothing else of it: a node's `top_level`, the list of node ids in a person's order that the person sets on their own node. The hub checks neither whose node it is set on, nor that the list holds at most 32 ids, nor that it is set whole with the list the asker held as its expected value: the server alone checks those, and refuses what fails them in its own words. The hub never sends `here`, so the presence change alters nothing it sends, reads or keeps. The log
message (section 4.4) is built; nothing the hub does yet reads the log.

It owns three files on disk, in the folder its caller names (the daemon passes `<state root>/shared/<workspace id>/`):
`key`, `cache.json` (the copy of what reads gave: the records, the names and the read's `since`) and `outbox.json` (the
person's own work: their changes not yet answered, the conflicts the server reported for them and the changes it
refused). Its run-time state is the open store's revision and the reads applied and not yet written to the copy, and, while a
link runs, the link's state, its clock correction and its address list, which the link holds in memory only: a
restart begins with no correction and no remembered address. The store has no network: the link
(`link.rs`) connects it to the server, and the daemon starts it (the daemon's half, below).

## Guarantees
1. **A key is made once, kept owner-only, and never replaced.** `Key::load_or_make(folder)` reads `<folder>/key` through
   platform's `open_regular` (a FIFO or device is no key), and when the file is missing makes the folder
   (`ensure_private_dir`), an Ed25519 key from `ring` (`generate_pkcs8`) and writes its PKCS#8 bytes with platform's
   `write_durable_private`, owner-only from the temporary file's creation, under a temporary name of its own, then
   publishes it with platform's `publish_noreplace`, whose rename refuses any existing entry. So a first use never
   replaces what is at the key's name: a link to nothing is refused with words naming the file and left as it is, and
   callers making the key at once all end holding the one that was published (a loser drops its own key and reads the
   winner's). A later load returns the same key. A file
   that exists and does not parse as an Ed25519 PKCS#8 key (or is over 4 KiB) is `KeyError::Damaged`, whose words name
   the file and say a new key would end this computer's membership; the file is left exactly as it is, because a new key
   would silently end the person's membership. Any other failure to read or write is `KeyError::Io` with the file named; a publication the file system refuses as an invalid or unsupported call (a network file system such as NFS cannot rename without replacing) says so and that the state folder must be on a local disk (`publish_error`).
   `Key` gives the 32-byte public key, its id (the SHA-256 of the public key, 32 bytes) and a signature of a byte
   string; its `Debug` prints a fixed mask and no byte of the private key. Limits: a key file is as private as its folder's
   parent (`ensure_private_dir` trusts a parent no hostile account can write into, as the state folder is); the
   permissions of an existing key file or folder are not checked on a load, so a key restored from a backup with group
   or other bits set stays readable by them wherever the folders above it let them through; a key's
   bytes live in `ring`'s key pair in memory and are not zeroed by this crate; the text forms are guarantee 4's.
2. **The connection trusts exactly the pinned certificate and nothing else.** A `Pin` is the SHA-256 of the server's
   whole certificate, its DER bytes. `Client::new(pin)` is a `reqwest` client over a rustls configuration of the ring
   provider with its own server-certificate check: TLS 1.3 only; the end-entity certificate's SHA-256 equals the pin,
   compared as the public hash it is; the handshake's signature verified by rustls's `verify_tls13_signature` with the
   provider's algorithms, so a server that shows the pinned certificate without holding its key is refused; no name,
   date or chain check, since the pin replaces them (the certificate is self-signed and long-lived by the protocol). A
   server showing any other certificate, or speaking less than TLS 1.3, is `Error::Tls`, during the handshake and before
   a byte of the request is sent. TLS session resumption is off, so no connection is trusted on an earlier one: a resumed
   connection shows no certificate, and every call is a full handshake that checks the pin and the signature (one round
   trip, as a resumed one takes in TLS 1.3). The client is built as chat's is: HTTPS only, HTTP/1 only, no redirects, no retries, no
   proxy, no idle connection kept, so one call is one request. Limits: the pin is only as good as the invitation that
   carried it; its text form is guarantee 4's; nothing here rotates a certificate (a server that changes its
   certificate is refused until the person joins again with a new invitation).
3. **Every call is bounded, and its failure is a fixed code.** `Client::send(addr, signed)` takes a `Signed` request by value, so the path,
   body and headers sent are the ones signed together and a request is sent once (to send it again, sign it again), and
   returns the answer's status, headers and body. The connection is made within `CONNECT_WITHIN` (3 s); the whole call, connect to the
   last body byte, within `REQUEST_WITHIN` (40 s), of which the server may hold a read up to 25 s; an answer's body is at
   most `MAX_ANSWER` (1 MiB), counted as it streams whatever its `Content-Length` claims, and one byte over is
   `Error::TooLarge` with the bytes read so far dropped. `addr` is exactly a host (a name, an IPv4 address or an IPv6 address in
   brackets) and a port from 1 to 65535: an address holding `/`, `?`, `#`, `@` or `\`, or with no such port, is
   `Error::Invalid` before anything is sent, so the path sent is the path the caller signed. That check is
   `is_address` in `text.rs`, the one function that says whether an address is usable, and the `server` record's list
   is read through it too (guarantee 13). The server name sent in the handshake is the host as given when it
   is a name; for an IP address TLS allows no name, so none is sent (the pin is what identifies the server either way).
   A TLS error is `Error::Tls` only while the connection is made, where the pin, the handshake's signature and the
   version are settled; after that, a damaged record is `Error::Protocol`. `Error` is a code (`tls`, `connect`, `timeout`, `too_large`, `protocol`, `invalid`)
   with a fixed explanation; the library's text, which can hold the address, is dropped. Limits: the crate logs nothing;
   a name lookup that outlives the bound keeps its blocking thread until the resolver returns.

4. **Every text form of the protocol is made in one place** (`text.rs`, `key.rs`). A key's public key is 64 lowercase hex
   digits and its id (`keyid`) the 64 digits of the SHA-256 of the 32 public-key bytes (`Key::public_key_hex`,
   `Key::id_hex`); a certificate hash, the `Pin`, is 64 digits (`Pin::to_hex`, `Pin::from_hex`, which refuses any other
   form, uppercase included); an id is 32 lowercase hex digits (`is_id`); a right's id is the first 32 digits of the
   SHA-256 of `<node id>:<member id>` (`right_id`); a new id (a change's, a new record's) and an invitation code are one
   thing, 32 hex digits from 16 bytes of `ring`'s system random (`new_id`, `Err(Words)` when the system gives none, the
   only function that makes one), and a code's hash is the SHA-256 of its 32 characters (`code_hash`). `Words` is the one error of the protocol's own checks: a sentence for a person. Limit: the functions
   that take ids (`right_id`, `code_hash`) do not check them; the messages' callers hold the ids.
5. **A request is signed exactly as the specification's section 3 says, and a refused one is never signed.**
   `Key::sign_request(&request, created)` writes the request's JSON, refuses a body past 64 KiB (65,536 bytes) or past a
   bound its `Request::check` holds, and returns `Signed`: the path, the body's bytes and the four headers
   (`Content-Type`, `Content-Digest`, `Signature-Input`, `Signature`, in that order), the signature made over the
   signature base of the specification, with `alg="ed25519"`, the three components and four parameters in its order and
   spacing. The nonce is the base64url form, without padding, of 16 bytes from `ring`'s system random: 22 characters,
   new for every call, so a resend is signed again. `created` is an argument: the hub's clock plus the correction the
   caller holds from a `clock` refusal, which the link holds (guarantee 13). Limits: signing sends nothing (`Client::send` does); a nonce is not checked for uniqueness beyond its randomness.

6. **A request carries exactly the members the specification names, and nothing past its bounds is signed.** `Join`,
   `Read`, `Change` and `Log` (`messages.rs`) are serde types whose JSON members are those of the specification's
   sections 4.1 to 4.4, in its order, and an optional member (`label`, `wait`, `here`, `for`, a log's `from`, `to` and
   `node`) is left out when not given, since the
   server refuses a member it does not know. A `Join` is made only by `Key::join(workspace, code, label)`, which fills
   `public_key` from the key that will sign it, so the two cannot differ. A `Value` is null, a bool, an integer, a string
   of at most 4,096 bytes or a list of at most 32 such strings; `Request::check` refuses, with words and before a
   signature, any other value (a `Value::Unknown`, which only an answer produces) in `value` or in `expected`, a join's
   `label` over 4,096 bytes (the bound of the key record's `label` field), a change of no set or more than 32, a change
   that sets the same field of the same record twice (the server refuses it as a whole, which would drop the person's
   other sets), a `via` over 128 bytes, a read that waits over 25 seconds or names over 32 open nodes, a log position past 2^53 - 1. A read's `since`
   is `null` the first time and then the string of the last answer, held and sent back exactly (the specification fixes it as
   a string whose form is the server's own). Every integer lies within plus or minus 2^53 - 1 and a time is not negative:
   a `Value::Int` past the bound, a change's `made_at` and the `created` of a signature outside 0 to 2^53 - 1 are refused
   with words before they are signed. Limits: that each set of a new record expects `null` (section 4.3) is the caller's,
   since the types cannot know whether a record is new; ids are not checked (the server refuses a bad one as `bad_request`);
   `Join` and `Signed` carry the invitation's code and print it in `Debug`, so a caller does not log them before the
   join's answer.
7. **An answer is read leniently: what a later version adds never refuses it.** `Joined`, `ReadAnswer` (with `Record`,
   `Provenance`, `Removed`, `Present`) and `Changed` (with `SetResult`) take every member as optional and ignore members
   they do not know; a record's `kind` and a field's name are text, so an unknown kind or field reads; a value that is
   not one of `Value`'s forms (a number with a fraction or past 2^53 - 1 either way, an object, a list of non-texts) reads
   as `Value::Unknown` and an unknown set result as `SetResult::Other`. A record's `via` is always there (empty when the
   maker gave no words), and a position or a time in an answer (`made_at`, `at`, a change's `position`) that is negative or
   past 2^53 - 1 refuses the whole answer. `Refusal::read(status, body)` is a refusal's one reader and never fails:
   `refused`, `words`, and `now` for `clock` and `versions` for `unsupported_version`, each member read as absent when it
   is not of its form (a `words` that is null or a `now` that is a float, negative or past 2^53 - 1 leaves the real code in place); a body that is
   not JSON, or has no `refused` that is text, is `Code::Other` with words naming the status. `Code` is the table of
   section 5, a code added later reads as `Code::Other`, and `Code::is_unavailable` is true for `Unavailable`, for
   `TooManyReads` (section 5 says to wait as for `unavailable`) and for `Other`, so a refusal that cannot be read is
   retried and never drops a person's change; a caller then waits 1 s, doubling to 30 s, and sends again. A server
   certificate that is not the pinned one is `Error::Tls` from the connection, which section 2 counts as an address that
   cannot be reached: the caller tries the next address and, with none left, waits as for `unavailable`. Limits: a status
   other than 200 is the caller's to read as a refusal (`Refusal::read`); an answer's members are all optional, so an
   answer with a required member missing reads as one with an empty one, and a member of the wrong type (`null` included)
   fails the whole answer, so a caller checks that `sets` has one entry for each set it sent.

8. **An invitation is read with every part checked, and its contents are what count.** `Invitation::decode` takes the text
   `sw1_` and the base64url form, without padding, of a JSON object, and returns the workspace id (32 lowercase hex
   digits), the certificate (a `Pin`, 64 digits), 1 to 32 addresses and the code (32 digits). It refuses, with words that
   start `this is not an invitation:` and say which part is wrong, a text over 4,096 bytes (before decoding it), another
   prefix, a base64 that is not (padding included), contents that are not a JSON object with the four members (an array
   of the four values included), a hash, id or code not in its exact form (uppercase included), and no address or more
   than 32. A member it does not know is ignored, as in an answer, and white space around the text is dropped. The
   string is not canonical: the reference server writes the members sorted, the specification's example in the table's
   order, and either has the same contents. So two invitations are the same when their contents are
   (`PartialEq`), and `Invitation::encode` writes its contents in the specification's order and form, which is the input
   string only when the input was written that way, and refuses (`Err(Words)`) contents of no address, more than 32 or a
   string over 4,096 bytes, so it never writes what `decode` would refuse. `Debug` shows every part but the code, a one-time secret until the
   join is answered. Limits: an address is not parsed (the connection refuses one it cannot use); the code is not
   checked against a server; the `Join` and `Signed` that carry the code print it in `Debug`, so a caller logs neither
   before the join's answer; the invitation a member makes is `Offer`'s, below.

   `Offer::make(workspace, pin, addresses, Terms { node, level, name, days }, now)` is an invitation made by a member
   (section 6, `invitation`; section 8, step 5): a new code (`new_id`) and the change's five sets on a new id, in the
   specification's order (`node`, `level`, `name`, `code_hash`, `expires`, each expecting `null`), `expires` being
   `now` plus `days` of 86,400 s and at most `now` plus 30 days less 300 s (the server's own bound on a request's time),
   so a hub whose clock is a little ahead of the server's still has its 30-day invitation made, 300 s short. It
   refuses with words a node that is not an id, a level other than `see`, `change` and `manage`, a name over 4,096
   bytes or with no visible character, days outside 1 to 30, a `now` outside 0 to 2^53 - 1 less 30 days, a workspace
   that is not an id (`Invitation::encode` refuses one too, so it never writes what `decode` would refuse) and
   addresses an invitation cannot hold. The caller sends `Offer::sets` as a change, by the store's `queue` or the
   link's, and then reads; `Offer::finish(&Store)` gives the string only when the store's copy holds the `invitation`
   record of the offer's id (`Store::record`) with a `code_hash` equal to the hash of its code. So the string is given
   for an invitation the server holds whichever way the change was sent, no other change's answer can stand for it, and
   a refused change the person has dismissed (gone from the queue, as an applied one is) gives none. The daemon calls `finish` on the
   locked `SharedStore` every 50 ms until it gives the string (guarantee 20).
   The code is in that string and nowhere else: `Offer`'s `Debug` withholds it and no refusal's words hold it. Limits: the
   code is in memory until the caller drops the `Offer`, and an answer lost between the change's send and the caller's
   read leaves the change queued and the code gone with the process, so the server later holds an invitation nobody
   can use, which the inviter's copy and the log show until it expires; `Offer` makes only an invitation for a new
   member (`node`, `level`, `name`), not the invitation for a member's own new client (section 6's `member`) or the
   withdrawal (`expires` 0); the addresses in the string are the caller's choice, and the daemon passes the link's
   list (`Link::addresses`: the `server` record's usable addresses first, then the invitation's, guarantee 13) where the
   test tool passes the invitation's own.
9. **The copy is what reads gave, in one owner-only file written only by `flush`; a copy that cannot be read is set
   aside.** `Store::record(kind, id)` gives one record of the copy and `Store::records_of(kind)` the records of one kind. `Store::open(folder, workspace, member)` makes the folder (`ensure_private_dir`) and reads `outbox.json` and
   `cache.json` through platform's `read_regular`; each is written whole by `write_durable_private`, a JSON document
   with a `version` (1) of its own. The copy holds the records the person may see by kind and id, each as the read gave
   it, the member names and the read's `since` unchanged (a string, `Store::since`, `None` until a read is applied).
   `apply_read` applies an answer in memory: `whole` drops every record and every name first (section 4.2), each record
   replaces the one with its kind and id, each `removed` entry is dropped (one not held is ignored), `names` are merged,
   `since` is stored; it returns whether anything a page shows changed. `flush` writes the copy only if a read changed
   it, and nothing else writes it (and, after a write, drops from the outbox the answered changes the copy holds, guarantee 11); the caller (the link, guarantee 12) writes at most once every 2 s, a read applied and not flushed is lost at a
   crash, and the next read from the older `since` brings it again. A copy that does not parse, is over 256 MiB or has
   another version is renamed beside itself to `cache.json.damaged-<n>`, the first `n` not in use, never deleted or
   written over, and the store starts empty with `since` null, so the next read asks for the whole view; the person's
   own work is in the outbox and is not touched. Limits: a record is kept as `Record` reads it, so a member of a record
   or of its provenance that a later version of the protocol adds is not in the copy (a field's value of a form `Value`
   does not know is); the copy is one file rewritten whole at each flush, and `flush` writes a copy past 256 MiB
   without a word, which the next open sets aside, at every open; a directory or a FIFO at `cache.json` refuses the open
   as `StoreError::Io` and is not set aside.
10. **A change is queued as it will be sent, once it is on disk, and an outbox that cannot be read refuses the open.**
    The store is opened with the workspace's id and the person's member id, and `queue(sets, made_at, via)` makes the
    whole `Change` request: `workspace`, a new `change_id` (`new_id`), `made_at`, `via`, `for` (the member) and the sets.
    `next` returns that `Change`, exactly what `sign_request` signs and the connection sends, so a resend is the first
    send's bytes again (the server refuses a resend whose body differs as `bad_request`). `queue` checks the change with
    `Change::check` (1 to 32 sets, none setting a field of a record twice, values within their bounds, `via` within 128
    bytes), refuses a set whose kind is not one of the specification's section 6 (`goal` and `note` are, since revision 8, and `link`, since revision 9) or whose field (a node's `top_level` is, since revision 11) a
    change may not set (a field only the server sets, such as `joined_through`, included), and refuses a change whose body is past the
    signer's 64 KiB (`sign.rs`'s `MAX_BODY`, the one owner of the bound), each as `StoreError::Refused` with words for
    the person and before anything is written. The outbox is then written, and only then is the change held in memory
    and the id returned, so the caller answers its page after the write. When the queue holds 256 changes already, or
    the outbox file with the new change would be past 1 MiB, `queue` refuses with `StoreError::Full` and writes nothing;
    the bound counts the answered changes not yet held by the copy, the refused changes and the conflicts the outbox holds, and its words say to dismiss some. The oldest
    change stays first, with its id, until `answered` or `refuse` removes it; `answered` and `refuse` refuse any other
    change id. An `outbox.json` that does not parse, has another version or is over 64 MiB is `StoreError::Damaged`,
    whose words name the file; it is left as it is, because it holds the person's unsent work, and the open fails.
    A pointer's forms are made here too (`address.rs`, the one owner of them): in a change a repository pointer's `address` is
    made from the git remote it is given (`repository_address`: scheme, user, credentials and port dropped, `user@host:path`
    read as `host/path`, the host in lowercase, a trailing `/` and then `.git` dropped; a remote that names no repository is
    refused with words that say to use the remote's url), a folder pointer's `address` must be absolute with no `.`, `..` or empty
    part and no trailing `/`, and a repository pointer's `path` must name a folder from the repository's top under the same
    part rules; the pointer's type is a set of the same change's, else the stored record's, and a pointer of another or an
    unknown type is left as given since the server checks no form. `owner` reads a stored `path` leniently, as guarantee 7 reads an answer: empty parts are dropped, so a `src/` or `lib//deep` another client wrote holds its folder; one with a `.` or `..` part holds nothing, no session's path having one. `repository_address` is tested against the `repository_addresses`
    of the revision 10 vectors. `needs_revision(&Set)` says which revision added what a set names: 9 for the kind `link`, 8 for the kinds `goal` and `note`, a task's
    `done_when`, `goal`, `by_person` and `result`, the `path` and `state` fields of a pointer, and a task's state `ready`, and 11 for a node's `top_level`, else none, so a caller can say that a
    server which refused such a change as `bad_request` is older than the change. `Store::server_revision()` is the revision the last read's answer said, none when it said none (an answer without it after one with it makes it unknown again; a value that is not a non-negative integer is none), kept in memory only: it is not in `cache.json`, so a copy written by an earlier hub opens unchanged, and the link's first read after an open gives it again. A change of it moves the revision a page asks after and writes nothing. Limits: a server that sends `revision` sends 10 or later and the table's newest entry is 11 (a node's `top_level`), so a server of revision 10 is the one the filtering leaves something out for, and the revisions 7 to 9 it is also tested at are none a server sends; between a start and the first read that reaches the server the revision is unknown, so the whole table is offered, a change queued then that the server lacks is told in the server's own words, and a refused change's words are made when it is read, so they can differ before and after the revision is known; a `revision` too large for a number (`1e400`) makes the whole answer unreadable, a faulty server's case. `settable(server)` is written from `SETTABLE` and the same `added_in` table `needs_revision` reads: with a revision known it leaves out each kind and field that a later revision added, and a kind with no field left; unknown it is the whole table. `queue` refuses a set that `needs_revision` puts past a known server revision, with words naming the field, the revision that added it and the revision the server follows, and queues nothing; a change queued before the revision was known stays queued and the server's refusal reaches the person in its own words. The task state `ready` is a value, so `settable` cannot show it and only this refusal holds it. An ended link or pointer may be set `active` again (state is `active`, `ended` or null for a link, and the check holds nothing about the stored state). `queue` checks a link's forms: `node` and `to` are ids, `type` is a single word of 1 to 32 lowercase letters, digits and `_` that begins with a letter, and `state` is `active`, `ended` or null. A change that gives one of `node`, `to` and `type` gives all three; the store looks nothing up, as for every other kind's fixed fields, which the server alone refuses to change. Whether `to` is a node the maker may see only the server knows. Limits: a set's ids, times and values are checked only against the message bounds, so a value the server refuses
    (a `state` or `level` outside its words, `revoked` other than true, a date not of the form, `addresses` empty or
    past 32, an id not of its form, `made_at` below 0, a right the person lacks) is queued and comes back refused; a
    whole number past plus or minus 2^53 - 1 is refused with words and no field the specification defines needs one;
    the outbox passes 1 MiB only through answers, which cannot be refused (one adds at most about 280 KiB of conflicts),
    so the read bound of 64 MiB holds a full queue's answers; an outbox of a newer release that this one cannot read is
    refused with the advice to restore a backup, which is wrong in that case; the store is not safe for two openers, and
    two stores on one folder lose each other's changes without an error, which the daemon prevents by being the one
    opener of a folder under its own state folder (its single-instance lock; platform guarantees 3 and 8).
11. **A conflict or a refused change is kept until the person sees it; every operation on the person's own work is one
    write of the outbox, and the revision moves for everything a page shows.** `queue`, `answered`, `refuse` and
    `dismiss` each build the whole next outbox, write it in one `write_durable_private`, and only then hold it in memory
    and move the revision, so a crash leaves the file as it was or as it will be, and a failed write changes nothing a
    page sees and leaves the revision where it was. `answered(&Changed)` keeps each set of the answered change whose
    result is `conflict` as a `Conflict` (the change id, the record, the field, the value the person set and the value
    stored), a later conflict of the same field replacing it, and drops any refused entry of the change, since the
    server judged it again. The sets it did not judge a conflict (a `SetResult::Other` is one of them: an unknown result is treated as
    applied, so it is held until the records show it, which for a result that changed nothing is the value rule below)
    stay in the outbox as an answered change (the id, `made_at`, the server's position and those sets), off the queue
    and never sent again, and `view()`'s `waiting` lists them, oldest first, before the queue, each with `answered:
    true` (the key is left out of a queued change, so a reader that does not know it is unaffected). The hub writes no
    record from an answer, since the server alone gives a record's position, time and consequences. Nothing in the
    protocol tells the hub the position a read's answer is complete through (a read's `since` is the server's own
    form), so release is judged from the records. A set is held by the copy when its record has the change's position
    or a later one (the server gives every record a change touched that change's position), or holds the set's value
    already (a set that changed nothing leaves its record's position where it was; a null value is a field the record
    lacks), or a read removed the record and none has given it back since (kept in memory only); a change is held when
    all its sets are and no earlier answered change that is not held sets the same field of the same record (the
    copy's value could be that change's, as in a revert). A whole answer releases nothing by being whole, whether or
    not more is to come, since it may have been composed before the change. `apply_read` and `answered` mark such
    changes, adding to the marks and never replacing them, and the link asks for a flush after each answer it
    records; `flush` writes the copy and only then drops the marked changes with one write of the outbox, so every
    answer the hub gives at or past the revision at which the change was answered holds it, in the records or in
    `waiting`, and so does a store opened again at any moment, which never sends it a second time. The outbox's
    bounds (guarantee 10) count answered changes: one adds what its applied sets take of the file, and if held
    changes fill the 256 or the 1 MiB a person's `queue` is refused as `Full` until reads release them. Tests:
    `an_answered_change_is_in_every_answer_until_a_read_brings_it_and_a_read_that_does_releases_it`,
    `an_answered_change_survives_a_reopen_before_its_read_and_is_not_sent_again`,
    `a_read_that_has_the_value_or_a_later_change_or_no_record_releases_and_a_conflict_is_not_held`,
    `a_whole_read_with_more_to_come_or_composed_before_the_change_releases_nothing`,
    `a_removal_marks_the_change_through_a_second_read_and_when_the_read_came_before_the_answer`,
    `a_revert_is_not_released_before_the_change_it_reverts`,
    `a_change_answered_after_the_read_that_carried_it_is_released_by_the_next_flush`,
    `an_answered_change_is_marked_in_the_view_and_an_unsent_one_is_not`,
    `an_outbox_written_before_answered_changes_existed_opens_and_sends_its_queue` and
    `the_copy_is_written_before_an_answered_change_is_dropped_from_the_outbox`. The bound behind that: the store numbers the answers it records (`recorded`, in memory; an answered change read back from the
    outbox file counts as recorded before any read of the new process), the link notes that number before it sends a
    read, and when the read's answer is complete (`more` false; for a read cut with more to come, the last part, with
    the note made before the first part was sent) `reached(note)` marks every answered change recorded at or before the
    note, whether or not any record shows it. So an answered change is released, at the latest, by the first complete
    read sent after its answer was recorded, and a later change of the same field released behind it goes with it. The
    bound rests on a rule of the protocol, which the specification states at revision 10 since its clarification of
    2026-12-20 (sections 4.2 and 4.3): a server applies a change before it answers it and answers a read from its state
    at or after it received the read. Against a server that broke the rule, a change released by the bound could be
    absent from the hub's answers until the next read. The new tests are
    `a_change_no_record_confirms_is_released_by_the_first_complete_read_sent_after_its_answer`,
    `a_change_held_across_a_reopen_is_released_by_the_first_complete_read_of_the_new_process`,
    `a_later_change_of_the_same_field_held_behind_it_is_released_with_it` and, in the link's tests,
    `a_change_no_record_confirms_is_released_by_the_last_part_of_a_read_sent_after_its_answer` (a read sent before the
    answer releases nothing, nor does the first part of a cut read sent after it). Limits: until such a read is
    answered, a change whose record this member may not see, or that a restart or a restored server lost, stays listed
    with `answered: true`, blocks later changes of the same field from release and counts toward the outbox's bounds;
    a person has no way to dismiss it `refuse(change_id, &Refusal)` is the server's refusal of the next change as a whole: with the
    code `not_allowed`, `bad_request`, `bad_signature` or `too_large` the change leaves the queue and is kept as a
    `Refused` (the change id, `made_at`, its sets, the code and the server's words), replacing any refused entry of the
    same change, and `refuse` returns true; with any other code the change stays first in the queue, nothing moves and it
    returns false (a resend is the caller's, as for `unavailable`). `refused(change_id)` gives a change's refused entry while it is kept. `dismiss(change_id)` removes that change's refused
    entry and all its conflicts, and is no error, and moves nothing, when none is left. `queue` clears the conflicts of
    the fields it sets in the write that queues the change. The revision is an integer that starts at the open's clock in
    milliseconds, so no open gives a number an earlier open gave (a page that held an older number reads the whole view),
    and moves by one for a read that changed something, a change queued, answered or refused, a change dismissed (when
    it had something to remove) and `moved()`, which the caller calls for a connect or a disconnect; a read that changed
    nothing does not move it. The number is held in the `tokio::sync::watch` channel it is told on, so none of these moves it
    without waking a reader (`Store::revisions()`; several moves before a look are one;
    `a_reader_of_the_revision_is_woken_by_every_move_of_it_and_by_nothing_else`). `view()` returns a `View` that borrows the store and serializes as the `records`,
    `names`, `waiting` (each change's id, time and sets), `conflicts` and `refused` of the page's `shared.read` answer,
    with no copy. Limits: refused changes and conflicts are bounded only by the outbox's 1 MiB at the next `queue` and
    by what the person leaves undismissed; an answer with fewer results than the change has sets takes the change off the
    queue and keeps a conflict only for the sets it has a result for (only a faulty server sends one); each operation
    rewrites the outbox, at most about 1 MiB and more only through answers.

12. **The link holds one read open and sends one change at a time, each as soon as it can.** `Link::start(pin, addresses,
    key, store)` takes the workspace's id from the store (`Store::workspace`), makes a `Client` for the pin and spawns
    one task of three loops: reads, changes and the copy's writes. The store is a `SharedStore`, an
    `Arc<tokio::sync::Mutex<Store>>`; the calls that write a file (`flush`, `queue`, `answered`, `refuse`) and the
    application of a read (`apply_read`) run on the blocking pool with the lock held, so the async loop never waits on a
    disk; the in-memory reads (`since`, `next`, `moved`) take the lock without the hop. Each wait for the store is
    polled by the loop that needs it (none sits in a branch of a `select!` that is not polled meanwhile), so a page
    that holds the store for a while delays the link and never locks it. The read loop sends `Read` with `wait` 25, or 0 while the link has not yet had an answer (so the state is `Connected` at
    once after a start and not after the server's 25 s hold; a read retried after a failed round keeps the `wait` it was
    built with), `since` from the store and no
    `here` (presence is not in this version); each answer is applied and the next read is sent at once, except that an
    answer that brought nothing new (no record or name changed, `more` false, `since` as sent) sooner than a second
    after its read was sent waits out the rest of that second. An answer with no `since` is a fault of the answer: it
    is not applied, the old `since` stays, and the read is waited out as for `unavailable`. After each applied read the
    copy loop writes the copy, at most once every 2 s (the store's contract), so a burst of answers is written once
    when the 2 s are out while the reads go on; a write that fails leaves the link running, the status's `copy` holds
    the words of the failure, and the write is tried again 2 s later until it succeeds (the person's own work is in the
    outbox, which this does not touch). The change loop sends the store's `next()` the moment it is queued
    (`Link::queue`, which queues in the store, wakes the loop and answers the change's id with the store's revision after the write; use it, not `Store::queue`, while a link runs; the wake is given on the blocking thread once the outbox is written, so a caller that drops the future during the write cannot lose it) on a
    connection of its own, so a held read never delays it; the next change is sent only after the answer to the one
    before is recorded (`answered`, or `refuse` for a code that drops a change). Every send of a change is its stored
    body, signed afresh (guarantee 5), so the server's once-only apply holds across resends and restarts. The loops end
    together: when one stops the others are dropped with their connections, and dropping the `Link` aborts the task, so
    both connections close at once (within a second in the test) and a change in flight is sent again at the next
    start. Limits: a change queued with `Store::queue` instead of `Link::queue` waits for the change loop's next
    turn, which comes only after the next answer; the last answer of a stopped or dropped link may be unwritten, and
    the next read from the older `since` brings it again; every request opens a new connection and makes a full TLS
    handshake (guarantee 2), so a change costs three round trips and an offline queue of N changes takes 3N of them;
    a read answer past 1 MiB (`MAX_ANSWER`) is refused as too large and read again with the same `since`, with words
    that say only that the answer could not be used; the specification (revisions 7 and 8) bounds an answer at 512 KiB of
    `records`, `removed` and `names` together, so a conforming server never sends one; an answer cut by `more` after a
    `whole` one shows the copy in parts until the last arrives, and the revision moves at each part; presence (`here`,
    `present`) is not built.
13. **Every failure is met as the specification's table says, and what ends the link is said in words.** One function
    sends a request. It tries the addresses in order, starting at the one that last answered (so a silent first
    address costs one connect bound, not one for every request), and signs afresh for each try. A connection that
    fails, closes mid-answer, times out, shows another certificate (`Error::Tls`), or answers with a body that cannot be
    read or is not usable, is passed over to the next address; when none answers the function waits and starts again.
    `unavailable`, `too_many_reads`, a refusal with no readable code and a code this client does not know
    (`Code::is_unavailable`) also wait; the wait starts at 1 s, doubles to 30 s and begins again at 1 s for each new
    request (an answer, or a refusal the caller must handle, ends the request). The wait is counted from the failure:
    setting the state takes the store's lock (guarantee 14), which a page or the copy's write may hold, and that time
    is part of the wait, not added to it. `clock` sets one offset, the server's
    `now` minus the hub's clock, added to every later `created` (never to `made_at`) for as long as the link runs, and
    sends the request again at once; each round (the tries before one wait) may correct once, so a server clock that
    moves on is followed, and a `clock` with no `now` is waited out. `replay` signs again at once, once, and then waits.
    `unknown_key`, `revoked`, `wrong_workspace` and `unsupported_version` stop the link with words that say what
    happened (the last names the versions the server serves); the changes stay queued. A read refused with any other
    code, and a change refused with a code that does not drop it (`bad_code`), stop the link with words that say it is a
    fault of this client; a change refused with `not_allowed`, `bad_request`, `bad_signature` or `too_large` is kept as
    refused (guarantee 11) and the next is sent. An answer that is not for the change sent, or has fewer or more
    results than its sets, stops the link, and so does a store that cannot record an answer (the change is sent again
    at the next start, and the server applies it once). The addresses are the `server` record's usable addresses
    (`Store::addresses`: those `is_address` accepts, in the record's order; none when none is usable) and then the
    invitation's (the addresses `Link::start` is given), each address once, as the specification's section 2 says: a
    record never replaces the invitation's list, so a mistake in it does not cut the client off. The record is read at the start and after every read. `Link::addresses()` gives the list as it stands. Limits: the wait is not randomized; a link
    whose servers stop answering waits at 30 s for as long as it runs; a `clock` refusal sets the correction from one
    reading of the server's time, with no allowance for the round trip, and the correction is not kept across a start,
    so a hub whose clock is off pays one refused round trip at each start; after a record changes the list, the next
    request starts at the record's first address, so each unreachable one costs a refused or timed-out connect before the
    one that answers; the stop words quote the server's own
    sentence, which is the server's, not checked here.
14. **The link's state can be read and watched, says why changes wait, and the store's revision moves with it.**
    `Link::status()` is a `Status`: `state`, `changed_at` and `copy`. The state is `Connecting(why)` (`None` before any
    try; afterwards the words of the last failed try or of the refusal that told the link to wait, for example the
    server's sentence for `unavailable`), `Connected` (the server answered the last read or send, a refusal the link
    handles included) or `Stopped(words)`. `changed_at`, in seconds since 1970, is when the state last changed; the page's
    `connection_changed_at` is read from it. `copy` is the words of a failed write of the copy while one fails.
    `Link::watch()` is a `tokio::sync::watch` receiver of the status, and `Link::revisions()` one of the store's revision, from
    the call on and without the store's lock. Each change of the status calls the store's
    `moved()`, so a page that watches the store's revision sees a connect, a disconnect or a failed write as it sees a
    read. The state is one value for both connections: whichever of the two last had an answer or a failure set it.
    Limits: a link that was dropped is not marked stopped (its status is no longer read); the state does not say which
    address answered; the words of a failure are the connection's fixed explanations (`Error`) and the server's own
    sentences, never an address.

## The daemon's half
`rust/backend/src/shared_service.rs` (the service, `SharedService`, one in the daemon's `Services`) and `shared_cli.rs`
(`sotd shared join`, `node` and `invite`), with `shared_suggest.rs` (what `git` says of the sessions' folders) and
`shared_place.rs` (opening a place), make the daemon a client of one shared workspace. They are part of `sotd`, not of the crate, and
call the crate only through its public items. The crate's guarantees above hold as the daemon uses them; these are the
daemon's own.
15. **One workspace per daemon, in one owner-only folder, and the daemon is the one opener of its store.** The folder is
    `<state>/shared/<workspace id>/`, made through `Key::load_or_make` and `Store::open` (`ensure_private_dir`), holding
    the crate's `key`, `cache.json` and `outbox.json` and the daemon's `joined.json`: the workspace, the member id, the
    certificate hash and the invitation's addresses, which the link tries after the `server` record's (guarantee 13),
    written owner-only by platform's durable private write. A join of another workspace while one is joined is refused
    with words naming that workspace and creates nothing; a join while a joined folder is not running opens the folder
    again first (guarantee 17). A join of the same workspace again, with an invitation to a further node of the member, uses the same key and the same open store and
    replaces the link (the done test client's join keeps the folder's key file too; its test `a_second_join_of_the_same_workspace_keeps_the_folders_key` shows only that the key file is unchanged, and the protocol's done test pins that the second join is signed with it), so the certificate hash or the addresses of a newer invitation take effect: the old workspace is
    taken out of service, the join waits, within 10 s, until no operation holds it, which drops its link, and only then
    starts the new link, so two links never run over one outbox and send its first change twice. A join whose answer
    names another member than the store's is refused with words and changes nothing: the store's member is the one copy.
    Limits: a join waits on its one lock, one at a time; an operation still holding the old workspace after 10 s ends
    the join with words and a status of `not running`, and the next join opens the folder again, and for that time the
    page verbs answer `not_joined`; a refused or failed join keeps the key and its folder (the specification's section
    4.1: a join whose answer was lost is sent again with the same key), and nothing deletes a workspace's folder; nothing
    leaves a workspace.
16. **A join is one op, the invitation never travels as an argument, and the folder's files follow the server's
    answer.** `sotd shared join` reads one invitation from standard input (at most 8 KiB; an argument is refused with
    words that do not repeat it, exit 2, and nothing is sent), and sends it to the running daemon as `shared.join`
    (`{"invitation"}`, a job; the reply is `{ok, workspace, member}` or `{error}`). The daemon decodes it
    (guarantee 8), makes or loads the key, sends the join to the invitation's addresses in order, signing afresh for each
    try and correcting the clock once on a `clock` refusal, within 30 s in all, and only after the server's answer
    writes `joined.json`, opens the store and starts the link, with no restart. The key is the one file written before
    the answer, and it is kept when the server refuses: a lost answer is joined again with it (section 4.1). A server's
    refusal is read as `Refusal::read` reads it and its words are the reply; neither the log nor a reply holds the
    invitation. When standard input is a terminal on Unix the command turns its echo off while it reads (and says so on
    standard error), so neither the screen nor a session's bounded screen file keeps the invitation. Limits: the
    invitation's code is a one-time secret in the daemon's memory, on its private socket and in the person's own input;
    on Windows the console shows what is pasted and the command says so, and a command ended by a signal while echo is
    off leaves the terminal without it until the shell or `stty echo` restores it; the usage tells the person to end the
    input with Ctrl+D, or Ctrl+Z and Enter on Windows, and does not suggest a file; a label is not sent; the CLI waits
    40 s, and a second join waits for the first (30 s and its disk work), so the CLI can print that the daemon did not
    answer for a join that then succeeds; a join answered after the daemon's end began says the workspace is joined and
    starts with the daemon's next start. A state folder on a file system that cannot rename without replacing (NFS)
    cannot hold the key, and the words say that.
17. **A restart opens what was joined, and a folder that cannot be used is said and left as it is.** At its start the
    daemon reads `joined.json` in the folder under `<state>/shared/` (only a directory whose name is an id is
    considered, so a stray file beside it, such as `.DS_Store`, is not a workspace), checks it (version, both ids, the
    hash, the addresses, the folder's name), loads the key (which must exist: a missing key file is not made again,
    since a new key would end the membership), opens the store and starts the link. Any failure is one sentence in the
    daemon's log and in the status line, `not running`, and the files are not touched; the daemon serves without the
    workspace and the page verbs answer `not_joined` with "the shared workspace on this computer is not running:
    <why>". A join that could not start the link again says so the same way (guarantee 15). A join opens the folder again and sets or clears that trouble from the result, so a folder put right while
    the daemon runs joins without a restart, and one still not usable refuses the join with the words. Limit: the first
    `joined.json` found is the workspace; two are not expected and not checked for.
18. **The page verbs always have their capability, and it answers from the store with the page's own deadlines.** The
    server gives `PageVerbs` the four operations in every daemon (`SharedService::ops`): `shared.read`, `shared.change`, `shared.dismiss` and `shared.projects`. Nothing joined: each answers
    `not_joined` with words naming `sotd shared join`. `shared.read` locks the store, and answers
    `{ok, revision, unchanged, connected}` when `after` equals the store's revision, else the whole view
    (`Store::view`) with `ok`, `revision`, `connected` and `connection_changed_at` from the link's status, `workspace`
    and `me` (the member id and its name in the store's names, empty until a read brought it) and `settable`, the kinds of
    record each with the fields a change may set, written by `settable(server_revision)` from `SETTABLE`, the one table `queue` checks
    against (no second list; the short answer has none; a hub whose answer has none is older than
    revision 8), and `server_revision`, the revision the server's last read said it follows, null while unknown (the short answer has none). `settable` is `settable(server_revision)`: the check's table with what that revision lacks left out, or the whole table while the revision is unknown, when a server of an older revision may still refuse a field or the kind `link`. `shared.change` takes each
    set as the specification's object (a set that is not one is `bad_change`, its number in the words), queues it
    through `Link::queue` with `via` `page` and the clock's time, and answers `{ok, change_id, revision}` (the revision
    `Link::queue` read in the same lock) once the outbox is on disk; the store's refusals are `bad_change` and `outbox_full` with the store's words. `shared.dismiss`
    answers `{ok, revision}` also for a change with nothing left. A store that cannot be written, or does not answer within
    6 s (a little past the page's 5 s answer), is `Fault`, which the page answers 500 `handler_error`. Limits: a timed-out
    `shared.change` may still have been queued, and is then still sent, which the page's `handler_timeout` says; a
    `shared.change` holds one of the page's four action slots and a read one of the four it shares with `states` for
    at most 6 s, so while the link holds the store the home page's `states` polls can get 503 `server_busy`. The fourth, `shared.projects`
    (`{after?}`), is answered with what the window's op of guarantee 22 answers for the same `after`, the suggestions included: it is
    that op's own work (`SharedService::projects`, its answer made by `projects_reply` from a held store, the link's state, the
    workspace's id and what `git` said of the sessions' folders), waited for on the verb's blocking thread. It takes a polling slot
    as `shared.read` does, and the page answers an `after` that is not a whole number 400 `bad_request` before the operation runs.
19. **The status is one line, and the daemon's end lets the link go.** `shared.status` answers `{line}`: `shared
    workspace: not joined`, `shared workspace <id>: connecting|connected|stopped` with the link's words in parentheses
    (and the words of a copy that cannot be written), or `shared workspace: not running (<why>)` for a folder that could
    not be started; control characters are spaces. `sotd status` prints the line of its own computer's daemon above the
    active-frontend line (and as `shared` in `--json`), or says that the daemon did not say; on a computer with no
    `hosts.toml` it prints the line alone (`{"shared": ...}` with `--json`) after its error, and exits 2 as before. The service is a
    retirement participant: at the daemon's end it closes admission (a join answers `the daemon is ending`), lets
    the running workspace go, which drops the link and ends both its connections, and is retired when nothing holds the
    workspace, within the terminal's 1 s. Limits: an operation still holding the workspace keeps it, and then the
    retirement is reported incomplete, never extending the end; the line is asked after the other probes, so a computer
    whose daemon does not answer adds up to 3 s to the command, and on one that runs no daemon the line holds the
    socket's path.

20. **A node and an invitation are made through the link's queue, and the string is given only when the copy holds the
    record.** `sotd shared node <type> <name>` sends `shared.node` (`{type, name}`; the reply `{ok, node}` or
    `{error}`) and `sotd shared invite <node> <level> <name> [<days>]` sends `shared.invite` (`{node, level, name,
    days?}`; the reply `{ok, invitation}` or `{error}`), each a job to the running daemon, which queues the change
    through `Link::queue` with `via` `command line`, so it keeps the store's one order of changes. Nothing joined, or
    a folder not running, answers with the page verbs' words (guarantee 18); a link that has stopped refuses the
    command before anything is queued, with the link's words. A node is a new id with the sets `type` and `name`,
    each expecting `null`, both words with a visible character; its id is answered once the copy holds the node, so a
    refused node gives none. An invitation is `Offer::make` for the workspace, the certificate hash the join recorded,
    `Link::addresses()` and the terms (`days` 7 when left out, 1 to 30 as the crate says), and its string is
    `Offer::finish` on the store, asked every 50 ms. The wait ends with the string; with the server's own words when
    it refused the change (the store's `refused`); or at 30 s, or when the store does not answer the queue within 6 s: then
    the words say the change may still be made and add the link's state in `sotd status`'s words. A node's say its id and
    to look at `sotd status` before making it again; an invitation's say that nobody can use it, since its code was never
    shown, and to make another when `sotd status` says connected, since each one asked for while the server does not
    answer is made when it comes back. `<node>` is an id, used as given, or the name of the one
    node of the copy whose `state` is not `retired`: no match and several matches are refused before anything is
    queued, the several by each one's id and type; a member's own node is not set apart, the server refuses an
    invitation on it and its words are shown. The wait holds the store and not the workspace, so it never keeps a join
    again waiting (guarantee 15). The string, which holds the code, is in the reply on the private socket and in the
    command's standard output and nowhere else: no log line (an op's refusal is not logged at all, since an argument
    may be an invitation given by mistake), no status, no file; the outbox holds the code's hash. The words of a
    refusal have control characters replaced, since some come from the server and from other members' records. The
    command prints a node's id or the string alone, its words go to standard error with exit 1, a usage error is exit
    2, and it waits for the daemon's longest answer (6 s for the name, 6 s for the queue and 30 s, and 6 s more, made
    from the daemon's own constants); when it hears no answer it says the change may still be made and that an
    invitation made so cannot be used. The usage says that making a node needs change on the workspace's own node.
    Limits: the string stays in a terminal's screen, and so in a session's bounded screen file, where the command was
    run, and no echo is turned off as `join` does, since the code is of use once and the person gives the string away
    at once; the wait looks at the store, it is not woken by a read, and it does not end when the link stops, only at
    its bound, with the link's words; a command that ends before the daemon's answer leaves the change queued and
    sent; a name is looked up in the copy, so a node made a moment ago is found once a read brought it, and one the
    person cannot see is not found; an invitation holds the first 32 addresses of the link's list, and one past 4 KiB is refused by `Offer::make` before
    anything is queued; `expires` is counted on this computer's clock, which may differ from
    the server's by the correction a signature takes after a `clock` refusal; a change the server refused stays in the outbox until a page dismisses it (no command
    does), up to the outbox's 1 MiB, so a person with no home page keeps every one.

21. **A session reads and changes the workspace as the person, and the change says through which session.** `sot-fe shared
    read` and `sot-fe shared change --stdin` (`agents/sot-fe/sot-fe-shared.sh`) send `shared.row_read` (`{by, project?}`)
    and `shared.row_change` (`{by, sets}`), each a job. `by` is `{row}`, the row's id from `$SOT_WORKSPACE_ID`, and the
    daemon takes the handle from that row (`rows::handle::bound_handle`; attribution among one account's programs and not a
    security boundary): a handle the request names is not read, since a session works in any folder (a worktree, a data
    folder, a subfolder) and the comm handle is derived from a folder only at the row's root. A row id the daemon does not
    hold, or a row with no handle, is refused with words and nothing is read or queued. Nothing here is enforced by the daemon: the server decides by the person's rights, and a session has
    the rights of the person whose hub it runs on. A read with no `project` lists the active nodes of the copy; with a
    node's id or name (resolved as guarantee 20 resolves `<node>`, an id read from the copy) it holds that node and every
    goal, task, note and pointer whose `node` it is, and each link whose `node` or `to` it is; with `here` (`{folder, path, remotes}`, which the command finds with git
    for the current folder, never together with a `project`) the node whose pointers hold that folder, by `owner` in
    `address.rs`: a folder pointer holds a folder inside its address, a repository pointer a checkout of its repository (any
    remote of the checkout matches, ignoring case, after the stored address is read as a remote is) whose path in the
    checkout is its `path` or below it, the most specific folder named wins, a retired node's pointers and an ended pointer hold nothing, and a tie
    between nodes is refused with each one's id and name and no choice made; no match is refused with words that say how to
    go on. A `here` that is not an absolute folder, a path in a checkout and at most 32 remotes is refused. The reply carries the workspace, who the person is, whether the
    link is up, `settable` as the page's read has it, the records, the members' names and the person's own waiting, conflicting and refused changes, a refused
    one in the words of the change below. A change is the page's sets (`parse_sets`, the one reading of a set's form, so
    its refusal is the page's) queued through `Link::queue` with `via` `session <handle>`, made by the daemon from the
    asking row's handle and taken from no member of the payload, and settled as guarantee 20 settles a node: the wait
    ends with the change answered (`applied` counts the sets the server applied and `conflicts` holds the ones it held back,
    each with what the person set and what the server holds), with the server's refusal in words, or at 15 s with the
    words that it is queued, will be sent when the server answers and must not be sent again (the reply then also says
    `queued`, which the command turns into exit 3). A `bad_request` for a change that names what a later revision added (a
    `goal` or `note`, a field or a value revision 8 added, the kind `link` of revision 9 or a node's `top_level` of revision 11: `needs_revision`), while the server's revision is unknown, says in one sentence for every revision that the server may be older than the newest revision the change names, what that revision added, that the server's own words are the cause where they name another, and
    otherwise asks whoever runs it to update it, followed by the server's own words, here and in the refused list of a read; with the revision known a `bad_request` is the server's own words alone;
    any other refusal is the server's words. The reply and the logs hold no key and no invitation, and a command prints
    neither. The command prints one line a record and, for a change, `applied <n> of <m> sets in change <id>` and a line a
    conflict; exit 0, 1 usage, 2 refused with nothing changed, 3 queued and not answered, 4 some sets held back, and a
    daemon that does not know the op is told in words that it is older. It waits 15 s (a read) and 40 s (a change), more
    than the daemon's bounds. Anything started in a row (a subagent, `codex exec`) acts as the row, as `sot-fe chat post`
    does. Limits: the row check is attribution and not a boundary: a program of the same account that sets `SOT_WORKSPACE_ID` to
    another row acts as that row, and a window's connection is not refused either; a folder pointer written through a link
    holds no session, whose folder is given with its links resolved; a stored pointer address is read as a remote is, but a
    form it does not name stays as given (a `.GIT` in capitals, `/.git`, a port with no number, `../name`, a query, a
    trailing dot in the host), so another client's different form of one repository may not match; a pointer of a type
    written with other capitals (`Repository`) is queued unchecked, credentials in its address kept; a project named in a
    read or a change that is an invitation's text is echoed in the refusal, not logged; no command dismisses a refused
    change, so a session that is refused again and again can fill the outbox's 1 MiB; the 6 s wait for the queue that
    ends the request says the change is queued when it may not be; `queued` in the reply is found by the words'
    beginning (`UNCONFIRMED_CHANGE`), not a typed outcome; the list of a read holds the person's and the workspace's nodes as well as projects; a
    refused change stays in the outbox until a page dismisses it, as in guarantee 20; a read shows the copy, which can
    trail the server by the link's delay; a revision 7 server's refusal of a field it does not know is told as older only
    for the kinds, fields and values `needs_revision` names.

22. **One function says which nodes a person sees as projects, which are at their top level in what order, which
    are part of which, and which places, goals and tasks each has.** `project_tree(&Store)` (`projects.rs`, with the pure `tree_of` over the copy's node, link,
    pointer, goal and task records) reads only the copy, which holds just what the person may see, so a node they hold no right on is never
    listed. A node is listed unless its state is `retired`, it is the workspace's own node (the node with the workspace's
    id), it is the person's own node (the node whose `member` field names them, under an id of its own), or its type is
    `person`; its name and type have control characters replaced by spaces, since a window draws them in cells. A node's
    `parts` are the listed nodes with an active `part_of` link to it (a link is active unless its state is `ended`), by
    name; a node part of two is listed under each, and a link to or from a node not listed is no part. The top level,
    `top`, is the person's own list when their own node holds `top_level` as a list (`chosen` true; the field is revision 11's, read when present and never required, and a value that is not a list is no list), that list in its order,
    keeping only the ids the copy lists and each once; an empty list is a choice of none. Where the node holds none,
    `chosen` is false and `top` is the starting set: the listed nodes of type `project` with an active `part_of` link to
    the workspace's own node, by name, and, only where the server keeps no link at all, every listed node of type
    `project` that is not part of another listed node by an active `part_of` link. Whether the server keeps links (not known to, where its revision is unknown) is
    one fact the caller gives (`project_tree`'s `server_keeps_links`, never inferred from the records, since a person with
    no right on the workspace's node sees no link to it on a server that keeps links: their starting set is empty and every
    project they see is among `others`). `others` is every listed node that no walk down from `top` through
    `parts` reaches, by name, so every node the person sees is on a row, under `top` or among `others`, and none is both.
    Names sort without regard to case, then as written, then by id, so every reader gets one order. The function lists
    one level of parts per node and never follows a cycle (a node may be its own part), and the caller that draws rows
    walks with what it has visited. A listed node's `places` are its pointers whose state is not `ended`, each once, in the
    first of four groups it fits, tried in this order: `code` (type `repository`, whatever its role), then `data`, `results`
    and `references` (the role of that name, any type). A pointer that fits none, and one of a node that is not listed, is
    not listed. Places are in the order of the groups, and within one by address as names sort: without regard to case, then as
    written, then by the pointer's id. A place is `ListedPlace {pointer, group, type, address, path?, opens}`: `path` is left
    out when the pointer has none, `opens` is true for the types `folder` and `repository`, which can be opened as a folder at
    all (whether one opens on a computer is not looked at here), and the type, address and path are shown text, control
    characters replaced as in a name. A listed node's `goals` are the goals whose `node` it is and whose state is not `dropped`, by the
    record's own `order`, those with none (or one that is no whole number) last, and within one order as they were made: by the position of
    the change that made them, smallest first, and then by title; a met goal keeps its place. A goal's `tasks` are the tasks of the same node that name it in their `goal` and whose state is not `dropped`, the
    unfinished first, whatever their state, by the position of the change that made them (`made.position`), smallest first, and then the `done`
    by the position of their last change (`changed.position`), largest first; those of one position are by title. The record has no field for the order of
    tasks, so this one is the hub's: they are mostly entered in the order they are to be done, and the page's rule is the same. A later change of a finished
    task, a corrected title for one, moves it to the front of the finished. Every record of the copy came from a read, with the positions the
    server gave it: a change of the person's own is in the outbox until a read brings its record, so a task or a goal made by one is not in the tree before that
    and one changed by it stands where it stood. A read that gave a record no position leaves 0 in the copy, and such a record comes after those of its part that have one.
    A node's own `tasks`, in the same order, are its other tasks that are not `dropped`: those of no goal, and those whose goal
    was dropped, is another node's or is not in the copy, since open work under such a goal would else be on no row. Goals and
    tasks of a node that is not listed are not listed. By title is the order names sort by, over the title as shown. A goal is `ListedGoal {id,
    title, state, tasks}` and a task `ListedTask {id, title, state}`, a list left out when it is empty. The state is the
    record's own word, so a state added later reads as itself. The title and the state are shown text of at most 100 characters:
    control characters are replaced as in a name, a longer one is its first 99 and `…`, and one that is missing or is not text is empty.
    `goals_listed` says which of them the tree holds, `all` as it is made. `ProjectTree::within(room)` leaves goals and tasks out of
    a tree longer than `room` bytes, measured as its JSON with the word it then has: first the `done` tasks and the `met` goals left
    with no task (`unfinished`; a met goal that still holds an unfinished task stays, since the task would otherwise read as of no goal), and, where
    that is still too long, every goal and task (`none`). Nothing else is ever left out, and a tree that holds no goal and no task
    is `all` whatever its size. Tests: `src/projects_tests.rs`, over written cases in `src/fixtures/project_tree_cases.json`
    (the rules, one case each) and `src/fixtures/project_tree_vectors.json` (a made-up lab asked as several people),
    both read by `the_written_cases_hold`, which runs every case and names each that fails; `every_node_the_person_sees_is_on_a_row`
    (about 1,500 generated graphs: the list absent, empty, partial and naming ids the copy lacks, the server keeping links and not,
    cycles, ended links, retired nodes), `a_copy_with_no_link_to_the_workspaces_node_on_a_server_that_keeps_links_has_an_empty_starting_set`,
    `a_stores_tree_is_made_for_the_member_it_was_opened_for`,
    `a_nodes_places_are_its_active_pointers_in_the_first_of_four_groups_they_fit`,
    `a_nodes_goals_come_in_their_order_each_with_its_tasks_and_the_tasks_of_no_goal_apart` (one made-up copy with a case of each),
    `unfinished_tasks_come_as_they_were_made_and_then_the_finished_the_last_changed_first`,
    `goals_with_no_order_come_after_the_others_as_they_were_made`,
    `a_goals_and_a_tasks_title_and_state_are_one_short_line_of_text` (100 and 101 characters of 4 bytes),
    `the_finished_are_left_out_first_then_every_goal_and_task_and_nothing_else` (rooms of the tree's own sizes, exactly enough and one byte too few),
    `the_tree_serializes_as_the_answer_names_it` (`places`, `path`, `goals` and `tasks` left out when there are none), `control_characters_in_a_name_or_type_are_replaced` and
    `the_cost_of_a_tree_grows_no_faster_than_the_copys_size` (the builder takes at most 6 times the steps on 8,000 nodes that it
    takes on 2,000, each with a place, a goal, a task of it and a task of none, by a count that only tests compile (`steps` in `projects.rs`), so no time is measured;
    `the_growth_bound_rejects_a_quadratic_stand_in` holds that a quadratic count fails that check; a new loop that reads no
    field, orders nothing and walks nothing is seen only if it counts its own turns). Each rule was seen
    red by a mutant of the finished function (retired, workspace, person type or the person's node kept, an ended link
    counted, a starting set that ignores the server's flag, a list not deduplicated, an empty list not a choice, a sort by id, a walk that
    does not follow parts, goals by title alone or those with no order first, a done task among the unfinished, tasks or goals with no order by title instead of by when they were made, goals of one order by title, the finished by when they were made or the first changed first, a record with no position before the others, a dropped goal or task kept, a task of another
    node's goal put under it, a title not cut, a goal searched for by each task, a met goal that holds a task left out or one that holds none kept, everything left out at once or never, places left out too, a starting set of every type, control characters kept, the person's node found by id, case not
    folded). Limits: the server's own `top_level` is the field revision 11 added and the hub can set, and the function still reads it when present and never requires it; the person's node is found
    by its `member` field alone, so a copy without it has no list and the starting set stands; a person with no right on the
    workspace's node sees no link to it, so on a server that keeps links their starting set is empty; `parts` is one level, a cycle is the caller's to stop.
    The daemon answers a window's `shared.projects` (`{after?}`, wire's guarantee 19) from it: `SharedService::projects` holds
    the store (at most `STORE_WAIT`, 6 s), makes the tree for the person the store was opened for (`server_keeps_links` is `Store::server_keeps_links()`: the server's revision is known and is at least 9, which added `link`; an unknown revision is no, since a server of revision 9 or earlier does not say its revision and `settable`'s whole table for an unknown revision is the change check's answer and not a fact about the server) and answers `{ok, revision,
    server_revision, connected, workspace, workspace_name?, chosen, top, others, nodes, goals_listed, suggested}`, `nodes` by id with `name`, `type`, `parts` and, where the node has any, `places`, `goals` and `tasks`; `workspace` is the id and `workspace_name`
    the name the copy gives the workspace's own node, left out when the copy holds no text name for it (a person with no right on it);
    `server_revision` is the revision the server follows, null until a read has told it, and `connected` is whether the link
    is up. When `after` is the copy's revision the answer is `{ok, revision, unchanged: true, connected, suggested}` and no tree is
    made (`suggested`, in both, is told below); the copy's revision moves with a change of the link's state, so no read is answered `unchanged` over a `connected` that changed since; between reads a window holds the last one. The tree is given a room of 983,040 bytes (`TREE_ROOM`, the envelope's 1 MiB less 64 KiB for the frame's own members, the
    workspace's name and the suggestions), so the answer goes in one message however many goals and tasks the workspace holds. A task takes 68 bytes
    and its title, a goal 11 more when it has tasks: about 8,300 tasks with titles of 50 letters fill the room, 5,850 with titles of 100 letters
    and 2,100 with titles of 100 characters of 4 bytes, the longest. The page verb's answer is cut as the window's is, being the same; the page's own
    reply has no such bound, and the page can read every record with `shared.read`. An
    `after` that is not a whole number is refused `bad_request`, and while nothing is joined or running every answer is the
    page verbs' (`not_joined`, with the words naming `sotd shared join` or why the workspace is not running), each as
    `{error, code}`, the words with control characters replaced; a computer whose daemon has joined nothing answers so, and
    this guarantee reads only the daemon's own copy, so a window asks the hub's daemon. The op is a job (`server/dispatch.rs`). The page verb
    `shared.projects` gives the same answer from the same function, as `{ok, ...}` with status 200, or a refusal with the page verbs'
    statuses (`not_joined` 409, `bad_request` 400, `handler_error` 500).
    Both answers, the full one and `unchanged`, carry `suggested`, a list of `{workspace_id, node}`: for each of this
    daemon's rows that has no project (never the inert default anchor), the node `owner` gives for the row's folder, and
    nothing for a row it gives no node or several for. The folder, its path from the checkout's top and the checkout's
    remotes are what `git` says of the row's folder, read as the session's own `sot-fe shared read .` reads them
    (`rev-parse --show-prefix`, `config --get-regexp '^remote\..*\.url$'`), through the daemon's contained child call,
    at most once for each row, and folder, in the life of the daemon (`shared_suggest.rs`). One bound, 5 s, holds all that is
    asked of a row's folder, for the suggestions and for the checkouts of guarantee 23 (`Suggest::asked`): a folder that is no
    repository, a `git` that cannot start or fails, one that passes the bound (its tree is ended) and a folder that does not
    answer within it (one on a network mount that is stuck, whose links cannot be read and in which no program starts) give
    the row nothing, and it is not asked again until the daemon starts
    again, so a repository made in a folder later is not seen until then; a folder pointer holds only a row that `git`
    found a checkout for. The rows are asked before the store is held, all at once, so a slow folder never holds the
    store, costs no other row its suggestion, and a first answer waits at most that bound; a page whose first read meets a `git` that uses it all is answered
    503 `handler_timeout` by the page's own 5 s and reads again. Suggestions are not part of the revision: they follow the rows
    and the pointers, which change without it, so they are made again for every answer, `unchanged` included, from the
    pointers of the store held at that moment and the cached `git` facts. The Widgets page's sessions stand under the same nodes (`SharedService::group_widgets`): each under the one it was placed in, of whatever kind, by the
    name the copy has, else a row of this daemon's under its suggestion, said to be one; under none where nothing is joined, where the copy has no such node or a retired one, and for a session of another computer that was placed nowhere. That list is asked for every 2 s, so it takes what `git` has said by now (`Suggest::known`), has the rest asked on, and waits 2 s for the
    store: a folder that does not answer costs its own session its group and no other. Test: `the_widgets_sessions_stand_under_their_nodes`. A suggestion places nothing and writes nothing: the
    window shows it and a person's word places a session (`workspace.place`, rows' contract). Limit: a folder's links are
    resolved once, with the `git` answer, and a folder that does not answer keeps one blocking thread until the system answers. Tests (`shared_suggest_tests.rs`):
    `a_row_in_a_checkout_has_its_folder_its_path_and_its_remotes_read_from_git`,
    `a_row_with_a_project_the_anchor_and_a_missing_folder_are_not_asked`,
    `git_is_asked_once_for_a_row_and_one_that_passes_its_bound_gives_nothing_and_is_not_asked_again` (a held `git`, the
    bound ending it),
    `a_folder_that_does_not_answer_costs_its_own_row_its_suggestion_and_no_other_row_its_own` (held at the point
    `shared.suggest.folder`, the runtime's clock moved by the test),
    `a_git_that_is_missing_or_fails_gives_the_row_no_suggestion`; and in `shared_service_tests.rs`
    `a_row_whose_remote_is_a_projects_pointer_is_suggested_that_project_and_a_row_with_a_project_is_not` and
    `a_folder_in_no_checkout_or_held_equally_by_two_projects_is_suggested_nothing`.
    Daemon tests (`shared_service_tests.rs`):
    `a_window_reads_the_project_tree_of_the_copy_and_the_revision_it_holds_is_answered_short`,
    `the_persons_own_list_is_the_top_level_in_its_order_and_the_servers_revision_is_carried`,
    `a_projects_goals_and_tasks_are_in_the_answer_in_their_order` (the exact answer of a made-up copy, none of it in an `unchanged` one, and a
    read that finishes a task moving the revision and the task),
    `an_answer_with_more_goals_than_fit_leaves_the_finished_out_and_stays_within_one_envelope` (3,000 done tasks; and only open ones, just within the room and just past it),
    `the_projects_answer_carries_each_nodes_places` (none in an `unchanged` answer, since a pointer moves the copy's revision),
    `the_page_verb_and_the_windows_op_give_one_answer` (the whole tree with its goals and tasks, `unchanged`, a later revision, a session's suggestion in each and `not_joined`),
    `the_starting_set_follows_whether_the_server_keeps_links_by_the_revision_it_says` (unknown, 8, 9 and 11, each over a copy with its links and one with none) and the store's `the_server_keeps_links_only_when_its_revision_is_known_and_added_them` (unknown, 7 to 11, unknown again),
    `before_a_join_or_while_not_running_the_tree_is_refused_not_joined_with_the_page_verbs_words` and
    `an_after_that_is_not_a_whole_number_is_a_bad_request_and_reads_nothing`, and over a real daemon
    `a_daemon_that_has_joined_nothing_answers_the_shared_verbs_not_joined_naming_the_command` (`tests/page_channel.rs`,
    which proves the op is in the dispatch). Each was seen red by a mutant (the unchanged answer removed, an `after` read as
    none, the code left out of a refusal, `server_revision` left out, a tree of the wrong copy, the op left out of the
    dispatch, a tree given no bound or the whole envelope, a node's tasks of no goal left out).
    **A window is told when that answer may have changed**, by the event `shared.changed`, which carries nothing (wire's
    guarantee 19): the window reads again itself. The answer changes with the copy's revision (a read's records, the server's
    revision becoming known, a change of the link's state, a change of the person's own) and with which workspace runs: one that
    came into service, or was found not to run (a join that found the folder unusable, or that could not start the new link).
    `SharedService::reader()` gives a connection both in one `Reader`, which holds no running workspace, so it keeps none from
    being let go. The server's loop takes one for each window at its hello, before the hello's reply, and for no other connection, and writes one frame
    for each wake; changes that come together before a frame is written are one frame, so a link that flaps tells at most once
    for each change and nothing is told twice. Two moments are not told, since a window that read then would be answered
    `not_joined` and drop the tree it holds: a join taking the old workspace out, whose outcome is told when it is known, and the
    daemon's end. The suggestions follow the sessions too, whose changes are not told here. A page is not told: it has no channel for an event, and its next `shared.read` or
    `shared.projects` with `after` sees the revision moved. Tests, over a served connection and a server that goes away and
    comes back (`server/conn_shared_tests.rs`): `a_window_is_told_when_the_server_comes_back_after_a_start_without_it` (the link's
    coming up and the first read's records are two changes, so once or twice), `one_change_is_told_once_to_each_window_and_to_nothing_else`,
    `a_join_is_told_and_the_daemons_end_is_not`; and
    `a_join_again_that_an_operation_outlasts_stops_the_workspace_and_a_reader_is_told_why_at_its_end`. Each was seen red before the
    event was sent or by a mutant (every connection told, a start or a failed join not told, the end told).
    Limits: an answer still too long without its goals and tasks is refused whole, as `envelope_too_large`, since nothing cuts a
    project's name or a place's address (each up to 4,096 bytes); past about 700 suggestions the 64 KiB kept for the rest can be passed; the tree is read when
    the window asks, so a task finished since then reads as it was; the tree is the copy's, which can trail the server by the link's delay; the daemon keeps nothing
    for a window between reads but what it has not yet told; until a read has told the server's revision, as while the server is
    away after a start, the starting set is the one of a server that keeps no links.
23. **A place of a project is opened only as files of that project's chat, through a link the hub makes beneath the chat's
    folder following no link, and only at the address its row showed.** `shared.open_place` (`{place: {pointer, address,
    path?}, chat?}`, wire's guarantee 19; `SharedService::open_place` and `shared_place.rs`) opens one place that `shared.projects`
    lists: the pointer is found among the places `project_tree` gives, so there is no second rule of what is listed. The address
    and path the request names are the ones its row showed, and the place opens only where the record's are still the same: a
    member can change a pointer at any time, so where they differ nothing is opened or made and the answer is `changed`, with
    the address and path as they are listed now. A record whose address or path the tree cannot show as it is (a control
    character, shown as a space) is `not_a_folder`, since no row showed it. A request that names no address, as an earlier
    window's, is `bad_request` and opens nothing. An unknown id, an ended pointer, a pointer of a node that is not listed and one that fits no group are
    `not_listed`. The chat is a session rows holds for the pointer's own node in the joined workspace (`running_chat`): the one the
    request's `chat` names by its row id when that is a running chat of that project, else the project's first running one; a
    project with none is `no_chat`, and another project's chat, or a session placed in the project, is never used. The
    folder is one of this computer alone. A pointer of type `folder` is its address, when it is in the folder form
    (`is_folder_address`) and the file system says it is a folder here, links followed: one not in the form is
    `not_a_folder`, one that is no folder here `no_folder`. A pointer of type `repository` is the top folder of a checkout one of this daemon's
    sessions works in, whatever project that session is in: `checkout_of(address, places)` (`address.rs`, a pure function beside `owner`,
    which compares addresses as `owner` does) over what `git` said of every session's folder but the inert default anchor's, the
    cached facts of guarantee 22's suggestion, asked with nothing of the store held; of several checkouts the first top folder by its
    bytes, so an address opens the same one each time, and with none `no_checkout`. Any other type is `not_a_folder`.
    The link is `<group>/<name>` in the chat's folder, made by rows (`ops/project_chat.rs`, `place_entry` and `link_place`)
    through platform's `link_beneath` (its guarantee 17): the name is the chat folder's own filter over the address's last
    part and the pointer's id, so nothing a member writes reaches it but ASCII letters, digits and hyphens. A link there
    already naming the folder is left, one naming another is replaced, and what else stands at the name, or a link or a
    file at the group's folder, is `in_the_way`, with words naming it, and is kept. The answer is the chat's session, the
    link's node id (`files:<group>/<name>`, a repository pointer's path appended as given) and the folder, to show.
    The boundary: a place is read only as files of its project's chat, through the files subsystem's own boundary. Its
    folder is reached by a link the hub makes beneath the chat's root following no link, and every read and write of it is
    the chat session's ordinary files request, whose resolver refuses `..`, a root and a drive in a node id and follows links
    on a read; nothing the daemon writes for a client reaches a place through its link (files' contract, `place_read_only`). Nothing here compares a path's text to decide what is inside a root,
    and the address a request names is compared and never opened: a member of the request other than `place` and `chat` is not read, and `chat` is a row's id and never a path. There
    is no list of allowed folders: a place's folder is whatever its pointer names, opened only when a person asks, at the
    address the person was shown.
    The look at the folder and the making of the link run on a blocking thread and are waited for 5 s (`FOLDER_BOUND`);
    past it the answer is `slow`. Nothing is written to the shared workspace: the open reads the copy and writes the link
    alone. Nothing removes a link: it stays after its pointer ended, its address changed or its folder went, and the next
    open of a place whose folder changed replaces it. On a Windows hub every place is
    `no_chat`, since no project's chat is made there (rows' contract); platform makes no link there either. A refusal of the whole op is `{error, code}` as `shared.projects` gives it: `not_joined`, `bad_request` (no `place`
    with a `pointer` and an `address` as text) or `handler_error` (the store did not answer in 6 s, or the link failed for another reason than what stands
    in its way).
    Limits: a file of a place can be read and previewed through the chat's session and not changed from the window: no save, new
    folder, delete, upload, pixel size, Quarto render or Pluto notebook there; the project's chat, an agent in that folder, edits through the link as any program does;
    a place opens only on the daemon that answers, and only where its project has a chat; two places of one group whose
    names and first 8 characters of id agree share one link, and the last opened holds it; the watcher never crosses a
    file system (files' contract), so a place on another file system than the chat's folder is not watched; a folder on a
    mount that does not answer holds its blocking thread until the system answers, and a link made after the answer `slow`
    is still made; the first open of a repository waits up to 5 s for `git` where no answer is cached, and a checkout made after its session's
    folder was asked is not found until the daemon starts again; a checkout whose top folder is gone is `no_checkout`, also when another stands;
    a folder address with a trailing `/` is not in the form and is `not_a_folder`.
    Tests, in `shared_service_tests.rs` over the fake server (all but the first on Unix):
    `an_open_without_a_place_and_its_address_is_a_bad_request_and_before_a_join_it_is_not_joined`,
    `a_place_opens_as_a_link_in_its_projects_chat_and_is_read_there_as_files` (also that the server hears no change),
    `a_place_opens_only_at_the_address_its_row_showed` (a changed address and path, and an address no row can show),
    `git_is_asked_for_a_repository_alone_and_no_wait_of_an_open_holds_the_store`,
    `only_a_place_the_tree_lists_opens_and_only_in_its_own_projects_chat`,
    `a_place_opens_in_the_running_chat_asked_for_and_never_in_another_projects`,
    `a_folder_place_is_its_address_here_and_a_repository_place_is_a_checkout_among_this_computers_sessions`,
    `a_place_is_linked_only_beneath_its_projects_chat_and_every_other_spelling_is_refused` (the boundary, a case each),
    `a_folder_that_does_not_answer_within_its_bound_is_slow` (held at the point `shared.open_place.folder`),
    `a_link_stays_after_its_pointer_ends_and_one_whose_folder_changed_is_replaced_at_the_next_open`, and in
    `shared_place_tests.rs` `a_link_that_was_not_made_is_an_entry_in_the_way_or_a_fault`; the crate's
    `a_repositorys_checkout_is_the_first_top_folder_whose_remotes_hold_its_address` (`src/address_tests.rs`); over a real
    daemon, the op in `a_daemon_that_has_joined_nothing_answers_the_shared_verbs_not_joined_naming_the_command`
    (`tests/page_channel.rs`), which proves it is in the dispatch. Each was seen red before what it holds was
    built, or by a mutant of it.

## Daemon tests
`rust/backend/src/shared_service_tests.rs`, against a fake server of the test's own over loopback TLS 1.3 under the
crate's test certificate (`src/fixtures/a.pem`, `a.key`, included by path; the gate runs these tests when a fixture
changes), each operation called on a blocking thread as the page channel calls it:
`a_join_writes_an_owner_only_folder_starts_the_link_and_a_read_shows_the_servers_records` (mode `0o700` and `0o600`, the
join's body, the records, the member's name, `settable` in the whole answer and not in the short one, the short answer),
`a_second_workspace_is_refused_and_the_first_stays_and_the_same_one_joins_again_with_its_key`,
`a_refused_join_writes_no_workspace_file_and_starts_nothing` (and keeps its key),
`a_restart_opens_the_joined_store_and_starts_its_link` (no second join, every read signed with the joined key),
`a_folder_that_cannot_be_read_is_reported_and_left_as_it_is`,
`a_join_opens_a_folder_that_was_put_right_while_the_daemon_ran` (a damaged outbox at the start, the join refused with the
words and asking the server nothing, then joined once the file is moved),
`while_a_joined_folder_is_not_running_the_page_verbs_say_why`,
`a_file_beside_the_workspace_folder_does_not_stop_the_start`,
`a_joined_folder_whose_key_was_removed_is_not_running_names_the_key_and_makes_none` (at the start and at a join),
`a_join_again_starts_the_new_link_only_when_no_operation_holds_the_old_one` (a change in flight, the old workspace held:
the server sees no second read and no second send until it is let go, and the line never says stopped),
`a_join_answered_with_another_member_is_refused_and_the_workspace_keeps_running`,
`a_join_answered_after_the_daemons_end_began_says_it_is_joined_and_starts_next_time`,
`a_join_answered_clock_is_corrected_once_and_then_joined` (the second send's `created` a server's 1,000 s ahead, the same
key),
`before_a_join_each_verb_answers_not_joined_naming_the_command`,
`a_change_through_the_capability_shows_in_waiting_and_reaches_the_server` (`via`, `for`, the change id and `made_at` at the
server and in `waiting`, the revision after the change; a set that is not a set and an unknown kind are `bad_change`),
`a_dismiss_of_an_unknown_change_answers_ok` and
`the_daemons_end_stops_the_link_and_closes_admission` (the held read closes),
`a_node_is_made_with_its_two_sets_and_its_id_is_given_once_the_copy_holds_it` (the two sets, `via`, `for`, the record in the
read, a blank type or name sending nothing),
`an_invitations_string_decodes_to_the_workspace_the_pin_and_the_links_addresses_in_order` (the server record's usable
address then the invitation's, the five sets, the hash and not the code at the server, `expires` seven days on),
`the_string_is_not_given_before_the_copy_holds_the_record` (the change applied, no read showing it: the call stays open
until it does), `a_refused_invitation_shows_the_servers_words_and_no_string` (and a refused node gives no id, both kept as
refused), `when_the_bound_passes_first_the_words_say_nobody_can_use_the_invitation` (and the node's, with its id),
`a_session_lists_the_active_nodes_and_reads_one_project_with_what_names_it` (`settable` in a session's read; by name and by id, a retired node, a name or
id the copy does not hold), `a_session_change_is_made_via_the_session_for_the_person_and_reports_what_the_server_applied`
(`via` `session alpha`, `for` the person, three sets),
`a_set_the_server_held_back_is_a_conflict_and_the_others_are_applied`,
`a_change_the_server_refuses_gives_its_words_and_a_server_that_does_not_know_goals_says_it_is_older` (a revision 7
server's `bad_request` for a goal, a task's `done_when` and the state `ready`, and for a field it knows, the server's own
words; the refused list of a read in the same words),
`a_change_not_answered_in_time_is_queued_and_the_words_say_not_to_send_it_again`,
`only_a_row_with_a_handle_reads_or_changes_and_its_via_is_the_daemons_whatever_handle_the_request_names` (an unknown row, a row with
no handle and no `by` refused with nothing sent; a handle, a `via` and a `for` in the payload ignored; the shapes) and
`a_session_in_a_folder_a_project_points_at_finds_it_with_here_and_a_tie_or_none_is_told` (a checkout of a pointed-at repository
in its top and a folder, the folder pointer's folder and below it, none, two nodes equally close),
`a_here_that_is_not_one_and_a_here_with_a_project_are_refused`,
`before_a_join_the_session_ops_answer_with_the_page_verbs_words` and
`a_sessions_read_and_change_print_and_log_no_key_and_no_invitation_with_trace_logging_on` (the key file's bytes, the code and
the string absent from every reply and every log line at TRACE),
`a_name_is_one_active_node_and_a_name_held_by_two_is_refused_with_both_ids` (a retired node of the name set apart, none
found, nothing sent for a refusal, an id used as given),
`before_a_join_or_while_not_running_node_and_invite_answer_with_the_page_verbs_words` (both the commands and the op) and
`the_invitations_code_is_in_no_log_line_and_no_file_with_trace_logging_on` (every thread of the runtime logging at TRACE,
every file of the folder, days left out, and days past 30 or not a number refused through `invite_op`),
`a_queue_that_outlasts_its_bound_says_the_node_may_still_be_made`
(the store held 6 s), `with_the_link_stopped_a_command_is_refused_with_the_links_words_and_nothing_is_queued`,
`while_the_server_does_not_answer_the_words_say_the_change_may_still_be_made_and_how_to_go_on`,
`an_invitation_takes_the_first_32_addresses_of_the_links_list`,
`a_join_again_is_not_kept_waiting_by_an_invitation_that_waits` (the join answers within 5 s, and the invitation then ends with the
new link), `control_characters_in_a_records_words_do_not_reach_the_terminal`. `shared_cli_tests.rs`:
`an_invitation_given_as_an_argument_is_refused_and_nothing_is_sent`,
`the_invitation_is_read_from_standard_input_and_the_daemons_answer_is_printed`,
`echo_is_off_while_a_terminal_is_read_and_restored_after` (a pseudo-terminal, Unix) and
`the_usage_keeps_the_invitation_out_of_files_and_names_the_end_of_input_on_both_systems`, and for the two new commands
`node_and_invite_ask_the_daemon_and_print_the_id_or_the_string_alone` and
`a_command_that_is_not_one_asks_nothing_and_a_refusal_is_the_daemons_words` (and the words of an answer that did not come);
`main_help_tests.rs`: `help_for_table` (the two commands' help). `topology/dial_tests.rs`:
`many_events_before_the_reply_do_not_end_the_call` (50 events, then the reply). The status line:
`topology/status_tests.rs` `the_shared_workspace_has_one_line_from_this_computers_daemon`; through a real daemon,
`tests/page_channel.rs` `a_daemon_that_has_joined_nothing_answers_the_shared_verbs_not_joined_naming_the_command` (the two new ops too), and
`tests/status_integration.rs` (the line on a computer with no `hosts.toml`, text and json). Each was seen red by a
mutant of the finished code, among them: the joined file written without the private write, a join that does not start
the link, an argument accepted, a second workspace allowed, a start that does not open the folder, a wrong refusal code,
words without the command, another `via`, a refused dismiss, no short answer, an end that keeps the workspace, a refusal
read as the answer, a join that ignores the end, a fault answered 400, a status line not printed, a help arm missing,
the capability not given, a new link started at once on a join again, a wake given after the write's future instead of
inside it, no filter on the folder's entries, no member check, no reopen at a join, the trouble's words not used, no
check for the key at a start, a clock refusal not corrected, a key removed after a refusal, echo left on, a file
unreadable read as no workspace, standard input not read and another printed answer, and no shared line on a computer
with no `hosts.toml`; for the node and the invitation: a string given before the copy holds the record, the refusal's words not read,
the bound's words, a name resolved to the first of several or a retired node, the link's list reversed, another `via`, the
string logged, a node answered without waiting, the not-joined words fixed, another default of days, a blank type or name
accepted, days dropped from the command's payload or a bad one accepted, the usage line and the op not wired to the dispatch,
the dial's count of eight frames, the queue's bound answered as no change made, the words of an answer that did not come
left out, the cut to 32 addresses, a stopped link not refused, the workspace kept during the wait, control characters kept, and a read that always
waits 25. Not tested: the invitation used by a second computer (the server's, the next change's); the real server, which is the next change's; the 6 s wait for a store a page holds; a
server that closes in the middle of a join's answer; an operation that holds the old workspace past the 10 s of a join
again; the no-echo read on Windows, where it is not built; the key's words on a real network file system (the words are
tested on the error kinds alone).

## Tests
`src/invite_tests.rs`: `the_log_request_carries_exactly_the_specifications_members` (each optional member left out, a
`from` and a `to` past 2^53 - 1 each refused before signing),
`an_invitation_made_by_a_member_has_five_sets_and_its_string_round_trips` (the sets, their order, one id, `expires`, the
store's `queue` takes them, and the string decodes to the workspace, the certificate, the addresses and a code whose
hash is the set's),
`an_invitation_is_given_only_when_the_copy_holds_its_record_with_the_hash_of_its_code` (no record, another offer's
record, the id with another hash, no hash, another kind, and a record then removed: each refused),
`an_invitation_is_not_made_past_its_bounds` (days, node, level, a name blank or over 4,096 bytes, addresses, the
workspace, the time at and past its limits), `an_invitation_of_30_days_is_made_300_seconds_short_and_the_others_exactly`,
`an_encoded_invitation_names_a_workspace_that_is_an_id` and `the_code_is_in_no_debug_output_and_no_error_words`. Each
was seen red by a mutant of the finished code (a log member always sent, no bound on `from`, no bound on `to`, `expires`
in a wrong unit, no 30-day cap, a hash not compared, `Debug` showing the code, the hash of the id, days unbounded, the
time unbounded, a name length or visibility unchecked, a workspace unchecked by `encode`, a code in an error's words).

`examples/done_test_client.rs` is the crate's test tool: the five commands (`join`, `read`, `change`, `invite`, `log`)
the protocol's done test drives a client through, over `Key`, `Store`, `Client` and `Offer`, the folder first, one JSON
value on standard output and a refusal as the server sent it with exit status 1. `invite` gives the string from
`Offer::finish` after a read that follows its change. A `join` into a folder that has joined another workspace is
refused with words before anything is written (its test, run with the crate's: `a_join_of_another_workspace_is_refused_with_words_and_touches_nothing`,
seen red by a mutant that accepts it). It is not product: no daemon, no link, nothing installed. It passes the
protocol's done test, one member's invitation to another and a conflict of two sets of one field, at revision 10 of the
specification, run by hand on a lab computer against a server from the specification's copy; no gate runs it.
Limits: it corrects no clock and retries nothing, so a `clock`, `replay`, `unavailable` or `too_many_reads` refusal ends
its command with exit 1, and a computer whose clock is more than 300 s from the server's fails the done test; the
status it keeps for a refused change is the server's, and no test reads it.

`src/tests.rs`. The key: `a_key_is_made_once_owner_only_and_signs` (the second load returns the same public key, the id is
the SHA-256 of it, a signature verifies with `ring`'s verifier, the file is mode `0o600` on Unix),
`a_damaged_key_file_is_refused_with_words_and_left_as_it_is`, `debug_prints_no_private_byte`, `a_file_system_that_cannot_rename_without_replacing_is_named_as_the_reason`. The connection runs
against a loopback TLS server the tests write over `tokio-rustls`, with two self-signed test certificates and keys in
`src/fixtures/` (made once with OpenSSL; the two `.key` files are test keys with no other use, and `.gitleaks.toml` allows
exactly them): `the_pinned_certificates_server_answers_a_post`,
`another_certificate_is_refused_before_a_byte_of_the_request` (the server reads none),
`the_pinned_certificate_with_another_key_is_refused`, `a_tls_12_only_server_is_refused`,
`an_answer_past_the_bound_is_refused_and_one_at_it_is_not`, `a_server_that_never_answers_is_cut_at_the_bound` (through
`Client::bounded`, which shortens the 40 s), `a_signed_request_is_sent_as_signed` (`Client::send` puts the signed path, the four headers and the body's length on the wire),
`a_server_that_accepts_and_never_speaks_is_cut_at_the_connect_bound` (the
3 s bound covers the handshake, so a listener that accepts and says nothing is cut under 5 s, while the whole-call bound is
40 s), `a_second_call_checks_the_certificate_as_the_first_did` (one client, two calls, the second handshake showing the
other certificate: refused), `a_bad_record_after_a_good_handshake_is_not_a_certificate_failure`,
`an_address_is_a_host_and_a_port_and_nothing_else` (a path, a fragment, a query, a user, no port and an empty address are
refused and the server sees no connection). The key's tests add `a_first_use_never_replaces_what_is_at_the_keys_name` (a
link to nothing, Unix) and `callers_making_the_key_at_once_all_hold_the_key_on_disk` (four threads, 20 rounds). Not tested:
the Windows owner-only descriptor of the key file, which is platform's guarantee; and `a_tls_12_only_server_is_refused` goes
red only when both the version restriction and the verifier's own refusal of a TLS 1.2 signature are removed, which is held
on purpose.

`src/protocol_tests.rs` runs on `src/fixtures/vectors.json`, the specification's worked examples, copied once and unchanged (its SHA-256
is in the paragraph at the top); its two private keys are for tests only (`Key::from_seed`, which exists only in
tests, builds a key from a vector's seed); the secret scan flags its digests and signatures as generic keys, so `.gitleaks.toml` allows that one file by its exact path.
`the_specifications_requests_sign_byte_for_byte` (for each of the four requests the digest, the signature base, the
`Signature-Input` and the `Signature`, which Ed25519 makes deterministic, from the vector's seed, body, time and nonce),
`the_specifications_hashes_and_ids_match` (the right's id, the code hash, the certificate hash),
`every_signature_of_one_request_has_a_new_nonce`, `a_body_past_64_kib_is_refused_before_it_is_signed`.
`the_messages_sign_to_the_specifications_requests` (the read, the change and the join, the join made by `Key::join`,
signed with the vector's key, time and nonce: the path, the body and the three headers that depend on them are the
vector's, so a wrong path, body or key in a message is red), `a_request_past_its_bound_is_refused_before_it_is_signed`
(a text of 4,097 bytes in a value, in a list's item and in `expected`, a list of 33, an unknown value, a change of 0 or 33 sets,
a `via` of 129 bytes, a body over 64 KiB, a join label of 4,097 bytes, a wait of 26, 33 open nodes; and accepted, each at its
limit: a label of 4,096, 32 open nodes, a wait of 25, 32 sets, a `via` of 128, a list of 32 texts, a list of one text of 4,096,
an `expected` of 4,096), `a_change_sets_a_field_of_a_record_at_most_once` (another field of the record, and the same field of
another record, are fine), `a_since_goes_back_exactly_as_the_server_gave_it` (a string with non-ASCII text, a quote, a backslash and a
line feed, an empty one, one that reads `null`; and the first read's `null`),
`an_integer_past_2_to_the_53_and_a_time_or_position_below_0_are_refused` (a value, a change's `made_at` and a signature's
`created` at and past the bound; in an answer, a value past it reading as unknown and a position or time past it or below 0
refusing the answer, and a refusal's `now` past it reading as absent),
`an_invitation_past_the_specifications_size_is_not_written` (no address, 33, and a string over 4,096 bytes),
`the_vectors_are_of_revision_10` (the copied file's revision),
`a_refusal_is_read_whatever_the_body_and_a_code_that_cannot_be_read_is_retried` (a body of HTML, empty, an array, a `refused`
missing, null, a number or an object; a `words` null, a `now` float and a `versions` number beside a real code; which codes
`is_unavailable`), `an_answer_with_what_it_does_not_know_reads_without_error` (an unknown member, kind, field, value, set
result and refusal code).
`the_specifications_invitation_decodes_and_encodes_its_contents` (the example's string decoded to its contents, encoded
to the same string, and decoded again to the same invitation), `an_invitation_written_another_way_has_the_same_contents`
(members sorted, a member added, white space around: the same contents and the specification's string from `encode`; `Debug`
shows no code), `a_wrong_invitation_is_refused_with_words` (each case by its exact words: another prefix, padding, bad
base64, missing members, an array, a certificate of 31 bytes or in uppercase, a short code, a short workspace id, no
address, 33 addresses, a text of 4,100 bytes; 32 addresses are accepted). The
specification's `refused_requests` are the server's to check and are not tested here.

`src/address_tests.rs`: `a_remote_becomes_the_vectors_address` (every pair of the vectors, and an address read as an https remote is
itself), `what_names_no_repository_gives_none_and_the_other_forms_are_checked`,
`the_most_specific_folder_wins_across_folder_and_repository_pointers` (a whole-repository pointer, a pointer with a `path`, a
folder pointer; the same folder named by two nodes is `Several`; a retired node's pointer and an ended one, a second checkout, a path that is only
a text prefix of another) and
`a_pointer_that_cannot_be_read_holds_nothing_and_a_nodes_pointers_are_one_owner`,
`a_stored_path_is_read_as_a_remote_is_before_it_is_compared_and_a_tilde_in_a_name_is_a_name` (a `src/` and a `lib//deep` path; a folder `run~2`) and
`a_remote_matches_ignoring_the_case_of_its_path_on_either_side` (a name with capitals and a dot in it, on either side). `src/store_tests.rs`, each on a folder in a temporary directory (a store is opened with a workspace id and a member id):
`what_a_client_reads_as_settable_is_the_table_the_check_reads_and_every_field_in_it_passes_the_check` (`settable(None)` equals the table, and every kind and field in it is queued),
`a_link_is_made_with_its_node_to_and_type_and_the_check_says_which_is_missing`, `a_links_node_and_to_are_ids_and_its_type_is_a_word_of_at_most_32` (32 characters queue, 33, none, an uppercase letter, a leading digit or `_`, `-`, a space and a non-ASCII letter are refused), `a_links_state_is_active_ended_or_null`, `a_links_state_is_set_alone_on_a_link_the_copy_does_not_hold_yet` (a link answered and not yet read back), `a_link_is_only_in_revision_9_and_a_server_older_than_it_is_told_from_the_set` (`needs_revision` and `settable(None)` listing `link`),
`the_servers_revision_is_what_the_last_read_said_and_unknown_when_it_said_none_or_a_malformed_one` (present, absent after present, a string, a negative number, a float, null, a list and an object; not in the copy's file), `a_change_of_the_servers_revision_moves_the_revision_a_page_asks_after`, `an_answer_that_differs_only_in_the_servers_revision_writes_nothing_and_moves_the_count`, `settable_leaves_out_what_the_known_revision_lacks_and_is_the_whole_table_unknown` (7, 8, 9, 10, 11 and unknown), `a_change_the_known_revision_lacks_is_refused_when_queued_with_words_naming_the_revision` (a link at 8, `ready` at 7, a goal at 7; nothing queued by a refusal) and `a_nodes_top_level_is_only_in_revision_11_and_is_queued_whole_as_any_other_field` (needs_revision, the whole table unknown, refused at 10 with words naming both revisions, queued at 11 as a list and as an empty list) and `an_ended_link_is_made_active_again_by_a_change`; `projects_tests.rs`'s `a_read_after_a_change_of_the_top_level_gives_the_tree_the_new_order`; the copy test over the vectors' reads also holds each answer's revision; in the daemon's `shared_service_tests.rs`, `the_page_and_a_session_read_say_the_servers_revision_and_what_the_check_takes_at_it` and `the_older_server_words_are_told_only_while_the_servers_revision_is_unknown` and `a_nodes_top_level_is_settable_at_revision_11_and_not_at_10` (the page's `settable` names it and a session's change passes at 11; at 10 it is left out and the change is refused with the words naming revisions 11 and 10), `a_change_of_the_top_level_is_told_as_possibly_made_against_an_older_server_while_its_revision_is_unknown` (the words name revision 11 and what it added) and `the_answer_says_whether_the_link_is_up` (a stopped link reads `connected` false, in the whole answer and the short one),
`a_repository_pointers_address_is_made_from_the_remote_it_is_given_and_its_path_is_checked` and
`a_folder_pointers_address_must_be_absolute_and_the_type_is_the_changes_or_the_stored_ones` (a refused change is not queued),
`a_queued_change_survives_a_reopen_and_its_answer_removes_it` (the next change holds the workspace and `for`, and is the
same one with the same id each time it is asked), `an_answer_that_is_not_the_next_changes_is_refused`,
`a_change_is_queued_as_it_is_signed_and_one_past_the_body_bound_is_refused` (a body of 65,536 bytes is queued and
`sign_request` signs it, a reopen holds the same bytes, one byte more is refused with nothing written and the revision
unmoved), `a_conflict_is_kept_and_a_new_change_of_the_field_clears_it` (kept across a reopen; a change of another field
keeps it), `a_later_conflict_of_the_same_field_replaces_the_earlier_one`,
`past_256_changes_or_1_mib_the_next_is_refused_and_the_file_is_unchanged` (the 1 MiB case with changes of about 63 KB, each
within what can be signed), `refused_changes_and_conflicts_count_toward_the_outbox_bound` (refused changes fill the outbox
with the queue empty, the next change is refused with words that say to dismiss, and two dismissals make room),
`a_whole_read_drops_records_and_a_removed_one_is_dropped` (and `records_of`),
`the_copy_the_specification_gives_after_each_read_is_the_copy_the_store_holds` (the specification's five read answers applied in
order to a store, flushed and read back: after each, the records, the names and the `since` equal the vector's copy; the store
holds no `present` list, which the vector's copy also has),
`a_change_the_server_refuses_as_a_whole_leaves_the_queue_and_shows_as_refused` (for each of the four codes; the entry and
the shortened queue survive a reopen; `refused` gives the entry until it is dismissed), `any_other_refusal_leaves_the_change_first_in_the_queue` (and an answer for a
change that is not the next is refused),
`a_change_judged_again_is_not_refused_twice_or_refused_after_it_was_applied` (the outbox put back with the change in the
queue, as a resend the server judges again meets it: the new refusal replaces the old entry, and an answer drops it),
`dismiss_removes_the_refused_entry_and_the_changes_conflicts_and_a_second_dismiss_is_fine`,
`a_failed_write_changes_nothing_a_page_sees` (Unix, an account that honors permissions: the folder made read-only,
`dismiss`, `answered`, `refuse` and `queue` fail, the view and the revision are as they were, and the retry holds one entry),
`a_read_replaces_a_record_and_merges_names_and_the_copy_reopens`, `a_read_not_flushed_is_lost_and_the_older_since_stands`,
`the_since_the_server_sent_is_kept_exactly_across_a_reopen`, `a_damaged_copy_is_set_aside_and_the_store_starts_empty` (a
second one is set aside beside the first; another version the same),
`a_damaged_copy_loses_nothing_of_the_persons_own_work` (the queue, a conflict and a refused change are held after the copy is
set aside), `a_damaged_queue_refuses_the_open_and_its_bytes_are_unchanged` (a truncated file, another version, bytes that
are not text), `an_outbox_one_byte_past_the_read_bound_is_damaged_and_one_at_it_is_read`,
`the_revision_moves_for_a_change_and_not_for_a_read_that_changed_nothing`, `the_revision_never_repeats_across_opens`,
`both_files_are_owner_only` (mode `0o600` on Unix), `a_set_with_an_unknown_kind_or_field_is_refused_before_it_is_queued` (a
field of a record set twice included), `goals_notes_and_a_tasks_new_fields_are_queued` and
`what_only_revision_8_knows_is_told_from_what_revision_7_knew`. Not tested: the Windows owner-only descriptor of the files, which is platform's
guarantee, and a crash inside `write_durable_private`, which is platform's.

`src/link_tests.rs`, each against fake servers of the test's own over loopback TLS (the certificates of `tests.rs`; a
fake hands the test each request with a way to answer it, and keeps the reads and the changes apart), under tokio's
paused clock. The clock moves only when a test advances it, and a test waits by yielding, never by parking the runtime:
tokio moves a paused clock to the next timer whenever the runtime parks, which fires the connection's own 3 s and 40 s
bounds at once while a socket is still settling. A test that drops a request without answering closes its connection,
which the link meets as a failure. `a_reads_records_reach_the_store_and_survive_a_reopen` (the first read's body, the
next read's `since`, and a reopened store holding the records and the `since`), `more_reads_again_at_once` (two `more`
answers and no wait between the reads), `the_copy_is_written_at_most_every_two_seconds` (the second answer is not on disk
until 2 s have passed, and the read does not wait for it),
`a_read_applied_while_a_page_holds_the_store_does_not_lock_it_for_good` (a change told to wait, a page holding the store
while a held read is answered and the copy falls due: after the page lets go the link reads again and the store is
free), `two_changes_go_out_in_order_the_second_after_the_first_is_answered_while_a_read_is_held` (the first goes out while
a read is held; nothing more in 10 s; the second after the answer),
`a_change_whose_caller_gave_up_during_its_write_is_still_sent` (the future of `Link::queue` polled once and dropped while the write runs; the change still reaches the server), `a_queued_change_answers_with_its_id_and_the_revision_it_made`,
`unavailable_is_retried_after_1_2_4_to_30_seconds_and_the_wait_resets_after_an_answer` (the waits 1, 2, 4, 8, 16, 30, 30
to the millisecond, then 1 s again after an answer),
`the_wait_is_counted_from_the_refusal_while_a_page_holds_the_store` (a page holds the store while a read is refused and
the clock passes 1 s less a millisecond; after the page lets go the next read comes at 1 s, not 1 s after the page let
go), `a_failed_round_says_why_and_moves_the_revision` (`Connecting`
with the server's words, and a higher revision), `a_read_answered_with_nothing_new_is_not_followed_at_once`,
`an_answer_without_since_is_waited_out_and_the_old_since_kept` (nothing applied, the next read carries the old `since`),
`an_answer_that_cannot_be_read_is_waited_out_and_does_not_stop_the_link`,
`clock_corrects_created_and_sends_once_more_and_never_moves_made_at` (the corrected `created` on a read and on a change,
a new nonce, `made_at` as given, and a second `clock` in the round waited out), `each_round_may_correct_the_clock_once`
(a second correction after the wait), `a_clock_refusal_without_the_time_is_waited_out`, `replay_is_signed_again_once` (a
new nonce at once, a second `replay` waited out), `revoked_stops_with_words_and_the_change_stays_queued` (a change queued
before the start stays queued and nothing is sent after the stop), `each_refusal_that_ends_the_link_says_why`
(`unknown_key`, `wrong_workspace`, `unsupported_version` with its versions), `a_read_refused_as_a_fault_of_the_client_stops_the_link`,
`a_change_refused_bad_code_stops_the_link_and_stays_queued`,
`an_answer_with_the_wrong_number_of_results_stops_the_link_and_stays_queued`,
`a_change_refused_not_allowed_is_kept_as_refused_and_the_next_is_sent` (the state is `Connected` at the next change),
`addresses_are_tried_in_order` (two working servers; the second sees nothing),
`each_request_starts_at_the_address_that_last_answered` (a silent first address costs the first read its 3 s and no
later request), `an_address_showing_another_certificate_is_passed_over` (the first address's server reads nothing),
`a_server_records_addresses_are_tried_before_the_invitations` (and `Link::addresses` gives the list before and after the record), `the_first_read_asks_for_an_answer_at_once_and_a_held_one_after` (`wait` 0, then 25), `the_stores_server_record_is_used_from_the_start`,
`the_list_is_the_records_usable_addresses_then_the_invitations_with_no_duplicates`,
`a_server_record_with_no_usable_address_leaves_the_list_as_it_was` (an address without its brackets, and an address that
is refused, and then a record of nothing usable: the invitation's address still answers),
`a_copy_that_cannot_be_written_leaves_the_link_running_and_says_so` (Unix, an account that honors permissions: the
folder read-only, `copy` holds the words and names the file, the link is still `Connected`, and after the folder is
writable the copy is written and `copy` clears), `a_connection_closed_mid_answer_is_retried` (after 1 s), and
`stopping_the_link_ends_both_connections_within_a_second` (a read and a change held, the link dropped, both connections
closed within 1 s of real time). The store's `a_server_record_gives_only_its_usable_addresses` (in `store_tests.rs`)
holds `Store::addresses` to the connection's own check (a port of 0 or 65536, a path, a user, an unbracketed IPv6
address and no port are refused; `an_address_is_a_host_and_a_port_and_nothing_else` in `tests.rs` holds the connection to
it, port 0 included). Each was seen red: those that run against the code before the
fix (the store locked by a page, the first address, the unusable record, the second correction, the answer without
`since`, the empty answer, the wait counted from the refusal) failed against it; the others by a mutant of the
finished code (the state change that does
not move the revision, a failed round that never sets `Connecting`, a failed round with no words, the addresses tried
last first, a `clock` with no `now` corrected, an answer with the wrong number of results recorded, a refusal that does
not drop ignored, an unreadable answer that stops the link, a handled refusal that leaves the state, a failed write
that stops the link or is not tried again, the last answering address not kept, the clock flag never reset, no pause
after an empty answer, an answer without `since` used, the invitation tried before the record or dropped, and the
unusable addresses kept). Not tested: that the store's work runs off the async loop; a store that cannot record an answer
while the link runs; the stop of a link whose copy loop cannot join its blocking task; a link against a real server, which
is the server repository's own test.
