# A change inside a Julia package

For any decision or merge whose change adds, removes or alters a type, a field, a method, a signature, a keyword, a default
or an export inside a Julia package, registered or not. A page only about results, a schedule or a release date has no code
section. When in doubt, include it.

The page then shows the new and changed types and methods, argues that they are good Julia, and gives enough around them
that your person understands the change without opening the package.

## The code section

It is the template's `id="code"`, after "What it does", in this order:

1. **Where it sits.** One figure: the types around the change (the abstract type, its concrete subtypes, the fields that
   hold other types), and the way from the call a user writes down to the changed methods, with the package that defines
   each box and the packages that call it. Changed boxes in cobalt, new ones green, removed ones red and struck. The reader
   should not need to remember the package's layout.
2. **The types.** Every new or changed type in full: `struct` or `abstract type`, its supertype, its type parameters and
   their bounds, every field with its type and a short comment (what it holds, in what unit), and its constructors with their
   defaults. A changed type is a diff. A type the change leans on but does not alter is shown once, short: name, supertype,
   fields. A type with many fields shows the ones the change touches and says what the others hold.
3. **The methods.** Every new or changed method: the function it belongs to and whose that is (the package's own, `Base`,
   another package's), the full signature with argument types and keywords, what it returns, whether it is exported, public
   or internal, and the first line of its docstring. Show the body when the decision turns on it (a numerical rule, the core
   of an algorithm, an error path), as a diff for a change, cut to the lines that matter.
4. **In use.** What a user writes, before and after, in a few runnable lines, each with what it now returns or throws. If
   nothing a user writes changes, say so in one line.
5. **Why this is good Julia.** One row per point: the claim, and its evidence, which is code shown above or a test named by
   what it checks. Cover each that applies:
   - field types concrete or parameters, not `Any` or abstract, and the methods type-stable (`@inferred` or JET in the
     tests);
   - behavior chosen by dispatch on types, not by `isa` chains or symbol flags, and a new behavior added as a method of an
     existing function, not as a new name for the same verb;
   - no type piracy: a method on another package's function only for this package's own types;
   - errors that say what is wrong (`ArgumentError`, `DimensionMismatch`), not `@assert`, which Julia may compile out;
   - the public interface: what is exported or public, keyword constructors, names in Julia's style and like the package's
     others;
   - immutable types, unless a field must change in place;
   - allocations and speed on a hot path, measured where speed is a claim;
   - optional dependencies as package extensions;
   - breaking or not, read off the diff, for each option the page offers: every argument type the change narrows, every
     return value and field that changes, the callers you know of and how you looked for them.
6. **The design not taken.** The alternative in two or three lines of Julia, and why this one is better.

A point with no evidence is a claim: test it or leave it out.

## How to show code

- Code is text inside `<pre class="jl">`, with `<` written `&lt;` and no markup: the page's script colors it. A change goes
  in `<pre class="jl diff">`, where each line starts with `+ `, `- ` or two spaces. Before and after stand side by side in a
  `pair`. A name in the section's prose goes in `<code>`.
- Show every changed line, and of the unchanged ones only those that decide what a changed line does: the guard before it,
  the value it returns into. The rest of a body is one comment line that says what it does, such as
  `# … (left out: reads the header and skips empty lines)`. Never leave out a line the decision turns on.
- Code is shown as it stands at the commit being decided. Copy it from there; do not type it again.
- Every type, field, function and keyword on the page is shown in this section or said in plain words where it first
  appears. A name from another package gets one line that says what it is.
- Say each thing once: a point made here is not made again on the cards. The rest of the page keeps plain words.

## Evidence

A test in the package is the best evidence. A run made for the page counts when its short output is on the page, in a
block of its own, with the Julia version and the computer it ran on. A claim about what a caller sees is run as the caller
runs it: a deprecation warning, for one, is silent unless Julia is started with `--depwarn=yes`. A claim that no test of
the package guards is named as a gap in its row, and the missing test goes to the package. A caller that gets the change
only through another package's next version is shown in "Where it sits" with that version, and the page says when the
change reaches it.

## A change that only fixes

A page about a change with no options to compare has "What it fixes" in place of "What fails, and how often": one card per
fix, with what went wrong, how it was found, the test that fails without it, and what it changes for a real use of the
package or for the packages that call it. It has no side by side.
