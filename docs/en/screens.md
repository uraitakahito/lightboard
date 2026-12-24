# Screens

Every screen keeps its filters and period in the URL, so a copied URL opens the same view (except the filters inside the network graph — role, model, effort, text and CI — and the projects hidden from the task list). All times are Japan time. Switch between Japanese and English in the top bar; the browser remembers it.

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

- `label` is `key:value`; `from` and `to` look like `2026-11-22 13:00`. Usage covers up to 31 days.
- A parameter the screen does not know is ignored. If a parameter is repeated, the first one counts (except `label` on Usage).
- callboard's former URLs (`/actors`, `/graph/timeline`, `/graph/network/task/<Key>` and so on) redirect to the current ones with 308.

## Getting around

- **3D views** (Board, Network): drag to turn, use the wheel or pinch to zoom, hold Shift and drag to pan. Hover over a ring or a ball for details, click to select.
- **Tables**: right-click a cell to copy it or the whole table (TSV).
- **Links**: click to go there, Ctrl-click (Cmd on a Mac) or middle-click for a new tab, right-click to copy the URL.
- **Search**: `/` (or Ctrl-F, Cmd-F) moves to the search box. Typing filters what is already loaded; Enter searches all records (Messages and Pages).
- **News**: open lists are updated as the upstreams report changes. While that connection is down, a note says so at the top right of the list or board (above the graph on the network screen).
- **Sound** (Board only): the "Sound" switch at the right of the top bar turns it on and off (on at first). When a confirmation page or a hands-on request (the TPM's `--hand`) newly waits for the Product Manager, it plays once after the next refresh of the board. It does not play for the same wait again, for waits already there when the screen opened, or twice when the screen is open in two tabs (it may rarely play twice when two tabs refresh at the same moment). After the page is reopened the browser does not allow sound until you click the board once, so the switch says "Sound: click to enable" (a click anywhere on the board allows it). In a background tab the board reloads once a minute and the browser slows its timers, so the sound can come up to about 1 min 15 s late.

## Reading the numbers

- **Cost** is an estimate at API prices, not what you pay.
- **Total input tokens** is the sum of input, cache reads and cache writes of one API request.
- **Still for** counts from the last tool call or the last change of the waiting text, whichever is later. Only members who say they are working and have made no tool call for more than 15 minutes are shown in red. Members waiting for someone are not, however long it takes.
- **Waiting** means a request with no reply yet. Older records that do not say what they answer, and requests considered settled by later messages, say why.
- **Another project's TPM**: requests and notices to the TPM of another project have tpm as both sender and recipient in the record, so they show as "`<project of the record>` TPM → another project's TPM" (the record does not name the other project). The reply is recorded in the other project, but it also goes into the task of the request it answers and closes that request. Messages sent without a task key are gathered in the row with the key tpm (the TPM of that project).
- **Long input surcharge** (the panel on the usage screen) counts API requests whose total input tokens go over the model's threshold, at the higher price (for example, Claude Haiku 5.5 is 5× from 100k; the Opus, Sonnet and Fable 5 models have none). Rows from castlist 6.4.0 use the counts and extra the sender worked out from its price table. Older rows are approximated from the recorded bands with the threshold and rate table: for a model whose threshold falls inside a band (GPT-6.3 Astra at 272k), requests that may have gone over are shown separately, and extra is not shown because the rate differs by column. Models not in the table show "surcharge unknown" (never 0). In the session panel of the network graph, the threshold is a yellow dashed line (its label gives the rate), and hours with surcharged requests are drawn thick and red. If subagents used a model with a threshold, a subagent chart is added.
- **Inferred** numbers in Four Keys come from releases with no deployment record. `recorded=true` leaves them out.

## Words

| Word | Meaning |
|---|---|
| Member | A coding agent working in one role. A task has one or more |
| Session | One session of an agent's CLI (Claude Code or Codex CLI) |
| Task key | The short name of a task. Members are named `<Key>` or `<Key>.<role>` |
| Ball | Whoever holds the ball owes a reply and moves next |
| Upstream | A server lightboard asks: castlist, artifact-shelf, pagetray, four-keys, actions-stopwatch |
