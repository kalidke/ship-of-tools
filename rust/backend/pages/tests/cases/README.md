# How a worked case is written

`node ../run.mjs` runs every case in this folder under node, with no browser, hub or server. Each file but `world.json`
is one rule with its cases:

```json
{ "rule": "the rule, in words", "cases": [ { "name": "...", "as": "biologist", "ask": { "project": "drift-study" }, "expect": { ... } } ] }
```

## The records

`world.json` holds made-up records: a workspace named Bench lab, three people (Analyst manages drift-study, Biologist
may change it, Curator may only see it), their private lists, a map of three entries (a list of folders and repositories a page may have of its own; the page that
ships has none), and the time the cases are asked at. A
case asks as one person (`as`, Analyst when left out) and gets the answer a server gives that person: the records of
every node they hold a right on. A case may change the world for itself:

| key | what it does |
|---|---|
| `add` | records added |
| `set` | `{ "kind:id": { field: value } }`, fields changed; `null` removes a field |
| `drop` | ids of records left out |
| `settable` | the hub's `settable` for this case; `null` for a hub that sends none |
| `waiting`, `conflicts`, `refused` | what the person's Ship of Tools holds, as in the answer to `shared.read` |
| `answer` | other members of the answer (`connected: false`, for one) |
| `shown` | `false` for a page with no shared records |
| `page` | the page's memory: `local`, `lost`, `dismissed`, `notTaken` |
| `link` | the connection: `state`, `gone`, `slow`, `away`, `readAt` |
| `map`, `entries` | the map's word, person, people; map entries added or put in place of others |
| `time` | another time, zone or locale |

## The question

`ask` is one of: `{ "project": at }`, `{ "list": { at, here, mine } }`, `{ "private": { mine } }`,
`{ "change": action, "entered": {...}, "ids": [...] }` (the action as a view names it, or `{ name, item, under }`),
`{ "said": action, "entered": {...}, "outcome": {...} }`, `{ "learned": true }`, and the address questions
`address`, `mapPlaces`, `placeHolds`, `tooLong`.

## What is expected

| key | passes when |
|---|---|
| `at` | `{ path: value }`: each value found at its path and equal to it |
| `like` | `{ path: value }`: each found and holding at least what is given |
| `keys` | `{ path: [names] }`: the object at the path holds those names, in that order |
| `actions` | `{ item: [names] }`: the names of every action on that item anywhere in the answer, exactly; `"*"` for all of them |
| `words`, `not words` | some string of the answer holds the text, or none does |
| `value` | the whole answer equals it |

A path is dotted, with `[key=value]` to find an element of a list: `goals[id=g-precision].actions`.

## The hub link's cases

`link.json` runs `../../projects/link.js` against a scripted hub. A case is `steps`, each one call of the link: `read`,
`send` (the changes to send), `dismiss` (a change's id), or `reads at once` (that many reads together). A step gives
the hub's answers to the posts it makes, in order (`hub`: `{ status, answer }`, or `{ throws: "TypeError" }` or
`"AbortError"` for a fetch that fails), and the time it runs at (`at`, in ms; no other time passes). `expect` holds
`result` (what the call returned), `posts` (what it posted) and `page` (`{ path: value }` in what the page then
remembers: `local`, `lost`, `dismissed`, `away`, and `raw`, the hub's last answer), each passing when it holds at least
what is given. A scripted answer the link did not ask for fails the step.

Every answer of the view is also checked to be plain data: it survives `JSON.parse(JSON.stringify(...))` unchanged.
