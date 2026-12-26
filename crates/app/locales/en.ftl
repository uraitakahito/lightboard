# The text of the screens (English). Has the same keys as ja.ftl.

list-separator = { ", " }
title = { $screen } · lightboard
loading = Loading…
reload = Reload
events-cut = New records are not arriving. Reconnecting
no-screen = There is no screen at this URL
no-screen-home = Go to Home
no-record = No record
as-of = Shown at: { $at } (times are in Japan time)
sent-moment = { $at } (times on screen are in Japan time, as written by the sender)
page-moment = { $at } (times on this screen are in Japan time)
tokens-from = { $low }–

# Tables
copy-cell = Copy this cell
copy-table = Copy as TSV

# The top bar
nav-home = Home
nav-board = Board
nav-network = Network
nav-usage = Usage
nav-four-keys = Four Keys
nav-messages = Messages
nav-tasks = Tasks
nav-pages = Pages
nav-settings = Settings
# The state words of an on/off switch.
switch-on = On
switch-off = Off
switch-label = { $name }: { $state }
# The sound switch, shown on the Board only (the switch and words give the state; the hover text says what a click does).

# Settings
settings-back = ← Back (Esc)
settings-browser = Settings are kept in this browser only (another browser opens with the defaults).
settings-sound = Sound
settings-look = Language and look
settings-sound-about = Plays on the Board when something newly waits for the CEO.
settings-sound-on = Play sound
settings-sound-now = Now
settings-sound-ready = Can play in this tab
settings-sound-locked = Cannot play yet (after the page is reopened, the browser does not allow sound until you click once)
settings-sound-unlock = Allow sound
settings-sound-off = Does not play (Play sound is off)
settings-volume = Volume
settings-volume-low = Low
settings-volume-middle = Medium
settings-volume-high = High
settings-ring = Play when
settings-ring-pages = A confirmation page newly waits
settings-ring-hands = A hands-on request newly waits
settings-chime = Play a test sound
settings-brightness = Brightness
settings-brightness-system = Follow the OS
settings-brightness-dark = Dark
settings-brightness-light = Light
settings-motion = Motion
settings-motion-system = Follow the OS
settings-motion-calm = Reduced
settings-motion-moving = Full
settings-board = Board
settings-board-folded = Folded cards
settings-board-unfold = Open all
settings-board-motion = Beads and glows on the lines follow "Motion" in "Language and look".
settings-saved = Kept in this browser
settings-saved-about = Values of lightboard kept in this browser. "Reset" deletes the value and goes back to the default (other open tabs get it right away).
settings-saved-reset = Reset
settings-saved-all = Delete all…
settings-saved-ask = This deletes all of the following from this browser. It cannot be undone.
settings-saved-ask-line = { $name }: { $after }
settings-saved-kept = Not deleted: { $names } (the server also reads the language cookie; deleting the record of rung waits can ring the same wait again). Values of other sites and upstream records are not touched.
settings-saved-forget = Delete (cannot be undone)
settings-saved-cancel = Cancel
saved-hidden = Projects left out of the task list
saved-hidden-after = The projects show in the task list again
saved-unread = Unread pages
saved-unread-after = Unread starts from the next time you open the page list, and the current unread marks go away
saved-unread-content = Since { $since }, { $seen } pages opened
saved-density = Message row density
saved-density-after = Back to "Wide"
saved-density-dense = Dense
saved-density-wide = Wide
saved-folded = Folded cards on the board
saved-folded-after = All cards on the board open
saved-settings = Settings (sound, language and look)
saved-settings-after = Sound turns on, and volume, when to ring, brightness and motion go back to the defaults (the language stays)
saved-settings-changed = Changed from the defaults
saved-settings-default = Defaults
saved-none = None
# 並べる時の区切り（前後の空白も字のうち）。
saved-join = {", "}
settings-about = About this screen
about-version = Version of this screen: { $version }
about-server-newer = The server is { $version }. Reload to get the new screen
about-links = External link targets
about-link-unset = Not set
about-docs = Documentation
about-docs-url = https://uraitakahito.github.io/lightboard/en/

# The context menu of a link
link-open = Open in a new tab
link-copy = Copy the URL

# Home
home-services = Upstreams
about-board = Members at work, messages in flight, and who has been waiting how long
about-network = Sessions of each task, who launched or took over from whom, and CI
about-usage = Cost and tokens by model, effort and task
about-four-keys = Deployment frequency, lead time, change failure rate and recovery time
about-pages = Briefs, proposals, results and other pages, and replies still waiting
about-messages = Messages between members, and the exchange of each task
home-up = Connected (version { $version })
home-down = Unreachable ({ $why })
home-unset = Not configured
home-castlist = Session ledger and usage
home-artifact-shelf = Page and file store
home-message-records = Message log
home-four-keys = Four development metrics
home-actions-stopwatch = Waiting and running time of CI
home-licenses = Licenses of the software in this page

