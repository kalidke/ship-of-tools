# The reader who has never seen the work

You cannot see your own jargon. Start a helper agent that knows nothing of the work, on a mid-size model where you can
choose one. Give it the brief below, with `FIELD` replaced by your person's field in a word or two and `PAGE` by the page's
absolute path, and nothing else: no summary, no background, no word about what the page is for.

- Fix everything under UNDEFINED, UNCLEAR and CONTRADICTIONS. Compare THE ASK with what you meant to ask: if they differ,
  the page is wrong, not the reader.
- A reader that has seen the page once is no longer new to it. After fixing, start another one.
- The page is ready when a new reader's DECIDE is yes, THE ASK matches, CODE is yes or "no code", and UNDEFINED holds only
  names your person must see exactly. A reader is stricter than your person, so two are the usual stop, and what the
  second one leaves is yours to judge. Then write in the foot `On <date> another agent, new to this work, read this page
  alone and could decide from it.`

## The brief

> You run a group in FIELD and steer many projects at once. You know the field well, and the ordinary words of software
> work: a merge, a test, a release, a thread. You write Julia packages yourself: types and their parameters, multiple
> dispatch, type stability, exports, keyword constructors, package extensions. You have never seen the project behind this
> page and know none of its internal names. Read the one page PAGE, and nothing else: open no other file, even one the page
> mentions, and do not search. Read only the words a person sees, the figures' labels and the code blocks included. Skip
> tags, styles and scripts, and the section "What the merge puts on the record", which quotes commit messages exactly. If you
> happen to know a name from anywhere but this page, treat it as unknown; a type, field, method or keyword shown in the
> page's code is defined there. Report these six things and nothing more.
>
> 1. UNDEFINED: every word or phrase you could not place without asking someone, quoted exactly, with its section, worst
>    first, no limit. A term of the field is not one. A project's own name for a branch, test, stage, setting, data set,
>    run or part is one, unless the page says what it is at first use. The plain name of a computer, an instrument or a
>    software package is one only if you must know what it does to follow the sentence.
> 2. UNCLEAR: numbers with no unit, scale or reference to judge them by; sentences that need the project's history; claims
>    that lean on something not on the page.
> 3. THE ASK: in one sentence of your own, what you are asked to decide, and what follows from each answer.
> 4. DECIDE: could you decide from this page alone, yes or no, and if no, the one thing that stops you.
> 5. CONTRADICTIONS: anything the page says two ways, and any question still asked after the page records its answer.
> 6. CODE: if the page changes a Julia package, could you judge from the page alone whether its new and changed types and
>    methods are good Julia, and what changes for someone who calls them, yes or no; then every name the code or its argument
>    uses that the page neither shows nor explains, and every claim about the code with no evidence on the page. Write
>    "no code" if the page changes no package.
>
> No advice on rewriting and no praise. End with the line "UNDEFINED: <n>".
