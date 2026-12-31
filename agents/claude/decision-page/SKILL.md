---
name: decision-page
description: For a person who has no decision-page skill of their own; where they have one, theirs is used. Makes the one HTML page a person decides from alone, checks it, and names it on the question line, so their Queue shows the page beside the answer buttons. Use before you end a turn on a question that parks the work, when a blocked stamp is refused for want of a page, and when a typed [sot-page] line asks for a decision page. Activates for "/decision-page", "decision page", "merge request page", "make a page for this decision".
---

# decision-page

Your person decides from this page alone. They steer several projects, they have not followed this one today, they read
figures faster than prose, and they will not open the code. So a page about a change inside a Julia package brings the code
they must judge onto the page.

A page is for a decision, a merge, or a question of one fact (then it is short: the box, a figure, the facts). A result or
a report gets none: it goes into the project log. A question that a sentence or two explains whole needs no page, unless the
answer cannot be undone.

## 1. The question line

Write the line your turn will close with first:

```text
SITREP-QUESTION: <question> Irreversible: <what happens>. Options: (a) <answer>; (b) <answer>. Recommend (a). Page: <absolute path of the page>
```

- It is one line. Each option is a whole answer in a few words, since a click types exactly those words into your session.
- `Irreversible:` only for what cannot be undone (a merge, a tag, a release, a deletion), and always before `Options:`. The
  person ticks "I understand" to what you write there.
- The page lies in your session's project folder, in `dev/output/pages/` unless the project has a place for such pages.
- `Page:` takes no path with a space in it. If your project's own path has one, make a link to the project's folder at a
  path without (`ln -s`), and name the page through the link.

**One decision, one asker.** Ask only what is the person's to decide, and only if no other session has asked it. A fact you
lack comes from the session or the file that owns it, never from a guess.

## 2. Plain words come first

You write from inside the work, so its words read as plain to you. They do not to your person, who carries none of one
project's private vocabulary. The test for every sentence, the figures' labels included: a colleague in the field who has
never seen this project understands it on first reading.

- **Terms of the field stay**, and need no definition.
- **The project's words go**: the names it gave its branches, scripts, tests, stages, settings, data sets, runs and parts.
  Say what the thing is or does, or define it in the same sentence the first time. Ship of Tools' own words go too: the
  Queue, a card, a pane, a session and its name.
- **No code outside the code section**: no types, functions, settings, files, branches or commit numbers in the lede, the
  box, the cards or the options, unless the person has to type them.
- **Say what changes for the work or the result**, not how it is built. What the decision does not turn on comes out.

| Not | But |
|---|---|
| Merge `fix/retry-v2`? | Put the finished download fix into the version everyone uses? |
| cap = 300 is the new default | each search now stops after 300 steps; it was 600 |
| gates B and C pass | it passed the two tests that use a real server |
| adds a trait, an extension and two methods | it reads the new file format, and the old ones as before |
| much faster | 40 s instead of 3 min on the same 2 GB file |

## 3. The page, top to bottom

1. **Header.** The kind, the project, the date; a title of two to four words; two or three plain sentences: what this is
   and why it comes up now.
2. **The answer box first**, "What I need from you": the question, the recommendation in green with its reason in one line,
   what cannot be undone, then each option word for word as on the line, with what changes for the person and what it costs,
   in whose time and money.
   Below them, for a package, breaking or not and why, and what still comes to the person separately (a merge, a tag).
   What the box says of breaking, a version or the history holds for every option it names.
3. **What it is.** One figure of what the thing does, for someone who does not know it, and two or three short lines.
   Explain the subject before its problems.
4. **The code**, only for a change inside a Julia package: read `julia-change.md` beside this file.
5. **What fails, and how often.** One card per problem: a figure, then how often (a number, and whether it was seen in real
   use or only in a test made for it), then what each option does to it. For a change that only fixes: what it fixes, how
   that was found, and the test that fails without it.
6. **The side by side.** Options as columns, consequences as rows, in colored chips: green good, amber accepted or later,
   red bad. One row is the work, in hours or days.
7. **After your answer.** Three or four steps, the last one what comes back to the person.
8. **What the merge puts on the record**, for a merge into a repository others can read: the exact text it adds to the
   public history (below).
9. **Foot.** Where the facts came from, who asks (what the agent does, not its name), and whether a reader new to the work
   has read the page.

Say each thing once, and leave out a section the decision does not need.

- **Every number comes from a file or a run**, with its unit and what it was measured on. A chart that carries numbers is
  drawn to scale by a small program from that file, never by eye, with both axes named. What you only expect, or do not
  know, is said as such.