# The lightboard server cannot be read
server-unreachable = Cannot reach lightboard
server-returned = lightboard returned { $status }
server-unreadable = Cannot read the answer. Reload the page

# The server refused
errors-host = Only Host 127.0.0.1 or localhost is accepted
errors-origin = Pages in the browser cannot write
errors-screen-only = Files can be uploaded only from this screen
errors-not-found = There is no { $path }
errors-too-slow = Took too long ({ $seconds } s). Wait a moment and reload
errors-too-slow-milliseconds = Took too long ({ $milliseconds } ms). Wait a moment and reload
errors-too-large = The body is limited to { $mebibytes } MiB
errors-unreadable-body = Cannot read the body
errors-internal = lightboard failed inside

# Wrong parameters in the URL
params-unknown = Unknown parameter: { $name } (use { $known })
params-once = Give { $name } only once
params-true = { $name } can only be true
params-days = { $name } is one of { $known }
params-label = Write a label as “key:value” ({ $value })
params-name = Write a name with up to 64 lowercase letters, digits, “.” or “-” ({ $value })
params-time = Cannot read the date and time of { $name ->
    [from] “From”
    [to] “To”
   *[other] { $name }
}. Write it like 2026-11-22 13:00
period-not-after = “To” must be later than “From”
period-too-long = The period can be up to { $days } days
period-starts-later = “From” is in the future

files-folder = Files cannot be placed under this project and key
files-name = The file has no name
files-missing = There is no such file
files-not-image = This file is not a picture

# An upstream cannot be read
upstream-slow = no answer in time
upstream-slow-maybe-placed = no answer in time. The file may have been placed, so check the list of files
upstream-unreachable = cannot connect
upstream-unreadable = unreadable answer
upstream-returned = returned { $status }
upstream-next-page = refused the next page ({ $detail })
upstream-rejected = { $service } refused: { $detail }
upstream-failed = Cannot ask { $service } ({ $why }). Wait a little and reload

# Filters
filters = Filters
filters-all = All
filters-apply = Apply
filters-clear = Clear filters
filters-other = Other labels
filters-other-choices = Known labels
filters-search = Filter by name
filters-choice = { $name } ({ $count ->
    [one] { $count } session
   *[other] { $count } sessions
})

# Period
period-from = Period (from)
period-to = Period (to)
period-from-day = Choose the day of "Period (from)"
period-to-day = Choose the day of "Period (to)"
period-hour = Last hour
period-today = Today
period-yesterday = Yesterday
period-week = Last 7 days
period-month = { $year }-{ $month }
period-month-before = Previous month
period-month-after = Next month
period-weekdays = Su Mo Tu We Th Fr Sa

