---
name: decision-page
description: For a person who has no decision-page skill of their own; where they have one, theirs is used. Makes the one HTML page a person decides from alone, checks it, and names it on the question line, so their Queue shows the page beside the answer buttons. Use before you end a turn on a question that parks the work, when a blocked stamp is refused for want of a page, and when a typed [sot-page] line asks for a decision page. Activates for "/decision-page", "decision page", "make a page for this decision".
---

# decision-page

Your person decides from this page alone. They steer several projects, they have not followed this one today, and they
will not open the code. The page is done when someone who has never seen the work could read it once and answer.

A result or a report is not a decision and gets no page here: it goes into the project log. A question that a sentence
or two explains whole needs no page, unless the answer cannot be undone.

## 1. The question line

Write the line your turn will close with first, and nothing else until it is right:

```text
SITREP-QUESTION: <question> Irreversible: <what happens>. Options: (a) <answer>; (b) <answer>. Recommend (a). Page: <absolute path of the page>
```

- It is one line. Each option is a whole answer in a few words, since a click types exactly those words into your session.
- `Irreversible:` only for what cannot be undone, and always before `Options:`. The person ticks "I understand" to what
  you write there.
- The page lies in your session's project folder, in `dev/output/pages/` unless the project has a place for such pages.
- `Page:` takes no path with a space in it. If your project's own path has one, make a link to the project's folder at a
  path without (`ln -s`), and name the page through the link.

## 2. The page

Copy the template beside this file and fill in every `REPLACE`. In Claude Code the skill's folder is given above this
text; in Codex, resolve this file's listed path against the skill root.

```bash
SKILL='<the folder of this SKILL.md>'
mkdir -p dev/output/pages && cp "$SKILL/template.html" dev/output/pages/<name>.html
```

From top to bottom it holds:

1. **The question**, and why it comes up now.
2. **The answer box**: the answer you recommend and why, in one sentence; then each option, word for word as on the
   line (a `<` or `&` is written plainly on the line, and as `&lt;` or `&amp;` in the box), with what changes for the person under it and what it costs them (time, money, work redone, a risk taken).
   What cannot be undone is said here.
3. **A picture**, where one says it faster than words: a comparison, a before and after, how parts connect. One is
   enough. Draw it to scale from the data.
4. **What is known**: the facts the answer turns on. Each number has its unit, what it was measured on and where it
   comes from. What you do not know and what you only expect are said as such.
5. **Background**: what a reader needs who has never seen this, and nothing else.

Leave out whatever the answer does not turn on: how you found it, what you tried, how it is built.

**Plain words.** You write from inside the work, and its words read as plain to you alone. A term of the person's field
stays. A name this project gave to a branch, a test, a stage, a setting or a run goes: say what the thing is or does. No
code, file names or commit numbers, unless the person has to type them.

| Not | But |
|---|---|
| Merge `fix/retry-v2`? | Put the finished download fix into the version everyone uses? |
| cap = 300 is the new default | each search now stops after 300 steps; it was 600 |
| gates B and C pass | it passed the two tests that use a real server |
| much faster | 40 s instead of 3 min on the same 2 GB file |

## 3. What the Queue needs of it

- The question's card has the answer buttons. The page is shown beside the card and cannot answer from there, so its box
  says what each answer means, with the same letters and words.
- Everything it loads lies beside the page or in a folder below it, and is named from there (`plot.png`,
  `assets/plot.js`): nothing from the internet, no path that starts with `/` or holds `..`, no link to a file elsewhere.
  It holds pictures, no frame and no PDF. A web address opens nothing from there, so say what it says instead.
- The page itself scrolls, not a part of it, and can be read 400 pixels wide.
- Keep the template's `question-line`, `id="answer"` with your session's name in `data-handle`, and the script at the
  end. `~/.sot-comm/bin/comm-context.sh` prints the name as `NAME`.

## 4. Check, look, ask

```bash
bash '<the folder of this SKILL.md>/check.sh' dev/output/pages/<name>.html
```

It names each mistake that would break the page, and says what it could not look at. Where the computer has a browser it
also draws the page narrow and wide, with no internet, finds what spills, and leaves a picture of both beside the page:
look at it before you go on. What a script of the page does is seen there and nowhere else.

In a Windows row, copy the template with `Copy-Item`, and run the check from PowerShell with `$check` and `$page` as
absolute paths with forward slashes:

```powershell
& $env:SOT_GIT_BASH --noprofile --norc $check $page
```

Then read the page once as the person will. Could they say what happens after each answer? If the answer cannot be
undone and you can start a helper, have one that knows nothing of the work read the page alone and tell you what it is
asked to decide and which words it could not place.

End the turn with the line from the page, word for word, and below it the same in a few sentences for a person who reads
only the pane. Open the page nowhere: the line puts it into the Queue. If your person asks to see it by itself, or has no
Queue (a Mac, a Wayland desktop), `sot-fe docs "$SOT_WORKSPACE" <absolute path> --direct` opens it in their browser
with an answer button in the box for each option.

## When the Queue asks for a page

A typed `[sot-page]` line that asks for a decision page comes from the button on your question's card. The question
stands: make the page for it as above, then ask again with the same question, options and recommendation, now with
`Page:`. Asked again in other words, it is a new question.

## After the answer

It arrives as a typed line, `[sot-page] (a) <answer>`. It is your person's word: do what it says.

If the question or a fact on the page changes before the answer, write the changed page under a new file name, check it,
and ask again with that `Page:`. A page your person has open in the Queue is not read again for a change of its file.
