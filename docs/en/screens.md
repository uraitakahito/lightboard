# Screens

Every screen keeps its filters and period in the URL, so a copied URL opens the same view (except the filters inside the network graph — role, model, effort, text and CI — and the projects hidden from the task list). All times are Japan time. Language (Japanese or English), brightness, motion and sound are set on the settings screen opened from the gear at the right end of the top bar; the browser remembers them.

| Screen | Path | What it shows | Parameters |
|---|---|---|---|
| Home | `/` | A guide to the screens, and whether each upstream is reachable | |
| Board | `/board` | Members at work, messages in flight, requests waiting for a reply, who is waiting for what and how long they have been still, CI | |
| Network | `/graph/network` | A 3D graph of the sessions of each task, and a panel for the selected one | `label`, `from`, `to`, `session`, `task` |
| Usage | `/usage/` | Cost and tokens by model and role, effort, task and session | `label` (repeatable), `cli`, `from`, `to` |
| Four Keys | `/four-keys/` | Deployment frequency, lead time, change failure rate, recovery time | `recorded=true` (recorded ones only) |
| Pages | `/pages/` | Briefs, proposals, results and other pages with their bodies, and the files of a key | `project`, `key`, `kind`, `role`, `workspace`, `q`, `reply`, `on`, `verdict`, `session`, `open` |
| Messages | `/messages` | Messages one by one | `project`, `key`, `to`, `from`, `state`, `q` |
| Tasks | `/messages/tasks` | The state of each task (whose reply it waits for) | `project`, `status` (`waiting`, `pm`, `staff`, `tpm`, `member`, `idle`, `done`), `days` |
| One task | `/messages/tasks/<Key>` | A timeline of the exchange and every message | `project`, `at` (a message id) |
| Settings | `/settings/sound`, `/settings/look`, `/settings/board`, `/settings/saved`, `/settings/about` | Sound (play, current state, volume, when to play, test sound), Language and look (language, brightness, motion), Board (open all folded cards), Kept in this browser (see the values kept in this browser with their contents, and reset them one by one or delete all) and About this screen (versions of the screen and the server, upstreams, external link targets). Opened from the gear at the right end of the top bar; click it again or press Esc to go back. `/settings` redirects to the sound page | |

- `label` is `key:value`; `from` and `to` look like `2026-11-22 13:00`. Usage covers up to 31 days.
- A parameter the screen does not know is ignored. If a parameter is repeated, the first one counts (except `label` on Usage).
- callboard's former URLs (`/actors`, `/graph/timeline`, `/graph/network/task/<Key>` and so on) redirect to the current ones with 308.

## Examples

All screenshots are taken with made-up records (how to retake them is in "[Development](development.md)").

![The thread of one task. The messages of task EA-1 newest first, with a time axis on the right and bars for the time each request waited for a reply. The top row shows who held the ball](images/task.webp)

<small>The thread of one task (`/messages/tasks/<Key>`)</small>

![The Usage screen. Totals for sessions, API requests and cost, a line of cost per hour, and a table of cost and requests by model and role](images/usage.webp)

<small>Usage (`/usage/`)</small>

The Board screenshot is in "[Overview](index.md)".

## Getting around

