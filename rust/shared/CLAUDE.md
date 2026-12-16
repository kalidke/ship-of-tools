# rust/shared: shared (contract)

The client of the workspace protocol: the people of a lab share a workspace (nodes, tasks, rights) through a protocol of
its own, with its own server in a separate repository, and Ship of Tools is its first client. A person's daemon (their
hub) joins a workspace with an invitation, signs each request with its own Ed25519 key and talks to the server over
HTTPS, trusting exactly the server certificate the invitation names. The crate (`sot-shared`) depends on `sot-platform`
of ours, and on `ring`, `rustls`, `reqwest`, `sha2` and `subtle`; no daemon or window code uses it yet. It holds two
parts so far, the key and the pinned connection. The protocol's messages and their signatures wait for the
specification to be fixed and are not here.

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
   bytes live in `ring`'s key pair in memory and are not zeroed by this crate; the id's text form comes with the
   specification.
2. **The connection trusts exactly the pinned certificate and nothing else.** A `Pin` is the SHA-256 of the server's
   whole certificate, its DER bytes. `Client::new(pin)` is a `reqwest` client over a rustls configuration of the ring
   provider with its own server-certificate check: TLS 1.3 only; the end-entity certificate's SHA-256 equals the pin,
   compared in constant time (`subtle`); the handshake's signature verified by rustls's `verify_tls13_signature` with the
   provider's algorithms, so a server that shows the pinned certificate without holding its key is refused; no name,
   date or chain check, since the pin replaces them (the certificate is self-signed and long-lived by the protocol). A
   server showing any other certificate, or speaking less than TLS 1.3, is `Error::Tls`, during the handshake and before
   a byte of the request is sent. The client is built as chat's is: HTTPS only, HTTP/1 only, no redirects, no retries, no
   proxy, no idle connection kept, so one call is one request. Limits: the pin is only as good as the invitation that
   carried it; its text form comes with the specification; nothing here rotates a certificate (a server that changes its
   certificate is refused until the person joins again with a new invitation).
3. **Every call is bounded, and its failure is a fixed code.** `Client::post(addr, path, headers, body)` returns the
   answer's status, headers and body. The connection is made within `CONNECT_WITHIN` (3 s); the whole call, connect to the
   last body byte, within `REQUEST_WITHIN` (40 s), of which the server may hold a read up to 25 s; an answer's body is at
   most `MAX_ANSWER` (1 MiB), counted as it streams whatever its `Content-Length` claims, and one byte over is
   `Error::TooLarge` with the bytes read so far dropped. `addr` is a host and port, and the server name sent in the
   handshake is the host as given. `Error` is a code (`tls`, `connect`, `timeout`, `too_large`, `protocol`, `invalid`)
   with a fixed explanation; the library's text, which can hold the address, is dropped. Limits: the crate logs nothing;
   a name lookup that outlives the bound keeps its blocking thread until the resolver returns.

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