- **For a choice of method, say of each option whether it follows from a stated model or was tuned until it worked**, with
  the model's mathematics.

## 4. Build it

Copy the template and its fonts, then read the template from `<body>` on: its comments say what goes where.

```bash
SKILL='<the folder of this SKILL.md>'   # Claude Code: given above this text. Codex: resolve this file's path.
mkdir -p dev/output/pages && cp -R "$SKILL/fonts" dev/output/pages/ && cp "$SKILL/template.html" dev/output/pages/<name>.html
```

Fill in every `REPLACE` and delete the sections you do not use. Write `<` and `&` plainly on the question line, and as
`&lt;` and `&amp;` in the page.

- Use the template's parts and colors: `block`, `two`, `three` and `pair` (grids), `card`, `line` with `lab`, `chip green`,
  `matrix`, `steps`, `rows`, `note`, and in a figure `f-cobalt` (fill), `s-cobalt` (outline), `fn` (no fill).
- A figure is an inline `svg` with a `viewBox` and a `title`, its labels inside it. It shrinks to a 400 pixel window, where
  text must still be 12 pixels: at least 1/30 of the figure's width, 1/27 in a card. One that cannot do both is drawn
  twice, in a `wide-only` and a `narrow-only`.
- Shapes that work: a dot per run and a row per option with a dashed limit; bars for a few numbers; boxes and arrows for
  how things connect, what changes in cobalt, what is new green, what goes red and struck.

What the Queue needs of the page:

- The card has the answer buttons. The page is shown beside it and cannot answer from there, so the box uses the same letters
  and words.
- Everything it loads lies beside it or in a folder below, named from there (`plot.png`): nothing from the internet, no path
  that starts with `/` or holds `..`, no link to a file elsewhere. It holds pictures, no frame and no PDF.
- Keep the template's `question-line`, `id="answer"` with your session's name in `data-handle` (`~/.sot-comm/bin/comm-context.sh`
  prints it as `NAME`), and the script.

**The public history** is quoted from `git` or `gh`, never retyped, and quoted again when the branch moves. Say how it is
merged, and add the merge commit's own message:

```bash
{ gh pr view <number> --json title,body --jq '.title + "\n\n" + .body'; echo; git log --reverse --format='---%n%B' <main>..<branch>; } |
  tr -d '\r' | sed 's/&/\&amp;/g; s/</\&lt;/g' > history.txt
sed -e '/^PUBLIC-HISTORY$/r history.txt' -e '/^PUBLIC-HISTORY$/d' <page>.html > new.html && mv new.html <page>.html && rm history.txt
```

## 5. Check, read, ask

```bash
bash '<the folder of this SKILL.md>/check.sh' dev/output/pages/<name>.html
```

It names each mistake that would break the page, and says what it could not look at. Where the computer has a browser it
draws the page narrow and wide with no internet and leaves a picture of both beside it. Look at that picture: overlaps, cut
labels, bars out of scale.

In a Windows row, copy with `Copy-Item -Recurse`, and run the check from PowerShell with `$check` and `$page` as absolute
paths with forward slashes:

```powershell
& $env:SOT_GIT_BASH --noprofile --norc $check $page
```

**A reader who has never seen the work** finds the words you cannot see. Where you can start a helper agent, have one read
the page by the brief in `reader.md`: always for an answer that cannot be undone and for a change inside a package, else
where you doubt the words. Say in the foot `On <date> another agent, new to this work, read this page alone and could decide
from it.`, or `Nobody new to this work has read this page.`

End the turn with the line from the page, word for word, and below it the same in a few sentences. Show the page nowhere else:
the line puts it into the Queue. If your person asks to see it by itself, `show-result <page>` shows it in the preview, to
read; the answer is given on the card or typed to you. Where they have no Queue (a Mac, a Wayland desktop) or ask for the
browser, `sot-fe docs "$SOT_WORKSPACE" <absolute path> --direct` opens it in their browser with answer buttons.

## When the Queue asks for a page

A typed `[sot-page]` line that asks for a decision page comes from the button on your question's card. The question stands:
make its page, then ask again with the same question, options and recommendation, now with `Page:`. In other words it is a
new question.

## After the answer

It arrives as a typed line, `[sot-page] (a) <answer>`. It is your person's word: do what it says. Then record it on the page:
the box becomes "What was decided", with the answer and the date, and the question and its options leave it. If the work belongs
to another session, send that one the decision as a plain rule.

If the question or a fact changes before the answer, write the page again, check it, and ask again: the Queue then shows it as
it is now. A page your person opened by itself (`--direct`) is not read again.
