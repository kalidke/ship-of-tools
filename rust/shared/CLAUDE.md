# rust/shared: shared (contract)

The client of the workspace protocol: the people of a lab share a workspace (nodes, tasks, rights) through a protocol of
its own, with its own server in a separate repository, and Ship of Tools is its first client. A person's daemon (their
hub) joins a workspace with an invitation, signs each request with its own Ed25519 key and talks to the server over
HTTPS, trusting exactly the server certificate the invitation names. The crate (`sot-shared`) depends on `sot-platform`
of ours, and on `ring`, `rustls`, `reqwest`, `sha2`, `subtle`, `base64`, `serde` and `serde_json`; no daemon or window
code uses it yet. It holds three parts so far: the key, the pinned connection, and the protocol's text forms and the
signature on a request, which follow the specification (version 1, in its own repository; `src/fixtures/vectors.json`
is its worked examples, copied unchanged from its commit 9af46d0). The messages and the invitation are not here yet.

It owns one file on disk and no run-time state: `<folder>/key`, in the folder its caller names (the daemon will pass
`<state root>/shared/<workspace id>/`). The copy of the workspace and the queue of changes made offline will live in
that state folder too and are unbuilt.

## Guarantees
1. **A key is made once, kept owner-only, and never replaced.** `Key::load_or_make(folder)` reads `<folder>/key` through
   platform's `open_regular` (a FIFO or device is no key), and when the file is missing makes the folder
   (`ensure_private_dir`), an Ed25519 key from `ring` (`generate_pkcs8`) and writes its PKCS#8 bytes with platform's
   `write_durable_private`, owner-only from the temporary file's creation. A later load returns the same key. A file
   that exists and does not parse as an Ed25519 PKCS#8 key (or is over 4 KiB) is `KeyError::Damaged`, whose words name
   the file and say a new key would end this computer's membership; the file is left exactly as it is, because a new key
   would silently end the person's membership. Any other failure to read or write is `KeyError::Io` with the file named.
   `Key` gives the 32-byte public key, its id (the SHA-256 of the public key, 32 bytes) and a signature of a byte
   string; its `Debug` prints a fixed mask and no byte of the private key. Limits: two callers racing the first use can
   each make a key and the later write wins, so the daemon is the one caller; a key file is as private as its folder's
   parent (`ensure_private_dir` trusts a parent no hostile account can write into, as the state folder is); a key's
   bytes live in `ring`'s key pair in memory and are not zeroed by this crate; the text forms are guarantee 4's.
2. **The connection trusts exactly the pinned certificate and nothing else.** A `Pin` is the SHA-256 of the server's
   whole certificate, its DER bytes. `Client::new(pin)` is a `reqwest` client over a rustls configuration of the ring
   provider with its own server-certificate check: TLS 1.3 only; the end-entity certificate's SHA-256 equals the pin,
   compared in constant time (`subtle`); the handshake's signature verified by rustls's `verify_tls13_signature` with the
   provider's algorithms, so a server that shows the pinned certificate without holding its key is refused; no name,
   date or chain check, since the pin replaces them (the certificate is self-signed and long-lived by the protocol). A
   server showing any other certificate, or speaking less than TLS 1.3, is `Error::Tls`, during the handshake and before
   a byte of the request is sent. The client is built as chat's is: HTTPS only, HTTP/1 only, no redirects, no retries, no
   proxy, no idle connection kept, so one call is one request. Limits: the pin is only as good as the invitation that
   carried it; its text form is guarantee 4's; nothing here rotates a certificate (a server that changes its
   certificate is refused until the person joins again with a new invitation).
3. **Every call is bounded, and its failure is a fixed code.** `Client::post(addr, path, headers, body)` returns the
   answer's status, headers and body. The connection is made within `CONNECT_WITHIN` (3 s); the whole call, connect to the
   last body byte, within `REQUEST_WITHIN` (40 s), of which the server may hold a read up to 25 s; an answer's body is at
   most `MAX_ANSWER` (1 MiB), counted as it streams whatever its `Content-Length` claims, and one byte over is
   `Error::TooLarge` with the bytes read so far dropped. `addr` is a host and port, and the server name sent in the
   handshake is the host as given. `Error` is a code (`tls`, `connect`, `timeout`, `too_large`, `protocol`, `invalid`)
   with a fixed explanation; the library's text, which can hold the address, is dropped. Limits: the crate logs nothing;
   a name lookup that outlives the bound keeps its blocking thread until the resolver returns.