# Usage
usage-window = Collected period: { $from } to { $to } (Japan time; the period is aligned to the hour)
usage-window-defaulted = . No period was set, so this shows the last { $days } days
usage-helper = { $requests } (cost { $cost })
usage-helper-share = { $requests } (cost { $cost }; { $share } of the total cost)
usage-agent = Subagent: { $name }
usage-trend = Cost over time ({ $hours ->
    [1] per hour
    [24] per day
   *[other] per { $hours } hours
})
usage-trend-value = { $cost } ({ $requests })
usage-trend-about = { $title }. The largest is { $cost }, from { $at }
usage-count-requests = { $count ->
    [one] { $shown } request
   *[other] { $shown } requests
}
usage-per-request-of = { $cost } per request
usage-effort-sessions = { $effort } ({ $count ->
    [one] { $count } session
   *[other] { $count } sessions
})
usage-note-models = Cell shading shows the cell's share of the total cost. Hover over a cell to see the cost per request. Hover over a name with a dotted underline to see what it does.
usage-note-groups = Roles are grouped by the label tpm.role, issues by the label tpm.subject (or tpm.key if missing).
usage-empty = No usage records in this period.
usage-total = Overall
usage-total-note = API requests: the number of requests the CLI running a session (Claude Code or Codex CLI) sent to the AI model, each getting one response back. One instruction takes many requests, so this is far more than the number of instructions. Requests from subagents count too.
usage-models = By model and role
usage-efforts = By effort
usage-roles = By role
usage-contexts = total input tokens by role (main agent)
usage-subjects = By issue
usage-sessions = Sessions
usage-requests = API requests
usage-cost = Cost
usage-per-request-all = Cost per request (main + subagents)
usage-helper-requests = Subagent requests
usage-role-or-agent = Role / agent type
usage-sum = Total
usage-share = Share of total cost
usage-per-request = Per request
usage-role = Role
usage-cli = CLI
usage-cli-unknown = Rows with an unknown CLI: { $rows } (included only in “All”)
usage-effort = Effort
usage-main-requests = Requests (main)
usage-main-cost = Cost (main)
usage-main-per-request = Per request (main)
usage-helper-cost = Subagent cost
usage-median = Median total input tokens
usage-p90 = Top 10%
usage-peak = Max total input tokens
usage-over-requests = Requests ≥ 200k
usage-over-requests-share = Share of requests ≥ 200k
usage-over-cost = Cost of requests ≥ 200k
usage-over-cost-share = Share of cost of requests ≥ 200k
usage-subject = Issue
usage-all-requests = Requests (main + subagents)
usage-all-input = Total input tokens (main + subagents)
usage-all-output = Output tokens (main + subagents)
usage-all-cost = Cost (main + subagents)
usage-all-per-request = Per request (main + subagents)
usage-no-name = (none)
usage-no-about = No description yet
usage-heat-high = Dark: { $high }% or more
usage-heat-mid = Medium: { $low }% to under { $high }%
usage-heat-low = Light: under { $low }%
usage-effort-unread = Could not read the sessions' latest effort. Only effort recorded on the rows is shown.
usage-effort-partial = Rows without a recorded effort are filled in for only the { $sessions } most recently entered sessions (more sessions were active in the period).
usage-cut-rows = There were too many records to read them all (read { $read } rows). The numbers below cover only what was read. Narrow the period.
usage-cut-time = Could not read all records in time (read { $read } rows). The numbers below cover only what was read. Narrow the period.
usage-note-effort = Effort in the role rows is the value recorded on main requests (rows without one fall back to the session's latest value). A session that changed effort counts under each.
usage-note-efforts = Effort is the value recorded on each row of numbers. Rows sent before castlist 6.1.0 and requests without an effort go under “No record”. A session that changed effort counts under each. Total input tokens are input plus cache reads and writes. Codex CLI models (gpt-*) are not in the price table and cost $0, so compare them by tokens.
usage-note-helper-model = A subagent's model is set either by the agent type's own setting or inherited from the main agent that started it. Filter by role to see which role's sessions the subagents belong to.
usage-note-context = total input tokens (median, top 10%, max, requests ≥ 200k) count the main agent's API requests only (subagent requests run in their own short contexts, so they are left out).
usage-note-bands = The median and top 10% are approximations from bands of { $width } (the lower edge of the band the request falls in; "225k–" means at least 225k and under 250k).
usage-note-cost = Cost is an estimate of usage at API prices, not an amount paid.
usage-note-delay = Numbers for running sessions can lag by up to about an hour.
usage-long = Long input surcharge
usage-long-about = Requests over each model's threshold
usage-long-models = By model
usage-long-model = Model
usage-long-terms = Threshold and rate
usage-long-terms-haiku = From 100k, 5× on every item
usage-long-terms-astra = From 272k, 2× input and cache, 1.5× output
usage-long-terms-plain = From { $tokens } (rate unknown)
usage-long-partial = { $extra } (only rows that can be counted)
usage-long-over = Over
usage-long-share = Share
usage-long-extra = Extra
usage-long-straddle = { $count } more may be over
usage-long-near = { $tokens } to go
usage-long-payers = Who paid the extra
usage-long-payer = Agent type @ role, task
usage-long-main = main
usage-long-rest = Others
usage-long-subject = Task { $name }
usage-long-note-cost = Amounts are estimates at API prices, not what is paid (Codex runs within the plan's limits).
usage-long-note-extra = Extra is the cost at surcharge prices minus the cost at normal prices. For older rows without the sender's counts, it is not shown (—) for models whose rate differs by item (gpt-6.3-astra), since the records do not split items.
usage-long-note-straddle = Where a 25k band crosses the threshold, it is unknown whether a request went over (gpt-6.3-astra, 250k–275k).
usage-long-note-bands = Older rows without the sender's counts are approximated from the recorded bands ("over" is decided at band edges, and extra applies the rate to the band's cost).
usage-long-unknown = Models with unknown surcharge (not in the threshold table): { $models }
usage-long-empty = No requests to models with a threshold in this period.

# What the roles and the agent types do
role-tpm = Works with the Product Manager: assigns issues to sessions and relays their messages. There is only one session, but it stays up and runs on every message, so it has many requests.
role-software-engineer = Owns one issue: investigates, proposes, plans, implements and tests. It has the most sessions and runs implementation and tests over long contexts, so its cost tends to be large.
role-staff-engineer = Reviews the plans, proposals and PRs the issue's session asks for and returns a verdict (does not fix). Its effort is high and it reads diffs deeply, so each request tends to cost more.
role-tech-lead = Coordinates an issue that spans several repositories: writes the plan and the agreements between repositories, starts a session per repository, and reviews their plans and PRs.
role-devops-engineer = Builds, deploys and maintains the shared environments (containers, the page store, the screen server and so on). Runs only when asked.
role-sustaining-engineer = Owns one Dependabot PR: checks the time since the release, fixes CI, and asks for the merge.
role-auditor = Examines how the sessions work, with evidence, and makes recommendations to the Product Manager (does not fix or decide). Runs only when the Product Manager starts it.
agent-general-purpose = A catch-all subagent the main agent hands research or multi-step work to. The bigger the task handed over, the bigger the cost.
agent-explore = A read-only subagent that searches files and text and returns where things are, with excerpts. It repeats searches many times, so its requests tend to be many.
agent-plan = A read-only subagent that drafts implementation plans.
agent-web-fetch = A subagent that fetches and reads web pages and returns a summarized answer.
agent-claude-code-guide = A subagent that answers questions about using Claude Code and the Claude API by reading the docs.
agent-statusline-setup = A subagent that configures Claude Code's status line.
agent-audit-reader = A read-only subagent used only when the Auditor collects evidence for a case (the audit-evidence skill).
agent-figure-fixer = A subagent that draws a document figure from the writer's draft and, looking at Archify visual-check captures, adjusts positions only (the figure-fix skill; Haiku).

# Network
network-cost-rows = Too many usage rows to read them all
network-session-none = There is no session { $id }

# Four Keys
four-keys-unset = Set { $name } (where to ask four-keys) to show the four metrics here.
four-keys-window = { $first }–{ $last }: { $from } to { $to } (Japan time; 4 weeks from Monday 00:00 UTC; the current week is in progress)
four-keys-mode-all = Including inferred records.
four-keys-mode-recorded = Showing recorded records only.
four-keys-to-all = Include inferred
four-keys-to-recorded = Show recorded only
four-keys-to-heptascope = Explore by issue in heptascope
four-keys-weeks = Weekly (all repos combined)
four-keys-repos = By repo
four-keys-incidents = Open incidents
four-keys-gaps = Possibly unrecorded
four-keys-synced = Last sync
four-keys-none = None
four-keys-chart = Deployments per week. The largest is { $deployments }, in { $week }
four-keys-key-recorded = Recorded deployments
four-keys-key-inferred = Inferred deployments
four-keys-key-all = Deployments (the inferred part cannot be told apart)
four-keys-week = Week
four-keys-week-current = { $week } (in progress)
four-keys-week-from = { $week } (from { $monday })
four-keys-repo = Repo
four-keys-deployments = Deployments
four-keys-deployments-of = { $deployments } deployments
four-keys-failure-rate = Change failure rate
four-keys-lead-time = Lead time (median)
four-keys-recovery = Time to restore (median)
four-keys-title = Title
four-keys-started = Started
four-keys-gap = Kind
four-keys-version = Version or digest
four-keys-at = Time
four-keys-inferred = { $count } (inferred { $inferred })
four-keys-inferred-short = { $count } (inf. { $inferred })
four-keys-elite = Elite
four-keys-high = High
four-keys-medium = Medium
four-keys-low = Low
four-keys-gap-fix = Fix release deployed without a recorded incident
four-keys-gap-open = Incident open for more than 7 days
four-keys-gap-version = Deployment with an unreadable version
four-keys-synced-at = { $at } ({ $repo })
four-keys-never = Never synced: { $repos }
four-keys-inferred-unread = Cannot show the inferred part: { $why }
four-keys-lead-time-unread = Cannot show the weekly lead time: { $why }
four-keys-cost-unread = Cannot show the weekly cost: { $why }
four-keys-cost-rows = Too many usage rows to read them all (cost of the { $read } rows read)
four-keys-cost-time = Could not read all usage rows in time (cost of the { $read } rows read)
four-keys-note-sum = Weekly numbers are summed over repos. The change failure rate is recomputed as summed failures divided by summed deployments. Time to restore is shown only per repo, because medians cannot be summed.
four-keys-note-lead-time = The weekly lead time is the median lead time of the changes deployed that week (excluding bots).
four-keys-note-cost = Cost is the cost of the usage rows (an estimate at API prices), added to the UTC week of each row’s end time.
four-keys-note-inferred = Inferred: deployments of releases without a restart record, and incidents of fix releases from before recording started. Inferred deployments are the default count minus the recorded-only count.
four-keys-note-levels = Below each per-repo number is the level over the whole window (DORA 2023).
four-keys-note-synced = Last sync is the oldest end time of each repo’s latest change sync (the numbers cover up to this time).

# Durations
under-minute = under 1 min
minutes = { $n } min
hours = { $n } h
days = { $n } d

# Messages
messages-waiting = Undelivered: { $count }
messages-by-task = By task
messages-reset = Remove filters
feed-news = ● { $count } new (go to top)
feed-news-many = ● More than { $count } new (to the top)
messages-empty = No matching messages
messages-end = No older records
messages-key = Key: { $value }
messages-to = Recipient: { $value }
messages-from = Sender: { $value }
messages-q = Search: { $value }
messages-tag-remove = Remove this filter
messages-state = State
messages-project = Project
messages-by-sender = Filter by this sender
messages-by-recipient = Filter by this recipient
messages-to-thread = Show the exchanges of this task
messages-delivered-at = Delivered { $at }
messages-via = Delivered via: { $via }
messages-again = Redelivered: { $count }
messages-unfold = Show all
messages-fold = Fold
messages-find = Search names and text
messages-sifted = { $shown } of the { $all } records read. Press Enter to search all records.
messages-wide = Wide
messages-dense = Dense
messages-copy = Copy
messages-copy-text = Copy the text
state-waiting = Not yet delivered
state-delivered = Delivered
state-undeliverable = Undeliverable
state-expired = Expired
state-carried = Carried by another tool
via-gate = after the gate stopped it
via-wake = woke the session
via-prompt = at human input
via-max-deliveries = exceeded the redelivery limit
via-ttl = expired by TTL
via-closed = the session was closed

# Who holds the ball
holder-pm = CEO
holder-staff = Staff (review)
holder-tpm = TPM
holder-member = Member
status-waiting = Waiting for { $who }
status-idle = Waiting for the next brief
status-done = Done
lasted-days = { $days } d { $hours } h
lasted-hours = { $hours } h { $minutes } min
lasted-minutes = { $minutes ->
    [0] under 1 min
   *[other] { $minutes } min
}

# Time axis
tracks-in = Zoom the time axis in (or scroll with Ctrl or Cmd, or pinch)
tracks-out = Zoom the time axis out
tracks-recent = 24 h
tracks-whole = All
tracks-shapes = Bars are exchanges (outlined: still waiting); ◆ is one-way
tracks-now = now

# Tasks
tasks-status = Status
tasks-project = Project
tasks-listed = List { $project }
tasks-left-out = { $count } tasks in projects not listed
tasks-waiting = All that wait
tasks-find = Find by key or text (/)
tasks-days = { $days } days
tasks-days-note = Older requests are not listed, even if still waiting
tasks-messages = One by one
tasks-others = { $count } more waiting
tasks-count = { $count } messages
tasks-empty = No matching tasks
tasks-partial = Too many records. Only those after { $from } were read
tasks-none = There are no records of the task { $key }

# Names of message headings
kind-brief = Brief
kind-dismiss = Wrap-up
kind-ask-pm = Ask CEO
kind-ask-review = Ask for review
kind-ask-tpm = Ask TPM
kind-ask-devops = Ask DevOps
kind-ask-lead = Ask Tech Lead
kind-done = Result
kind-end = Wrapped up
kind-review = Verdict
kind-answer = Answer
kind-notify = Notice
kind-merged = Merged
kind-doc-fix = Doc fix
kind-incident = Incident
kind-ask-other-tpm = Ask another TPM
kind-notify-other-tpm = Notice to another TPM
kind-ask-director = Ask the Director
kind-director-notify = Answer or notice from the Director
kind-instruct = Instruction from the Director
kind-report-director = Answer or notice to the Director
# The sender and recipient of a message to another project's TPM (both are tpm in the record).
way-tpm-of = { $project } TPM
way-other-tpm = another project's TPM
way-director = Director

# One task
task-find = Find in the text (/)
task-exchanges-only = Exchanges only
task-open-all = Open all
task-fold-all = Fold all
task-to-tasks = All tasks
task-sum = { $messages } messages ・ { $exchanges } exchanges ・ { $singles } one-way
task-projects = Several projects have records of this key:
task-unlinked = { $count } older records have no reply target (shown as one-way, as they cannot be linked to a request)
task-partial = Not all records were read (there are older ones)
task-unsure = This is an old task, so some records of its members may be missing
task-ball = Who held the ball
task-idle = Nobody
task-idle-why = Time with no request waiting for a reply
task-news = ● { $count } new (show)
task-empty = No matching records
task-waiting = Waiting
task-cancelled = Cancelled
task-ended = Ended without a reply
task-settled = (taken as settled)
task-settled-why = This brief itself was not reported as done, but a later brief was
task-moved-on = No known reply (taken as settled)
task-moved-on-why = No reply points to this question, but the asker went on for more than an hour after a note came from the other side. The held-time totals count up to that note
task-left = The member left
task-left-why = There is no record of the wrap-up, but every session of this task's member has ended
task-look = Zoom the time axis here
task-copy-url = Copy the URL of this
task-to-waiting = Show the request that is waiting

# Pages
pages-waiting = Waiting for a reply: { $count }
pages-waits-only = Clear the other filters and show only these
pages-waits-off = Clear this filter
pages-find = Search titles and text (/)
pages-sifted = { $shown } of the { $all } pages read match by title, key, kind and number, role or sender. Press Enter to search the titles and text of all pages.
pages-unreviewed = Could not read the review marks: { $why }
pages-empty = No matching pages
pages-end = No more pages
pages-reply = Reply
pages-verdict = Verdict
pages-sender = Sender
pages-role = Member (role)
pages-workspace = Workspace
pages-kind = Kind
pages-key = Key
pages-find-choice = Search the choices
pages-unfold = Show { $count } more
pages-fold = Fold
pages-body = The selected page
pages-close = ← Only the list
pages-open-tab = Open in a new tab
pages-by-key = Filter by this key
pages-unread = ● Unread
pages-next-unread = Open the next unread ({ $count })
pages-untitled = (no title)
pages-seen = Reviewed:
pages-to-see = To review:
pages-reviews = Reviews:
pages-unconfirmed = Unconfirmed sender
files-heading = Files of this Key: { $count }
files-upload = Upload a file…
files-drop-hint = or drop one on the screen
files-drop = Drop here to upload to { $key }
files-drop-nowhere = Choose one project and one Key in the filters to upload files
files-cut = Only the newest are shown
files-copy = Copy reference
files-copy-hint = Copy the path that pages of the same Key use ({ $path })
files-unread = Cannot read the files: { $why }
upload-title = Upload a file to { $key }
upload-names = { $original } ({ $size }) will be placed as { $name }
upload-extension = This kind cannot be uploaded. Use { $known }
upload-empty = The file is empty
upload-too-big = { $size } is too big. The limit is { $most } a file
upload-reading = Reading…
upload-unreadable = Cannot read the file on this computer
upload-unseen = The contents cannot be shown here. Open the file elsewhere to check it
upload-head = Only the first { $size } is shown. Open the file elsewhere to check the rest
upload-not-yet = The rules of the shelf (types and size) have not been read yet, so nothing can be uploaded now
upload-shrunk = The picture is shown smaller (the original is { $width } × { $height }). Open it elsewhere to check small text
upload-left = Files are uploaded one at a time. Not taken: { $count }
upload-reviewed = I checked that it shows no secrets (tokens, keys, personal data, other people's screens)
upload-send = Upload
upload-sending = Uploading…
upload-other = Choose another file…
upload-cancel = Cancel
upload-failed = Cannot upload: { $why }
upload-check = It may have been placed. Check that it is not among the files, then try again
upload-done = Uploaded. Pages refer to it as { $path }
reply-waiting = Waiting for a reply
reply-answered = Answered
reply-review-waiting = Waiting for review
reply-reviewed = Reviewed
reply-escalated = Escalated
reply-decided = Decided
verdict-approve = Approved
verdict-concerns = Concerns
verdict-reject = Needs changes
verdict-not-assessed = Not assessed

# The network screen
network-total = { $lanes } tasks, { $sessions } sessions, { $edges } links
network-seen = Showing { $counts }
network-window = { $from } to { $to }
network-cost = Cost { $cost }
network-cost-window = Cost from { $from } to { $to } (aligned to whole hours)
network-cost-failed = Cannot read the cost ({ $why }). All tubes have the same width
network-ci-unread = Cannot read the CI records ({ $why })
network-ci-unset = CI records: not configured
network-ci-stopped = CI records: stopped at { $until }
network-ci-never = CI records: collection is stopped
network-ci-no-repos = CI records: no repositories to measure
network-ci-partial = CI records: some repositories have not been read yet
network-ci-resumes = CI records: up to { $until }. Resumes at { $resumes }
network-ci-waiting = CI records: up to { $until }. Collection is waiting
network-ci-until = CI records: up to { $until }
network-ci-repo = { $name }: up to { $until }
network-ci-repo-none = { $name }: not read yet
network-ci-from = Records start at { $since }
network-ci-failing = Repositories that cannot be read: { $repos }
network-ci-truncated = Too many CI runs. Only the newest are drawn
network-unplaced = { $count } sessions belong to no task and are not drawn
network-truncated = Not all sessions could be read. Some are missing
network-empty = No session was active in this period. Widen the period or clear the filters
network-whole = See everything
network-fly = Travel from past to now
network-stop = Stop
network-strip = Time strip
network-busy = Active sessions: { $count }
network-day = Last 24 hours
network-label = Label (key:value)
network-find = Filter by task or name (/)
network-no-record = No record
network-ci = Show CI
network-all = Show all
network-human = Human
network-no-role = No role
network-no-model = No model record
network-present = Active
network-lost = Stopped (inferred)
network-gone = Stopped
network-since = Since { $start } (active)
network-beyond = Since { $start } (still active after { $end })
network-between = { $start } to { $end }
network-hour = Cost of this hour { $cost }
network-sessions = { $count } sessions
network-ci-again = { $name } (attempt { $n })
network-ci-live = Since { $start } (running)
network-ci-seen = Since { $start } (was still running at { $end })
network-ci-limit = Hit the time limit
network-ci-success = Passed
network-ci-failure = Failed
network-ci-cancelled = Cancelled
network-ci-waited = Waited { $minutes } min for a runner (within this period)
network-ci-other = Task { $key } (not in this figure)
network-ci-loose = CI of no known task
network-keys = How to read the figure
network-key-live = Active sessions and tasks
network-key-span = Time present (the color is the role; thicker means a higher cost in that hour, up to $20 an hour)
network-key-launched = Launched (the color is the role of the launcher; sparks flow to active sessions)
network-key-continued = Took over
network-key-ci = CI run
network-key-ci-live = CI still running
network-key-wait = Waiting for a runner
network-key-failed = × is a failed CI run
network-key-ci-loose = CI that belongs to no known task is drawn away from the lanes, at the very bottom
network-key-coin = The coin is the cost of the task in the period (larger is more)
network-key-effort = The dots above a shape are the effort (one is low, five is max)
network-key-hands = Drag to turn, right-drag or Shift-drag to move, scroll to zoom. The left and right keys move along time

# The panel of the item chosen in the network
panel-close = Close
panel-unread = Cannot read ({ $why })
panel-latest = Latest: { $event }
panel-skewed = Clock skew
panel-skewed-about = Some records were sent with a clock that differs from the receiver's
panel-to-task = Task { $key }
panel-messages = Messages
panel-sent = Messages sent
panel-received = Messages received
panel-thread = Exchanges of the task
panel-pages = Pages
panel-setting = Model, effort
panel-setting-now = { $setting } ({ $source }, received { $at })
panel-received-at = Received at: { $at }
panel-entered = First entered
panel-exited = Last exited
panel-registered = Registered
panel-usage = Usage (last 31 days)
panel-spent = Cost { $cost }, { $requests } requests
panel-helpers = { " " }(including { $cost } and { $requests } requests of subagents)
panel-no-usage = No usage record in the last 31 days
panel-usage-cut = Only a part could be read
panel-largest = Peak total input tokens { $tokens }
panel-context-keys = Line: peak total input tokens of each hour (main). Dashed vertical lines: context compactions. Red horizontal line: where the conversation is compacted automatically (the compaction window; it happens a little before it, at about 367k for 400k)
panel-context-keys-unwindowed = Line: peak total input tokens of each hour (main). Dashed vertical lines: context compactions (no compaction line for sessions not known to run on Claude Code)
panel-context-window = Compaction at { $tokens } (set)
panel-context-window-default = Compaction at { $tokens } (default)
panel-helper-context = Subagent peak total input tokens of each hour (rows of models with a surcharge threshold)
panel-long-keys = Yellow dashed line: the long input surcharge threshold (higher prices above it; the label gives the rate). Thick red parts of the line: hours with surcharged requests. Solid red line: the compaction window (compaction happens a little before it)
panel-long-line-haiku = Surcharge from { $tokens } (5×)
panel-long-line-astra = Surcharge from { $tokens } (2× input and cache, 1.5× output)
panel-long-line-plain = Surcharge from { $tokens } (rate unknown)
panel-usage-note = Cost is an estimate: the usage at API prices
panel-to-usage = Usage
panel-context-about = Peak total input tokens of each hour. The largest is { $tokens }
panel-family = Launches and takeovers
panel-ancestors = Launched from
panel-handed = → (handed over) →
panel-children = Launched
panel-before = Took over from
panel-after = Taken over by
panel-alone = None
panel-settings = Model and effort history ({ $count })
panel-events = Events ({ $count })
panel-labels = Labels ({ $count })
panel-ids = IDs
panel-id-key = { " " }(registered)
panel-id-old = { " " }(old value)
panel-at = Time
panel-source = Source
panel-requested = Requested
panel-observed = Observed
panel-mismatch = Observed (differs)
panel-mismatch-about = Differs from the last requested value before it
panel-event = Event
panel-detail = Details
panel-sent-at = Sender's time: { $at } (differs from the receiver's)
panel-start = Start
panel-end = End
panel-cost = Cost in the period
panel-no-lane = This task has no session in this period
panel-task-messages = Messages
panel-no-messages = No record
panel-count = Count
panel-exchanges = Exchanges
panel-waiting = Waiting for a reply
panel-last = Latest
panel-partial = Not all records could be read, so the numbers may be low
panel-members = Sessions ({ $count })
event-entered = Entered
event-reentered = Re-entered
event-forked = Forked
event-compacted = Compacted
event-cleared = Cleared
event-exited = Exited
event-closed = Closed
event-reported-in = Reported in
event-model-unreadable = Model unreadable
event-retracted = Retracted

# Board
board-working = Working for { $lasted }
board-since = Here since { $since }
# 現況の図で、組織の段が在る時に、段の板の右の縁に書く名。
board-tier-director = Director tier
board-tier-tpm = TPM tier
board-members = Members
board-hand = Needs the CEO to act
board-busy = Working right now
board-still = Still for { $lasted }
board-still-told = { $lasted } since the status changed
board-still-unknown = Unknown how long it has been still
board-active = Last tool call: { $at }
board-wait-none = No status recorded
board-wait-work = Working
board-wait-pm = Waiting for the CEO
board-wait-tpm = Waiting for the TPM
board-wait-review = Waiting for review
board-wait-lead = Waiting for the Tech Lead
board-wait-other = Waiting for something else
# The mark for a wait on permission for a CPU-heavy trial (read from the head of roster's text. DevOps decides, so the CEO need not act).
board-permit-asked = Permission: awaiting the answer
board-permit-queue = Permission: waiting in line
board-permit-load = Permission: the host is busy
board-late = { $count } undelivered messages
board-pm = For the CEO to confirm
board-reviews = Review requests
board-director = Requests to the Director
board-tpm = Requests to the TPM
board-tpm-waits = Requests from the TPM
board-standby = Standing by (no rush)
board-standby-short = Standing by for the next brief
board-turns = { $count ->
    [one] { $count } request
   *[other] { $count } requests
}
board-turns-pm = { $count } to confirm
board-routes = Routes taken
board-routes-short = { $count } routes
board-routes-more = { $count } more (not drawn)
board-routes-unreadable = This route started before the list. message-records cannot filter by route (older than 4.2.0, or its version is unreadable), so only the part read in the list is drawn
board-routes-estimated = Lengths marked ≈ are estimates (the relay or answer time is missing, so the send time stands in). Dotted steps too
board-route-steps = { $count } steps
board-routes-failed = Could not read this route that started before the list ({ $why }). Pick it again to retry
board-routes-partial = Could not read all the older steps of this route that started before the list (drawn as far as read)
board-route-closed = closed
board-route-pm = CEO holds
board-route-none = The route id is unreadable
board-open-github = Open { $name } on GitHub
board-asking = Waiting for an answer: { $heading }, { $lasted }
board-tpm-asking = Waiting → { $to }: { $heading }, { $lasted }
board-undelivered = Undelivered messages
board-cut = Showing only some of them
board-flow = Happening now
board-placed = { $page } placed
board-ci = CI (last 3 hours)
board-ci-live = Running
board-ci-repos = Recorded repos: { $repos }
board-ci-unset = actions-stopwatch is not configured
board-ci-numbers = { $live } running, { $failed } failed, { $all } in all
board-done = Finished (last 24 hours)
board-done-numbers = { $merged } PRs merged, { $done } reports, { $reviews } reviews, { $incidents } incidents
board-unread = Could not read { $name }: { $why }
board-nobody = No members are here now
board-members-unread = Could not read the members ({ $why })
board-waiting = Waiting on people
board-fold = Fold { $name }
board-unfold = Open { $name }
board-ci-short = { $live } running, { $failed } failed
board-done-short = { $merged } merged, { $done } reports
