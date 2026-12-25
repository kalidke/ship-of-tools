# Setting up Slack for Ship of Tools

**What it is for.** Each project can have a Slack channel of its own, shown beside the project's session in the
window's Chat panel. You read and post in the channel from the window, the project's agent can post its results there,
and everyone in the channel can follow the work in Slack. New posts in the channel can also reach the project's
session as mail, which starts the session when it is idle; that is off until you turn it on in the chat's settings
file ([the configuration reference](../ref/config.md#chat.toml-and-chat-secrets.toml)).

**How it works.** Ship of Tools' service on the hub (below) talks to Slack itself, through a Slack app you make in your
workspace; no server of Ship of Tools sits in between. The app's three Slack codes are kept on the hub, readable only by
your login there. What you write goes out under your own Slack account; what an agent posts goes out through your app,
labeled with the session's name.

**Why you set it up yourself.** Slack lets a program read and post in a workspace only through a Slack app installed
there, and Ship of Tools has no app of its own to install. So each person makes their own, once in each workspace: the
Chat panel opens Slack's page with the app already described and takes you through the rest. Make your own even when a
colleague already has one in the same workspace: Slack hands each new message to only one of an app's connections, so
two people sharing one app each miss messages.

**For now, only sessions on the hub.** The chat runs on one computer, the hub: with one computer, that one; with
several, the one your `hosts.toml` names on its `hub =` line. A project whose session runs on any other computer has no
chat yet, and its panel says `the chat does not run on <computer>`. To use a project's channel, run its session on the
hub.

This page takes you through the setup once, with the window open beside it: connect a Slack workspace, pick a project's channel, connect a
second workspace, and get a private channel into the list. The panel does all of it and writes the settings files for
you; [Setting it up by hand](#Setting-it-up-by-hand), at the end, writes the same files yourself instead. How to use the
panel afterward is in [The project chat](chat.md).

Keys are written as on Linux and Windows. On a Mac, press Cmd where this page says Ctrl (`Ctrl+Shift+k` is
Cmd+Shift+k); the window's own key lists show the Mac's symbols, such as `⇧⌘k` (⇧ is Shift, ⌘ is Cmd), and the setup
screens write `Cmd`. A letter in a key is always lowercase: `Ctrl+k` is Ctrl and k, and `Ctrl+Shift+k` adds Shift.

## Before you start

- **Sessions.** A session is one coding agent, such as Claude Code or Codex, running in one project's folder. The
  navigation tree, the window's left column, has modes: press `s` there for Sessions mode, which lists your sessions,
  and `f` for Files mode, which lists the project's files. Select the project's session in Sessions mode, or move
  between sessions with `Shift+ArrowLeft` and `Shift+ArrowRight`.
- **The Chat panel.** The bottom of the window's left side, under the navigation tree and the preview, shows one thing
  at a time: the Julia REPL, a terminal, the monitor, Help or the Chat panel. `Ctrl+k` shows the Chat panel there and
  gives it the keys, so what you type goes to it; `Ctrl+k` again makes it full height, and a third `Ctrl+k` hides it.
  What a key did is said on the status line, the line starting `status:` at the top of the navigation tree. A panel
  at full height covers the tree, and the status line then shows at the right of the panel's top line; its
  `connected` is the window's link to the computer that runs the session, not Slack.
- **The panel's top line.** The panel's top line names the panel and says what it shows: the step of the setup, a
  channel's name, or what the panel is waiting for. While the panel has the keys, as it does all through the setup, the line
  reads `Chat ·`, that title and then keys that work there (`Ctrl+?` opens Help). A window too narrow for all of it leaves the keys out first, then cuts the status line's idle words, and only then cuts the
  title with `…`; the panel's name stays. At full height those idle words (`connected`, the window's link to the computer that
  runs the session) sit at the right of the same line, and a message answering a key you pressed shows before the title for
  its ten seconds. This page also names each screen by the words it begins with.
- **The computer that runs your sessions.** The panel's messages and the rest of this page call the hub that. On each
  of your computers, Ship of Tools' service (`sotd`, a background program apart from the window) runs the sessions
  there, and the hub's also runs the chat. `hosts.toml`, the file that lists your computers, is in `~/.config/sot` on
  Linux and macOS and `%LOCALAPPDATA%\sot\config` on Windows. The panel's messages name a computer by its name,
  `this computer` for the one the window runs on, or `the computer that runs your sessions`.
- **Slack.** You need Slack's website open and signed in, in your web browser (the Slack desktop app is not enough),
  and permission to add apps to your workspace, or an administrator who approves them.
- **Your Slack app.** It reads the project's channel and posts your agents' messages. In Slack the app is a member of
  its own, named like the app, which a channel invites as it would a person.
- **Slack codes.** Three Slack codes (Slack calls them tokens) let Ship of Tools use your Slack app and your account:
  the **User OAuth Token**, which starts with `xoxp-` and posts your messages as you; the **Bot User OAuth Token**,
  which starts with `xoxb-` and lets your Slack app read and post; and the **App-Level Token**, which starts with
  `xapp-` and lets your Slack app receive new messages as they arrive. A Slack code is like a password: paste it only
  in the panel.

## Connect your first Slack workspace

Select a project's session and press `Ctrl+k`, then `Ctrl+k` again to make the panel full height, as it is in the
pictures below. While no Slack workspace is connected, the panel shows the first screen,
then step 1, step 2 and step 3, which you follow on Slack's website, then the connected screen. Two other screens come
only when something needs fixing, each in its own section below: the first screen as it shows after Slack refused the
saved codes ([When Slack stops accepting the codes](#When-Slack-stops-accepting-the-codes)), and the post-as-you screen,
which asks for new codes after a post of yours was refused ([The post-as-you screen](#The-post-as-you-screen)). Each
screen lists its keys at its foot, and [The keys on each screen](#The-keys-on-each-screen) has them all in one table:
Left and Right move between the steps. A screen taller than the panel says `PageDown for more`; PageUp, PageDown and
the mouse wheel scroll it.

The panel holds the codes you paste until it has all three, then sends them. Closing the panel before that (Escape,
pressing `Ctrl+k` until it hides, or selecting another session) drops every code pasted so far, and you start again at the first screen. Once
the three are sent, closing the panel does not stop the check.

The first screen and the three steps each have a picture below; the screens after them are told in words. The
pictures of the Chat panel are taken from a window with a demo project, so the Slack app in them is named
`Ship of Tools (demo)` where yours carries your own name. The pictures of Slack's website are screenshots of one setup
in December 2026, with the workspace's name, the person's login, every Slack code and the app's identifiers covered;
Slack changes its pages from time to time, so yours may look a little different. Only the picture of a private
channel's message box, further down, is a drawing: in it, what you click is blue, and a number in a yellow circle is
the item of the list above it.

```@raw html
<DemoShot name="chat-setup-panel" caption="Where the Chat panel is: at the bottom of the window's left side, under the navigation tree and the preview. Here it is at its first height, after one Ctrl+k, with the first screen. The pictures below show the panel at full height, after a second Ctrl+k, where each screen fits without scrolling." />
```

### The first screen

It says what the panel is for. Nothing opens until you press Enter: then your browser opens Slack's page that makes
your Slack app, and the panel shows step 1. If the browser cannot be opened, the status line says
`could not open the browser` and why; go to [api.slack.com/apps](https://api.slack.com/apps) yourself. If you already
made your Slack app in this workspace, press Right instead. (After Slack refused the saved codes, the first screen says
so and its keys differ: see [When Slack stops accepting the codes](#When-Slack-stops-accepting-the-codes).)

```@raw html
<DemoShot name="chat-setup-first" caption="The first screen. Its keys are on its last lines: Enter starts, Right goes straight to step 2 for a Slack app you already made." />
```

### Step 1: make your Slack app

Slack's page has your Slack app filled in, named `Ship of Tools (<your login>)`. Your login is the name you sign in to
the window's computer with, even when your sessions run on another, so a person who signs in as `lab-user` gets
`Ship of Tools (lab-user)`. Slack shows that name on what your Slack app posts, and you invite the app to a channel by
it. You can change it on Slack's page. Slack takes at most 35 characters for the name, so a long login is cut short,
and with no login the name is `Ship of Tools`.

```@raw html
<DemoShot name="chat-setup-step1" caption="Step 1 in the panel, after Enter on the first screen. The picture was taken before the app asked to read channels as you: where it says that the app cannot read channels it is not in, the panel now says that with your own Slack code the app can also read what you can read in channels." />
```

1. Slack shows the app's description (Slack calls it a manifest) and asks which workspace the app is for. Under
   **Workspace**, pick the one you are connecting, and click **Next**. Slack warns that the description was made by
   someone else (Ship of Tools made it) and that Socket Mode needs more setup (the code of step 3 is that setup).
2. Slack shows what the app can do. Click **Create**.
3. Slack opens your app's **Install App** page. Click the button **Install to** and your workspace's name.
4. Slack asks you to allow the app in your workspace. Click **Allow**.
5. Press Enter in the panel: it shows step 2.

![Slack's dialog Create from a manifest: the app's description, the Workspace menu and the Next button. The picture was taken before the description added the user scopes channels:read, groups:read, channels:history and groups:history, so it lists two user scopes where the description now lists six](../assets/chat-setup/slack-1-manifest.png)

*Item 1. The workspace's name is covered in this picture. The picture was taken before the description added four user scopes, `channels:read`, `groups:read`, `channels:history` and `groups:history`, so it lists two user scopes where the description now lists six.*

![Slack's dialog Review your app, with the Create button](../assets/chat-setup/slack-2-review.png)

*Item 2.*

![Slack's Install App page for the new app, with the install button](../assets/chat-setup/slack-3-install.png)

*Item 3.*

![Slack's page that asks to allow Ship of Tools (demo) to access Slack, with the Allow button](../assets/chat-setup/slack-4-allow.png)

*Item 4.*

If Slack's page shows errors in place of your Slack app, press Left in the panel and then Enter to open it again: a
second opening has worked where the first showed errors.

Your Slack app can list your workspace's channels, read and post in the ones it is in, and, with the User OAuth Token,
post your messages as you and read what you can read in channels. Ship of Tools uses that reading only to ask Slack how
far you have read. The app cannot read direct messages.

If Slack says the app needs an administrator's approval, send the request and wait for Slack's message that it is
approved; then, on the app's **Install App** page in Slack, click the install button and **Allow**. If you closed the panel
meanwhile, open it and press Right on the first screen to go straight to step 2.

If Slack's page came up empty, press `Ctrl+c` in the panel on step 1: it copies the app's description (Slack calls it a
manifest). At [api.slack.com/apps](https://api.slack.com/apps) click **Create New App**, then **From a manifest**, choose
the workspace you are connecting, paste it, then **Next** and **Create**, and go on at item 3 above.

### Step 2: the first two Slack codes

Slack now shows the User OAuth Token (`xoxp-`) and the Bot User OAuth Token (`xoxb-`), on the app's **Install App**
page, which after the install is titled **Installed App Settings**.

1. If they are not on screen, at [api.slack.com/apps](https://api.slack.com/apps) click your Slack app, then
   **Install App** in the menu on the left.
2. Click **Copy** beside one of the two, click in the panel and press `Ctrl+v`; then do the same with the other. The
   order does not matter.

![Slack's Installed App Settings page: the User OAuth Token and the Bot User OAuth Token, each with a Copy button](../assets/chat-setup/slack-5-two-codes.png)

*The rest of each code and the workspace's name are covered in this picture.*

The panel shows each code as its first five characters and its length (`pasted: xoxb-…, 57 characters`), and
shows step 3 once both are pasted. A paste that is not a Slack code is dropped, and the status line says
`that is not a Slack code` and how each of the three starts.

```@raw html
<DemoShot name="chat-setup-step2" caption="Step 2 in the panel with one of the two codes pasted. The code in this picture is a stand-in, not a Slack code. The picture was taken before two permissions were added: where it names channels:read and groups:read for a later release, the panel now says what they are for and names channels:history and groups:history too." />
```

If the page shows no User OAuth Token, your Slack app was made before Ship of Tools posted as you. Click
**OAuth & Permissions** in the menu on the left, and under **User Token Scopes** click **Add an OAuth Scope** and
choose `chat:write` (post as you), then again for `files:write` (post a file as you), `channels:read` and `groups:read`
(see how far you have read in a channel, so that reading it in Slack clears its count of new posts in Ship of Tools),
`channels:history` and `groups:history` (the same of a thread, so that reading it in Slack clears its new replies). Then click the reinstall button
(**Reinstall to** and your workspace's name) and **Allow**; the User OAuth Token then shows on the **Install App**
page.

### Step 3: the last Slack code

Copy the App-Level Token from the same Slack app as the two codes of step 2: all three come from one app.

1. In Slack's menu on the left, click **Basic Information**.
2. Scroll down to **App-Level Tokens** and click **Generate Token and Scopes**.
3. Type a name, such as `messages`.
4. Click **Add Scope** (a button on this page, not step 2's Add an OAuth Scope) and choose `connections:write`.
5. Click **Generate**. Slack shows the new token.
6. Click **Copy**. If that copies nothing, select the whole token in its box with the mouse and press `Ctrl+c`.
7. Click in the panel and press `Ctrl+v`.

![Slack's Basic Information page: the menu on the left, the app's credentials, and at the foot App-Level Tokens with the button Generate Token and Scopes](../assets/chat-setup/slack-6-basic-info.png)

*Items 1 and 2. The app's ID, client ID and verification token are covered in this picture.*

![Slack's dialog Generate an app-level token: the name messages, the scope connections:write and the Generate button](../assets/chat-setup/slack-7-generate.png)

*Items 3 to 5.*

![Slack's dialog for the new token, the token selected in its box beside the Copy button](../assets/chat-setup/slack-8-token.png)

*Item 6, with the token selected by hand. The rest of the token and the name of the person who made it are covered in
this picture.*

```@raw html
<DemoShot name="chat-setup-step3" caption="Step 3 in the panel, shown once both codes of step 2 are pasted." />
```

### The connected screen

With the three codes pasted, the panel sends them to the computer that runs your sessions, which checks them with
Slack; meanwhile the panel says `Slack is checking the three codes.` When Slack accepts them, the connected screen
begins `Ship of Tools is connected to` and names the workspace. That
computer keeps the three codes in its settings folder (`~/.config/sot` on Linux and macOS, `%LOCALAPPDATA%\sot\config`
on Windows), readable only by your login there, and the panel forgets them.

If Slack refuses a code, the panel goes back to that code's step and says which code it was; the other two stay held,
so paste only that one again. Any other failure brings back the first screen, which then begins `Not connected:` and the
reason.

For a few seconds the connected screen says it is checking which of the projects' channels your Slack app can read.
Then it offers to choose this project's channel: press Enter. It stops checking after about 12 seconds and then says it
could not tell; a project whose panel then shows nothing needs your Slack app invited to its channel, as
[A private channel](#A-private-channel) shows (a public one is joined by picking it in the channel list).

### The keys on each screen

Each screen lists its own keys at its foot; this table has them all in one place. On each of these screens Escape
closes the panel (in the channel list it closes only the list), and `Ctrl+v` pastes a Slack code until the codes are
sent.

| Screen (the words it begins with) | Enter | Right | Left |
|---|---|---|---|
| The first screen (`This panel shows a Slack channel beside this project`) | Opens Slack's page that makes your Slack app in your browser, and shows step 1. | Shows step 2, opening nothing: for a Slack app you already made. | Nothing. |
| The first screen when Slack refused the saved codes (`Slack no longer accepts the Slack codes Ship of Tools holds`, or `The chat stopped:`), and the post-as-you screen (it names the Slack app to keep, or begins `Press Enter: your list of Slack apps opens`) | Opens your Slack app's page, or your list of Slack apps, and shows step 2. | Nothing. | Opens Slack's page that makes a new Slack app, and shows step 1. |
| Step 1 (`Slack's website now shows a page that makes your Slack app`) | Shows step 2. | Shows step 2. | Shows the first screen. |
| Step 2 (`Slack now shows two long codes like passwords`) | Nothing, unless the status line said to wait: then it sends the codes (see below). | Shows step 3. | Shows step 1. |
| Step 3 (`One more code, the "App-Level Token"`) | The same as on step 2. | Nothing. | Shows step 2. |
| The checking screen (`Slack is checking the three codes.`) | Nothing. | Nothing. | Nothing. |
| The different Slack app's screen, when it says the codes belong to a different Slack app (`These Slack codes belong to a different Slack app`) | Keeps the Slack app the workspace is connected to now: opens that app's page in your browser and shows step 2, with the codes you pasted dropped. | Connects the codes you pasted anyway, in place of the Slack app connected now (the screen names this key `→ (Right)`). | Nothing. |
| The same screen, when it says Ship of Tools could not tell whose codes these are (`Ship of Tools could not tell whether these Slack codes belong to`) | Asks Slack again, with the same three codes; nothing is changed unless Slack then says they belong to the app connected now. | Connects the codes you pasted anyway (the screen names this key `→ (Right)`). | Nothing. |
| The connected screen (`Ship of Tools is connected to`, or first the channels your Slack app is not in) | Opens the channel list. | Nothing. | Nothing. |

After Slack refused a code, step 2 or step 3 begins `Slack did not accept the code you pasted`, and after any other
failure the first screen begins `Not connected:`.

The three codes are sent by themselves when the last one is pasted. Only if an earlier check is still running does the
status line say `Slack is still checking the codes sent before`; then wait, and press Enter to send them.

## Choose a project's channel

Each project has one channel, and each channel serves one project. The channel list opens when you press Enter on the
connected screen, and by itself when you open the Chat panel on a project with no channel; after you close it with
Escape, it waits for Enter until you select another session. Its title is
`chat · choose this project's channel`. In it, every running workspace is a row, with its channels beneath it when it is
open; the workspace the project's channel is in is open when the list appears.

- Type to narrow the list (case does not matter, and a `#` is ignored); it narrows the channels of the open workspaces.
  Up and Down choose, Right opens a workspace, Left closes it (on a channel, it goes to that channel's workspace), Enter
  picks a channel (on a closed workspace it opens it), Escape closes the list.
- After Escape the panel says `this project has no channel: press Enter to pick one`, and Enter opens the list again.
- A public channel your Slack app is not in is marked `your Slack app joins it when you pick it`: picking it makes the
  app join, and Slack shows that it joined.
- A channel another project already uses cannot be picked: the status line says `not set: another project already uses
  that channel`.

After you pick, the panel shows the channel's messages.

### A private channel

Slack lists a private channel only to a Slack app that is a member of it, so a private channel is missing from the
list until someone in it invites your Slack app. To get it into the list:

1. In Slack, open the private channel. You must be a member of it; otherwise ask a member to do this.
2. In its message box, type `/invite @` and your Slack app's name, such as `/invite @Ship of Tools (lab-user)`.
3. Slack offers matching names as you type: pick your app's.
4. Send the message.
5. In the Chat panel, press Escape to close the list, then `Ctrl+Shift+k` to open it again.

![A drawing of Slack's message box in a private channel: /invite @ and the Slack app's name typed, the app picked from the names Slack offers, and the send button](../assets/chat-setup/slack-invite.svg)

*Drawing of Slack's message box for items 2 to 4 of the list above.*

The channel is then in the list, marked `private; your Slack app is in it`. The list says the same above its entries.

### A channel the list does not show

The list holds 1,000 channels, a fixed limit of Ship of Tools; for a workspace with more it says `More channels exist than are
listed: paste a channel's link to pick one.` Paste a channel's link or ID with `Ctrl+v` to pick it. A channel's link is
in its details in Slack; its last part is the channel's ID, which begins with `C` or `G` and is made of capital letters
and digits. The address in your browser's Slack tab (`https://app.slack.com/client/T.../C...`) also names the workspace,
and is picked in that workspace, or refused when it is not connected here; the link Slack's **Copy link** gives names no
workspace, so it is picked in the workspace the cursor is in.

### Change or remove a project's channel

Select the project's session, open the Chat panel and press `Ctrl+Shift+k`. The list then ends with
`No channel for this project` and `Connect a Slack workspace`. Your choice is written into `chat.toml`, the
chat's settings file on the computer that runs your sessions. If you edited that file by hand, a pick from the panel
rewrites it whole: its comments and the order of its keys are not kept.

A session's agent can pair a project with a channel, or remove it, when you ask it to, with `sot-fe chat pair` and
`sot-fe chat unpair` ([Pairing and unpairing a project's channel](chat.md#Pairing-and-unpairing-a-project's-channel)).
It never moves a project that has a channel or takes another project's channel, so a move is an unpair and a pair, and
taking the channel of a project whose folder is gone stays yours to do here.

## Connect another Slack workspace

The computer that runs your sessions can connect up to 8 Slack workspaces, a fixed limit of Ship of Tools, each with
your own Slack app made there, and each project's channel can be in any of them: one workspace per project, if you
want. Connecting another workspace leaves the ones already connected, and their projects' channels, as they are. A
ninth is refused, and the first screen says to remove one workspace's file, `chat-secrets-<id>.toml` (`<id>` is that
workspace's Slack ID), from the settings folder to make room.

1. In the Chat panel of any project, press `Ctrl+Shift+k`.
2. With nothing typed, choose `Connect a Slack workspace`, the last entry (marked `add a Slack workspace, or give one
   new Slack codes`), and press Enter: the first screen shows.
3. Follow the steps above. In step 1, pick the new workspace on Slack's page, so the new Slack app is made there.
4. On the connected screen, Enter opens the new workspace's channels for the project you started from. Pick one to
   move that project there, or press Escape to leave its channel as it is.

The panel's title names the workspace's short name, a colon and the channel (`chat · acme:lab-general`).

### Pick a channel in another workspace

Nothing needs to be set up again. Select the project's session and open the Chat panel; the channel list opens by
itself if the project has no channel, and `Ctrl+Shift+k` opens it otherwise. The list shows each running workspace as a row.
Move to a workspace and press Right (or Enter) to open it and see its channels, then pick as before; Left closes it. The
list opens with the workspace of the project's channel open; for a project with no channel, the workspace connected
first; and after you connect one, that one.

## Add permissions to a connected Slack app

A Slack app keeps the permissions it was made with, and Ship of Tools has asked for more since. When the foot of the Chat
panel says that your Slack app lacks two permissions, add them to the app the workspace is connected to:

1. At [api.slack.com/apps](https://api.slack.com/apps) click that app, then **OAuth & Permissions** in the menu on the
   left.
2. Under **User Token Scopes** click **Add an OAuth Scope** and choose, one after the other, those of these four that are
   not there: `channels:read` and `groups:read`, for reading a channel, and `channels:history` and `groups:history`, for
   reading a thread.
3. Click the reinstall button (**Reinstall to** and your workspace's name), then **Allow**.

In the one workspace where this has been done, nothing had to be pasted again: the User OAuth Token that the computer
running the sessions already held worked with the new permissions. Ship of Tools asks Slack again about 10 minutes after it
was last refused, while something is new:

- What the foot says about threads shows only while the channel has new replies in your threads. It goes once Slack has
  answered, and from then on reading a thread in Slack clears its replies.
- What the foot says about a channel stays longer. After you have added the permissions it goes when a new post comes in that
  channel while the panel shows another one, or when you start the window again.

## Give a connected workspace new Slack codes

You give a workspace new codes when the panel asks for them (the post-as-you screen, or the first screen saying Slack
no longer accepts the codes), or when you choose to. **Keep the Slack app that workspace is connected to now; do not
make a new one.** That app is in every channel your projects use; a new app is in none of them.

### The post-as-you screen

It shows in place of the channel when your post is refused because the computer that runs your sessions holds no code
that posts as you: it was connected before Ship of Tools posted as you, or Slack stopped accepting that code. Your
message is kept.

A moment after it opens, the screen names the Slack app this workspace is connected to now, as Slack calls it, and
says to keep it; Enter then opens that app's page in Slack and shows step 2. If your browser shows your list of Slack
apps instead, click the app the screen names. When the screen does not say which app to keep (an older Ship of Tools
on the computer that runs your sessions does not tell it), Enter opens your list of Slack apps: click the app you
connected this workspace with before, whatever its name.

Then, on the app's page:

1. Under **User Token Scopes**, on its **OAuth & Permissions** page, add `chat:write`, `files:write`, `channels:read`,
   `groups:read`, `channels:history` and `groups:history`, as step 2 describes, if they are not there.
2. Click the reinstall button (**Reinstall to** and your workspace's name), then **Allow**.
3. Paste the User OAuth Token and the Bot User OAuth Token (step 2), then an App-Level Token of the same app (step 3).

Press Left on the post-as-you screen to make a new app only if the old one is gone (it is not in your list of Slack
apps).

### At any other time

Press `Ctrl+Shift+k`, choose `Connect a Slack workspace`, and on the first screen press **Right**, not Enter: Enter opens
Slack's page that makes a new app. At [api.slack.com/apps](https://api.slack.com/apps) click the app this workspace is
connected to now, and copy its codes as steps 2 and 3 describe.

### If you paste the codes of a new app

When the codes you paste belong to a different Slack app than the one the workspace is connected to now, or Slack does
not say which app they belong to, nothing is changed yet: the panel asks first, on a screen that names the app
connected now as Slack calls it (its title is `chat · a different Slack app`). It has two forms.

**The codes belong to a different app.** The screen begins `These Slack codes belong to a different Slack app`, and
says that a new app is in no channel yet, so each project's channel would show nothing until someone invites the new
app to it in Slack.

- **Enter keeps everything as it is.** Your browser opens the page of the app connected now, the panel shows step 2,
  and the codes you pasted are dropped: paste that app's three codes (steps 2 and 3).
- **Right (`→`) connects the codes you pasted anyway**, in place of the app connected now. The connected screen follows
  (below).

**Ship of Tools could not tell whose codes these are.** The screen begins `Ship of Tools could not tell whether these
Slack codes belong to`: Slack did not say which app the codes belong to, or which app the workspace is connected to.

- **Enter asks Slack again**, with the same three codes: which app they belong to, and which app the workspace is
  connected to if that is not known yet. If Slack then says they belong to the app connected now, they are saved; if it
  says they belong to a different app, the screen above shows; if it still does not say, this screen shows again.
- **Right (`→`) connects the codes you pasted anyway.** Use it when this screen comes back and you copied the codes
  from the connected app's own page. If they belong to a new app, it is in no channel yet; if the three are not from
  one app, the chat stops a moment later (below).

### If the three codes are not from one app

All three codes must come from one Slack app. If the App-Level Token of step 3 belongs to a different Slack app than
the Bot User OAuth Token of step 2 (for example, the last code you copied from a new app was still on the clipboard
when you pasted the old app's two), nothing is saved and the workspace keeps its connection. The panel shows step 3
again with the App-Level Token dropped and the other two kept, and says first:
`Not connected: the "App-Level Token" belongs to a different Slack app than the "Bot User OAuth Token", so nothing was
changed; all three codes must come from one Slack app.` Copy the App-Level Token again from the same app as the two
codes of step 2 and paste it; or, if the two codes of step 2 came from the wrong app, press Left, paste the right two
there, then paste the App-Level Token again. If you closed the panel while the codes were checked, the status line
says the same, and to open the channel list (`Ctrl+Shift+k`), choose `Connect a Slack workspace` and paste the three
codes of one app. The User OAuth Token must come from that app too, though Ship of Tools cannot check it.

This holds for every way of pasting them, the first time you connect a workspace too. The computer that runs your
sessions checks it when it can tell both apps; if Slack does not say which app one of the codes belongs to while
nothing is connected yet, the codes are saved, and codes of two apps then stop the chat a moment later
([When Slack stops accepting the codes](#When-Slack-stops-accepting-the-codes)).

### When the panel asks

The panel asks whenever the workspace's chat is running or starting on the computer that runs your sessions and the
codes are not known to belong to its app. It does not ask, and new codes are saved at once, when Slack says they belong
to the app connected now; when the workspace's chat is not running (a first connection, or after Slack stopped
accepting its codes); or when Ship of Tools on that computer is older than this question. A Ship of Tools window older
than this question cannot answer it: it says `Slack may be connected` because the computer did not answer, which is not
so (the computer answered, and nothing was connected), and the workspace keeps its app; paste the old app's codes, or
update the window.

### If you connected a new app

A new app is in no channel, public or private, until it is invited, so each project whose channel it is not in shows
nothing. A few seconds after the codes are accepted, the connected screen names each project's channel the new app is
not in, and what to type in it. Read it before pressing Enter: Enter opens the channel list, and choosing another channel
there gives up the one the project had. To recover:

- In each channel it names, type `/invite @` and the new app's name in Slack's message box, and send it. The panel
  tries the channel again each minute, so it shows within two minutes of the invite.
- For a public channel, picking the same channel again in the list (`Ctrl+Shift+k`) also works: the app joins it.

Until then, the project's panel says what to type, and its title says `your Slack app cannot read this channel`.

## When Slack stops accepting the codes

If Slack stops accepting the saved codes (the app was removed from the workspace, say), the first screen shows in place
of the channel and says so. If the App-Level Token held belongs to another Slack app (a colleague's, or one of your
older apps), the chat stops rather than take that app's messages, and the first screen says the code belongs to another
app. The check made when you connect refuses such codes when Slack says which app each belongs to
([If the three codes are not from one app](#If-the-three-codes-are-not-from-one-app)); this screen shows, a moment
after `chat · connected`, only when Slack did not say. Either way, Enter opens your list of Slack apps and shows step 2: click your Slack app and copy its
three codes again. If your Slack app is not in the list, press Left to make it again (step 1), and then invite it to
your projects' private channels.

The other workspaces go on. A project whose channel is in the stopped workspace names that workspace on its first
screen; there, while another workspace runs, `Ctrl+Shift+k` opens that workspace's channel list, to move the project to
a channel in it.

An older Ship of Tools connects one workspace only; if yours is older, its channel list says so, and whoever runs it
can update it.

## Setting it up by hand

These are the two files that connecting and picking from the panel write. To write them yourself instead:

1. At [api.slack.com/apps](https://api.slack.com/apps), choose **Create New App**, then **From a manifest**, pick your
   workspace, paste this (with your own name in the two names; Slack takes at most 35 characters), then **Next**,
   **Create**, the install button (**Install to** and your workspace's name), **Allow**. The settings under
   `settings:` are Slack's own, and the chat needs them as
   written.

   ```yaml
   display_information:
     name: Ship of Tools (lab-user)
   features:
     bot_user:
       display_name: Ship of Tools (lab-user)
       always_online: true
   oauth_config:
     scopes:
       user:
         - chat:write
         - files:write
         - channels:read
         - groups:read
         - channels:history
         - groups:history
       bot:
         - channels:history
         - channels:read
         - channels:join
         - groups:history
         - groups:read
         - users:read
         - chat:write
         - chat:write.customize
         - files:read
         - files:write
   settings:
     event_subscriptions:
       bot_events:
         - message.channels
         - message.groups
     org_deploy_enabled: false
     socket_mode_enabled: true
     token_rotation_enabled: false
   ```

   Copy the User OAuth Token (`xoxp-`) and the Bot User OAuth Token (`xoxb-`), and make an App-Level Token with the
   scope `connections:write` as in step 3 above (`xapp-`).
2. Open Slack in a web browser and click the channel. The address looks like
   `https://app.slack.com/client/T0123ABCD/C0456EFGH`: `T0123ABCD` is your workspace's ID and `C0456EFGH` the
   channel's. Invite your app to the channel.
3. In the settings folder of the computer that runs your sessions (`~/.config/sot` on Linux and macOS,
   `%LOCALAPPDATA%\sot\config` on Windows), make `chat-secrets.toml`, readable only by you (on Linux or macOS,
   `chmod 600 ~/.config/sot/chat-secrets.toml`):

   ```toml
   workspace = "T0123ABCD"
   bot_token = "xoxb-..."
   user_token = "xoxp-..."
   app_token = "xapp-..."
   ```

   and `chat.toml`. Each `[[mapping]]` entry pairs one project folder (the folder as its session shows it; on Windows in
   single quotes, `folder = 'C:\Users\you\projects\my-project'`) with its one channel; `channels` must list every
   channel a mapping uses, in any workspace; and `workspace` is the workspace a mapping is in unless it names another:

   ```toml
   workspace = "T0123ABCD"
   channels = ["C0456EFGH"]

   [[mapping]]
   folder = "/home/you/projects/my-project"
   channel = "C0456EFGH"
   ```

   For a project whose channel is in another workspace, make that workspace's file beside it, named for its ID
   (`chat-secrets-T0987WXYZ.toml`), in the same four lines with that workspace's ID and the three Slack codes of the app
   made there, add the channel to `channels`, and give the project's mapping that workspace:

   ```toml
   [[mapping]]
   folder = "/home/you/projects/other-project"
   workspace = "T0987WXYZ"
   channel = "C0789IJKL"
   ```
4. Restart Ship of Tools' service on that computer (on Linux: `systemctl --user restart sotd`). Your sessions keep
   running; each session's Julia REPL (the Julia prompt at the bottom of the window) starts fresh, losing what it held. The
   service reads a file edited by hand when it starts; a change from the panel applies at once.

The full rules for both files are in [the configuration reference](../ref/config.md#chat.toml-and-chat-secrets.toml).

## If the panel shows no channel

The panel's title says what is wrong; it shows on the panel's top line. [The project chat](chat.md#What-the-top-line-says)
lists every case. The ones met while setting up:

- `no channel`: the project has no channel yet. Press Enter in the panel to pick one. If you wrote `chat.toml` by hand,
  its `folder` is not exactly the project's folder.
- `your Slack app cannot read this channel`: invite your Slack app to the channel, as above.
- `the chat on <computer> is not set up correctly`: a file was refused. Run `sotd log-path` in a terminal on that
  computer: it prints where the service's log is, and the log says which file and which line. A Slack code or ID is
  never printed in the log.
- `the chat does not run on <computer>`: the project's session runs on a computer other than the one named on the
  `hub =` line of `hosts.toml`.