4. **Every text form of the protocol is made in one place** (`text.rs`, `key.rs`). A key's public key is 64 lowercase hex
   digits and its id (`keyid`) the 64 digits of the SHA-256 of the 32 public-key bytes (`Key::public_key_hex`,
   `Key::id_hex`); a certificate hash, the `Pin`, is 64 digits (`Pin::to_hex`, `Pin::from_hex`, which refuses any other
   form, uppercase included); an id is 32 lowercase hex digits (`is_id`); a right's id is the first 32 digits of the
   SHA-256 of `<node id>:<member id>` (`right_id`); an invitation code is 32 hex digits from 16 bytes of `ring`'s system
   random (`new_code`, `Err(Words)` when the system gives none) and its hash the SHA-256 of its 32 characters
   (`code_hash`). `Words` is the one error of the protocol's own checks: a sentence for a person. Limit: the functions
   that take ids (`right_id`, `code_hash`) do not check them; the messages' callers hold the ids.
5. **A request is signed exactly as the specification's section 3 says, and a refused one is never signed.**
   `Key::sign_request(&request, created)` writes the request's JSON, refuses a body past 64 KiB (65,536 bytes) or past a
   bound its `Request::check` holds, and returns `Signed`: the path, the body's bytes and the four headers
   (`Content-Type`, `Content-Digest`, `Signature-Input`, `Signature`, in that order), the signature made over the
   signature base of the specification, with `alg="ed25519"`, the three components and four parameters in its order and
   spacing. The nonce is the base64url form, without padding, of 16 bytes from `ring`'s system random: 22 characters,
   new for every call, so a resend is signed again. `created` is an argument: the hub's clock plus the correction the
   caller holds from a `clock` refusal, which this crate does not hold. Limits: the crate sends nothing; the caller
   passes `Signed`'s headers to `Client::post`; a nonce is not checked for uniqueness beyond its randomness.

## Tests
`src/tests.rs`. The key: `a_key_is_made_once_owner_only_and_signs` (the second load returns the same public key, the id is
the SHA-256 of it, a signature verifies with `ring`'s verifier, the file is mode `0o600` on Unix),
`a_damaged_key_file_is_refused_with_words_and_left_as_it_is`, `debug_prints_no_private_byte`. The connection runs
against a loopback TLS server the tests write over `tokio-rustls`, with two self-signed test certificates and keys in
`src/fixtures/` (made once with OpenSSL; the two `.key` files are test keys with no other use, and `.gitleaks.toml` allows
exactly them): `the_pinned_certificates_server_answers_a_post`,
`another_certificate_is_refused_before_a_byte_of_the_request` (the server reads none),
`the_pinned_certificate_with_another_key_is_refused`, `a_tls_12_only_server_is_refused`,
`an_answer_past_the_bound_is_refused_and_one_at_it_is_not`, `a_server_that_never_answers_is_cut_at_the_bound` (through
`Client::bounded`, which shortens the 40 s). Not tested: the 3 s connect bound, which needs an address that never
completes a connection, and the Windows owner-only descriptor of the key file, which is platform's guarantee.

`src/protocol_tests.rs` runs on `src/fixtures/vectors.json`, the specification's worked examples, copied once and unchanged
from the specification's commit 9af46d0; its two private keys are for tests only (`Key::from_seed`, which exists only in
tests, builds a key from a vector's seed); the secret scan flags nothing in the file, so `.gitleaks.toml` has no entry for it.
`the_specifications_requests_sign_byte_for_byte` (for each of the four requests the digest, the signature base, the
`Signature-Input` and the `Signature`, which Ed25519 makes deterministic, from the vector's seed, body, time and nonce),
`the_specifications_hashes_and_ids_match` (the right's id, the code hash, the certificate hash),
`every_signature_of_one_request_has_a_new_nonce`, `a_body_past_64_kib_is_refused_before_it_is_signed`. The
specification's `refused_requests` are the server's to check and are not tested here.
