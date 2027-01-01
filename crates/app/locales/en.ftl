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

# Tables
copy-cell = Copy this cell

# The top bar
nav-home = Home
nav-board = Board
nav-network = Timeline
# Where the usage screen moved (token-usage-view). Opens in a new tab.
nav-token-usage-view = Usage ↗
# The screen of the links between issues (local-issues-view). Opens in a new tab.
nav-local-issues-view = Issue links ↗
# The screen of the CPU permits (resource-scheduler-view). Opens in a new tab.
nav-resource-scheduler-view = CPU permits ↗
# The glossary screen (glossary-view). Opens in a new tab.
nav-glossary-view = Glossary ↗
nav-messages = Messages
nav-tasks = Tasks
nav-pages = Pages
nav-settings = Settings
nav-members = Members { $count }
nav-members-about = Members present now (on the Board screen only)
# The state words of an on/off switch.
switch-on = On
switch-off = Off
switch-label = { $name }: { $state }
# The sound switch, shown on the Board only (the switch and words give the state; the hover text says what a click does).

# Settings
settings-back = ← Back (Esc)
settings-browser = Settings are kept in this browser only (another browser opens with the defaults).
settings-sound = Sound
settings-language = Language
settings-look = Look
settings-sound-about = Plays on the Board when something newly waits for HUMAN.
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
settings-repeat = Times
settings-repeat-times = { $count ->
    [1] Once
    [2] Twice
   *[other] { $count } times
}
settings-ring = Play when
settings-ring-pages = A confirmation page newly waits
settings-ring-hands = A hands-on request newly waits
settings-chime = Play a test sound
settings-skin = Skin
settings-skin-standard = Standard
settings-skin-none = A skin is a folder that the person who runs the server puts there (setting LIGHTBOARD_SKINS_DIR). Once there, it shows up here.
settings-skin-note = A skin changes the role colors and shapes, the sign model and the figure mapping together. Choosing a skin that has a figure mapping also sets the figure mapping under "Board" (you can change it afterwards).
settings-skin-unread = { $name } cannot be read: { $why }
settings-skin-ignored = These fields of this skin do not fit, so they are not read and stay standard: { $names }
skin-unread-reserved = "standard" is the name of the standard skin (rename the folder)
skin-unread-no-file = skin.json is missing or cannot be opened
skin-unread-too-large = skin.json is too large (up to 64 KiB)
skin-unread-shape = skin.json is not JSON, or a field has the wrong type
skin-unread-sign-name = "sign" must be the name of a .glb directly in that folder
skin-unread-sign-file = the sign model cannot be read (missing, over 8 MiB, or not a .glb)
skin-unread-total = the models of the skins are over 32 MiB in total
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
settings-board-crown = Director's tier
settings-board-crown-rings = Armillary rings
settings-board-crown-disc = Disc and pillar
settings-board-crown-note = Gold beads on the armillary rings are members at work (past 5, one big bead per 5); lamps on the disc's rim are requests to the Director (older ones turn orange).
settings-board-motes = Specks of finished work
settings-board-motes-off = Hidden
settings-board-motes-faint = Faint
settings-board-motes-standard = Normal
settings-board-motes-bright = Bright
settings-board-motes-note = Brightness of the specks of light above each team's TPM plate (one per item finished in the last 24 hours). The default is Normal. Bright is the brightness up to 1.42.0. Even when Hidden, the Done card still shows its counts and rows.
settings-board-plinth = GitHub plinth
settings-board-plinth-shown = Repos shown
settings-board-plinth-gray = Gray after
settings-board-plinth-hours = { $hours } h
settings-board-plinth-note = Repos shown: only repos whose CI ran or that merged within this span stand on the plinth. Gray after: blocks with no CI attempt within this span turn gray, and arcs, release pillars and merge returns are drawn only for this span (it can't be longer than Repos shown).
settings-board-motion = Beads and glows on the lines follow "Motion" in "Look".
settings-board-rules = Figure mapping
settings-board-rules-note = For each slot of the board figure, choose which field drives it. The screen decides how values become steps, order and colors. The defaults match the figure as it was; changed slots show in a legend at the lower left of the figure.
settings-board-rules-reset = Back to defaults
rules-slot-height = Height (lift)
rules-slot-across = Left to right (team order)
rules-slot-center = Toward the center (island order)
rules-slot-size = Size
rules-slot-color = Color
rules-slot-form = Shape
rules-slot-glow = Brightness
rules-item-role = Role
rules-item-project = Project name
rules-item-task = Task
rules-item-model = Model
rules-item-effort = Effort
rules-item-pace = Pace
rules-item-waiting = Waiting on
rules-item-still = Time stopped
rules-item-age = Time present
rules-item-undelivered = Undelivered messages
rules-item-team-size = Team size
rules-item-island-size = Island size
rules-step-waiting-0 = Not waiting
rules-step-waiting-1 = Review
rules-step-waiting-2 = TPM
rules-step-waiting-3 = HUMAN
rules-step-still-0 = Under 10 min
rules-step-still-1 = 10 min+
rules-step-still-2 = 30 min+
rules-step-still-3 = 60 min+
rules-step-age-0 = Under 1 h
rules-step-age-1 = 1 h+
rules-step-age-2 = 3 h+
rules-step-age-3 = 6 h+
rules-step-undelivered-0 = None
rules-step-undelivered-1 = 1+
rules-step-undelivered-2 = 3+
rules-step-undelivered-3 = 5+
rules-step-pace-0 = Working
rules-step-pace-1 = Other
rules-step-pace-2 = Stuck
rules-step-effort-0 = Up to low
rules-step-effort-1 = medium
rules-step-effort-2 = high
rules-step-effort-3 = xhigh+
rules-legend-bright-waiting = Bright while waiting on an answer
rules-legend-bright-still = Bright from 10 min
rules-legend-bright-undelivered = Bright from 1
rules-legend-size-effort-top = high+
rules-legend-line = { $slot }: { $item }
rules-legend-rest = Lines, name tags and lists keep the role colors
rules-legend-more = { $count } more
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
saved-settings = Settings (sound, language, look, skin, Director's tier, specks of finished work, GitHub plinth, figure mapping)
saved-settings-after = Sound turns on, and volume, times, when to ring, brightness, motion, the Director's tier, the brightness of the specks of finished work, the GitHub plinth's spans and the figure mapping go back to the defaults, and the skin to Standard (the language stays)
saved-settings-changed = Changed from the defaults
saved-settings-default = Defaults
saved-none = None
# 並べる時の区切り（前後の空白も字のうち）。
saved-join = {", "}
settings-about = About this screen
about-version = Version of this screen: { $version }
# 窓の右下の角の透かし（ja・en とも同じ字）。time は描いた時の日本時間（2026-12-30 23:41:07。秒まで）。
version-mark = lightboard { $version } · { $time } JST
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
about-pages = Briefs, proposals, results and other pages, and replies still waiting
about-messages = Messages between members, and the exchange of each task
home-up = Connected (version { $version })
home-down = Unreachable ({ $why })
home-unset = Not configured
home-castlist = Session ledger and usage
home-artifact-shelf = Page and file store
home-message-records = Message log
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
params-days = { $name } is one of { $known }
params-hours = { $name } is one of { $known }
params-label = Write a label as “key:value” ({ $value })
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

# Timeline
network-cost-rows = Too many usage rows to read them all
network-session-none = There is no session { $id }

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
holder-pm = HUMAN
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
kind-ask-pm = Ask HUMAN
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
kind-note = Note
kind-copy = Copy
way-ask-pm = Ask
way-ask-tpm = Ask
way-ask = Ask
way-answer-or-notice = Answer or notice
way-instruct = Instruction

# 現況の飛ぶ光の札（日本語の画面でも英語。宛先の名を書かない。CEO の決め、t-nast confirm-6）
comet-ask = Ask
comet-answer-or-notice = Answer or notice
comet-instruction = Instruction
comet-notice = Notice
comet-brief = Brief
comet-dismiss = Wrap-up
comet-ask-review = Ask for review
comet-done = Result
comet-end = Wrapped up
comet-review = Verdict
comet-answer = Answer
comet-merged = Merged
comet-doc-fix = Doc fix
comet-incident = Incident
comet-note = Note
comet-copy = Copy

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
pages-shrink = Shrinking old images: last shrunk { $at }, { $shrunk } so far ({ $saved } saved), { $pending } waiting now ({ $pendingBytes }; shrinks once over { $threshold })
pages-shrink-never = not yet
pages-shrink-not-stopped = none (looked at all)
pages-shrink-off = Shrinking old images is off (a setting of the store). Last shrunk { $at }, { $pending } waiting now ({ $pendingBytes })
pages-shrink-failed = The last run of shrinking old images failed ({ $failed } images failed; stopped by: { $stopped }). See the store's log. Last shrunk { $at }
pages-shrink-behind = Shrinking old images has not moved for over 2 days: { $pending } waiting ({ $pendingBytes }) is over { $threshold }. Last shrunk { $at }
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

# The timeline screen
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

# The panel of the item chosen on the timeline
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
panel-usage = Usage
panel-to-usage = Open usage ↗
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
board-busy = Working right now
board-still = Still for { $lasted }
board-still-told = { $lasted } since the status changed
board-still-unknown = Unknown how long it has been still
board-wait-work = Working
board-wait-pm = Waiting for HUMAN
board-wait-tpm = Waiting for the TPM
board-wait-review = Waiting for review
board-wait-lead = Waiting for the Tech Lead
board-wait-other = Waiting for something else
# The mark for a wait on permission for a CPU-heavy trial (read from the head of roster's text. DevOps decides, so HUMAN need not act).
board-permit-asked = CPU allocation: awaiting the answer
board-permit-queue = CPU allocation: waiting in line
board-permit-load = CPU allocation: the host is busy
board-late = { $count } undelivered messages
board-pm = For HUMAN to confirm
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
board-ceo-owed = { $count } to confirm
board-ceo-hand = HUMAN to act
board-ceo-line = { $head } · { $what }
board-routes-unreadable = This route started before the list. message-records cannot filter by route (older than 4.2.0, or its version is unreadable), so only the part read in the list is drawn
board-route-none = The route id is unreadable
board-member-none = The member id is unreadable
board-member-gone = This member is not here now
board-member-close = Close
board-member-left = This member has left
board-member-timeline = Open in the timeline
board-member-tasks = Tasks
board-member-tasks-more = { $count } more
board-member-messages = Recent messages
board-member-pages = Recent pages
board-member-empty = None
board-open-github = Open { $name } on GitHub
board-asking = Waiting for an answer: { $heading }, { $lasted }
board-bead-way = { $from } → { $to }
board-bead-via = { $from } → HUMAN (the Director receives it)
board-bead-to-pm = HUMAN
board-bead-to-review = Review
board-bead-to-tpm = TPM
board-bead-to-other-tpm = Another TPM
board-bead-to-director = Director
board-bead-waited = Waiting { $lasted } (since { $since })
board-bead-same = { $count } more on this line
board-bead-open = Open
board-bead-reveal = Show in the list
board-tpm-asking = Waiting → { $to }: { $heading }, { $lasted }
board-undelivered = Undelivered messages
board-cut = Showing only some of them
board-done = Finished (last 24 hours)
board-done-numbers = { $merged } PRs merged, { $done } reports, { $reviews } reviews, { $incidents } incidents
board-unread = Could not read { $name }: { $why }
board-nobody = No members are here now
board-members-unread = Could not read the members ({ $why })
board-model-unread = Cannot read the model ({ $why })
board-model-partial = Parts of the model were not read ({ $count })
board-model-why-large = too large; up to { $most } MiB
board-model-why-not-glb = not a glb (the binary form of glTF 2)
board-model-why-broken = not readable as glTF
board-model-why-empty = no triangles to draw
board-model-skip-buffer = buffer { $n }: points outside the glb (another file or a data: URI), so it is not read
board-model-skip-picture = image { $n }: points outside the glb (another file or a data: URI), so it is not read
board-model-skip-undecoded = image { $n }: cannot be decoded, so it is not used (PNG or JPEG only)
board-model-skip-coordinates = image { $n }: uses a second UV map, so it is not used
board-model-skip-spread = mesh { $n }: the UV map cannot be read, so no image is put on it
board-model-skip-pictures = image { $n }: too many images, so it is not used; up to { $most } in total
board-model-skip-blend = material { $n }: drawn as a cutout instead of translucent
board-model-skip-extension = extension { $name }: drawn without it
board-model-skip-mode = mesh { $n }: shapes other than triangles (points, lines) are not drawn
board-model-skip-shape = mesh { $n }: the shape cannot be read (no positions, wrong value types, or an index past the vertices)
board-model-skip-triangles = mesh { $n }: too many triangles; up to { $most } in total
board-model-skip-values = mesh { $n }: too many values to read (for example, too many nodes placing the same mesh)
board-model-skip-parts = mesh { $n }: too many changes of material; up to { $most } in total
board-model-skip-rig = mesh { $n }: its bones or motion cannot be used, so it is drawn still (wrong value types, or more than { $most } bones)
board-model-skip-motion = part of the motion cannot be read (wrong value types, too many values, or shape keys)
board-model-skip-motions = there are { $n } animations, so only the first is used
board-model-skip-long = the motion is longer than { $most } seconds, so it is not played
board-model-skip-depth = nodes are nested too deep (the rest is not read)
board-model-skip-again = node { $n }: has more than one parent or forms a loop (read only the first time)
board-waiting = Waiting on people
board-fold = Fold { $name }
board-unfold = Open { $name }
board-done-short = { $merged } merged, { $done } reports
board-done-grain = On busy rings, one speck in the graph stands for up to { $per } items

## The GitHub plinth on the board
github-ci-running = CI running
github-ci-failed = CI failed
github-merged = { $count } merged
github-released = Released { $tag }
github-releasing = Releasing { $tag }
github-empty = No repos ran in the last { $hours } h
