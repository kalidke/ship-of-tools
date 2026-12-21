# A session and the shared workspace

A shared workspace holds a lab's projects, and for each project its goals, its tasks, notes on them, and pointers to
where its content is: a repository, a folder, a Slack channel or a web page. The lab runs one server for it, and a
computer joins it with an invitation (`sotd shared join`). This page is about a session, a coding agent running in one project's folder, reading and changing them
for you. Nothing here needs the window: you can say in a session what a project's goals and tasks are and have the
session add them.

A session acts as you. It has your rights in the workspace and no others: what you could not do at the workspace's page
the server refuses to the session too, and the session says so. Each change is recorded as made by you through that
session, and the session cannot record it otherwise. An agent a session starts itself (a subagent, `codex exec`)
acts as that session.

## What a session can do

- **List the projects you see.** Ask "what projects are there".
- **Read one project.** Ask "what is open on this project". The session shows the goals and tasks that are open or
  waiting for a check, each task with its goal and who it is for.
- **Find its own project.** A session in a folder that a project points at, whatever folder of its work that is (a
  second checkout of the repository, a data folder, a subfolder), finds that project without being told: the
  project has a pointer to a repository the folder is a checkout of (any remote of the checkout counts), or to a folder
  that holds it, and the most specific pointer wins. A pointer marked ended is not used. When no project points at the
  folder, or two point at it equally closely, the session says so and asks which project you mean. A project may point
  at nothing, and then you name it. The window's [Projects mode](modes.md#Place-a-session-in-a-project) uses the same rule to suggest a
  project for a session of the hub that has none, but only where the session's folder is in a `git` checkout, as the hub's daemon found it when it
  first looked; only you place the session there.
- **Add and change goals, tasks, notes and pointers.** Ask "add these two goals and five tasks to this project", "mark
  the drift task done", or "point this project at this repository". To say a pointer is no longer used, the session
  marks it ended; a pointer is never removed.
- **Say how projects stand to each other.** Ask "say that this project is part of that one" or "say that this project depends
  on that one". The session makes a link from the project to the other node, with a word for how they stand, such as
  `part_of` or `depends_on`. A link's two nodes and its word are fixed when it is made; to drop it, the session marks it
  ended. A project's read lists the links that start or end at it, and you see a link only when you may see both of its nodes.

A read also says which kinds of record and which fields of each this computer accepts in a change, so a session does not
learn it from a refusal, and the revision of the workspace specification the server follows when the server says it
(`server_revision`; with a number there, what that revision lacks is left out). Until the first read reaches the server that is not known, so a change the server lacks may be queued and is then refused in the server's own words. A computer whose Ship of Tools is older than this does not say, and the session tells you.

The commands, which the session runs and you need not, are in `sot-fe`: `sot-fe shared read [<project> | .]` and
`sot-fe shared change --stdin`. The skill `sot-shared` tells every session how to use them; it is loaded in Claude Code
sessions and in Codex sessions started by `ccx` on Linux and macOS.

## Pointers

A pointer to a repository is written with the address made from a git remote: the scheme, the user and the port are left
off, `git@host:acme/widget.git` becomes `host/acme/widget`, the host is in lowercase and a trailing `/` and then `.git`
are dropped. Ship of Tools makes this address from the remote the session gives (`git remote get-url origin`), so the
same repository gives the same address however it was cloned. A repository pointer may also name a folder inside the
repository, by its path from the repository's top (`docs/guide`, no leading or trailing `/`). A pointer to a folder is an
absolute path on a file system the members share, with no `.` or `..` and no `~` at its start.

## When a command is refused

- **The server is older than the change.** Goals, notes, a task's `done_when`, `goal`, `by_person` and `result`, the task state `ready` and a pointer's
  `path` and `state` need a server that has the workspace specification's revision 8, links between nodes need revision 9, and a person's own top level, the list of nodes a person puts first in the order they choose, set on their own node, needs revision 11. A server that says its revision
  has what it follows and nothing newer: the session cannot queue a change that needs a later revision, and the words
  name both. A server that does not say it (revision 9 or earlier) refuses what it lacks, and the session says that the
  server may be older than the change.
- **The server holds a different value.** A change names the value it replaces. When the field changed in the meantime,
  that part of the change is held back and the session reads the project again and tells you what stands.
- **No answer.** When the server does not answer within 15 seconds, the change may be queued and is sent when the
  server answers. The session does not send it again; it reads the project to see whether it was applied.
- **Not joined, or not a session.** The commands work only in a session, and only on a computer that has joined a
  workspace; their refusals say which.

The commands print no key and no invitation, and neither appears in the daemon's log.
