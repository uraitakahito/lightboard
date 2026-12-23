# The text of the screens (English). Has the same keys as ja.ftl.

list-separator = { ", " }
title = { $screen } · lightboard
loading = Loading…
reload = Reload
not-built = This screen is not built yet

# The top bar
nav-home = Home
nav-board = Board
nav-network = Network
nav-usage = Usage
nav-four-keys = Four Keys
nav-messages = Messages
nav-tasks = Tasks
nav-pages = Pages

# The context menu of a link
link-open = Open in a new tab
link-copy = Copy the URL

# Home
home-up = Connected (version { $version })
home-down = Unreachable ({ $why })
home-unset = Not configured
home-castlist = Session ledger and usage
home-artifact-shelf = Page and file store
home-pagetray = Message log
home-four-keys = Four development metrics
home-actions-stopwatch = Waiting and running time of CI

# The lightboard server cannot be read
server-unreachable = Cannot reach lightboard
server-returned = lightboard returned { $status }
server-unreadable = Cannot read the answer. Reload the page

# The server refused
errors-host = Only Host 127.0.0.1 or localhost is accepted
errors-origin = Pages in the browser cannot write
errors-not-found = There is no { $path }
errors-too-slow = Took too long ({ $seconds } s). Wait a moment and reload
errors-too-slow-milliseconds = Took too long ({ $milliseconds } ms). Wait a moment and reload
errors-too-large = The body is limited to { $mebibytes } MiB
errors-unreadable-body = Cannot read the body

# An upstream cannot be read
upstream-slow = no answer in time
upstream-unreachable = cannot connect
upstream-unreadable = unreadable answer
upstream-returned = returned { $status }