- **3D views** (Board, Network): drag to turn, use the wheel or pinch to zoom, hold Shift and drag to pan. Double-click to fit the whole graph again. Hover over a ring or a ball for details, click to select.
- **Board cards**: in a window wider than about 1000, the graph fills the window and the lists float over it as see-through cards (top left: waiting on people, top right: happening now, bottom: members, CI, finished). Fold a card with the "—" at its top right to leave a small chip with its name and numbers; click the chip to open it again. The browser remembers which cards are folded. The graph fits around the open cards, and you can turn, zoom and pan it anywhere outside them. Cards cannot be resized by dragging (fold them to give the graph more room). In a narrow window, the lists stay below the graph as before.
- **Turns to answer on the board**: of the requests without a reply, those answered by someone other than the task's member (the CEO, a reviewer, the TPM, the Director, or another project's TPM) are drawn as a colored line with an arrow from who waits to who answers, and whoever has a turn to answer glows (lines to another project's TPM are dashed, and are not drawn for older records that do not name the project). The waiting member's label says what it waits for and for how long, the answering one says how many turns it has, and the TPM's label shows its own wait (a question to another project's TPM). Members who finished and wait for the next brief (standing by) get gray text and no line. Rows in the lists that open something show where they go at their right end: the GitHub mark on a dark tile for rows that open GitHub, a page sign for pages in the shelf, → for another screen of lightboard, and ↗ for other sites opened in a new tab. The pointer turns into a hand over a row, and a row chosen with the keyboard looks the same. The GitHub mark is a trademark of GitHub, Inc., and the lightboard license does not apply to it (NOTICE). Each line carries one bead that moves no faster than 60 px a second on screen, and the glow of whoever has a turn to answer swells slowly every 2.4 s. With reduced motion on (the browser's `prefers-reduced-motion`, such as macOS "Reduce motion"), beads and glows stand still. The left card is split into "For the CEO to answer", "To review", "For the Director to answer" (only when there is a Director or a turn for one), "For the TPM to answer", "The TPM is waiting", "Standing by (no rush)" and "Undelivered messages".
- **Organization on the board**: the board draws roster's organization (CEO → Director → team TPMs → members, with a shared DevOps). Whoever has roster's role `director` is the Director; its ring is lifted to a tier between the other projects' rings and the person on top (CEO), with the Director in the middle. Who is above a member: for members inside a task (such as Staff), the task's member (or the team TPM when the task's member is away); otherwise the session label `tpm.boss` (roster writes the roster row's boss; `ceo` puts only the Director right under the CEO, and others fall through to the inference); without the label, or when that one is away, the TPM-side row of the same team (team TPMs are under the Director). The Auditor ignores the label: beside the CEO when there is an organization, under the TPM as before when there is none. Lines go up from the other TPMs to the Director and from the Director to the CEO (only who is under whom; message lines stay as before). Messages inside the organization (recorded under the organization's name, addressed with roster keys such as `director` and `tpm/<team>`) are tied to their recipients by the labels `tpm.org` and `tpm.key`. Records between the Director and the team TPMs (keys `director` and `tpm/<team>`) are gathered into one row "director" (the Director's channel) in the task list and on the board, so a reply closes its request. `ask-director` is a turn for the Director to answer, and `instruct` a turn for the TPM that got it. Questions to the Director are written as "Director" in the "The TPM is waiting" rows and on labels, and the network graph lists the Director in its own "Director" row of the key and on the axis (the same cube as the TPM in a deeper yellow, between the person and the TPMs in height; the graph's lines show who launched or continued whom, so no line for who is under whom is drawn there). The person on top is labeled "CEO". Without anyone in role `director`, who is under whom stays within each project as before.
  - For older rows (a TPM with role `tpm` on top), the setting `LIGHTBOARD_DIRECTOR_PROJECT` names the project on top. Its TPM-side rows are all read as the Director, its ring is lifted the same way and the seat is labeled "Director". When the named project has no TPM, or the name matches more than one project, no line is drawn above the other TPMs.
- **Routes taken on the board**: which members a question passed through (the route fields recorded from pagetray 4.2.0) stays on the map as a faint trail on the arcs. Newer steps are brighter, trails fade to gray in 2 hours, and routes that last moved over 2 hours ago are not drawn. "Routes taken" in the flow card lists a row per route (task key, number of steps, current holder, last move), newest first and up to 10 (the rest only as "N more"). Clicking a row picks it (click again or press Esc to let go; clicking a trail on the map picks it too). Only the picked route is drawn as a thick trail in its holder's color, with step numbers at the middle of the arcs and how long each receiver held it under the receiver. The CEO's turn is one step between the TPM and the CEO; when the relay or answer time is missing, the send time stands in, marked "≈" and dotted. A reply from another project whose records have no route fields is also drawn as one dotted step. Nothing moves when the screen opens; only when a step is added does a light run along it once in 0.8 s (steps longer than 250 px on screen light up instead of running, and nothing runs with reduced motion on). While a route is picked, the beads and glows of the turns stand still. A route that started before the list's period is read from message-records when picked (not when message-records is older than 4.2.0 or its version is unreadable; then only the part in the list is drawn). Older records without route fields are not counted as routes.
- **Tables**: right-click a cell to copy it or the whole table (TSV).
- **Links**: click to go there, Ctrl-click (Cmd on a Mac) or middle-click for a new tab, right-click to copy the URL.
- **Search**: `/` (or Ctrl-F, Cmd-F) moves to the search box. Typing filters what is already loaded; Enter searches all records (Messages and Pages).
- **News**: open lists are updated as the upstreams report changes. While that connection is down, a note says so at the top right of the list (on the board, under the heading of the happening now card; on the network screen, above the graph).
- **Sound** (Board only): the Sound page of the settings turns it on and off (on at first; the top bar has no sound switch). When a confirmation page or a hands-on request (the TPM's `--hand`) newly waits for the Product Manager, it plays once after the next refresh of the board. It does not play for the same wait again, for waits already there when the screen opened, or twice when the screen is open in two tabs (it may rarely play twice when two tabs refresh at the same moment). After the page is reopened the browser does not allow sound until you click once (a click anywhere on the board or the Sound settings allows it). Meanwhile, "Now" on the Sound page of the settings says it cannot play yet. The volume (low, medium, high) and when to play (confirmation pages, hands-on requests) are set on the settings screen. In a background tab the board reloads once a minute and the browser slows its timers, so the sound can come up to about 1 min 15 s late.

![The Sound page of the settings. Play sound, current state, volume, when to play, test sound](images/settings-sound.webp)

- **Kept in this browser** (settings): resetting and deleting touch only the values of lightboard in this browser (other open tabs get it right away). "Delete all" shows a confirmation step listing what goes away and what happens after (for example, unread starts from the next time you open the list); it deletes only when you press again, and cannot be undone. The language cookie and the record of rung waits are not deleted.

![The Kept in this browser page of the settings (sample values)](images/settings-saved.webp)


## Reading the numbers

- **Cost** is an estimate at API prices, not what you pay.
- **Total input tokens** is the sum of input, cache reads and cache writes of one API request.
- **Still for** counts from the last tool call or the last change of the waiting text, whichever is later. Only members who say they are working and have made no tool call for more than 15 minutes are shown in red. Members waiting for someone are not, however long it takes.
- **Waiting** means a request with no reply yet. Older records that do not say what they answer, and requests considered settled by later messages, say why.
- **Another project's TPM**: requests and notices to the TPM of another project have tpm as both sender and recipient in the record, so they show as "`<project of the record>` TPM → another project's TPM" (the record does not name the other project). The reply is recorded in the other project, but it also goes into the task of the request it answers and closes that request. Messages sent without a task key are gathered in the row with the key tpm (the TPM of that project). The headings between the Director and the TPMs (`ask-director`, `director-notify`, `instruct`, `report-director`) are read the same way, with the Director's side written as "Director" (the recipient of `ask-director` and `report-director`, which go up, and the sender of `instruct` and `director-notify`, which go down). `instruct` is a request, and the turn to answer it belongs to the TPM who received it.
- **Long input surcharge** (the panel on the usage screen) counts API requests whose total input tokens go over the model's threshold, at the higher price (for example, Claude Haiku 5.5 is 5× from 100k; the Opus, Sonnet and Fable 5 models have none). Rows from castlist 6.4.0 use the counts and extra the sender worked out from its price table. Older rows are approximated from the recorded bands with the threshold and rate table: for a model whose threshold falls inside a band (GPT-6.3 Astra at 272k), requests that may have gone over are shown separately, and extra is not shown because the rate differs by column. Models not in the table show "surcharge unknown" (never 0). In the session panel of the network graph, the threshold is a yellow dashed line (its label gives the rate), and hours with surcharged requests are drawn thick and red. If subagents used a model with a threshold, a subagent chart is added.
- **Review verdicts** are shown in English on the Japanese screen too (Approved, Concerns, Needs changes, Not assessed). They come from the verdict field of the artifact-shelf record, not from the text of messages.
- **Inferred** numbers in Four Keys come from releases with no deployment record. `recorded=true` leaves them out.

## Words

| Word | Meaning |
|---|---|
| Member | A coding agent working in one role. A task has one or more |
| Session | One session of an agent's CLI (Claude Code or Codex CLI) |
| Task key | The short name of a task. Members are named `<Key>` or `<Key>.<role>` |
| Ball | Whoever holds the ball owes a reply and moves next |
| Upstream | A server lightboard asks: castlist, artifact-shelf, message-records, four-keys, actions-stopwatch |
