# LLP 1197: The Windows host in exact3: direct Win32 carrier, TSF live editing, DirectWrite text, DirectComposition islands, and native MSVC verification

**Type:** RFC
**Status:** Accepted for staged implementation, 2026-12-14
**Systems:** `host/windows/`, `painted/`, `scene/`, `text/`, Windows delivery and verification lanes
**Governs:** `host/windows/`
**Related:** LLP 1197.000 (empirical evidence), LLP 1115, LLP 1115.004, LLP 1172, LLP 1172.001, LLP 1172.004, LLP 1172.006, LLP 1172.014, LLP 1172.015, LLP 1172.023, LLP 1172.023.000, LLP 1172.023.005, LLP 1172.023.006, LLP 1172.025, LLP 1177, LLP 1177.002, LLP 1177.008, LLP 1177.010, LLP 1183, LLP 1185.003, LLP 1185.004, LLP 1186, LLP 1172.017, LLP 1207, LLP 1209.010, LLP 1212.000

## Summary

The [Windows preview](../host/windows/README.md) defaults to the CPU comparison arm. The owner waiver in `rules/DEFERRED.md` (LLP 1207 D8) permits staged host work and checks. The beta platforms stay fixed. Windows joins the release matrix only after the trials and delivery checks in LLP 1209.010 D3 pass.

One `ExactApp` owns shared data. Each window has a session and URL. Use direct Win32, a retained scene and one TSF editor. Prove admission, input, accessibility, text and application behavior on the CPU path. LLP 1197.000 supplies the failure cases. A preview qualifies only the combinations exercised.

The optional D3D11 and DirectComposition tally measures presentation. W1 still requires M3 authorization under LLP 1172.023.006 D7. The workspace lacks the proposed Ink implementation. Direct3D 12 remains deferred.

## 1. Decisions (D1–D7)

### D1. Direct Win32 carrier; no `winit` or `accesskit_winit` in the Windows UI host

`exact3`'s Windows UI host owns its Win32 window class, `CreateWindowExW`, `WndProc`, and message loop directly over `windows` / `windows-sys`. (`exact3`'s standalone `game/native` harness stays governed by `LLP 1183`.)

- **Admission.** Derive capabilities from the selected links. Inspect the entire validated plan, including inactive routes, conditional bodies, application calls and the declared update envelope. Check at bake and again before creating a window or replacing a revision. Name the unsupported feature. Include the [shared repair advice](../engine/core-plan/src/admission_support.rs) for unsupported list layouts in a display plan. The loose-plan preview checks at load and has no update channel.
- **Keyboard focus.** Use the [two Windows focus borders](https://learn.microsoft.com/en-us/windows/apps/develop/input/guidelines-for-visualfeedback)
  for authored faces on a DirectWrite display. Keep the inversion
  of built-in button faces. Inset both strokes so a clipped row
  keeps its outline. Draw a two-DIP outer stroke and a one-DIP
  inner stroke. Use black over white in a light scope and reverse
  them in a dark scope. Preserve the fill and label inside the
  borders. [Check](../host/windows/tests/labels.rs) the rounded
  corners, label pixels and focus change at 96, 120, 144 and 192 DPI.
- **Window title.** Admit one permanent `head` with only a title
  directly under the root view of a display. Use the shared desktop
  title after a successful turn, including a track change while
  minimized. Keep the latest change in the window's mailbox. Post
  once while a change is pending. Release the mailbox before setting
  the caption on the window thread. Use **Exact** for absent, empty,
  null-containing or oversized titles. Limit titles to 4,096 UTF-8
  bytes. [Check a changing Unicode title](../host/windows/tests/desktop/mod.rs).
  Give Chat history a fixed title. Local Chat can show the latest
  request status in fixed words. Keep the title neutral in history,
  review and export. Report a [complete answer](../host/windows/tests/loopback.rs)
  only after the request succeeds, including while minimized. Never
  put message text or a model name in the title.
  In Files show the path within the
  chosen folder. In Sheet flag unsaved changes while at least one
  edit remains applied.
- **Close requests.** With `before-unload`, admit one permanent root
  view listening for `beforeunload`. The [window thread](../host/windows/src/win32/closing.rs)
  flushes pending edits and queues one ordinary close request at a
  time. Leave the window open during composition or a pending save.
  The shared display settles the handler and honors `preventDefault()`
  for that request. Keep clipboard and save operations available after
  a veto. An explicit `close()` from a button or key skips the handler.
  Leave `close(id)` outside this window operation.
  Before exiting, require the native draft revision to match the one
  the app saw. Only the worker waits for this decision. A committed
  session end bypasses the handler and invalidates pending picker results.
  This preview offers no recovery guarantee on shutdown.
  [Sheet](../host/windows/tests/sheet/app.rs) asks before discarding
  applied changes or a nonempty draft that differs from its loaded
  value. Focus **Keep editing**. Withdraw confirmation on an edit.
  Saving a copy leaves the original and the warning unchanged.
- **Application functions.** A packaged display can bind a trusted
  Contract to a window's [source provider](../host/windows/src/lib.rs).
  Reject a reference outside its declared names before opening the
  window. The loose-plan runner links no provider. Only a packaged
  window with the local service grant below can use HTTP. Both paths
  refuse native modules. Use the asynchronous answer and mailbox in
  LLP 1231 D8. The mailbox wakes only its own window. Settle after
  installing the wake to cover an early answer, then on each input
  turn so a full queue cannot strand a reply. A late answer holds
  neither the window nor its input channel open. [Check the idle
  and closed cases](../host/windows/tests/window.rs).
- **TypeScript calls.** Link the [application worker](../host/linux/src/worker.rs)
  only when selected. Reuse LLP 1231.000 D25 and LLP 1208. Verify the
  bundled bytecode against the plan and its native source partition
  before opening the display. Run one interpreter off the engine and
  window threads. Deliver replies with the original request and window.
  A package can bind the native partition on that same serial worker.
  Decode the argument list there and return one value or failure per
  call. Keep each binding and its captured state local to the window.
  [Check missing exports, invalid bytecode, the source partition and
  typed delivery](../host/windows/tests/window.rs).
  Launch Chat and Sheet with one explicit path or show a
  [single-file picker](../host/windows/src/win32/choose.rs) when
  there are no paths. Cancel before starting the worker. Reject
  multiple paths. Use the same snapshot checks for a choice and
  an argument. Reserve multiple selection for apps that accept
  it. Both modes can [read the dialog results](https://learn.microsoft.com/en-us/windows/win32/api/shobjidl_core/nf-shobjidl_core-ifileopendialog-getresults)
  after the dialog succeeds.
  Run the picker and the window in the same single-threaded
  apartment. Closing the dialog must leave the apartment active
  so UI Automation can still reach the editing controls.
  [Check the handoff and final release](../host/windows/tests/desktop/mod.rs).
  In Chat and Sheet wait for the input request to succeed before
  calling the script. On failure offer a manual retry against the
  open snapshot. Preserve the draft and applied edits. Withhold
  copy and export after failed recalculation so a previous result
  cannot stand in for the current edits.
  [Interrupt one request](../host/windows/tests/document/retry.rs)
  and check recovery in both packaged plans.
- **Folder access.** [Files](../apps/files/app.contract) uses an
  embedded plan. [Open the selected directory](../fs/src/documents.rs)
  from a local drive, one component per held parent. Reject reparse
  points throughout the path, including a junction above the selected
  directory. For selected directory documents, request
  [no recall](https://learn.microsoft.com/en-us/windows-hardware/drivers/ddi/ntifs/nf-ntifs-ntcreatefile)
  on file opens. Check each held handle for
  [offline or recall-on-data-access attributes](https://learn.microsoft.com/en-us/windows/win32/fileio/file-attribute-constants)
  before reading or enumerating. Refuse either. Keep the separate
  known-folder policy. [Check](../fs/src/windows_directory.rs)
  a marked file alongside a locally available one.
  Give a worker the directory handle selected at
  launch and a read grant for one [document](../host/windows/files/main.rs).
  Keep paths and handles in the worker. Return display names, sizes,
  kinds and opaque navigation keys. Resolve only the root, current
  directory, parent and folders on the current page for navigation.
  Keep separate keys for regular files. Read contents only for
  **Preview**, **Photos** or explicit text searches. Use the same document grant and directory
  handle. For text, limit the filesystem result to 12 KiB of UTF-8 before
  decoding. Strip one leading byte order mark. Reject control characters
  except tabs and line endings. Render plain text. Expand a successful
  text preview in place. Give its scroll view keyboard focus and
  suspend row navigation. Escape restores the list and reveals the
  selection by key. Keep the text until the preview closes. [Check a
  file that changes during reading](../host/windows/tests/files/folder.rs).
  Close the preview when the filter or selection changes. Retire previous keys on a
  successful page read. **Search folder** submits a term of up
  to 128 UTF-16 units. Match immediate names by lowercase substring
  before sorting and paging. Return the applied term, count and page
  with the rows. Clamp the page if the directory shrinks. Request
  metadata for up to 128 entries. Keep a selection on the
  current page by entry key. Retire it when the listing changes.
  Filter that page in Contract without another directory read.
  For a name listing with more than one page, Ctrl+G can request
  up to 8,192 sorted names from the same directory and submitted
  search. Limit the UTF-8 payload plus four bytes per name to 1 MiB.
  Keep pages available beyond either limit. Issue no entry keys,
  retire none and read no metadata or contents for this list.
  Virtualize and filter the result in Contract. Escape keeps the
  page usable. On selection, find the exact name in a fresh listing
  before paging. Reveal it by its new key without opening it. Show
  an empty selection if the name disappeared. A name identifies
  the current entry only. [Check cancellation, insertion, removal,
  filtering and both bounds](../host/windows/tests/files/folder.rs).
  Show the current name order in the folder bar. Reverse the sorted
  names before paging, including the candidate names for text search.
  Changing order returns to the first page with the current filter
  and search. New folders inherit the current order.
  Paging and refresh keep the submitted term and page filter.
  Opening a folder, Home, Up and **End search** start a read without
  either filter. Keep the text in the editor and label the list as
  unfiltered. The next edit filters the page, even if the read is
  still pending. Enter can submit the retained text for the new folder.
  **Back** requests the previous page and submitted name search using
  the current listing's parent key. Keep at most 32 parent visits in
  Contract. Store the child name, page number, name order, search and
  filter for each step. Keep up to 32 return steps for **Forward**.
  On Back select the exact child folder by its fresh key if visible
  on the restored page. Reveal the row once without moving focus.
  Editing the filter, choosing another row or requesting another
  listing cancels the return. A file of the same name cannot match.
  Offer it only when a folder of that exact name is on the visible
  page. Use the new listing's key. Restore a name search and page in
  either direction. After a content search return to the child's
  first page without reading file contents. Opening a folder directly,
  Up, Home and **End search** clear the forward steps.
  Apply the previous page filter only if it still matches the draft.
  Up discards one visit. Home clears the history. [Return through two
  folders](../host/windows/tests/files/folder.rs) and clamp the page
  after a removal.
  **Find in .md and .txt** searches the contents of immediate files.
  Select matching extensions before sorting. Page the names before
  reading any text. On the worker, apply the same 12 KiB text checks
  as Preview to one file at a time. Never search a partial file.
  Match a literal substring of a single line after lowercasing both
  strings. Show the first matching line number and up to 160 source
  characters. Mark omitted ends. Count hits and skipped entries per
  page and keep Next available on an empty page with more names.
  Only submitting a text search, changing its page or refreshing it
  starts a scan. Preview reopens the selected result.
  Key the results by the lowercase search term. Start a new set
  of matches at the top, keeping the filter editor mounted.
  Match the row highlight by the same key. Filtering changes the row
  number. Hide the selection and its actions while the entry is filtered out.
  Arrow keys move one row. Home and End reveal the first and last
  row on the page.
  Focus **Open** for a folder and **Preview** for a file. Enter and
  the first shortcut menu command open the folder or toggle the file
  preview. Escape closes a preview and keeps the file selected.
  In the page list, extend a selection with Shift and Up, Down,
  Home or End. Ctrl+A selects the current filtered page. Preserve
  native text selection in the filter. Resolve both ends by entry
  key in the same ordered page. Reveal the active end and show the
  selected count and page scope before copying. Clear a range on
  Escape, filter edit, reload, navigation, sorting or mode change.
  A plain arrow or context menu selects a single row again.
  With the packaged clipboard grant, one explicit copy sends only
  the selected display names in list order, one per line. Include
  selected rows outside the viewport. Bind the range button to the
  page revision and endpoints. Refuse the whole list above 21,845
  UTF-16 units including LF separators. Even three UTF-8 bytes per
  unit fit the 64 KiB limit before Windows expands line breaks.
  [Check](../host/windows/tests/files/selection.rs) that a held
  press or an old key cannot copy a changed selection.
  [Check navigation,
  virtualization, shortcuts and stale keys](../host/windows/tests/files/folder.rs).
- **Open a dropped folder.** An embedding with `folder-drop` and
  `Sources::OPEN_FOLDER` can receive a
  [shell drop](https://learn.microsoft.com/en-us/windows/win32/shell/wm-dropfiles).
  Treat a drop as an offer, even from a process on the same desktop.
  [Copy](../host/windows/src/win32/incoming.rs) one absolute drive
  path of up to 512 UTF-16 units. Reject malformed text, controls and
  directional overrides. Release the shell data before asking for
  confirmation. Default to No. Admit one offer per window through
  launch. Leave the loose viewer closed to drops.

  After confirmation, the Files worker opens a local folder through
  the same directory walk as the picker. Pass that directory as the
  standard input handle of a new instance. Use its name only for
  display. Give the new instance its own document grant and entry
  keys. The original session never sees the dropped path. This
  gesture opens a window. It cannot copy, move or delete entries.
- **Secondary press.** Deliver [WM_CONTEXTMENU](https://learn.microsoft.com/en-us/windows/win32/menurc/wm-contextmenu)
  to the displayed control's `contextmenu` handler. Convert signed
  screen coordinates to client pixels. Leave the caption to Windows.
  For a keyboard request use the focused control only if some part
  is visible. Reject stale frames as for a primary press. Do not
  invoke `press` or authorize a clipboard write. Files selects the
  row and shows its actions without opening the folder.
  [Check the two targets at 200%](../host/windows/tests/window.rs).
- **Shortcut actions.** With `shortcut-menu` link the displayed
  control's `contextPopover` to one automatic popover with role
  `menu` in its visit and surface. Resolve that pair before dispatch
  and again after `contextmenu` updates selection. Honor
  `preventDefault()`. Read one to 32 named buttons, each with a
  press action that hides the same popover. A missing target,
  unsupported child, control character in a label or label longer
  than 256 UTF-8 bytes rules out the whole menu.

  Keep at most one [shortcut menu](../host/linux/src/host/shortcut.rs)
  per display. Accept a choice once, from the same presentation.
  Recheck the scene revision, owner, labels, actions and disabled
  states before pressing the chosen button. A new request invalidates
  the old one even when the commands are identical. Files declares
  its actions in Contract. Only a folder enables Open folder.

  Post a snapshot to the window thread after presentation. Anchor
  a keyboard request below the visible portion of the focused control.
  For a pointer use the request point. Show a [Windows shortcut menu](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-trackpopupmenuex)
  without holding a lock during the nested message loop. Use literal
  labels and reserve zero for cancellation. Queue the returned command
  behind earlier input. Drop it on a different frame or lost focus.
  Only a foreground choice can authorize a clipboard write.
  [Inspect the native commands and their labels](../host/windows/tests/desktop/mod.rs).
- **Display shortcuts.** Forward F5, Alt+Left, Alt+Right and Alt+Up to the existing
  [shortcut dispatcher](../host/linux/src/host/typing.rs) with the
  modifiers and repeat bit recorded on receipt. A visible button
  declares the chord in `aria-keyshortcuts`. If no button takes it,
  deliver the key name to `keydown`. For a handler that requests a
  `KeyboardEvent`, preserve Shift, Control, Alt, Meta and repeat.
  Send the arrow name with Alt for Alt+Left and Alt+Right. Only the
  dedicated keys send `BrowserBack` and `BrowserForward` (LLP 1231 D10).
  On the display, map Control with A through Z to a lowercase
  [key name](../host/windows/src/win32/keys.rs). Preserve Shift.
  Leave Control with Alt to Windows for layouts that use AltGr.
  The native editor retains its own input handling.
  Leave other unrecognized
  system keys to the default window procedure. Accept the zero-argument
  `preventDefault()` command handled by the shared display. A keydown
  handler can keep Enter from pressing the focused button or an arrow
  from scrolling. [Require the default when the handler lets the key
  through](../host/windows/tests/window.rs).
- **Active cell.** Allow the four-argument element form of
  `scrollIntoView` on the shared display. Reveal the mounted element
  vertically at the nearest edge. The preview ignores alignment
  and animation options for an element. Accept
  `focus(id)` for a mounted target in the same display. Leave the
  other commands closed. [Sheet](../apps/sheet/app.contract) keeps
  one grid tab stop on the current address so pressing Enter after
  a move cannot select a previously clicked cell. Reveal the row
  by key after a move. Hold Shift to keep the other corner of the
  selection fixed. Ctrl+A selects the table and Escape collapses
  the selection to its active cell.
  Verify that the [last cell and the first cell](../host/windows/tests/sheet/app.rs)
  become visible when their original rows are no longer mounted.
- **Row geometry.** A display can [look up](../engine/core-engine/src/input_scroll.rs)
  a virtualized row by list ID, key and optional enclosing key. Use
  the list index, including estimates for unmeasured rows. Return the
  displayed list node, row top and height. A query cannot move the
  [addressed window or its siblings](../engine/core-plan/src/state/list/revealed_tests.rs).
  The presenter owns the actual scroll offset. On a locally drawn
  display with keyed scrolling, keep the list's measured anchor
  when applying the revision. Rows measured above the reading
  position can move its offset without moving its text. Read the
  settled position before applying new commands. Never send it
  back as another scroll.
  - Select `list-seek` for the seven-argument keyed form of
    `scrollIntoView`. Keep the request in action order on both button
    presses and key events. Resolve its key after applying the revision
    that changes the rows. Use the vertical start, center, end, nearest
    or explicit offset. The preview moves immediately and ignores
    inline alignment. After a seek moves the list, resolve the key
    once more against the measured window. Correct the offset only
    for the same list node and generation. A later scroll on that
    list [cancels the correction](../host/linux/src/host/stage_tests.rs).
    A fixed-height row at its destination needs no further scroll.
- **One picture per preview.** A packaged window can provide a
  [picture preview](../host/windows/src/picture.rs). Files chooses the
  image resource for PNG, JPEG and WebP extensions. Read up to 8 MiB
  on the directory worker. Use the [static decoder](../host/linux/api/src/images.rs)
  with its dimension, pixel and format limits. Scale to a maximum
  edge of 1,024 pixels. Give Contract the oriented dimensions and
  a fresh opaque key. Serialize publications on that worker. Keep at
  most one pending and one mounted full preview, each at most
  4 MiB of RGBA. A reply mounts the key through the ordinary resource
  ticket. Only the matching source can take the pixels. Reuse them
  across repaints and discard them on unmount. A missing key cannot
  start I/O. [Check](../host/windows/tests/files/folder.rs) foreign
  keys, replacement, resizing and dismissal. Reject loose image plans.
- **Thumbnails.** A press on **Photos** requests up to four matching
  pictures in filtered page order, starting with the group containing
  the selected picture. Changing groups issues a fresh request.
  Selecting a tile, scrolling and resizing read no files.
  Left and Right step through pictures on the filtered page across
  group boundaries. With a preview open, request the adjacent preview
  too. Stop at either end without another read. A failed preview
  keeps its place so the next step can open a readable picture.
  In Photos give the preview at least 184 logical pixels and two
  thirds of the shared height when there is room. Resize from the
  mounted picture without another read.
  The directory worker accepts one to four distinct keys. For each,
  use the same grant, size limit and decoder as the full preview.
  Scale to a maximum edge of 192 pixels. A failed read or decode
  leaves an empty source in its original position. Keep its name.
  Retain at most four pending and four mounted thumbnails per window,
  up to 576 KiB per group in addition to the full preview. Reuse the
  [desktop call key](../host/linux/src/answer.rs) to stop between
  reads and check the owner again before publishing. An in-progress
  read or decode can finish. Replacing or closing the group retires
  pending thumbnails. [Check](../host/windows/tests/files/folder.rs)
  cancellation during the first read, partial failure, paging,
  selection and preview while thumbnails remain mounted.
- **Conversation history.** [Chat](../apps/chat/app.contract) and
  Sheet share a [verified document binding](../host/windows/script_file.rs).
  Load one explicitly selected local conversation of at most 1 MiB.
  [Parse](../apps/chat/app.ts) up to 4,096 messages in TypeScript.
  Admit up to eight [embedded images](https://docs.ollama.com/capabilities/vision)
  per message within the file limit. On explicit selection, decode
  standard base64 on the document worker and publish one picture
  through the same preview as Files. Never resolve a path or URL.
  A failed decode leaves the text available. Retire the picture on
  message navigation, filtering or dismissal. Check replacement,
  failure and late replies against the displayed pixels.
  Reject unsupported content before displaying the thread. Keep
  selection, full-message search and reply filtering in Contract.
  Key the results pane by query so the first match stays visible
  on a new search and after clearing the field. Retain the original
  message number and body for each match. Let the reader open
  a match in the full thread by its original number. Keep the
  result position, query and reply filter while the reader moves
  through the thread. Return to the same match. A new query ends
  that visit and selects the first result. Allow clipboard writing
  and text export. Save only the selected body to a new Markdown
  file. Use the original message number in the suggested name.
  Key the detail pane by message number so a new message opens at
  the top. Focus its scroll box on selection and after closing a
  picture. Page Up and Page Down move that pane independently of
  the timeline. Offer Latest in the unfiltered thread. End reveals
  the last message in the current list, including filtered results.
  Offer continuous reading in the unfiltered conversation. Start
  at the selected message. Virtualize the full bodies and show
  image counts without decoding. Page through the focused list,
  including within a single reply taller than the viewport.
  Let Details select a message by its original number and Escape
  restore the starting selection. Editing the search ends reading.
  Opening history cannot issue a network request.
  [Filter at the end of the list](../host/windows/tests/chat/app.rs)
  and verify that the first reply is fully visible. Copy a reply
  and export a match that extends beyond its preview.
- **Local model list.** Build [Local Chat](../apps/local-chat/app.contract)
  separately. Give it no document reader or imported conversation.
  Show the local address before asking for the
  [model list](https://docs.ollama.com/api/tags). A packaged app
  can name one literal HTTP GET on 127.0.0.1 with an explicit port,
  an exact origin grant and a fixed path. Connect issues one bodyless
  GET in the first turn of a press. Recheck the method, URL,
  body and headers at dispatch. Use the desktop read worker and
  session reply ticket from LLP 1231.000 D7. Disable redirects and
  proxies. Limit the body to 8 MiB, connection to five seconds and
  request to fifteen. On window close, shut down that window’s
  connections, including a blocked read. Check closure at the server.
  Treat model names as untrusted text. No retry
  without another press. [Check](../host/windows/tests/loopback.rs)
  the offline start, grant, path, key handler, redirect, size limit
  and retry. The GET and the default local question expect one
  JSON value. Before reading the body, refuse any Content-Type field
  naming NDJSON, JSON sequences or server-sent events. A single
  streamed record can otherwise look like a complete exchange.
- **Taskbar attention for a local question.** A packaged form may
  request one taskbar flash after an explicit choice for this send.
  Capture the boolean consent state on the admitted POST ticket.
  Consume that ticket once. Require a successful terminal HTTP status,
  an accepted delivery and a true completion derive in Contract.
  A fragment, history navigation or title change cannot trigger it.
  [Check](../host/windows/tests/loopback.rs) ordinary and streamed
  replies, cancellation and a second review.
  Require the same minimized interval on the worker and window
  thread. Confirm the window is still minimized and outside the
  foreground. Use [FlashWindowEx](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-flashwindowex)
  with [FLASHW_TRAY](https://learn.microsoft.com/en-us/windows/win32/api/winuser/ns-winuser-flashwinfo)
  and a count of one. Restore and close cancel queued and active
  requests. Keep message text out of the request.
- **Local question.** [LocalForm](../host/windows/chat/local.rs)
  adds one fixed JSON POST path at that same origin. Use the live
  mutation owner from LLP 1172.000 E12. Require its named source,
  exact method and URL, one press, the standard JSON headers and
  a nonempty encoded body of at most 64 KiB. Allow one pending
  operation per window. Keep the GET limits on single replies.
  Let an on-wire single reply finish within the process. Never deliver to
  a retired window. This transient exchange has no durable effect
  guarantee. Keep operations that need a warning across restarts
  on their own path under LLP 1231.000 D16.
  Show the selected model and the draft before asking for confirmation.
  Editing cancels review. Start each review with just the new user
  message. Allow one explicit addition of the last complete exchange
  with the selected model. Show the prior question, assistant reply
  and new question in wire order. Let the user remove the pair again.
  Cap their combined length at 10,000 UTF-16 units to leave space for
  JSON escaping, the model name and the envelope. Keep the 64 KiB
  encoded limit. Never truncate. Capture the reviewed array before
  replacing the question. Returning to the model list or receiving
  an incomplete reply makes the previous pair ineligible.
  On submission, keep the displaced pair in window state only if
  complete and at most 10,000 UTF-16 units. Keep at most eight such
  pairs. Show one in full at a time. In **History** or on Ctrl+H,
  list the earlier pairs in order with a line for each question
  and reply. Selecting one opens the answer. Escape returns to
  the previous selection. Browsing preserves the draft and any
  warning about the latest request. Leave history on review. Never
  take outgoing context from history. Forget it on return to the
  model list or close. Confirm before clearing a conversation or
  closing a window with a draft. Keep the draft on a model switch.
  Keep the two decisions distinct even on a repeated close request.
  An edit withdraws either choice. Neither action sends a message.
  Keep the waiting message in view above a long question. Open
  each answer at its start below a single line of the question.
  Let the reader return to the full question. Give the reading
  pane focus on an explicit switch. Leave draft focus alone
  when a reply arrives. Offer reply actions only while reading it.
  Offer **New message** on the latest complete exchange only while
  the draft still holds the untouched sent question. Hide it during
  review. Clear the native draft with one reversible replacement
  (D2). Preserve the exchange and send nothing.
  Offer separate presses to copy or save the displayed assistant
  text alone. Bind the buttons to the displayed pair so a held press
  cannot cross a change of reply. Exclude pending and incomplete
  replies and the review screen. Require the respective output grant
  in the same packaged manifest. Suggest a fixed Markdown filename.
  Refuse nulls and replies over 20,000 UTF-16 units so the whole
  answer fits the 64 KiB output limit even at three bytes per unit.
  On **Export chat**, preview every retained complete exchange in
  chronological order. Warn when any are missing. Exclude drafts.
  Cancel the preview on edit or model change. Prepare the
  [offline conversation](../apps/local-chat/app.ts) on the verified
  script worker while the preview is open. Keep the GET and POST on
  the loopback carrier. Refuse nulls, messages over 16,384 UTF-16
  units or JSON over 64 KiB. Offer a separate press to save the
  complete preview as plain text in a new JSON file. Never replay it.
  Default to [a single reply](https://docs.ollama.com/api/chat). Accept
  a complete assistant reply as plain text. A failure leaves the
  outcome uncertain. Preserve edits made while waiting. Keep no
  journal and never replay or retry automatically. [Check the body,
  duplicate press, draft and malformed replies](../host/windows/tests/loopback.rs).
- **Live replies.** Offer streaming during Review under LLP 1016.000 D5
  and LLP 1172.000 E14. Keep the choice until another toggle or
  a return to Models. A toggle sends nothing. Show the answer as
  records arrive and allow edits to the next draft. Follow the latest
  streamed reply under LLP 1172.002.001 D4. Keep the same scroll
  through completion. Let the reader scroll away and keep that place.
  Open previous exchanges and single replies at the top. Stop and
  window close disconnect. Use a one-minute idle limit. Require assistant
  records, at most 20,000 UTF-16 units in total, one final `done`
  and a clean end before offering a reply for reuse. Preserve and
  label incomplete text. Exclude it from history, clipboard, files
  and subsequent requests. Check the open socket, interruption,
  malformed data, late records and a return to single replies.
- **Copy a value.** A packaged display can link `copy-text`. Require
  the embedding's `clipboard.write` grant before admitting the
  one-argument `copyText` command. Keep the loose display closed.
  A button press or shortcut can copy on its first committed turn.
  Attach the window's focus interval at input receipt. Reject stale
  targets, repeats and later replies. Queue at most 16 writes of up
  to 64 KiB of UTF-8 each. Drop pending writes on focus loss or close.
  Recheck foreground, visibility and focus on the UI thread before
  writing Unicode text. Grant no read access. Verify [admission and
  order](../host/windows/tests/window.rs) and [copying values and
  formulas](../host/windows/tests/sheet/app.rs). Sheet copies the
  rectangle in reading order with tabs between cells and a newline
  between rows. For a single column with multiple rows and an empty
  last cell, include a final newline. Paste consumes one terminator.
  [Check the last blank and the byte limit](../host/windows/tests/sheet/history.rs).
  Reject nulls at import. Count the UTF-8 bytes including any
  terminator before enabling Copy. A formula can
  expand beyond the limit even when its source fits.
- **Audio.** A packaged display can select `desktop-audio` for the
  built-in audio element. [Admit](../engine/core-plan/src/admission_tests.rs)
  a source, pause state, identifiers and end or error handlers by default.
  Publish a paused track unless playback is explicit. Deliver source
  and pause changes even when [no pixels change](../engine/core-engine/src/terminal_companion/tests/carried.rs).
  Check the mounted node, generation and source before dispatch.
  The presenter also checks the load identity so a late event cannot
  finish a second play of the same track. Keep video, native controls
  and loose plans outside this selection.
  - [Player](../apps/player/app.contract) opens up to 32 local WAV,
    MP3 or MP4 files. At 64 MiB total or less use immutable snapshots.
    Only the window's map resolves a track ID.
    Pass each source to [MediaSource.CreateFromStream](https://learn.microsoft.com/en-us/uwp/api/windows.media.core.mediasource.createfromstream).
    Never interpret a Contract source as a path or URL.
  - Above the snapshot limit ask before streaming the selection.
    Declining exits. Accept at most 64 GiB across local tracks.
    [Open each file](../fs/src/documents.rs) for overlapped reads
    relative to a held parent on a local drive. Refuse reparse points,
    offline entries and competing writers. Allow renames. Keep the
    handles for the window. A handle pins identity without promising
    immutable content. Limit reads to the length at open.
  - Give the decoder a [read-only stream](../host/windows/src/win32/stream.rs)
    with no filename. A [clone](https://learn.microsoft.com/en-us/windows/win32/api/objidl/nf-objidl-istream-clone)
    starts at the same offset and seeks independently. Read in chunks
    of at most 128 KiB. Retire readers on replacement, completion or
    close. [Cancel](https://learn.microsoft.com/en-us/windows/win32/api/ioapiset/nf-ioapiset-cancelioex)
    an outstanding read and wait for it to finish before releasing
    its buffer. [Check](../host/windows/tests/player/stream.rs)
    the snapshot boundary, writer exclusion, rename, seek and release.
  - A selected `.m3u8` document can supply the opening order for
    explicitly chosen tracks. Accept one UTF-8 list up to 64 KiB
    alongside the 32 tracks. Match every entry to an exact selected
    filename once. Refuse partial matches, extras, repeats, names
    with equal uppercase forms, directives and path syntax. Open only
    the original selected paths. Never use playlist text as a file
    path or URL. [Check](../host/windows/tests/player/app.rs)
    unselected siblings, Unicode, extra entries and the track limit.
  - **Play next** moves an existing queue entry immediately after the
    current track. Key the list by track ID. Keep the same media load,
    clock and pause state when the current position changes. Restore
    the opening order by ID. Titles can repeat. [Check](../host/windows/tests/player/app.rs)
    a move from each side of the playing row, automatic advance, media
    keys and restoration while paused. Enable `reorder-steps` (LLP 1215.004 D4)
    to move any track one position with Ctrl+Up or Ctrl+Down on its
    handle. Keep focus on the moved track, reveal it and save the new
    order. Check an old key after a move, a repeated title, completion
    of the same load and travel both ways through all 32 positions.
  - Keep one [MediaPlayer](https://learn.microsoft.com/en-us/uwp/api/windows.media.playback.mediaplayer)
    on a worker for the window. Give the worker the latest committed
    track and a single pending wake. Preserve a load across pause and
    resume. Retire it on replacement, removal or replay after completion.
    Deliver the first completion to the window even while minimized.
    [Check](../host/windows/tests/player/turn.rs) replacement followed by
    replay of the original track and a duplicate completion.
  - With `Sources::MEDIA_VOLUME`, admit `volume` and `muted` on audio and
    video. Clamp volume to 0 through 1. Publish zero while muted and
    preserve the authored level. Send changes even when no pixels
    change. Apply the latest level on the worker before play, resume
    and release of the video mute after the dimension check. Keep the
    load, clock and pause state through level changes. Leave the system
    mixer alone. [Check](../host/windows/tests/player/turn.rs) a mute
    during opening and late validation of a replaced video.
  - A presenter with `Sources::MEDIA_TIME` can also admit `timeupdate`
    and `durationchange` on the selected media elements. Register for
    position and duration changes on the playback session before setting
    the source. Keep the latest whole second and positive duration per
    load. Deliver at most one event per turn, in seconds. Give completion
    priority and discard pending clock values when a load ends.
    Wait for queued input and an active press before repainting the clock.
    While minimized, retain the latest samples without waking the window
    for them. [Player](../apps/player/app.contract) shows the known
    duration at completion and resets the clock on failure, replacement
    or replay.
  - With `slider`, paint a horizontal range from the normalized value
    published in the scene (LLP 1258.001 D1). Keep the captured thumb
    local to the displayed revision and track bounds. Share the track
    geometry with pointer input. Keep one pending motion sample per
    capture. Commit only on release, using its final position. Escape,
    lost capture, replacement or resize cancels the edit. The focused
    control owns unmodified arrows, Home, End, Page Up and Page Down.
    Ignore auto-repeat. Use the engine's form edit path for the step
    and for ordered input and change. [Check a scaled track](../host/windows/tests/window/slider.rs)
    across capture loss, a changed revision and a disabled control.
  - A timed presenter may opt into `Sources::MEDIA_SEEK`. Route each
    committed `fastSeek(id, seconds)` to the unique media element in
    the action's input frame. Require finite seconds, the matching
    load and a positive duration. Clamp to the native duration. Keep
    pause state. Retire pending requests on completion or replacement.
    [MediaPlaybackSession](https://learn.microsoft.com/en-us/uwp/api/windows.media.playback.mediaplaybacksession)
    supplies no request ID on `SeekCompleted`. Allow one outstanding
    seek and queue up to sixteen more in order, including equal targets.
    Discard old positions and pending frames when seeking. Resume
    sampling from the actual landing position. Publish the position
    after the final seek even if it lands on the same whole second.
    Until then suppress earlier position samples. Player holds only
    the most recent additional timeline target for that load. Fail the load on
    overflow, refusal or five seconds without acknowledgment.
  - With audio sources and `Sources::MEDIA_KEYS`, convert
    [WM_APPCOMMAND](https://learn.microsoft.com/en-us/windows/win32/inputdev/wm-appcommand)
    play, pause, play/pause, previous and next into unmodified desktop
    keys. Keep the window and frame identity. Ignore device flags and
    leave other commands to Windows. This registers no global shortcut.
    [Check the full queue](../host/windows/tests/player/app.rs) through
    wraparound, repeated play and pause, and automatic advance. Keep
    the current row visible by its source ID.
    Let Player choose the next track at completion. Stop at the end
    by default. Repeat all wraps to the first entry in the current
    order. To replay the same entry, change the key of the media
    element so the worker retires the finished load. Keep the key
    stable during playback, including a change of repeat mode.
    An error always stops playback.
  - `Sources::SYSTEM_PLAYBACK` also requires audio and media keys.
    After playback starts, attach [system controls](https://learn.microsoft.com/en-us/windows/win32/api/systemmediatransportcontrolsinterop/nf-systemmediatransportcontrolsinterop-isystemmediatransportcontrolsinterop-getforwindow)
    to the window. Other apps on the account can observe playback
    status. Publish only “Player” as the title. Keep the session across
    pause and automatic advance, including a [pause before the next
    decoder opens](../host/windows/tests/player/turn.rs).
    The worker posts its latest result
    without polling. The window thread updates the session outside
    the mailbox lock and retires it on stop, failure or close.
    [Route](../host/windows/src/win32/transport.rs) explicit Play
    and Pause through the window's bounded key queue. A repeated
    request for the current state leaves it unchanged. Leave toggle
    to the window. Panel failure leaves local playback and focused
    controls available.
  - For a wrapping queue with one audio map entry per track and both
    track shortcuts, `Sources::SYSTEM_TRACKS` adds Next and Previous
    to system playback. Require a minimized window and at least two
    entries. While the panel owns these commands, consume their
    window messages so a single press cannot skip twice. Capture
    the current route when registering the callback. [Retire it](../host/windows/tests/player/turn.rs)
    on restore, stop, failure or close, even across coalesced updates.
    Drop a skip if the route has expired at dispatch or the queue is
    full. Keep selection, wrapping and paused state in Contract.
- **Video.** Select `NativeTables::DESKTOP_VIDEO` for a presenter
  that also paints frames. Keep `DESKTOP_AUDIO` closed to video.
  Require `Sources::VIDEO`, the window's file map and the same
  playback bindings as audio. Permit an audio site and a video site
  in separate branches. Mount only one media element at a time.
  Use an MP4 snapshot for video. Reject a mismatched file type.
  Keep the window's picture provider exclusive to the player.
  - Use the [MediaPlayer frame server](https://learn.microsoft.com/en-us/windows/apps/develop/media-playback/play-audio-and-video-with-mediaplayer#use-mediaplayer-in-frame-server-mode).
    Check for video dimensions before enabling sound. Accept positive
    dimensions up to 8,192 pixels per axis and 8,388,608 pixels in all.
    [Copy](../host/windows/src/win32/video.rs) a frame into a hardware
    Direct3D 11 texture and a staging texture at up to 960 by 540
    pixels. Respect row pitch and convert BGRA to the painter's RGBA.
    Avoid readback during minimization or while a frame awaits pickup.
  - Check load identity before copying and again at publication.
    Use the existing wake and picture cache. Fit and clip the picture
    in the committed video box. Keep the last picture through pause.
    Drop pending frames on replacement and reject callbacks from a
    previous load, including replay. [Check](../host/windows/tests/player/app.rs)
    audio to video to audio, pause, painted pixels and late errors.
  - Let Player expand a video into the space used by its queue.
    Keep the video mounted so a paused frame and its playback
    position survive expansion and resize. Move focus to the size
    button when hiding the queue. Keep playback controls reachable.
    Escape restores the playing row. Changing tracks reveals the new
    row. Repeating a track keeps the chosen size.
- **Tabular input.** [Open](../host/windows/sheet/main.rs) one regular
  UTF-8 table of at most 64 KiB at launch. Answer `tableText` from that
  snapshot. Keep the path out of the plan. Compile and check
  [the calculation module](../apps/sheet/app.ts) against both
  Contract sources `calculate` and `sortRows`. At build time, pass the
  native names to the declaration generator and the exported names
  to the bytecode builder. The document worker dispatches only the
  declared snapshot and picture bindings to native code. Limit the
  grid to 512 rows, 26 columns and
  6,144 cells including padding to the widest row.
  A formula can read numbers and cell references, never executable
  code or host services. Selection and formula display stay in Contract.
  - Carry a literal's text once. Only a formula adds a result string,
    always a number or an error. Use the source when that string is
    empty. Keep the byte counts for copying sources and displayed
    values separate. [Check](../host/windows/tests/sheet/app.rs) a
    512-row table with 12 columns through a fill, offscreen copy,
    last-cell formula, paste at the limit and undo.
  - Use the extension to declare comma or tab separation alongside
    the snapshot text. In TypeScript strip one initial byte order mark
    and split records at CRLF, LF or CR. For CSV accept quoted commas,
    doubled quotes, empty fields and a final record separator. Reject
    broken quoting, tabs and embedded line breaks before showing a
    grid. Count the 256 UTF-16 units per cell after decoding. Interpret
    formulas the same way in both formats. Mark CSV imports and offer
    only TSV export. [Compare copied sources with the reopened
    table](../host/windows/tests/sheet/app.rs).
  - Show at most six adjacent columns in the header and each mounted
    row. Use the full address for identity. Arrow keys reveal the
    active cell with the smallest shift. Offer three wider columns
    for longer values and formulas. On a width change, show the
    active column and preserve the range, draft and edit history.
    Change only the view. Browse by five columns in compact mode or
    two in the wider view to keep at least one column in common.
    Let the user return to the active cell. Keep range operations,
    formulas, undo and export in whole-table coordinates. [Check a
    range crossing the visible columns](../host/windows/tests/sheet/app.rs)
    through copy, paste, recalculation, export and reopening.
  - In the grid, Ctrl+Arrow follows the current row or column.
    When both the active and adjacent cells have a source, stop
    at the last contiguous source. Otherwise find the next source
    or stop at the table edge. Use the settled grid without another
    calculation. Shift keeps the original anchor. [Check gaps,
    formula errors and distant rows](../host/windows/tests/sheet/app.rs).
  - Select a whole column by its letter or Ctrl+Space and a whole row
    by its number or Shift+Space in the grid. Keep the other coordinate
    of the active cell, scroll position and draft. Derive the full
    bounds for display, copy and paste without mounting hidden cells.
    Even a single-cell row or column requires a matching paste. Escape
    reveals the active cell. Start the next arrow selection from it.
  - Evaluate `SUM`, `AVERAGE`, `COUNT`, `MIN` and `MAX` over one
    rectangle. Check both corners against the grid before reading.
    Count each visit against the calculation limit. Include zeroes,
    skip labels and blanks and propagate formula errors. With no
    numbers return zero except for `AVERAGE`, which reports division
    by zero. In direct arithmetic an empty cell contributes zero and
    a text cell gives a value error. Align finite decimal entries
    and numeric results to the right. Keep labels, errors and
    formula sources on the left. Switching views changes neither
    the source nor the exported text.
  - Offer to sum two or more selected cells in one column or row.
    Name the destination immediately below or to the right. Require
    empty source text there and an empty draft. Keep fill, copy and
    revision warnings visible. Insert the formula as one undoable
    edit and reveal its cell. [Check both directions and a late
    click after typing](../host/windows/tests/sheet/history.rs).
  - Within one calculation, retain at most one completed summary
    per pair of column endpoints. Reuse it for an equal rectangle
    or extend it down from the same first row. Visit new cells in
    row order. Count each read against the existing budget. Never
    publish a partial result after an error or use a summary to
    cross the reference depth limit. [Check running totals and
    averages](../host/windows/tests/sheet/app.rs) through row 512,
    an edit and undo.
  - Keep a replacement draft in a native textarea. Start at one
    selected cell or fill a selected rectangle of the same shape.
    A selected range starts at its top left in either selection
    direction. Keep the range selected after applying the draft.
    Separate columns with tabs and rows with LF.
    Ignore one final LF. Show the destination of a rectangular paste
    before applying it. Reject uneven rows. Keep **Apply** inside
    the table. Apply the whole rectangle on one explicit command. Preserve
    formulas as entered and clear cells with empty values. Treat one
    paste as one edit for undo and redo. Ignore a paste that matches
    the entire destination. Compare one source row at a time.
    Allow 4,096 UTF-16 units in the draft after newline conversion.
    A column of 512 seven-digit numbers fits with a final newline.
    Keep each cell within 256 units. Check these bounds before
    applying or expanding and again when replaying the edits.
    Keep up to 128 edits in window state. For the first N edits,
    limit the combined replacement text to 32,768 + 256 × N units.
    This leaves room for a full cell in every remaining edit even
    after eight large pastes. Count the stored text after removing
    one terminator. [Check the column, a correction and a new branch
    after undo](../host/windows/tests/sheet/history.rs). Undo and redo
    move through the applied prefix. After undo, a new edit replaces
    the remaining history. The input owns its editing keys while focused.
  - For a rectangular paste starting at one cell and crossing a table
    edge, offer **Expand and apply** beside the destination. Check
    both axes and the padded cell count in Contract and TypeScript.
    Add only the rows and columns needed. Key earlier fills by a
    fixed stride so widening cannot move them. Recalculate with the
    new bounds. [Undo the paste and growth together](../host/windows/tests/sheet/app.rs),
    returning to the starting cell even if the selection has moved.
  - Forward Delete to the display as a key. Keep native editing in
    the input. **Clear** or Delete in Sheet clears the applied sources
    in the whole selection as one edit. Leave the draft and selection
    intact. Skip empty rectangles. Use the existing byte counts to
    detect a selection containing only separators. In TypeScript
    remove earlier fills from the cleared cells. [Check](../host/windows/tests/sheet/app.rs)
    recalculation, undo and redo after clearing a column and undo
    after clearing a filled grid larger than the export limit.
  - **Sort rows** takes two or more cells in one column of a
    formula-free table. Show the full row span, key column and
    endpoint values before asking for a direction. Include every
    column in each record. The user excludes any heading. Keep the
    draft separate. Escape, changing the selection or typing cancels
    the choice. Request orders only during review.
    Compare trimmed decimal literals by sign and digits, then
    compare text in lowercase UTF-16 order. Keep blanks last and
    preserve ties in both directions. Leave source strings intact.
    Store the chosen permutation within the existing edit and text
    budgets. Validate it on replay and resolve deferred fills before
    moving rows. Invalidate from the first affected row. [Check
    precision, offscreen cells, cancellation, undo and replay at
    128 edits](../host/windows/tests/sheet/sort.rs).
  - **Fill down** or Ctrl+D in the grid copies the applied sources
    of the top row through a selection of at least two rows.
    **Fill right** or Ctrl+R copies the left column through at least
    two columns. Keep the draft and selection. Record the rectangle
    and direction as one edit and ignore an immediate repeat. Advance
    relative references by the row or column offset. A dollar sign
    before either coordinate fixes it. Preserve case, spaces and
    literal text. Translate Z to AA on the next step. Such a reference
    remains outside the table and evaluates to `#REF!`.
    Refuse the entire fill before committing if a translated cell
    would exceed 256 UTF-16 units. During replay, carry at most one
    source and offset per cell. Resolve each final expression once
    before calculation. [Check](../host/windows/tests/sheet/app.rs)
    overlapping fills on both axes, a full grid, export, reopening,
    the length limit at Z and undo.
  - Keep every fill in the undo history. During replay of the applied
    prefix, skip a fill if the next fill or clear covers its entire
    rectangle and either clears it or fills in the same direction.
    Intervening pastes supply their own text. A fill in the other
    direction can read the earlier result along its starting edge.
    [Check both directions and undo at 128 edits](../host/windows/tests/sheet/history.rs).
  - In a settled sheet, **Edit** or F2 loads the active cell's source
    into the draft and puts the caret at the end. Require a single
    cell and room for another revision. Preserve a different nonempty
    draft until the user clears or applies it. A native edit revokes
    permission to replace an applied draft. Only **Apply** changes
    the table. [Check](../host/windows/tests/sheet/app.rs) that a
    formula edit recalculates on Apply and undoes in one step.
  - Replay the snapshot and applied edits in TypeScript. Typing
    into the draft issues no calculation. Disable copying while a result
    is pending. [Check](../host/windows/tests/sheet/app.rs) dependent
    references, cycles, undo, redo, formula export, a four-cell paste
    with an empty cell and an edit to F512.
    A window cannot overwrite the original file.
  - On an edit, undo or redo, keep settled rows before both the
    changed range and the first formula. A formula above the range
    can read a changed cell below it. Recalculate every formula in
    the original order under the same read and depth limits.
    Restart at row one on a size change, an error or fewer than two
    reusable rows. Sending one row to save one row breaks even.
    Otherwise pass the last retained row to carry cumulative byte
    counts into the reply. Keep enough rows for the previous view
    while waiting. Join the reply at its first row and export the
    entire table from the replayed sources.
    [Check](../host/windows/tests/sheet/history.rs) reply length, a
    new forward reference after undo and both copy limits at L512.
  - **Save a copy** exports the applied cells as TSV even when the grid
    displays calculated values. Pad each row to the table width. Preserve
    an initial byte order mark in a cell and a final empty row through
    the next import. Count those bytes against the 64 KiB limit.
    [Reopen an edited table](../host/windows/tests/sheet/app.rs), compare
    the exported bytes and check a dependent value. Keep the original
    snapshot and the window's dirty state.
- **Text export.** Link only the four-argument lowering of
  `saveFile(id, text=body, suggestedName=name)` for a packaged display
  that opts in with `fs.write doc:/`. Reject the source-path overload.
  The display delivers at most one snapshot in the first committed turn
  of a press. Require foreground focus at input and at the
  [picker](../host/windows/src/win32/save.rs). Cancel a waiting request
  when focus leaves. Open one owned
  [save dialog](https://learn.microsoft.com/en-us/windows/win32/api/shobjidl_core/ne-shobjidl_core-_fileopendialogoptions)
  on the window thread without creating a test file or offering replacement.
  Require a bare suggestion and a matching final extension of `.md`,
  `.txt`, `.tsv` or `.json`. Stage at most 64 KiB of UTF-8 without nulls
  on the worker and publish only to an absent destination. No path or
  acknowledgment enters the plan. [Check the grant, focus interval,
  duplicate request and competing file](../host/windows/tests/window.rs).
  - A media display can additionally offer `.m3u8` by registering
    [the selected filenames](../host/windows/src/playlist.rs) for
    this window. Require the same complete permutation on export as
    on import. Include only filenames. Keep video, time and seek
    support when enabling text export. Check [a saved queue with
    video](../host/windows/tests/player/app.rs), a missing selection,
    a stale press and an occupied filename.
- **One application owner.** Use LLP 1172.017 E11 and LLP 1212.000 D1. The app owns shared facts and durable writes. Each session owns its router, viewport, focus, capture, scroll offsets, presentation and live edit. Navigation causes zero writes or wakes in another window. Both windows see an app-scoped write within one commit. Close A during a reply and verify that B continues without duplicate work. Keep the preview single-window until these checks pass.
- **Input at acquisition.** Publish the displayed window, revision, target
  identities, clips and physical transform as one immutable result. Capture
  that identity at message receipt. Never retarget queued input to a new
  occupant of the same pixel. Cancel on ambiguous or retired identity.
  Publish the physical transform, offsets, focus, glyph runs and damage
  together with the same scene revision. Window-thread readers never wait
  on the presenter. Until that interface exists, the Windows trial stamps
  messages with a per-window counter and cancels ambiguous input on change.
  A failed present publishes nothing. Each tally presenter keeps one frame
  in flight and queues up to 256 ordinary messages. A display with
  fields reserves additional space for small edits under D2.
  Overflow ends the trial explicitly
  so losing a release cannot leave a button armed. Verify under
  separate 200 ms engine and presenter stalls, including a scroll, DPI change,
  capture loss, resize and focus transfer.
- **Consecutive arrows.** A package may bind plain arrows to one
  collection through a single permanent root key handler. Check that
  listener when opening the plan. Before presenting, sample at most
  two adjacent identical presses from the same window and displayed
  revision. Never wait for the second. Require an idle display with
  no pending request or pointer press. After the first keydown, check
  the queue once before delivering replies it released. A reply's
  wake ahead of the next key ends the pair. Dispatch the second as its own
  keydown only if the first prevented the default and the same enabled
  control retains focus and generation. A field, shortcut, modal,
  deadline, resource delivery, modifier or auto-repeat rules out the
  pair. Preserve any different message with its original identity.
  [Check](../host/windows/tests/files/folder.rs) photo order, focus
  transfer, a competing listener, an immediate read failure, a reversal
  and a stale Enter.
  - A grid may name one persistent focus target for these pairs.
    Its root updates the cursor synchronously in the same collection.
    Under the same checks, also allow Home or End followed by one
    plain arrow. The second key uses the new cursor. Require the
    named target before and after the first step. Keep the second
    key pending with its original revision if the owner changes or a
    request starts. [Check](../host/windows/tests/sheet/history.rs)
    End then Left to K512, focus transfer, shortcuts and a stale Delete.
- **Apartments and thread ownership:**
  - The Win32 UI thread initializes **COM STA (`OleInitialize`)**—required by OLE `RegisterDragDrop`, TSF, and `ICoreWebView2CompositionController`—and owns HWNDs, message dispatch, input, TSF, UIA, and modal loops.
  - The engine runs off the UI thread (`LLP 1172.023` E14), publishing atomic scene revisions (`LLP 1172.023` E13).
  - Presentation runs on a dedicated render/present thread with a bounded handoff (`LLP 1172.023` E14) so Win32 modal loops (`WM_ENTERMENULOOP`, `WM_ENTERSIZEMOVE`, `DoDragDrop`, system dialogs) and synchronous TSF/UIA callbacks never stall frames. Spike W1a resolves Open Question 2 (dedicated present thread vs. UI-thread DirectComposition commit, including live-resize synchronization on `WM_ENTERSIZEMOVE`/`WM_EXITSIZEMOVE` and DirectManipulation thread affinity); if W1a demonstrates that D3D11/DirectComposition commit must stay on the UI thread, the carrier runs a modal-loop timer pump (as `exact2`'s `host/windows/src/modal.rs` does) and explicitly amends `LLP 1172.023` E14.
  - The optional WARP tally waits for input or an armed engine deadline. On the first timed wait it requests an auto-reset event and a high-resolution one-shot timer for that window. A post enters the queue before it signals the event. The engine checks the queue after publishing the event and after each signal, since signals can coalesce. A failed timer request falls back to a channel wait for the time left. The engine checks the clock again before delivering a deadline. An idle window has no periodic wake.
  - For the Win32 tally, sample up to 64 queued wheel turns against the displayed frame (LLP 1231 D11). Never wait for another turn. Keep the first change of point, direction or input kind with its original target identity. A wheel reversal can cross a sampled scroll only if the sole scrollport keeps its node, rectangle, content extent and physical transform. A press from before the scroll cannot activate the new row. An animation, an armed engine deadline or an unshown frame keeps individual dispatch. The bound lets the engine check its clock and present even with a continuous sender. Check the final pixels and the following press against individual dispatch with `cargo test -p exact-windows --test wheel`.
- **Reentrancy, synchronous queries, and FFI panic boundary:**
  - **No borrow across outbound dispatching calls:** Carrier code never holds a mutable borrow of window or session state across any outbound Win32, COM, UIA, TSF, or OLE call that can synchronously dispatch inbound messages or callbacks (`SetWindowPos`, `ShowWindow`, `SetFocus`, `DefWindowProcW`, TSF sink notifications, UIA event raises, `DoDragDrop`).
  - **Synchronous inbound queries vs. deferrable notifications:** Inbound calls that require an immediate return value or synchronous state (`WM_NCCALCSIZE`, `WM_NCHITTEST`, `WM_GETOBJECT` and UIA getters, `ITextStoreACP` getters and `SetText` under lock, `IDropTarget::DragOver`) read published immutable scene state or the window-thread live editing store without waiting on the engine. Deferrable notifications (focus/display changes, timers, post-lock sink updates) enqueue for deterministic drain after the active turn returns.
  - **FFI boundary law:** Release builds compile with `panic = "abort"` (`Cargo.toml`), so Rust unwinding never crosses an `extern "system"` Win32/COM boundary in shipped binaries. Debug and test builds catch panics at `extern "system"` entry points, logging the violation and returning a safe Win32/COM error code (`E_FAIL` / default proc) so fault-injection tests fail cleanly without tearing down the harness.
  - When the [engine worker](../host/windows/src/win32.rs) catches a panic,
    it posts the stop message before the window thread joins it. Keep
    `RefUnwindSafe` on the shared page cache so the compiler can check
    this boundary even when the plan uses paged bytecode. [Read a shared
    plan](../plan/tests/format/paged.rs) inside `catch_unwind` and check
    that the pool stays paged.
- **What the carrier owns directly:**
  1. Top-level windows, owned top-level popups that extend outside parent bounds, non-activating/borderless/topmost/click-through utility overlays (`LLP 1185.003` D5), multi-window sessions (`LLP 1172.017`), and acrylic tray flyouts from one windowing primitive.
  2. **Session-end and Restart Manager protocol:** `WM_QUERYENDSESSION` answers synchronously without waiting on an arbitrary engine turn—evaluating any close-veto predicate (`exact2` wires `beforeunload`; `exact3` declares whether a host close-veto hook carries forward) and never blocking `ENDSESSION_CRITICAL`. Whenever `WM_QUERYENDSESSION` vetoes shutdown (`return 0`), the carrier registers a localized reason with `ShutdownBlockReasonCreate` and clears it via `ShutdownBlockReasonDestroy` when the veto resolves or shutdown cancels. `WM_ENDSESSION` with `wparam == FALSE` cancels shutdown cleanly and restores normal state. `WM_ENDSESSION` with `wparam != 0` releases any window borrow before touching window state, runs the bounded durable flush and orderly teardown **to completion before `WM_ENDSESSION` returns** on standard logoff/shutdown (keeping the window with a block reason while flushing so Windows does not terminate a windowless process early), and exits the message loop cleanly on `ENDSESSION_CLOSEAPP` for Restart Manager.
  3. `WM_NCCALCSIZE`, `DwmDefWindowProc`, and `WM_NCHITTEST` (`HTCAPTION`, `HTMAXBUTTON`) for integrated title bars and Snap Layouts when opted in.
  4. `WM_POINTERDOWN`/`UPDATE`/`UP`/`CAPTURECHANGED` with `GetPointerInfoHistory` native timestamps, plus DirectManipulation (`IDirectManipulationManager`) for precision touchpad and touch inertia (wheel input stays handled separately on `WM_MOUSEWHEEL`/`WM_MOUSEHWHEEL`). Because `IDirectManipulationViewport::SetContact` transfers a contact away from the `WM_POINTER` stream, W1a reconciles pointer-history flick velocity measurement with DirectManipulation contact handoff.
  5. `WM_GETOBJECT` wired directly into the UI Automation provider (`D5`) with zero window subclassing.
  6. `WM_DPICHANGED`, `WM_DISPLAYCHANGE`, `WM_WTSSESSION_CHANGE` (RDP connect/disconnect and GPU recovery), `WM_SETTINGCHANGE`, `WM_SYSCOLORCHANGE`, `WM_THEMECHANGED`, `WM_INPUTLANGCHANGE`, `WM_TIMECHANGE`, `WM_POWERBROADCAST`, `WM_MOUSEACTIVATE`, plus reachability-generated optional rows (P9) for `WM_HOTKEY`, `TaskbarCreated` (re-registering the tray icon after Explorer restarts), and OLE `IDropTarget` / `DoDragDrop` in one dispatch table, with explicit resource-destruction order on `WM_NCDESTROY`.
- **Client geometry in the Windows trial.** Start with a 640 × 480 client area in
  96-DPI units. Add the nonclient frame at the window's DPI. On
  [`WM_DPICHANGED`](https://learn.microsoft.com/en-us/windows/win32/hidpi/wm-dpichanged)
  use the suggested rectangle and read the resulting client size even when no
  `WM_SIZE` arrives. Round the layout extent to the nearest whole unit, at
  least one per nonempty axis. Mouse and wheel targeting invert the
  transform of the last successful presentation. On a physical size
  change alone the bitmap preview stretches its last frame or command
  batch to the full client. The DirectWrite preview repaints the same
  logical layout at the new resolution (D3). A duplicate size and DPI
  produce zero presents. Check these cases at 96, 120, 144 and 192 DPI with
  `cargo test -p exact-windows`.
- **Ceilings (`LLP 1177.010`):** Under **1,200 lines** for the core HWND/WndProc/dispatch/lifecycle carrier. Each companion adapter (input/TSF, UIA, DirectComposition, tray/shell, file-drop) gets its own explicit line ceiling fixed at Windows trial W1/W2 entry so complexity cannot migrate silently out of the core carrier, and assembled host size is tracked beside `LLP 1177.008`'s M3 census.

### D2. One Windows text-editing architecture: window-thread live editing store + Windows TSF (`ITextStoreACP`)

The first W2 check connects [a Contract note](../host/windows/tests/edit.contract)
to the [window-thread store](../host/windows/editor/src/lib.rs) through a
dedicated desktop test. The runner team owns this stage under the Windows
waiver of 2026-12-14. The display-only runner still refuses fields.
Use the separate line ceilings in [pieces.toml](../pieces.toml) for
the carrier, editor, password adapter and form. Charge the store, TSF
binding, input scopes, history, navigation and DirectWrite viewport
to `host/windows/editor`.

Link the [native field control](../host/windows/src/field/control.rs)
through the carrier's optional `fields` feature. Share the implementation
of text services, clipboard transfer and accessibility across windows.
Each mounted field owns its draft and pending inputs.
The [form](../host/windows/form/src/desktop.rs) supplies focus traversal,
scrolling, document search and ordered event delivery through `FieldHost`.
The mount supplies its initial text and line renderer once. A frame
can resize a retained field without replacing that draft. Linking the
control alone cannot admit a text input in a supplied display plan.

A packaged display with its own field presenter can select
`Sources::SINGLE_INPUT`. Admit one permanent, labeled input or textarea
outside scroll areas and conditional or repeated rows. Give it a
constant initial string and a maximum of 1 to 4,096 UTF-16 units.
Use the [form rules](../host/windows/src/field/admit.rs) for properties
and the assignment. Only its input action may write the slot.
In a packaged display the assignment can precede literal writes to
other transient state. Accept only number, string and boolean literals.
Reject a transformed input, another write to the field, a computed
value or a persisted target. A search can then reset its cursor
in the same action without replacing the editor. When the assignment
fails admission, name the bound state. Explain that in a display the
direct assignment must come first.

Allow a keyed change task in that display to reveal a row after a
resource settles. Accept one `scrollIntoView` command with string or
number literals, omitted arguments and direct reads of slots or derives.
Reject other instructions and calls to the input action. This keeps
focus, state and the task's trigger unchanged. [Check](../host/windows/tests/files/folder.rs)
the visible row after a sibling disappears, the next arrow, a filter
edit during loading and the rejected actions.

Take the field and frame number from `Display::input_face` after
presentation. Capture splices with that window's `Targets::edit`.
An edit can cross a frame that changes the list. Require the same
window, field generation and next draft revision. Reject a split
surrogate, null character, carriage return or overflow before changing
the value. Admit LF only in a textarea. Normalize pasted line endings
in the native control. [Check row breaks and tabs](../host/windows/tests/window.rs)
across edits from the same frame. While the
field has focus, send only Tab traversal through desktop key handling.

Use [one ordered queue](../host/windows/src/win32/input.rs) per display
with fields. Reserve 4,096 places for edits outside composition that
insert at most four UTF-8 bytes. A burst filling the largest empty field
one character at a time then leaves all 256 ordinary places available.
Charge composition and larger edits to ordinary input. Keep both
limits independent across windows. Return a place on removal or
failed submission. [Check](../host/windows/tests/alarm.rs) ordering,
overflow, concurrent producers and recovery of each place.

Outside animation, sample up to eight consecutive plain edits already
queued for one window, field generation, displayed frame and draft
base. Require consecutive revisions. Run each input action in order.
The engine can defer intermediate frames behind its first unshown
revision. Stop sampling on composition, a pending deadline or request,
or any other message. Keep the next message with its original target
and frame. [Check the final text and reject a stale press](../host/windows/tests/window.rs)
before accepting a fresh press.

An optional single-line `submit` action takes no arguments and cannot
write the draft. On plain Enter outside composition, flush the edits
then post `Targets::submit` in order. Skip key repeats. Require the
same window and permanently mounted field, a displayed frame, current
focus and the exact accepted draft revision. A newer list frame may
have arrived while typing. Keep the [host](../host/linux/src/host.rs)
checks for enabled and inert state. Grant no button privileges.
In Files both Enter and **Search folder** request names. Ignore a
pending read or an unchanged name search.
[Filter a virtual list](../host/windows/tests/window.rs) with two edits
from the same displayed frame and check the results after each.

For a single editable field, `range-text` opts into `setRangeText`
(LLP 1258.001 D3). Resolve one unique ID in
the projected scene. The action can request one replacement and
cannot also request focus. Pass the last accepted draft revision
to the window thread with the field placement. Discard a request
for an older draft, a busy store or a composition. Clamp explicit
UTF-16 offsets to the text length. Reject reversed ranges, split
surrogates, unsupported line breaks and overlong results before
changing selection. Focus on success. Publish changed text once
through the input action. The command and its selection form
[one undo step](../host/windows/editor/tests/history.rs).
Outside the editor, send Ctrl+F through desktop key handling. Files
and Chat request focus in Contract. Reserve space beside Chat's field
for the match count. [Check its bounds](../host/windows/tests/chat/app.rs)
with no query and with zero, one and multiple matches. This keeps
the old child rectangle from covering text in a new frame.

The [Windows presenter](../host/windows/src/win32/entry.rs) publishes
the latest field bounds and focus after a successful frame. Drop the
mailbox lock before any window call. Mount one child control, resize
it in physical pixels and retain its draft. Offer keys to the text
service first. Tab leaves the editor in display order. A pointer
press in the parent returns focus to the display. The field can
transfer selected text independently of a button's copy grant.

The store uses a line-indexed rope. Locate UTF-16 positions by tree descent.
Copy only the requested units on reads. A replacement publishes at most one
splice containing exactly the replaced range and inserted text. An identical
replacement publishes none. Verify one-unit changes on 2,048 and 16,384
lines of 64 bytes each. A whole authored value can require a full comparison.
The test consumer reconstructs values for the existing Contract input event.
Each event can contain the entire field. The shared display keeps only
the newest engine turn between edits, even while a frame waits for
presentation ([LLP 1231 D2](1231-linux-host-on-the-flipper-one-panel.rfc.md)).
The editor owns Undo independently of the engine journal.

For arrows and deletion, [walk back from the caret](../host/windows/editor/src/lib.rs)
to a grapheme boundary independent of earlier text (LLP 1186 §5.2).
Stop at the hard line start if necessary. Replay the shared forward rules
from that boundary. Compare both directions with a walk from the start
at every scalar boundary in a mixed-script sample. Time both neighbors
near the end of 2,048, 65,536 and 1,048,576 UTF-16 units in
[the store](../host/windows/editor/tests/document.rs). Separately time
100 [arrow moves](../host/windows/tests/multiline/bidi.rs) through
`GdiFlush` on the laid-out paragraphs below. Require the expected caret
and no new layouts on every move.

In a host edit, insertion or deletion can join characters on opposite
sides of the splice. Keep the reported change limited to the splice.
If the caret now falls inside a grapheme, move it to the end of that
grapheme before [recording history](../host/windows/editor/tests/history.rs)
or [drawing the private field](../host/windows/password/tests/password.rs).
Leave selection to the text service during a write lock or composition.

An identical replacement still places the caret at the end of the
range. End the current undo group and forget the column saved for
vertical movement. Keep Redo and leave tracked text ranges intact.
[Set the same value](../host/windows/editor/tests/tsf.rs) between
two Backspaces at different positions. Undo each separately and
check the range between them. In a [text service write](../host/windows/tests/multiline/reflow/composition.rs),
replace 京 with itself. The next Down Arrow must follow the new caret.

A text service can set the final selection after replacing text or
ending composition. At the end of its write lock, save the range and
active end for Redo on the last edit committed in that lock. A service
can commit text it composed in an earlier lock without rewriting it.
[Keep earlier undo steps intact](../host/windows/editor/tests/tsf.rs).
A later move or rejected composition leaves Redo intact.
[Replace 京 with 東京](../host/windows/tests/multiline/reflow/composition.rs)
in a wrapped note. Select both characters backwards and move away.
Undo and redo the replacement. Shift+Right should leave 京 selected.

A text service can replace just the base of an accented letter and
leave the caret between the base and the accent. Keep that position
until the next host edit. With no active composition, insert after
the whole grapheme. Backspace and Delete both remove that grapheme.
Word deletion starts at the edge that includes it. Honor an explicit
selection as given. [Check both directions](../host/windows/editor/tests/document.rs)
inside joined emoji, accents, flags, conjuncts and CRLF. A refused
edit preserves the caret. [Undo](../host/windows/editor/tests/tsf.rs)
restores the service's text and position.

Export the [store](../host/windows/editor/src/tsf.rs) for Rust callers.
Keep the generated COM callback type private. Its raw pointer arguments
depend on the buffer and lifetime guarantees of the text service.
Check that an external Rust caller cannot import the implementation.
Use the [TSF document lock protocol](https://learn.microsoft.com/en-us/windows/win32/tsf/document-locks).
A TSF write returns its change directly. Only a host change calls
[OnTextChange](https://learn.microsoft.com/en-us/windows/win32/api/textstor/nf-textstor-itextstoreacpsink-ontextchange).

For [InsertTextAtSelection](https://learn.microsoft.com/en-us/windows/win32/api/textstor/nf-textstor-itextstoreacp-inserttextatselection)
with `TS_IAS_QUERYONLY`, check the proposed text under a read lock.
Apply the same rules as a write. Reject unpaired surrogates in either
field and CR or LF in a single-line field. Leave the text, selection
and Redo untouched. [Replace the second letter of ab](../host/windows/editor/tests/tsf.rs)
with an emoji, a CRLF in a textarea and an empty string. Compare each
query with the write and check Undo and Redo. In a TSF edit session
during conversion, allow an emoji past the limit but refuse CR.
Check the length again when the composition ends.

For adjacent appends at the end of a multiline field, report one UTF-16
range and one selection change to TSF per redraw. This reduces the work
Windows does after a long burst. Keep the individual app edits, live
ranges, undo grouping and automation events. Require a collapsed caret
and no composition. Report before drawing or handling a reentrant field
message, including focus loss. End the group on navigation, deletion,
history replay or a selection request.

Follow [RequestLock](https://learn.microsoft.com/en-us/windows/win32/api/textstor/nf-textstor-itextstoreacp-requestlock)
while a change awaits delivery. Refuse synchronous access and remember
the strongest asynchronous request. Report the change outside the lock
request. Grant the outstanding access once, unless the sink disconnects
or a synchronous grant succeeds during notification.
[Check](../host/windows/editor/tests/tsf.rs) the callback order, a failed
synchronous read, a deferred write, a disconnected sink, a refused
character and an interrupted group.

Use the same [DirectWrite layouts](../host/windows/editor/src/tsf/viewport.rs)
for pixels, pointer hits, caret movement and text service queries. Keep one
unwrapped layout for a single-line field. Preserve horizontal scroll as
long as the caret fits. When the line shrinks, remove excess space at
the right, including trailing spaces. Get the rightmost cluster with
[`HitTestPoint`](https://learn.microsoft.com/en-us/windows/win32/api/dwrite/nf-dwrite-idwritetextlayout-hittestpoint)
past the visual edge. At the base level, use the end caret to set the
limit. Adding the last cluster's width to its left edge can round
differently and move a text service rectangle by one pixel on resize.
At an embedded level, use the cluster's right edge. The last logical
character can be elsewhere in a bidi line.
On Windows x64 build 26300, the width from `GetMetrics` fell 234 pixels
short of the last caret on a 65,524-unit English line at 144 DPI.

Far along an unwrapped line, a point can fall outside the rectangle
that DirectWrite returns for it. For an inside hit strictly beyond
either horizontal edge, [search toward the point](../host/windows/editor/src/tsf/viewport/runs.rs).
Start just past the whole cluster, in logical order for its bidi
level. Double the distance in UTF-16 units until the search passes
the point or leaves the row or level, then bisect. Accept only a
[cluster](https://learn.microsoft.com/en-us/windows/win32/api/dwrite/nf-dwrite-idwritetextlayout-hittesttextposition)
on the original row and level that contains the queried offset and
the point, including either horizontal edge. A point exactly between
two letters must still reach the shared caret. Use the midpoint and
direction to decide the trailing side. Keep the original answer if
the search finds no such cluster.

[Check both halves and edges](../host/windows/editor/tests/shaping/reference.rs)
of clusters after English prefixes of 65,536, 131,072 and 1,048,576
units. Include combining marks and supplementary characters.
[Check TSF and clicks](../host/windows/tests/multiline/reflow/jumps.rs)
around six accented letters in a scrolled field. Also check both arrow
directions across the last 16 letters typed before an emoji.

On Windows 11 x64, double the prefix from 32,768 through 1,048,576
units at 96, 120, 144 and 192 DPI. For 13 samples including accents,
flags and right-to-left text, query each cluster at its edges and
three rounded quarter positions. Windows classified nine of 24,480
points as outside. Of the 24,471 inside, 2,696 fell outside the box
returned with a single-unit neighbor check. The search left zero
such misses. Requiring a strict interior left 1,174.

[Check the caret and a visible TSF glyph](../host/windows/tests/multiline/reflow.rs)
while moving left from the right edge, then narrow and widen the field.
Include a final Hebrew run at 144 DPI. Repeat with a 65,525-unit English
line ending in spaces at 96, 120, 144 and 192 DPI. Test Home, End and a
short replacement.

A width change moves the edges of a single-line field. Its leading
alignment and [unwrapped text](https://learn.microsoft.com/en-us/windows/win32/api/dwrite/ne-dwrite-dwrite_word_wrapping)
let the same glyphs scroll under the new clip. Keep the horizontal
offset while the caret fits and the line still fills the field.
Recompute the caret, scroll limits, selection ink and text service
bounds. A DPI change still requires a new layout.

At 96 and 144 DPI [resize a line](../host/windows/tests/multiline/reflow.rs)
of 65,542 UTF-16 units before consuming the worker reply. Require that
reply on the next paint. Alternate widths of 406 and 220 pixels 24
times with no new layouts. Check the system caret and text service
hit each time. Compare the selected tail with a fresh layout at 220
pixels. For timing, discard four changes and report observations 10
and 19 of the remaining 20 through `GdiFlush`.

For the multiline comparison,
start at the active selection end or the top visible paragraph when
scrolling. Shape each visible paragraph in full. Keep one row of
neighboring text on either side when available. Match
unchanged paragraphs by position from either end of the file. If a
long paragraph moved or was copied, also look for its complete text
in the current and saved views. Check text and decorations before reuse.
Recompute UTF-16 offsets after each splice. Retain the visual side
of a soft wrap for the caret and preserve the preferred column through
short lines. Clip text extents to the field.

For [line movement](../host/windows/editor/src/tsf/span.rs), use
the same paragraph layout for UI Automation and the keyboard. On the
first line query, read its
[DirectWrite line lengths](https://learn.microsoft.com/en-us/windows/win32/api/dwrite/nf-dwrite-idwritetextlayout-getlinemetrics).
Keep one 32-bit UTF-16 offset per internal row boundary. Measure from
the start of the paragraph so an edit above it can move all its rows
without invalidating its breaks. Read the final boundary from the
current document, including any LF or CRLF. Count a terminal separator
only once even when DirectWrite reports an empty row after it.

At a shared edge, move into the next row going forward and the previous
row going back. Look up the requested row by index before crossing to
another paragraph. Preserve a nonempty final range on a forward move.
Outside the painted view, and while a newer revision awaits paint, only
the document's hard breaks are available.

[Compare the range endpoints](../host/windows/tests/multiline.rs)
with text service rectangles after moving a paragraph, shortening its
line ending and resizing the field. In an optimized build, wrap 4,096
copies of `Latin עברית كتب ` at 144 DIPs and 96 DPI. Walk all rows
forward and back. After one warmup take the median of five round trips
per method. Require single steps to cost less than eight
times as much as the same number of paragraph steps, and two bulk
requests to take less than a quarter of the time for single steps.

On Windows 11 x64 build 26300, visiting all 4,096 rows in both directions
took 32.93 ms with repeated line queries, 2.81 ms with saved offsets
and 1.2 µs for two bulk requests. The offsets occupied 16,380 bytes
before allocation overhead. These are text store times. They exclude
the first query, calls across processes, layout and presentation.

For a wrapped range of at least 1,024 UTF-16 units in one paragraph,
[limit the rectangle query](../host/windows/editor/src/tsf/viewport/runs.rs)
on the full layout. Probe two line heights above and below the field
where the paragraph extends that far. A hit at the left edge can fall
inside a bidirectional row. Keep the cluster at each hit so a partial
row at either edge of the field keeps all its runs. Query the original
range on probe failure. Report clipping to TSF even when the entire
range is outside the field. Use the same runs for selection paint,
composition marks and UI Automation.

[Compare visible runs](../host/windows/editor/tests/shaping/reference.rs)
with the full query at four scales, including partial rows, mixed
directions, isolates, emoji and line separators. [Select](../host/windows/tests/multiline/reflow/jumps.rs)
65,536 units at the top, middle and end of a note. Match the pixels,
visible text and rectangles of a shorter selection covering the same
rows. In the middle, time 21 requests for visible spans, document
rectangles and selection bounds. Report observations 11 and 20 in
ascending order.

Give the [live store](../host/windows/editor/src/tsf.rs) a text scale
independent of monitor DPI. Scale the DirectWrite font, baseline and
line spacing together. Changing scale retires screen coordinates,
saved layouts and pending paragraph measurements. Preserve the
document, selection, composition and undo groups. Use the same scale
for hints and for each new password mask.

In a multiline form, subtract the two 10 DIP insets from the field's
logical width. Add the [line fit allowance](../layout/unit/src/lib.rs)
before scaling the result for DirectWrite. Use that width for both the
immediate layout and the worker. A width change retires the old geometry
even if both clips round to the same rectangle. Use the physical bounds
for clipping. Rounding the width before layout can move a word and
change the insertion made after Home.

[Compare Home](../host/windows/tests/multiline/reflow.rs) at 96, 120,
144 and 192 DPI before typing X. Include a background layout, a change
of logical width under a fixed clip and the side of a bidi boundary.
In a [mounted form](../host/windows/form/tests/desktop/services.rs)
check the UTF-16 insertion offset for 149 and 153 DIPs of content.

In Notes, support the [Windows text selection shortcuts](https://support.microsoft.com/en-us/accessibility/windows/keyboard-shortcuts-in-windows).
Ctrl+Up moves to the start of the current paragraph or, from there, to
the previous start. Ctrl+Down moves to the next start or document end.
Use the [rope line index](../host/windows/editor/tests/words.rs) even
during layout. Include empty paragraphs and treat CRLF as one break.

Share the [paragraph index](../host/windows/editor/src/tsf/span.rs)
with UI Automation. For a paragraph request, convert the starting
position to a hard line number and look up the destination directly.
For a line request, stop at the first laid-out paragraph in the
direction of travel. Count its visual rows before continuing. This
keeps jumps across distant paragraphs independent of the number of
unpainted lines. No request starts layout.

Return the actual signed distance for a
[range endpoint](https://learn.microsoft.com/en-us/windows/win32/api/uiautomationcore/nf-uiautomationcore-itextrangeprovider-moveendpointbyunit).
A final newline and the end of the document are one stop. Leave room
for the last unit when [moving a nonempty range](https://learn.microsoft.com/en-us/windows/win32/api/uiautomationcore/nf-uiautomationcore-itextrangeprovider-move).
[Compare with Ctrl+Up and Ctrl+Down](../host/windows/editor/tests/words.rs)
from inside CRLF, at an empty paragraph and at both document edges.

[Put a two-row paragraph](../host/windows/tests/multiline.rs) between
8,192 short paragraphs on each side. End with a newline. Before paint,
count 16,385 steps. After paint, count 16,386 and reach the wrap on
step 8,193 from either end. Time five warm round trips in the editor
at 96 DPI. Require the median for two bulk requests to be less than
a quarter of a forward walk in individual steps. In an optimized
Windows 11 x64 build, the round trip fell from 8.72 ms to 4.4 µs and
the individual forward walk from 7.68 to 5.66 ms. The times exclude
layout, painting and calls across processes.

Page Up and Page Down move by the number of complete visual rows less
one, with a minimum step of one row. Keep the preferred column and the
caret's position on screen when space permits. Clamp at the document
edges. When the destination lies beyond the cached rows, request another
screen of geometry in that direction before retrying. This can require
synchronous layout. [Compare wrapped movement](../host/windows/tests/multiline.rs)
with repeated arrows at 96 and 144 DPI. Hold Shift to extend a selection
and [verify deletion and undo](../host/windows/form/tests/mixed.rs)
through the app.

For [WM_KEYDOWN](https://learn.microsoft.com/en-us/windows/win32/inputdev/wm-keydown),
read the press count from the low word of `lParam`. Treat zero as one.
Left or Right alone collapses a selection on the first press.
[Apply the remaining steps](../host/windows/src/field/control.rs)
from that edge. Keep the active end and side of a soft wrap. Stop when
neither changes. Use the word stops and paragraph index for Ctrl+arrow.
For page keys, reveal each destination before computing the next page.

If a movement runs out of measured rows, queue only the unused presses.
In the [mounted form](../host/windows/form/tests/desktop/services.rs),
compare a held Up key crossing into a hidden paragraph with individual
presses. Type immediately and check the insertion offset and caret.
For Enter, insert the line breaks that fit in one edit. One Undo must
restore the previous text.

The [horizontal arrow check](../host/windows/tests/multiline/bidi.rs)
reads the system caret after every key. At a bidi boundary, the same
coordinate can name two logical positions. Use the [DirectWrite hit
on the requested side](https://learn.microsoft.com/en-us/windows/win32/api/dwrite/nf-dwrite-idwritetextlayout-hittestpoint)
to identify the run, then step by a shared grapheme boundary in its
direction. Keep the logical edge of that grapheme for the next paint.
Test Latin surrounding Hebrew and Arabic, a combining mark, selection
collapse, deletion, undo and two right-to-left lines separated by CRLF.

Far along a scrolled line, rounding can put both side probes at
the caret. Use at least a quarter pixel and at least one step
between representable layout coordinates. When that step reaches
a quarter pixel in a single-line field, the probe can also skip
a narrow space. [Check the logical neighbor](../host/windows/editor/src/tsf/viewport.rs)
in the caret's direction first. Require positive width, the same
bidi level and an edge within one step of the caret. Otherwise,
prefer the glyph at the caret itself if its edge faces the requested
direction. Fall back to the side probe.

[Move both ways](../host/windows/tests/multiline/bidi.rs) over a hair
space, an emoji and an accented letter after 524,288 to 1,650,000
UTF-16 units. Check the system caret after each key. Select the
accented letter with Shift+Left and type Q. Check its position
through TSF and restore the selection and its accessible rectangle
with Undo. Use Shift+Right to select each of the two hair spaces
surrounding a Hebrew word.

On Windows 11 x64 compare Left, Right, Shift+Left and Shift+Right
at every grapheme boundary of 19 samples in a short field and after
13 English prefixes of 65,536 to 1,650,000 units. Include numbers,
combining marks, joined emoji, hair spaces and direction changes.
At 96, 120, 144 and 192 DPI, a fixed quarter-pixel probe gave a
different selection or active end in 8,656 of 36,816 comparisons.
The edge checks matched the short field in all 36,816.

When a glyph cluster ends inside a [grapheme](https://www.unicode.org/reports/tr29/#Grapheme_Cluster_Boundary_Rules),
align a host hit to the whole character. Use the hit side for a click,
Home, End and vertical movement. When an arrow crosses a visual row,
finish the step in the direction of travel. DirectWrite can put part
of a joined emoji on the following row. Keep text service selections
and active compositions under service control.

[Select a family emoji and a keycap](../host/windows/tests/multiline/bidi.rs)
at the end of a mixed paragraph. Use widths of 6, 8, 9 and 12 pixels at
96, 120, 144 and 192 DPI and 406 pixels at 96 DPI. Check hits at every
column and every fourth pixel down the field against the shared
grapheme boundaries. Press Shift+Left and replace the selection.
Require the full prefix followed by the replacement alone.

Reuse the field bitmap only while the same positioned paragraph layouts,
DPI, client size, selection ink and marked range still apply. On a move,
retire screen coordinates immediately. Keep the scroll position and
reuse line layouts at the same width and scale. Publish the new TSF
bounds after painting. The system caret moves independently. A change
of height can require more paragraphs.

When the field gets shorter at the same wrap width, keep the active
end of the selection in view. Move the text only as far as needed to
fit that row. If the reader scrolled away from the selection, keep
the top row at its current position, including any partial clipping.
[Check both cases](../host/windows/tests/multiline/reflow/jumps.rs)
with hard line breaks and wrapped emoji at 96 and 144 DPI. After
growing and shortening the field, the system caret and the last
character must return to their original screen rectangles.

When scrolling or an automation request takes the active end of the
selection out of view, remember the document revision and the UTF-16
position of the cluster at the upper left of the field. If wrapping,
scale or fonts change, put the row containing that position at the
top when space permits. Keep the original position through successive
resizes to avoid drifting backward by part of a row each time.
[Move the window](../host/windows/tests/multiline/reflow.rs) after
scrolling away from the caret. Narrow the field and change scale.
Check that the reading position still has a text service hit while
the caret is clipped. Select the caret again and compare its rectangle
with a fresh layout at each scale.

Keep wheel turns in order while waiting for new rows, including across
a font change. Apply each turn once at the new line height. Limit each
turn to one page and stop at the document edges before applying the
next turn. A turn toward the start when already there must leave the
next downward turn intact. Retain only the view and its row margins
between steps. Paint and publish only the final view.

Group equal turns in runs of up to eight. For equal step sizes a
forward run, a retreat and another forward run can collapse into one
when each forward run covers the retreat. This holds even at an edge
and in either direction. Keep up to 64 runs so a repaint replays at
most 512 pending turns. If another turn arrives with all 64 slots in
use, finish synchronously. A repaint alone can still wait for the worker.

On Windows 11 x64, change the width before each of 64 turns over
65,536 UTF-16 units of mixed Latin, Hebrew and Arabic. With no layout
ready, the median time to return from the last turn fell from 91.87 ms
to 3.5 µs. Completing the paint still took 93.48 ms with the worker.
These are ten warm trials after two practice runs at 96 DPI.

Resolve pending scrolling before a pointer hit. A keyboard movement
or edit needs the caret's rows and takes precedence over pending scroll.
Leave the selection unchanged until the user or a service moves it.

[Scroll twelve rows](../host/windows/tests/multiline/reflow/jumps.rs)
and resize at 96, 144 and 120 DPI. Check the same text service hit
on the first row. Return to the original dimensions and require the
same pixels without measuring again. Invalidate fonts, type and check
the original insertion point. At 150% text size keep an empty row
after emoji and CRLF. Compare a wheel turn during reflow with one
afterward, including visible ranges, pixels and a click in mixed text.
Repeat with three turns spanning more than a page, full pages and
reversals at each document edge. Compare bursts of 64 and 144 turns
with separate paints. Force the bound with 65 distinct turns. Check
[every six-turn sequence of one or two lines in either direction](../host/windows/editor/tests/document.rs)
from each possible starting position in three small views.
Click during reflow, type and undo at that hit.
Without the click, typing must return to the original insertion point.

In a focused plain field use the [system highlight and text colors](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-getsyscolor).
Draw the existing layouts once more in those colors for a visible
selection. Copy only the selected rectangles. Bound the temporary
bitmap by the viewport. Include both colors in the bitmap reuse check
and repaint on [system color changes](https://learn.microsoft.com/en-us/windows/win32/gdi/wm-syscolorchange).
Check that [selecting a color emoji](../host/windows/tests/multiline.rs)
preserves its ink, line breaks and surrounding text.

A [DirectWrite drawing effect](https://learn.microsoft.com/en-us/windows/win32/api/dwrite/nf-dwrite-idwritetextlayout-setdrawingeffect)
can give a span its own brush. Keep the brush and authored color
with the layout. Use the system highlight text color on the selection
layer and the contrast theme's text color on the ordinary layer while
the theme is active. Otherwise restore the authored color. Leave fully
transparent spans transparent. Preserve italics and glyph positions.
[Select across overlapping spans](../host/windows/tests/multiline.rs)
whose colors match the highlight and contrast backgrounds. Switch
contrast on, collapse the selection and switch it off. Check the
pixels after each change and require zero new paragraph layouts.

While the field has focus, a change of selection alone can reuse the
ordinary and highlighted pixels. Require the same positioned layouts,
size, DPI and drawing target. Exclude composition and decorated fields.
Keep at most two 1 MiB [memory bitmaps](https://learn.microsoft.com/en-us/windows/win32/api/dwrite/nf-dwrite-idwritebitmaprendertarget-getmemorydc).
On the first visible selection, save the plain field before copying
any highlight rectangles. On each change, [restore the plain pixels](https://learn.microsoft.com/en-us/windows/win32/api/wingdi/nf-wingdi-bitblt)
and copy the new rectangles from the highlight. Keep both layers when
Shift crosses the anchor. Check both system colors before reusing the
highlight. Redraw the plain field if the saved copy is unavailable.

[Compare each selection](../host/windows/form/tests/desktop/device.rs)
with a fresh field on the same painter at 96, 120, 144 and 192 DPI.
Check the caret, bounds and every pixel through a reversal in a short
mixed-direction line and at both ends of a wrapped paragraph. Repeat
with the save and restore operations forced to fail in turn.

When an edit replaces a painted selection, start with the
[saved ordinary pixels](../host/windows/editor/src/tsf/line.rs).
Move that bitmap into place before comparing the old and new runs.
The last painted selection can extend beyond the text being replaced.
Repainting only changed ink over the highlight could leave the rest
of it visible. Without the ordinary bitmap, redraw the whole field.
Keep the same restrictions on target, layout, composition and reflow.

[Select a digit](../host/windows/form/tests/desktop/device.rs) in
`Plan 0` above two more lines. Replace it with `1`. Repeat with the
first two lines highlighted, narrowing the selection to the digit
without painting in between. At 96, 120, 144 and 192 DPI require the
pixels, caret and selection bounds to match a fresh paint on each
renderer.

In a 406 × 220 field on Windows 11 x64, alternate the selected
digit between 0 and 1 above twelve copies of the same line. Use
`불🔥떡🍡호랑이🐯콩🌱`, `英🇬🇧日🇯🇵韓🇰🇷米🇺🇸` and
`North end of the lake trail`. Run four pairs of optimized builds,
starting with the updated one in the middle two. Drop two warmups
and time sixteen replacements per build, text, renderer and scale
at 96 and 144 DPI. Start after painting the selection. Stop at
GDI flush, before display refresh.

At 96 DPI above the Korean line, the median fell from 16.08 to
1.38 ms in software and from 17.22 to 2.25 ms on hardware. The
95th percentiles fell from 17.94 to 1.59 ms and from 18.35 to
2.63 ms. Across all cases 746 of 768 replacements finished sooner.
Including the selection paint, 722 finished sooner. Repeat without
painting the selection as a control. The control medians moved
by less than 0.11 ms in either direction.

[Bind Direct2D](https://learn.microsoft.com/en-us/windows/win32/api/d2d1/nf-d2d1-id2d1dcrendertarget-binddc)
only to the [missing strip](../host/windows/editor/src/tsf/line/bounds.rs).
Use [grayscale text smoothing](https://learn.microsoft.com/en-us/windows/win32/direct2d/supported-pixel-formats-and-alpha-modes#cleartype-and-alpha-modes)
for the highlight. Restore the shared target's text mode even on failure.
When both layers cover the selection, skip Direct2D and its readback.
Use the whole field if the run visitor ruled out color glyphs. For
color or unknown ink, start with 24 extra pixels on each side of a
selected box. On a row that already has a touching or overlapping
highlight, extend 144 pixels past each growing edge. A narrow first
paint reduces the pause at the anchor. Painting farther on extension
avoids another walk over the layout for each new character.

Keep up to 16 painted rectangles. Merge touching or overlapping spans
on the same row only when the top and bottom match. On a miss at
capacity, paint the whole field. Discard the layer on failure.
[Check coverage](../host/windows/editor/tests/shaping.rs) across gaps,
offset rows, a reversal and the limit.

On Windows 11 x64, fill a 406 × 110 field at 96 DPI. From the end,
hold Shift for 24 Left presses then eight Right presses. Time each
through the local window copy and GDI flush. Compare full and partial
highlights on four pairs of optimized software builds, reversing order
in the middle pairs. Start with a new field for each sequence. Report
medians of first presses, maxima over the remaining 31 presses and
totals in milliseconds. Take three sequences per build for the first
row and one for the others. Display presentation is separate.

| Repeated text | Count | First, full → partial | Slowest later press | Total |
|---|---:|---:|---:|---:|
| 불🔥떡🍡호랑이🐯콩🌱 | 450 | 39.81 → 10.67 | 0.65 → 7.34 | 49.66 → 48.32 |
| 불🔥떡🍡호랑이🐯콩🌱 | 12 | 44.47 → 8.02 | 0.49 → 7.84 | 54.21 → 44.87 |
| 👩‍🚒👨‍👩‍👧‍👦🚒 | 320 | 53.00 → 22.85 | 0.73 → 8.46 | 63.14 → 63.87 |
| 😀 | 3,250 | 10.07 → 6.01 | 0.45 → 2.84 | 19.41 → 26.24 |

The slowest of 384 presses in the first row took 12.28 ms with partial
painting. The joined emoji still miss 16 ms on first use. Repeated
walks can cost more in total for a single repeated glyph. Prefer
the shorter wait for the first selection.

Measure the same 32 presses with Direct2D composition and with memory
copies. Alternate software and hardware for four sequences each per
build. Reverse build order in the middle two of four pairs. Report the
median total per build, then the median across pairs, in milliseconds
through the local window copy. Use 406 × 38 for the single line and
406 × 110 otherwise.

| Windows 11 x64 at 96 DPI | Software, draw → copy | Hardware, draw → copy |
|---|---:|---:|
| Single line | 9.06 → 1.46 | 37.41 → 3.10 |
| Wrapped note | 9.78 → 1.72 | 36.12 → 3.77 |
| Latin, Hebrew and Arabic | 10.50 → 1.80 | 37.52 → 2.83 |
| Scientist emoji with combining marks | 15.34 → 7.10 | 43.95 → 11.12 |
| Korean and emoji | 29.32 → 20.83 | 56.14 → 26.02 |
| Firefighter and family emoji | 36.43 → 29.13 | 60.58 → 35.50 |

Each total improved in every pair. A missing strip still costs a draw.
For Korean and emoji on hardware the median slowest press after the
first took 8.05 ms, up from 7.65 ms. For the scientist emoji in software,
the median first press took 1.59 ms, up from 1.42 ms.

A font or system setting change retires every cached layout. Advance
the font generation to reject outstanding worker replies.

A plain field keeps up to two views in [history](../host/windows/editor/src/tsf/history.rs).
Save the start of an undo group. On Undo or Redo save the view being left.
Give it priority over the older views. Keep the most recent other view
that fits and differs from the one just drawn. Save only views with a long
paragraph. Together they may hold at most 64 paragraphs and 131,072 UTF-16
units. Count DirectWrite storage separately.
Match renderer, scale, wrap width, complete paragraph text and decorations.
Recompute placement, selection and screen hits from the live document.
[Check](../host/windows/tests/multiline/reflow.rs) two separately painted
keystrokes in one undo group, repeated undo and redo, an oversized edit,
moving a scrolled window and changing width, scale and fonts.

During a typing group use the second slot for the last painted keystroke.
The keystroke must come after the start of the group and fit alongside
the first saved view, if any. Keep an earlier undo group in preference
to a keystroke. Backspace can then recover the preceding layout if it
restores the full text.

During a composition, the same spare slot can hold the last candidate
the field painted. A return to that text can reuse its layout. Keep the
view from before composition for Undo. Discard the spare view when the
composition ends if its revision is newer than that starting view.

[Alternate 冬季 and 登記](../host/windows/tests/multiline/reflow/composition.rs)
in 65,536 UTF-16 units of Latin, Hebrew and Arabic. The original and
one candidate exactly fill the budget. Returning to とうき requires a
new layout because the extra unit puts it over. At 8,192 units all
three candidates can use the spare slot in turn. Repeat after an
earlier edit. Both Undo steps must restore their original views without
measuring the paragraph again. Compare text service hits, selection,
rectangles and pixels, including the removal of the underline.

On Windows 11 x64, replace the last two units of 4,096 copies of
`Latin עברית كتب ` with 冬季, then 登記. In a 406 × 110 field at
96 DPI, switch between them 22 more times. Measure from the TSF
edit request through GDI flush. Compare four pairs of optimized
processes, with reuse first in the middle two pairs. Omit two
warmups per process. Across 80 switches per build the median fell
from 88.88 to 1.25 ms. Median process private commit after the last
switch rose from 13.8 to 17.5 MiB. After commit and Undo it was
14.2 and 14.4 MiB respectively. Append Z to the initial paragraph
and repeat at the same offset. All 80 returns required full layout
with both builds. These timings exclude input delivery, candidate
window updates and display refresh.

Typing can start before a paste has a layout. In the
[mounted form](../host/windows/form/tests/desktop/reflow.rs), paste
65,536 units of mixed Latin, Hebrew and Arabic. Type W at the end
before the paste is drawn. Paint W, X and Y separately. Backspace must
restore the WX caret without waiting for layout and send just the
deletion to the app.

[Repeat at the start](../host/windows/tests/multiline/reflow/jumps.rs)
with a saved 4,096-unit view from an earlier edit. Compare selection,
caret, text service hit and field pixels with WX. Undo the deletion,
typing, paste and earlier edit. With a paste of 126,974 units, WX
and the earlier view exactly fill the budget. One more unit requires
a fresh layout on Backspace.

On Windows 11 x64, start with an empty 406 × 110 field at 96 DPI.
Paste the mixed paragraph and go to the start before typing. With
the four-pair method below, median Backspace time through GDI flush
fell from 89.4 to 1.5 ms. Private commit before Backspace rose from
10.9 to 13.7 MiB. A new letter still took about 88 ms. If the paste
was already drawn, its layout counts against the budget.

[Type WXY and press Backspace](../host/windows/tests/multiline/reflow/jumps.rs)
at offset two in a mixed Latin, Hebrew and Arabic paragraph. Paint each
letter. Match selection, caret, text service hit and every field pixel
with WX. At 65,535 initial units require zero new layouts. At 65,536
require a fresh layout. At 65,533 replay both edits in both directions
without reshaping. In a separate run insert P before the typing group
and undo twice. Both original views must survive.

On Windows 11 x64 at 96 DPI, run four pairs of optimized builds in a
406 × 110 field with 65,535 initial units. Reverse the middle two pairs.
Discard two cycles per process and take the median of ten, then the
median across runs. Backspace through GDI flush fell from 90.2 to 1.9 ms.
Private commit just before Backspace rose from 14.1 to 17.3 MiB. After
Backspace both used 13.9 MiB. Typing a new letter still took about 89 ms.
These timings exclude physical input and display refresh.

[Undo twice and redo twice](../host/windows/tests/multiline/reflow/jumps.rs)
in 65,534 UTF-16 units of Latin, Hebrew and Arabic. Starting at offset
two, insert W then 🦊 in separate groups. The two edited views fill the
budget. Require no new layout during replay. Match selection, system
caret, text service hit and every field pixel at each step. With one
extra unit in the original, require a new layout on the second Undo
and second Redo. Invalidate fonts and require fresh layouts for both
Undo steps.

[Check the paragraph limit](../host/windows/tests/multiline/reflow/jumps.rs)
with 50 short lines before a long paragraph. Place the caret two units
into that paragraph. Show 31 rows at 96 DPI. Count the extra paragraph
above the clip. Insert W and X as separate edits. Undo twice without
new layout. Repeat with one extra row in the initial view only. At
65 paragraphs the second Undo must measure the long paragraph again.

On Windows 11 x64, run four pairs of optimized builds at 96 DPI,
reversing order in the middle two. In each process discard two cycles
and time ten more from each history command through GDI flush. For
the 65,534-unit case the median p95 (38th of 40 commands per run) fell
from 91.0 to 3.2 ms. After replay, median process
[private commit](https://learn.microsoft.com/en-us/windows/win32/api/psapi/ns-psapi-process_memory_counters_ex)
rose from 23.2 to 29.4 MiB. The new insertions still took about 90
and 98 ms. These times exclude physical input and display refresh.

Reserve both slots for Undo and Redo when needed. If one is free,
use it to save the start of a resize. Count both views against the
same limits. Keep the original size through intermediate widths and
scales. Swap views on return and reuse only matching paragraphs.

When both slots are free, keep the starting size and the most recent
intermediate size. Reversing a resize by one step can then restore
a measured paragraph. Keep both views within the same 64 paragraphs
and 131,072 UTF-16 units. Never replace a saved edit to do this.

[Resize a wrapped field](../host/windows/tests/multiline/reflow.rs)
containing 4,096 copies of `Latin עברית كتب `. Use widths of 406,
328 and 296 pixels at 96 DPI and 234 pixels at 144 DPI. Return to
296, 406 and 234 at their original scales. Require zero new layouts
and the same caret, text service hit and sampled pixels each time.
With 65,537 units the previous step no longer fits beside the start.
Check the same reversal at 120 DPI with a fixed clip and three
logical widths. Require Home to reach the same offsets on return.

Compare four pairs of optimized builds on Windows 11 x64 build 26300.
Reverse build order in the middle two pairs. Per paragraph and process
discard one sequence and keep four. Time each reversal from geometry
invalidation through `GdiFlush`. All 80 reversals that fit finished
sooner across English, emoji, English with Nko or Mandaic and the
mixed paragraph above. For that paragraph the median fell from 91.0
to 1.5 ms. Median private memory after reversal rose from 13.6 to
18.2 MiB. Emoji fell from 40.3 to 21.3 ms, still above the 16 ms
target. These times exclude physical input and presentation.

When returning to a long paragraph with color glyphs, reuse its
pixels if there is no selection. Drawing emoji can take longer than
measuring them. Use the two spare bitmaps from the selection budget,
each at most 1 MiB. Copy the current view before overwriting it.
When the saved pixels match, swap the bitmaps. Hold the layout
weakly so history can evict it. Give priority to the starting width
or the undo view.

Require equal field dimensions, scale and positioned DirectWrite
layouts. Keep the caret and screen geometry live. Discard saved
pixels on selection, composition, a palette change or a change of
drawing target. A failed copy leaves the editor free to paint again.

A scroll within one tall wrapped paragraph can borrow the same two
slots for color pixels. Keep the layout and horizontal origin fixed.
When an edit starts, give up other scroll positions in that paragraph.
An undo view or the starting width of a resize has first claim.

[Scroll two rows and back](../host/windows/form/tests/desktop/device.rs)
one row at a time in a 406 × 110 field. Use 55 and 450 copies of
`불🔥떡🍡호랑이🐯콩🌱` at 96, 120, 144 and 192 DPI with both painters.
Require both returns to restore the pixels, caret, selection, visible
ranges, first row bounds and hit without measuring or drawing glyphs
again. After one edit, require one return. After a second edit, require
a repaint on return and reuse the saved pixels on both Undos.

A shorter paragraph can also cost more to paint than to measure.
After an edit, allow one locally measured paragraph that wraps past
the bottom of the field to use the same history slots if its text
can contain emoji. Check for possible emoji only to decide what to
save. Reuse still requires the same text, effects and positioned
layouts. Keep the bitmap and layout budgets and give Undo priority.

[Type W, press Backspace and repeat with X](../host/windows/tests/multiline/reflow/jumps.rs)
after 55 copies of `불🔥떡🍡호랑이🐯콩🌱`. At 96 and 144 DPI, require a
fresh layout for each new letter. Each Backspace must restore the
pixels, caret, selection, visible text ranges and final hit without
measuring or painting the paragraph again.

On Windows 11 x64, append a different phrase on each of eight turns
and remove it with repeated Backspace. Compare four pairs of optimized
builds in opposite order for the middle pairs. Use both painters at
96 and 144 DPI and fields of 406 × 110 and 406 × 220 pixels. In three
paragraphs with emoji, all 768 returns to the saved text finished
sooner. Median time through the local graphics flush fell from 16.53
to 0.12 ms. Insertion still took 17.91 ms at the median for Korean
with emoji. Across the three samples the median paired cost of
insertion rose by 0.05 ms.

For mixed Latin, Hebrew and Arabic without emoji the median time
to remove the phrase rose from 1.60 to 1.74 ms. Repeat with just
that sample and plain English for 32 turns. Across 4,096 edits the
median paired changes for each sample and direction were below
0.01 ms. These measurements exclude delivery to the display.

[Restore a field](../host/windows/tests/multiline/reflow/jumps.rs)
with 400 repetitions of `👍👍🏾👍🏻❤️🎶🤝` through the widths above,
then type, undo and redo. Compare every pixel, the caret, text
service hit and visible range. Change contrast, move to the other
end of the paragraph and try a 400 × 656 surface. Reject stale or
oversized bitmaps. [Replace the hardware target](../host/windows/form/tests/desktop/device.rs)
between two visits. Require a repaint without a new layout.

Repeat the paired comparison above. After returning to 234 pixels,
insert Z at UTF-16 offset two and time Undo and Redo separately.
Use four color paragraphs. Repeat the sequence above 400 times,
`👩‍🚒👨‍👩‍👧‍👦🚒` 320 times, `😀` 3,250 times and
`불🔥떡🍡호랑이🐯콩🌱` 450 times. Prefix the second and fourth
with `abc ` to put the edit on a character boundary.

All 320 returns to these paragraphs finished sooner. The 95th
percentile through flush was 0.20 ms. In the first paragraph the median reversal fell
from 22.74 to 0.11 ms and Undo from 9.36 to 0.12 ms. Median process
private memory after reversal rose from 28.58 to 29.00 MiB. A new
width still requires painting. The first step to 328 pixels rose
from 40.37 to 43.01 ms and typing from 32.13 to 32.43 ms.

At a fixed width and scale, use the free slots for up to two recent
views of long paragraphs. Keep them through moves within a paragraph
and through short rows. A jump to an identical copy can keep the same
layout in view, leaving both slots free for other paragraphs. A resize
can replace a saved location. During a drag keep the original size.
A saved undo or redo view takes precedence over both. If the rows
before an edit were too short to save, keep a distant view from
that revision. Only the current view supplies screen coordinates.

[Jump to copies](../host/windows/tests/multiline/reflow/jumps.rs)
of a 65,536-unit paragraph separated by CRLF, 🦊 and LF. Check the
new text service hit, the clipped old hit, caret and pixels. Require
a new layout when only the last character changes outside the clip.
Move the paragraph in a replacement and undo it without reshaping.
Cycle among three distinct paragraphs of the same length, including a
detour to a copy of the second. After the first visit to each, require
zero new layouts. Add one unit to the first and check the evictions.

On Windows 11 x64 at 96 DPI, start with four 65,536-unit paragraphs
in a 406 × 110 field. The middle two are identical. Visit the second,
third and fourth, then cycle twice through the first, second and
fourth. Time selection and reveal at offset 2,050 through GDI flush.
Run four pairs of optimized processes, reversing order in the middle
two pairs. Discard the first of six documents per process.

The median of process medians fell from 104 to 1.6 ms for the copy
and from 101 to 1.4 ms in the cycle. The first visits to distinct text
still took 89 ms. After the cycle, median process private commit rose
from 14.2 to 18.2 MiB.

[Jump between paragraphs](../host/windows/tests/multiline/reflow/jumps.rs)
at 96 DPI in a 406 × 110 field. Separate two 65,527-unit paragraphs
by twenty short lines. After visiting both, alternate Ctrl+Home and
Ctrl+End twelve times. Move one character before each jump. Require
zero new layouts and match the system caret, text service hits,
offscreen clipping and field pixels with the first visits. Repeat
the jumps at 306 pixels and check the original width on return.
Type at the end, jump to the start and undo. Require the original
layout without a worker request. Separately insert 🦊 and CRLF
before a distant paragraph. Check its shifted text service offset
and unchanged screen location.

[Return to an edited paragraph](../host/windows/tests/multiline/reflow/jumps.rs)
with 65,535 UTF-16 units before a CRLF and 65,537 after it. Insert WX at
offset two. The original and edited paragraphs now fill the budget.
Go to the start, then the end. On three more jumps between them require
no new layout. Match selection, caret, text service hits and pixels on
return, Undo and Redo. Insert WXY instead. Only the second paragraph
fits beside the original. With shorter paragraphs, resize twice and
return without rebuilding the edited view. After another edit keep
both Undo steps through a round trip. In the
[Letter form](../host/windows/form/tests/desktop/reflow.rs), type W at
the end. Ctrl+Home and Ctrl+End must restore the caret without sending
edits. Ctrl+Z sends just the deletion of W.

On Windows 11 x64 at 96 DPI, compare four pairs of optimized builds
in a 406 × 110 field. Run the previous build first in pairs one and
four. Start each cycle in a fresh editor. Discard two warmups, then
measure the three repeat jumps after WX in each of ten cycles through
GDI flush. Take the median per process, then across processes. Median
time fell from 90.6 to 1.4 ms. New layouts fell from 120 to zero.
Before the return, private commit rose from 14.2 to 18.2 MiB. The
first trip to the end still took about 90 ms. These times exclude
physical input and display refresh.

[Restore a wrapped field](../host/windows/tests/multiline/reflow.rs) with
65,536 UTF-16 units of Latin, Hebrew and Arabic text. Go from 406 to 328
pixels at 96 DPI, then to 234 pixels at 144 DPI. Alternate the first and
last settings twelve times. Require zero new layouts and match the initial
caret, text service hit and 96-pixel strip at each size. Insert a letter,
resize and return. Undo must recover the layout without a worker request.
At 120 DPI in a hidden window on a private desktop, hold the field at
191 pixels and change 153 logical pixels to 152 and back. Check Home
and the side of the bidi boundary at both widths. A font change
retires both layouts.

A hidden window can supply a valid drawing context with no visible
pixels. On Windows 11 x64 build 26300, [copying the field](https://learn.microsoft.com/en-us/windows/win32/api/wingdi/nf-wingdi-bitblt)
to this window failed with an invalid handle. When [GetClipBox](https://learn.microsoft.com/en-us/windows/win32/api/wingdi/nf-wingdi-getclipbox)
returns `NULLREGION`, keep the rendered bitmap and skip only that copy.
A query error gives no such permission. [Flush](https://learn.microsoft.com/en-us/windows/win32/api/wingdi/nf-wingdi-gdiflush)
the pending drawing in either case. Show the window without activation
and require zero new layouts on the first visible paint. Compare all
191 × 110 pixels with a fresh field at the same logical width.

On Windows 11 x64 build 26300, alternate build order over four pairs.
For 48 returns per build through GdiFlush, measurement took 114.0 ms at
the median and 132.5 ms at p95. Restoration took 7.8 and 8.7 ms, excluding
window management and composition. Measure each new width.

Compare incremental and fresh paint in mixed-direction paragraphs of
2,048, 16,384 and 65,536 UTF-16 units. Time initial layout, five unchanged
redraws and one edit separately. Keep full context until D3 proves safe cuts.

While measuring an interactive paragraph, preserve the full source,
offsets and [variable axis requests](https://learn.microsoft.com/en-us/windows/win32/api/dwrite_3/nn-dwrite_3-idwritefontfallback1).
Apply these [font lookup rules](../host/windows/editor/src/tsf/fallback.rs) until GetMetrics returns.

- From 512 UTF-16 units, reuse up to 1,024 whole sources of 1–16 units
  at offset zero. Match text, locale, direction, number substitution,
  collection, family, weight, style and stretch. Keep separate entries
  for weight and style under the same 1,024-entry limit. A bold word
  at the start of a Markdown paragraph must leave later regular text
  eligible for reuse. Try reuse with at least
  floor(length / 8) transitions into or out of kana or Khmer blocks.
  Also try it for [recurring labels](../host/windows/editor/tests/shaping/reference.rs)
  separated by other scripts or tabs. Distinct names can change scripts
  just as often while providing few repeated font requests.
  For this sample a label is a maximal run drawn from U+0900–0EFF,
  U+1000–109F, U+3400–4DBF, U+4E00–9FFF and U+AC00–D7A3. This includes
  Indic, Thai, Lao and Myanmar labels. The worker uses a separate
  count of switches from ASCII letters or digits to Han or Hangul.
  Consider a run of at most 16 units when the text since the previous
  run or paragraph start contains a tab or an alphabetic character in
  the Basic Multilingual Plane. On a miss, remember the label and evict
  the oldest of 16 entries if full. Require at least floor(length / 32)
  hits. Han and Hangul can touch within the same run. If Han and
  another label script occur together, also try the same rule with
  just the two Han ranges as labels. Keep the counts separate.
  Also count halfwidth katakana and Hangul (U+FF66–FFDC) and the
  [Unicode scripts](../text/tables/src/lib.rs) Bopomofo, Braille,
  Canadian Aboriginal, Cherokee, Ethiopic, Han, Mandaic, Nko,
  Samaritan, Syriac, Thaana, Vai and Yi. This
  includes compatibility ideographs. For Han outside the Basic
  Multilingual Plane, sample runs of surrogate pairs separately.
  Count a run if its first scalar is Han. Keep both units of every
  pair in the key. All label samples also recognize a zero-width
  space, line separator or paragraph separator before a label.
  An ordinary space, digit or nonbreaking space alone does not
  qualify. In numbered districts Windows can request a different
  suffix for every character.
  Discard the samples before measurement. Only a matching whole request
  can supply a font.
- Keep the text and its UTF-16 length together in the key. Zero
  padding alone would make `A` and `A\0` match. Store the text and
  both names inline. For a null-terminated locale or family, distinguish
  a missing name from an empty one. Bypass reuse for a name longer than
  32 UTF-16 units. [Check the last unit](../host/windows/editor/tests/shaping/reference.rs)
  at the limit and reject a 33rd.

  On Windows 11 x64 the table grows from 136 to 240 bytes and each
  key and mapping pair from 40 to 64, excluding separate buffers and
  spare capacity. For 4,096 copies of `Latin עברית كتب `, four keys
  serve 16,384 requests. Inline storage removes 32,768 nonempty text
  and name buffers holding 384 KiB in total over one layout.

  At 406 DIPs, alternate the two paths in one optimized process.
  Reverse the order in the middle two of every four pairs. Discard
  four warmups and time 40 pairs from layout creation through metrics.
  Match each result to plain DirectWrite. On that paragraph the median
  paired saving was 0.53 ms, with 30 of 40 pairs faster. With 32 copies
  of `ticket price ` appended, the saving was 0.52 ms. Replacing
  successive copies of `Latin` with `L0000` through `L4095` bypassed
  reuse. The median difference was 0.02 ms with 21 of 40 pairs faster.
- On a worker, also reuse whole requests for recurring pairs of short
  runs in paragraphs of at least 16,384 UTF-16 units. Split the sample
  on entry to and exit from U+0590–06FF. Match the run inside that
  range with the entire run immediately before it. Require at most
  16 UTF-16 units in each run. Decode the preceding run and require an
  alphabetic character with [bidirectional class L](https://www.unicode.org/reports/tr9/#Table_Bidirectional_Character_Types).
  A direction mark alone cannot qualify a run. Apply the same 16-entry
  rule and hit threshold to the pair. Distinct numbered prefixes stay
  on system fallback. Check for cancellation at each
  lookup, including a cache hit. The sample determines only when to
  install the callback. DirectWrite still receives the whole paragraph.
- From 512 to 1,023 UTF-16 units, shorten searches when pictures
  and accompanying text cover at least two thirds of the paragraph.
  Count picture units as for background layout below. Add up to one
  Han character, kana letter, Hangul syllable or listed punctuation
  mark per picture unit. From 1,024 units use the same density rule
  as background layout. Scheduling stays independent of font lookup.
- For these paragraphs avoid repeated scans to the end. Try ending a contiguous
  [MapCharacters](https://learn.microsoft.com/en-us/windows/win32/api/dwrite_2/nf-dwrite_2-idwritefontfallback-mapcharacters) request between Han characters or before a new [pictograph](https://www.unicode.org/reports/tr29/#Grapheme_Cluster_Boundary_Rules).
  Try 32–64, 128–160 and 512–544 units in order while the run approaches
  the cut. If a window has no such boundary, look immediately after a
  picture, flag or variation selector. The next unit must be Han,
  U+3041–3096, U+30A1–30FA, U+AC00–D7A3, U+3001, U+3002 or U+FF0C.
  Keep the entire source available to DirectWrite. Require a font and
  a nonempty run ending at least eight units before the cut. Otherwise
  ask for the full range. Never cache a shortened request.

[Compare](../host/windows/editor/tests/shaping/reference.rs) face, length, scale and carets
with full requests. Check pixels at four scales and after font changes.

In a 406 × 110 or 406 × 220 field at 96 and 144 DPI, type W then X
after 55 copies of `불🔥떡🍡호랑이🐯콩🌱` or 80 of `さ🍣な🍡か🦊`.
Start each turn with a fresh field. Measure each key through the local
graphics flush. After one warm-up, run eight turns with each painter
in four pairs of optimized builds, reversing order in the middle two.
Compare the pixels, caret, selection bounds and visible ranges.

On Windows 11 x64 all 512 keys per sample finished sooner with
shorter searches. The 95th percentile fell from 17.58 to 11.34 ms
for Korean and from 22.94 to 11.00 ms for Japanese. With the mixed
600-unit [scroll sample](../host/windows/form/tests/desktop/device.rs)
the median rose from 4.14 to 4.33 ms. With 40 copies of
`英🇬🇧日🇯🇵韓🇰🇷米🇺🇸` the 95th percentile fell from 78.01 to
69.49 ms. With a 256-run limit the taller field at 96 DPI still
exceeded 16 ms. See the [repaint comparison](../host/windows/form/tests/desktop/device.rs) below.
These times exclude key delivery and display refresh.

For interactive paragraphs taller than the field or scrolled sideways
by more than its width, [draw runs](../host/windows/editor/src/tsf/line/visible.rs)
from the full layout with [color](https://learn.microsoft.com/en-us/windows/win32/api/d2d1_3/nf-d2d1_3-id2d1devicecontext7-drawglyphrunwithcolorsupport) on both layers.
Expand the [font box](https://learn.microsoft.com/en-us/windows/win32/api/dwrite_1/ns-dwrite_1-dwrite_font_metrics1) by glyph offsets and two pixels.
Sum leftward and rightward advances separately using the [run direction](https://learn.microsoft.com/en-us/windows/win32/api/dwrite/ns-dwrite-dwrite_glyph_run).
Skip runs wholly outside the clip. Apply each [brush](https://learn.microsoft.com/en-us/windows/win32/api/dwrite/nf-dwrite-idwritetextlayout-setdrawingeffect)
after setting its normal or selected color. Draw a
[strikethrough](https://learn.microsoft.com/en-us/windows/win32/api/dwrite/nf-dwrite-idwritetextrenderer-drawstrikethrough)
from the left edge DirectWrite supplies in either reading direction.
Use the baseline plus the offset, width and thickness from the callback.
On error clear and retry with `DrawTextLayout`.

A paragraph can give Direct2D several adjacent runs in the same
color font. [Draw them together](../host/windows/editor/src/tsf/line/color.rs)
within a single paint pass. Draw the first color run directly to
avoid copying isolated emoji between words. Start collecting glyphs
when two consecutive visible runs qualify. Keep DirectWrite's glyphs
and advances. Require the same font face, size and baseline,
natural measuring, bidirectional level zero, the default brush
and no glyph offsets.
Each advance must be positive. Require each pen position to fit
exactly in a single-precision float and the next origin to match
the previous end. Keep at most 128 glyphs. Copy the callback data
before returning. Finish the pending draw before any other ink
and at the end of the paragraph. Compare edited layouts using
the original runs.

The font box can reach a scroll strip even when no color glyph
does. When at most two rows of pixels overlap, check the
[paint clip](https://github.com/microsoft/win32metadata/blob/main/generation/WinSDK/RecompiledIdlHeaders/um/dwrite_3.h#L3917-L3947)
for runs eligible for grouping. Require a COLR v1 target and a
face offering exactly TrueType outlines, COLR and a COLR paint
tree. Share one reader for one face during the paragraph draw.
Skip the run only when every glyph has a paint and a nonempty
clip wholly outside the strip by more than two pixels. Scale
each clip from ems at the snapped baseline. Draw the run if a query fails.
Keep the original runs when comparing layouts.

[Check](../host/windows/editor/tests/shaping.rs) both margins, em
size, an empty box, a missing paint and a different font face.
[Compare](../host/windows/form/tests/desktop/device.rs) a scrolled
field with a fresh paint after one and three rows in either direction,
including a 389 × 115 field with Korean, emoji and combining marks.

[Check the draw boundaries](../host/windows/editor/tests/shaping.rs)
at a fractional gap, a new line, a size or font change and the
glyph limit. [Insert and replace text](../host/windows/form/tests/desktop/device.rs)
between emoji at 96, 120, 144 and 192 DPI. Compare the field with a
fresh paint on each renderer, including the caret and selection bounds.

Repeat the color paragraph comparison above with eight pairs of
optimized builds on one Windows 11 x64 PC. Reverse the order for
the second set of four pairs. Use 32 observations per build and
step, timing through the local graphics flush. In the mixed emoji
paragraph all 128 comparisons at new widths and on insertion were
faster. At 328 pixels the median fell from 39.68 to 22.29 ms and
private process memory rose from 27.15 to 28.33 MiB. At 296 pixels
the median fell from 34.06 to 18.57 ms. At 234 pixels and 144 DPI
it fell from 47.00 to 41.06 ms. The time to insert Z at that size
fell from 30.36 to 24.76 ms, above the 16 ms target. The other three
color paragraphs had no consistent gain. Korean with emoji took
44.89 and 43.87 ms for insertion, with 18 of 32 pairs faster.
These times exclude input delivery and display refresh.

For a field with several paragraphs, [repaint the changed runs](../host/windows/editor/src/tsf/viewport.rs)
when exactly one layout changes and every paragraph keeps its origin.
This includes the first paragraph even if its first lines have scrolled
above the field. A new wrap that moves a later paragraph requires a full
repaint. Unchanged paragraphs can have ink inside the damaged rectangle.
Draw that ink in its original order.

[Edit the first paragraph](../host/windows/form/tests/desktop/device.rs)
above stacked accents, Japanese, emoji and flags. Include a replacement
that wraps, then shorten the line again. Scroll the start of a wrapped
paragraph out of view and change the last digit. Compare the pixels,
caret, selection bounds and visible ranges with a fresh paint at 96,
120, 144 and 192 DPI on software and hardware Direct2D. Reusing the
old glyphs for the edited line must fail both comparisons.

On one Windows 11 x64 PC, replace the digit in `Plan 0` above 12
copies of a line in a 406 × 220 field. Use `英🇬🇧日🇯🇵韓🇰🇷米🇺🇸`,
`불🔥떡🍡호랑이🐯콩🌱` and `North end of the lake trail`. Alternate
1 and 0. Run four pairs of optimized builds, with the updated build
first in the middle two. At 96 and 144 DPI on each painter, discard
two warmups and measure ten edits per build and line in each pair.

All 320 paired edits above color text and 154 of 160 above English
finished sooner. At 96 DPI above the Korean line, the 95th percentile
of 40 edits fell from 16.04 to 1.66 ms in software and from 18.96 to
3.09 ms on hardware. Time from insertion through GDI flush excludes
keyboard delivery and display refresh.

DirectWrite visits runs outside the field even when the painter skips
their ink. On a full paint, [count those visits](../host/windows/editor/src/tsf/line/visible.rs)
along with the visible runs. Count glyphs from color fonts only in
runs that can reach the field. Use the [ratio](../host/windows/editor/src/tsf/line/bounds.rs)
to choose how much to paint next. It affects cost only. Reuse still
requires a matching layout or matching runs.

* At 4,096 or more visits per color glyph in a single paragraph, paint
  the field once on a miss. Comparing the old and new runs first would
  add two passes.
* At 1,024 or more visits per color glyph, paint the entire highlight
  layer on the first selection. Extending the selection across rows
  can otherwise require several more passes.
* Keep color bitmaps eligible for Undo and reverse scrolling at either
  ratio. Save the choice with the bitmap. Use the most color-intensive
  paragraph in a field. A partial paint or an unknown count keeps the
  comparisons and the smaller highlight clips. With no color glyphs,
  keep the monochrome path.

On one Windows 11 x64 PC, repeat `Latin עברית كتب ` 4,096 times and
append a space and 🦊. Start at the end of a 406 × 110 field with
history off. Time a one-row scroll up, then separately extend the
selection left 72 times, drawing after each move. Include the final
GDI flush. Check both results against a full paint. Alternate four
pairs of optimized builds with the new build first in the middle two.
For each build discard two scrolls and one selection. Take the fifth
of ten sorted scroll times and the second of four selection times.
Compare the median of those four runs per build.

All 16 pairs finished both operations sooner. At 96 DPI scrolling fell
from 3.11 to 1.70 ms in software and from 4.41 to 2.67 ms on hardware.
At 144 DPI the 72 moves fell from 15.36 to 5.33 ms in software and
from 25.42 to 6.10 ms on hardware. These times exclude input delivery
and display refresh. For 2,304 copies of `Latin עברית كتب 🦊 `, using
the highlight threshold for scrolling cost 19% in software at 144 DPI.
With separate thresholds, scrolling took 4.34 ms against 4.21 ms
and selection fell from 20.80 to 8.40 ms.

If a wrapped color paragraph exceeds the field height both before
and after an edit, [compare visible runs](../host/windows/editor/src/tsf/line/visible.rs) in paint order.
Match font, size, origin, direction, measuring mode, glyphs, advances and offsets.
For a whole-pixel scroll in either direction, translate old baselines
after snapping, compare the overlap and [move the bitmap](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-scrolldc).
When scrolling without an edit, require the same paragraph layout.
Repaint the exposed strip at the top or bottom. A shift of a full
field or more requires a complete repaint.
Remove the matching prefix of runs from both samples, then the matching
suffix. This keeps a repeated run from matching twice.
[Enclose the remaining runs](../host/windows/editor/src/tsf/line/bounds.rs)
from both samples in one rectangle. Round expanded font bounds
outward on all sides. A deletion at the bottom can uncover a row at
the top. If the vertical gap between the rectangle and the exposed
strip is at least three times the strip height, paint the strip and
rectangle separately. For a smaller gap, enclose both in one draw.
A second draw costs another pass over the paragraph. In each clip
repaint all ink that reaches it in the original draw order, including
runs that matched. Reuse a completed bitmap only after both draws.
Include brush identity and strikethrough rectangles in the comparison.
A new decoration gets its own brush. Equal letters can have different
colors after opening a Markdown code fence. Compare the brushes by
identity because a selection can temporarily change their colors.
[Sample](../host/windows/editor/src/tsf/line/bounds.rs) at most 512 runs
including strikes and 2,048 glyphs per layout. Drop samples immediately.
Repaint on error, incomplete samples, selection,
composition, new fonts, other movement, resize or scale change.
[Compare pixels](../host/windows/tests/multiline.rs) at four scales with and without wrapping, scroll, undo, stacked
marks, joined emoji and selections. [Scroll two rows and reverse](../host/windows/form/tests/desktop/device.rs).
Compare visible ranges, caret, bounds and pixels against a fresh
paint at each step, including after inserting and deleting the final
words of a wrapped line. Run at 406 × 110 and 406 × 220 pixels
with software and hardware Direct2D. Omitting either clip or reusing
the bitmap after only the first clip must fail the taller comparison.
Time local flush and presentation separately.

Repeat the two-key test with Han and flags, holding the shorter font
search fixed. Use heights of 198, 220 and 242 pixels. At 96 DPI in
the 220-pixel field the 256-run limit forced a full redraw. With
512 slots, typing W drew a 61 × 28 rectangle in 12 calls. The full
field took 269 calls. All 128 keystrokes at this
height and scale finished sooner. The median fell from 67.45 to
7.15 ms and the 95th percentile from 74.39 to 9.12 ms. At 242 pixels
the 95th percentile fell from 82.35 to 9.53 ms. The 198-pixel field
at 96 DPI and all three heights at 144 DPI stayed under 10 ms at that
percentile.

On x64 a run and its rectangle take 80 bytes. The extra slots cost
up to 40 KiB across the two temporary vectors. Measure glyph storage
separately. A glyph with its advance and offset takes 16 bytes.

In a 406 × 110 field, scroll one row three times, reverse one row at
a time, then scroll three rows and reverse. At 96 and 144 DPI warm
up once and time three sequences through the local graphics flush.
Compare four pairs of optimized builds, reversing order in the middle
two. Use both painters. Repeat the mixed emoji sequence above 400
times, `불🔥떡🍡호랑이🐯콩🌱` 450 times, `👩🏽‍🚒👨‍👩‍👧‍👦` 300 times
and `👩🏾‍🔬 é 12 z ` 512 times in separate paragraphs.

On Windows 11 x64, all 1,152 one-row comparisons and 336 of 384
three-row comparisons finished sooner. For Korean with emoji at
96 DPI the one-row median fell from 24.98 to 12.10 ms in software
and from 27.47 to 13.49 ms on hardware. Hardware still took 16.20 ms
at the 95th percentile. With plain English and with mixed Latin,
Hebrew and Arabic the one-row medians pooled across the two
scales changed by at most 0.04 ms. The three-row hardware median for mixed text
rose from 1.60 to 1.70 ms. These times exclude display refresh.

To measure scroll returns, repeat that eight-step sequence with the
two lengths of Korean above and 300 copies of `👩🏽‍🚒👨‍👩‍👧‍👦`. Use both
painters and scales. In each of four pairs of optimized processes
discard the first sequence and time four. Run the new build first in
the middle two pairs. Measure each step through the graphics flush.

On Windows 11 x64, 576 of the 768 backward steps reused pixels. The
third one-row return fell outside the two saved positions. Across all
backward steps the median fell from 7.21 to 0.08 ms and the 95th
percentile from 18.32 to 9.64 ms. New positions still cost a full
or partial draw. At 96 DPI the hardware 95th percentile for all steps
was 20.68 ms. Neither plain text control reused pixels. The hardware
median across scales went from 1.21 to 1.20 ms for English and rose
from 1.24 to 1.40 ms for mixed Latin, Hebrew and Arabic. These times
exclude input delivery and display refresh.

To measure new positions, start each sequence at the top of a
406 × 110 field. Scroll down one row three times, then three rows
three times. Repeat the scroll return protocol with eight pairs,
reversing the order for the last four. Use the same three paragraphs,
400 copies of `👍👍🏾👍🏻❤️🎶🤝` and 47 numbered copies of the
[Korean note](../host/windows/form/tests/desktop/device.rs).
Include English and mixed Latin, Hebrew and Arabic as controls.

On one Windows 11 x64 PC the 95th percentile for the 3,840
steps with emoji fell from 21.27 to 15.00 ms. At 96 DPI the
median fell from 12.53 to 6.40 ms. At 144 DPI it rose from
6.41 to 6.71 ms. The family emoji median across scales rose from
4.60 to 4.87 ms. For the two controls together the median rose
from 1.09 to 1.12 ms. All 5,376 pairs matched on checksums of
pixels and visible ranges. These timings end at the graphics
flush and exclude input delivery and display refresh.

Repeat at 144 DPI alone for four pairs, running the new build
first in the middle two. Across 960 steps with emoji the median
went from 6.60 to 6.52 ms and the 95th percentile from 12.97 to
12.90 ms. The two trials show no consistent gain at this scale.

To time a wrapping edit, append ` a few more words that wrap to the next row`
and remove it in one edit. Run in the same two fields at 96 and
144 DPI. Use the [scroll test](../host/windows/form/tests/desktop/device.rs)
paragraph, 50 repetitions of the mixed emoji sequence above and
55 of `불🔥떡🍡호랑이🐯콩🌱`. Include plain English and mixed Latin,
Hebrew and Arabic as controls. Time from insertion or deletion through
the local graphics flush. Warm up once and measure eight cycles per
case in each of four pairs of optimized processes. Run the original
before the candidate in pairs one and four.

On Windows 11 x64, 320 of 2,560 paired edits qualified for two
draws. All 320 were deletions and finished sooner. At 96 DPI in
the taller field the scroll test redrew rows 0–21 and 192–219.
With Korean and emoji the
median fell from 55.17 to 29.19 ms in software and from 55.17 to
33.85 ms on hardware, still over 16 ms. For the scroll test in the
shorter field the median across painters and scales rose from 14.58
to 14.80 ms. The shorter field kept a single draw. Drawing twice
across gaps as small as one strip slowed that case at 144 DPI.
These times exclude input delivery and display refresh.

Also compare runs in an unwrapped line or a paragraph that fits the
field. Require the same origin and locally shaped text before and
after the edit. To avoid sampling plain text, check both versions for
a leading surrogate for U+1F000–U+1FBFF, U+FE0F or an extended
pictograph in the Basic Multilingual Plane. Only the run comparison
can authorize reuse. [Check](../host/windows/form/tests/desktop/device.rs)
a trailing digit, text before a mixed-direction suffix and a line
that scrolls sideways at higher scales.

For a note with several paragraphs, use the same comparison when exactly
one paragraph changes below the top of the field. Require the same
surface, wrap width, paragraph count and origins. Keep the bitmap in
place. For each partial repaint, use the same run bounds on every row.
An earlier paragraph can reach down into the damaged area. A later
one can start outside the damaged columns and still cross both edges.
[Check every pixel](../host/windows/form/tests/desktop/device.rs) against
a fresh paint on the same renderer after each of 240 edits. Cover the
last and middle paragraphs, wrapping, mixed scripts, combining marks
and scale changes on software and hardware. Change a digit near the
start of a wrapped paragraph with joined emoji. Check insertions,
deletions and [repeated runs on either side](../host/windows/editor/tests/shaping.rs)
of a change. Verify that marks below the baseline enlarge the clip.

In a 406 × 110 field at 96 DPI put 52 copies of `🦊a אב 12 z`
after `Paris` and a space. Add one space before and after each copy
in both samples. At the boundary after the first space, cycle through
1, 2, 東 and 🦊, replacing the previous entry. Time character delivery through the local
window copy, excluding selection setup and presentation. Perform
four passes, alternating painter order. Per pass discard two cycles
and measure five. Take the 76th of 80 sorted times per painter.
On Windows 11 x64 build 26300, compare four pairs of optimized builds,
reversing order in the middle two. On a paragraph taller than twice
the field, matching both ends and clipping below the changed ink
reduced the median p95 from 15.56 to 6.26 ms on
software and from 14.47 to 7.13 ms on hardware.

Repeat with 45 copies of `👩🏾‍🔬 é 12 z`. The paragraph measures
198 pixels. A cutoff of twice the field height made the editor
repaint all 110 rows of pixels on every edit. At 96 DPI
replacing 1 with 2 left 71 of 72 visible runs unchanged. Only the
first 85 columns of the top 26 rows needed repainting. In four pairs
with the same method, comparing runs as soon as the paragraph
outgrows the field reduced the median p95 from 21.39 to 6.13 ms on
software and from 23.62 to 8.99 ms on hardware. With eleven copies
of ` A paragraph with words and spaces.` the paired differences
included both gains and losses on both painters. The measurements
exclude initial paint and presentation. The 16 ms echo target
remains open.

In the same field put 16 copies of `👩🏾‍🔬 é 12 z` with one space
before and after each copy. Edit at the end using the same cycle and
four pairs of runs. Comparing runs while the paragraph still fit
reduced the median p95 from 8.88 to 1.56 ms on software and from
10.06 to 2.65 ms on hardware. Repeat with three copies in an unwrapped
406 × 38 field. The median p95 fell from 2.52 to 1.01 ms on software
and from 3.53 to 2.16 ms on hardware. With `Short text` and a
space before the edit, 400 replacements per run gave both gains
and losses on each painter.

On one Windows 11 x64 host, the median of four 95th percentiles for
editing the last line of a five-line note fell from 4.87 to 1.21 ms
on software and from 7.12 to 2.51 ms on hardware. Alternate builds
and measure 400 edits per painter per run through the local window
copy. Single-line times overlapped. Measure presentation separately.

Defer ordinary paragraphs from 4,096 UTF-16 units and dense ones from 1,024.
Count a paragraph as dense if at least two thirds of its units are in
U+3400–4DBF, U+4E00–9FFF, U+1F000–1FBFF, U+FE0F or single-unit extended
pictographs. For each picture unit, including U+FE0F, also count up to
one kana letter, Hangul syllable or punctuation mark from the set above.
This keeps mixed text on the worker when typing adds a few Latin letters.
Keep private input on the window thread.

From 1,024 units, also [use the worker](../host/windows/editor/src/tsf/viewport.rs)
for frequent switches from ASCII letters or digits to Han or Hangul.
Ignore other units while counting. Require at least one such switch
per 32 units. A number between labels can make Windows ask for a
different font at every character. Schedule distinct and repeating
labels alike. Keep font reuse and shorter searches independent of
scheduling. A digit alone cannot enable either.

Use the worker when at least 256 UTF-16 units come from
[ranges where a single run can stall input](../host/windows/editor/src/tsf/fallback.rs).
Count across runs and ignore intervening letters from other ranges.
Decode each scalar before deciding whether to count its one or two
units. For example, 128 Adlam letters meet the cutoff. A high
surrogate alone cannot identify such a letter. Keep this decision
separate from shorter font searches and repeated font lookups.

To find expensive runs, repeat up to five letters from each script
to fill about 2,048 UTF-16 units. Compare an unbroken run, words
separated by spaces and words with Latin labels. Average the time
DirectWrite takes to lay out the text at widths of 406 and 370 pixels.
On one Windows 11 x64 system, samples from 175 scripts identified
long delays for Sinhala, Tibetan, Mongolian and Tai Tham among others.
Count units in the selected ranges together with Nko and Mandaic.
These ranges group nearby scripts. Costs depend on the installed fonts.

[Check both sides of the cutoff](../host/windows/editor/tests/shaping/reference.rs)
in short paragraphs and in paragraphs padded with Latin text and
spaces. Mix 127 units of Nko with 128 units from another block.
One Mandaic letter must move measurement to the worker.
[Type across a pending layout](../host/windows/tests/multiline/reflow/dense.rs)
in Sinhala, Tibetan, Mongolian, Tai Tham, Brahmi, Gurung Khema,
Miao and Adlam. Compare Undo, Redo, caret, text service hits,
selection bounds and field pixels with a fresh layout.

In the Gurung Khema and Miao fields, repeat four letters and a
space 32 times. The 128 letters occupy exactly 256 UTF-16 units
and must put layout on the worker. The spaces do not count.

For 24 of the affected scripts, fill about 2,048 UTF-16 units with
short runs separated by spaces. In each cycle append W and wait for
the redraw. Then time W and X together, requesting a draw after
each key. At 96 and 192 DPI, compare four pairs of optimized
processes. Reverse the order in the middle two pairs. Discard the
first cycle and measure three per script and scale. Across 576
paired observations the median time to handle both keys fell from
91.26 to 0.12 ms. Including the wait through GDI flush, the median
fell from 91.26 to 44.13 ms.
This excludes desktop presentation. The 16 ms target remains open.

[Check the threshold](../host/windows/tests/multiline/reflow/dense.rs)
with 4,093 letters and a supplementary character. Type X, undo before
the new text appears, then redo. Require the original text and caret on
undo and compare the final caret with fresh layout. Also check mixed
Latin, Hebrew and Arabic, Thai with numbers and Korean at four scales.

On Windows 11 x64, type W then X with a paint request after each key.
Use 11 paragraphs of 6,560 to 7,680 units, 96, 120, 144 and 192 DPI
and four pairs of optimized builds. Reverse build order for the middle
two pairs. Across the 176 comparisons, moving the cutoff from 8,192
to 4,096 cut median dispatch time from 23.79 to 0.05 ms and time
through `GdiFlush` from 23.79 to 11.36 ms. The worker can measure
both edits together.

For Nko and Mandaic on Windows 11 x64 build 26300, compare four pairs
of optimized builds at 96 and 192 DPI. Reverse order in pairs two and
three. At the end of each paragraph, type W alone, then W and X
together. Ask for paint after each key. Discard one warmup and keep
three trials of each edit per scale. All 192 paired two-key edits in
eight affected paragraphs finished sooner through `GdiFlush`.

With 128 copies of `ߞߊ߲ `, the median for two keys fell from 17.12
to 7.56 ms through flush. With 370 copies of `City ࡌࡀࡍࡃࡀ `, median
time on the window thread fell from 80.42 to 0.13 ms. Time through
flush fell from 80.42 to 36.20 ms, still above the 16 ms goal.
These times exclude keyboard hardware and display refresh.

The handoff can cost time for a single edit. At 96 DPI in a paragraph
of 4,097 English units, median time through flush rose from 0.89 to
0.93 ms over 80 separate insertions per build. In 65,536 units of
Latin, Hebrew and Arabic, both builds already used the worker and p95
remained above 90 ms. These times exclude physical input and display.

On Windows 11 x64 build 26300, repeat `第1区 第2区 第3区 第4区 `
420 times in a 406 × 110 field. Type W and X at the end and ask
for paint after each. Compare four optimized pairs at 96, 120, 144
and 192 DPI. Reverse build order in the middle two pairs. Across
16 pairs, the median time to handle both keys fell from 62.81 to
0.12 ms. Time through `GdiFlush` fell from 62.82 to 31.12 ms.
With 420 copies of `1호선 2호선 3호선 4호선 ` the corresponding
flush times were 29.36 and 14.28 ms. The worker measured only
the final text. This excludes desktop composition.

[Compare](../host/windows/tests/multiline/reflow/dense.rs) two insertions,
undo, redo, caret, TSF hit, selection bounds and all 406 × 110 field
pixels with fresh layout. Exercise Korean labels with pictures and Han
with flag pairs at 96, 120, 144 and 192 DPI. Check [unwrapped fields](../host/windows/tests/multiline/reflow.rs)
separately. Include a [station list and Korean terms](../host/windows/tests/multiline/reflow/dense.rs)
mixed with Latin words. With 420 copies of `A 東京駅 B 新宿駅 C 品川駅 `,
time both rules in one process at 572, 328 and 406 DIPs,
then reverse both orders. On Windows 11 x64 build 26300 the median
time from layout creation through measurement fell from 20.71 to
9.37 ms. With 290 copies of `GPU 렌더링 CPU 테스트 16 ms ` it fell
from 6.70 to 4.03 ms. Exclude paint and presentation. Check every
reused answer against system fallback in a separate run. Compare
length, face and scale before and after a middle insertion.

For [bilingual fields](../host/windows/editor/tests/shaping/reference.rs),
compare both sides of each UTF-16 position with system layout. Repeat
after inserting a letter and a supplementary character. Include Han
next to Hangul, Thai and Arabic, Cyrillic with Hangul or Devanagari,
and columns of Han names separated by tabs. Neither distinct labels
nor repeated labels separated only by spaces, digits or emoji should
qualify through this sample.

Place the caret halfway through the paragraph in a 406 × 110 field at
96 DPI. Type W and X alternately. Discard the first four edits.
Time the next 40 from character delivery through the local drawing
flush. Take the 38th sorted time. Compare four pairs of optimized
builds and reverse the order for the middle two. On Windows 11 x64
build 26300 the median p95 fell from 11.76 to 8.89 ms with 160 copies of
`नाम Name पता Address शहर City ईमेल Email ` and from 9.38 to 6.41 ms
with 200 copies of `A ภูเก็ต B กรุงเทพ C เชียงใหม่ `. With 420 copies
of `A भारत B दिल्ली C मुंबई ` it fell from 23.12 to 17.44 ms.
These times exclude keyboard hardware and presentation.

For [first paint and typing](../host/windows/tests/multiline/reflow/dense.rs),
start with a fresh 406 × 110 field and the caret at the end. Paint,
then type W and X with a paint request after each. Time each phase
through the local GDI flush. Use 96 and 192 DPI, two repetitions per
scale in each of four optimized pairs and the same build order as
above. On Windows 11 x64 build 26300, with 382 copies of
`東京역 서울駅 南京駅 경로道 北駅 `, median first paint fell from
29.61 to 14.82 ms and typing from 28.82 to 13.70 ms. With 605 copies
of four tab-terminated names (東京, 新宿, 品川, 北区), first paint fell
from 22.75 to 10.21 ms and typing from 21.89 to 9.19 ms. Compare
the caret, text service hit, selection and pixels with fresh layout
after Undo and Redo. These times exclude presentation.

[Compare both caret edges](../host/windows/editor/tests/shaping/reference.rs)
at every UTF-16 position before and after inserting a letter and emoji.
For numbered stations include U+200B, U+2028 and U+2029. Check
ordinary spaces, nonbreaking spaces, distinct names and emoji as
controls. Verify each reused face, length and scale against a direct
system request in a separate run.

In a 406 × 110 field, run the [two-keystroke check](../host/windows/tests/multiline/reflow/dense.rs)
with 14 samples of 6,080 to 7,124 units at 96 and 192 DPI. Use four
optimized build pairs and reverse order for the middle two. Discard
one trial per sample, scale and build, then keep two. On Windows 11
x64 the median through local flush across 224 pairs fell from 9.88
to 6.01 ms. The 213th sorted time fell from 16.17 to 9.51 ms. With
420 copies of three numbered stations separated from their numbers
by U+200B, median time fell from 15.88 to 9.49 ms. These times
exclude keyboard hardware and display refresh.

For five more scripts, repeat each phrase below with a trailing
space. In the same field, append W and X with a paint request after
each letter. Send both before submitting the new text to the worker.
Use four optimized pairs on Windows 11 x64 at 96 and 192 DPI with
reuse first in the middle pairs. Discard one warmup and keep three
edits per phrase, scale and process. Times are medians in milliseconds
from W through the local graphics flush, excluding input delivery
and display refresh.

| Repeated text | Copies | System lookup | With reuse | Faster pairs |
| --- | ---: | ---: | ---: | ---: |
| `City ܫܠܡܐ` | 1,000 | 14.02 | 9.74 | 24/24 |
| `שלום ދިވެހި` | 850 | 13.95 | 9.94 | 24/24 |
| `Name ࠀࠁࠂࠃ` | 1,000 | 13.56 | 9.22 | 24/24 |
| `City ߞߊ߲` | 1,100 | 61.84 | 56.35 | 24/24 |
| `City ࡌࡀࡍࡃࡀ` | 900 | 91.43 | 86.78 | 22/24 |

Keep the 512-unit cutoff and the existing limit on whole requests.
Check the caret on both sides of every offset after a middle edit.
A number alone between labels still cannot enable reuse. Nko and
Mandaic remain above the 16 ms goal.

Allow one [worker request](../host/windows/editor/src/tsf/prepare.rs)
per field. Pass text, DirectWrite formatting and any Markdown brushes. [Invalidate the
field](https://learn.microsoft.com/en-us/windows/win32/gdi/invalidating-and-validating-the-update-region)
on completion. Before scheduling more work, accept a completed layout
across revisions only for identical text, decorations, wrap width,
DPI and font generation. An unwrapped input has no wrap width. Recompute offsets
and placement from the live document and selection.

For deferred text, share an immutable rope slice of the paragraph
without its line ending. Preserve the full length including the
break when locating the next paragraph. Convert to UTF-16 when
creating the DirectWrite layout. A burst can then replace pending
input without copying the full paragraph for every keystroke.
On a return to the same paragraph in the same revision of a store,
compare decorations and reuse the layout at a matching width and
scale. Across revisions compare the full text too.

[Type 44 letters](../host/windows/tests/multiline/reflow/jumps.rs)
before an emoji without servicing paint. Check every published edit.
Compare the final pixels, caret and text service hit with a fresh layout
on each side of the emoji. Alternate build order in four pairs. Time
each of the last 40 inputs through the request for paint. Record
the median of the four 38th sorted times. On Windows 11 x64 build
26300 this fell from 156 to 19 µs for a 65,536-unit mixed paragraph
and from 2,540 to 19 µs for 1,048,576 English units. After the burst,
the median wait through flush was still 94 and 96 ms respectively.
These times exclude desktop presentation.

For a [worker reply](../host/windows/editor/tests/shaping/worker.rs),
accept shared rope identity as proof of equal text. Compare the contents
of independently stored paragraphs. In both cases check every decoration.
On Windows 11 x64, matching two requests for 1,048,576 UTF-16 units
of repeated `Latin עברית كتب ` took 60 µs at p95 by content and under
0.01 µs by identity. With separate copies it took 75 and 73 µs respectively.
These are the medians of four paired runs of 100 batches, after four
warmups. Time only the comparison, with 2,048 calls per batch for
the identity hit and one otherwise.

When both paragraphs need the worker, the editor asks for the caret
paragraph first. Until the view is complete, keep one successful
result for another paragraph from an older revision, up to 131,072
UTF-16 units. The paragraph number helps choose what to keep. Require
the same text and formatting checks before reuse. Release unused
results when the view is complete.

An edit can move a paragraph across the caret or split it in two.
When a worker is still measuring a different paragraph from an
earlier revision, its old line number can be misleading. Instead,
count bytes in the rope within one field height plus two rows on
either side of the requested paragraph. Include the requested
line, then subtract its text. The remaining bytes, including line
endings, bound the size of any neighbor. Stop work on a paragraph
larger than that bound. For an unbounded request use the whole
document to compute the bound.

For a range of at most 64 lines, check that the pending text could
fit on one other line. Count bytes including the line ending. A
candidate line must have the same length as the text or one or two
more bytes for LF or CRLF. Stop if no line qualifies. A possible fit
keeps work in progress. Reuse still requires matching text, styles
and layout settings. For larger ranges keep the aggregate check alone
to bound work on the input thread.

[Hold the original request](../host/windows/editor/tests/shaping/worker.rs)
for `東京abcdef` in a five-row field. Keep it beside a new paragraph
after CRLF and when it moves seven lines past the requested paragraph.
Cancel it on a split after 東京 and when eight lines away with only
blank lines between them. Reject the late reply even on return to
the original text. Repeat with the original after the new paragraph,
ending in LF, CRLF or no break. Keep the work in each case. Cancel
it when only four shorter neighbors remain, even though their total
size exceeds the original.
In an unbounded request, check both sides of the 64-line limit.

In the [Letter form](../host/windows/form/tests/desktop/reflow.rs),
submit a paste for layout and press Enter before painting the reply.
Split 4,096 copies of `Latin עברית كتب ` at the midpoint or three
quarters, 4,680 copies of `Αθήνα תל אביב ` at one quarter and
2,572 copies of `GPU 렌더링 CPU 테스트 16 ms ` at the midpoint.
Request an 8 ms delay before Enter, or 21 ms at three quarters.
Prefix each paste with the case and cycle. On Windows 11 x64
compare four optimized pairs, running the new editor first in the
middle two. Exclude the first two of seven cycles per launch.

Time Enter through local GDI flush. The median fell from 138.68 to
88.55 ms and p95 from 174.16 to 122.26 ms. All 80 splits improved.
Undo still needed the original paragraph and rose from 87.12 to
87.35 ms at the median. Splitting the first sample at the midpoint
before submission took 73.12 ms, up from 71.69 ms. Adding a break
at its end after submission took 80.58 ms, down from 81.31 ms.
All 168 pairs including controls and warmups matched on text, caret
rectangles and field pixel hashes after Enter and Undo. These times
exclude desktop presentation.

Repeat the four delayed splits after three paragraphs of 30,000
ASCII letters each. These paragraphs can keep obsolete work alive
if only their combined length is checked. Across 80 paired splits,
the median time from Enter through GDI flush fell from 147.52 to
92.84 ms. The 95th percentile fell from 193.87 to 129.93 ms.
Undo took 88.99 and 90.33 ms at the median. The median sum
of Enter and Undo fell from 238.74 to 185.80 ms.

Use five controls with the first mixed sample. Split before submission,
add a break at the end, press Ctrl+Left and Enter after appending
`parcel`, omit the earlier paragraphs or replace them with a copy
of the original. Across these controls, 47 of 100 splits finished
sooner. With the copy, median time went from 154.20 to 159.09 ms.
All 252 pairs including warmups matched on text, selection, caret
rectangles and field pixel hashes after Enter and Undo. These times
exclude display refresh.

A jump can change the destination without editing any text. When
a key returns the active end of the selection to a paragraph in the
last view of this revision, try painting immediately. A change of
geometry rules out this shortcut. Paint still checks all layout inputs.
Otherwise request a repaint so the latest movement can redirect the
worker before its reply arrives.

When revealing the caret, count the field height in rows, rounding
up. Allow one more row on each side. Each hard paragraph occupies at
least one row. If a missing paragraph is farther than this count from
the one in flight in the same revision, stop that work unless the full
text matches. Keep completed replies available. Page keys, scrolling
and requests to reveal a text range can need rows outside this bound.

[Hold a worker reply](../host/windows/editor/tests/shaping/worker.rs)
for a five-row field. At seven paragraphs keep it. At nine with
identical text keep it. At eight with different text cancel it.
In [Letter](../host/windows/form/tests/desktop/reflow.rs), type W at
the end. Reverse Ctrl+Home with Ctrl+End before submission. Repeat
with Shift after submission. Require the caret and painted selection
immediately, with no app edit. Redirect Ctrl+Home with 41 Ctrl+Down
steps and require a new paint request. Return to W and undo it.

On Windows 11 x64 separate three long paragraphs by 40 short rows
each. Begin at the end. Submit the first paragraph and request an
8 ms delay before the next key. Time that key through the local GDI
flush. Compare four pairs of optimized builds in Letter, with the
earlier build first in pairs one and four. Discard one cycle and take
the median of six per process, then across processes. With 4,096
copies of `Latin עברית كتب ` per long paragraph, returning to the
last took 78.91 ms before and 0.22 ms after. Redirecting to the
middle took 186.31 and 114.15 ms. A direct jump to the middle still
took 87.27 ms. These times exclude physical input and presentation.

When the pending paragraph no longer qualifies for reuse, signal its
worker to stop. Keep the request slot until it replies. Check each
chunk during UTF-16 conversion and check again before `GetMetrics`.
Where a [font callback](../host/windows/editor/src/tsf/fallback.rs)
already handles reuse or shorter searches, return `E_ABORT` from
the next lookup, including requests with font axes. Keep ordinary
paragraphs on system fallback. A callback added only for cancellation
increased the median time to measure 65,536 units of mixed Latin,
Hebrew and Arabic from 88.37 to 108.24 ms on Windows 11 x64. Alternate
both paths in one process at 406 DIPs over eight warm pairs.

On Windows 11 x64, compare four pairs of optimized builds at 96 and
192 DPI. Run the new build first in pairs one and four.
[Type W and X](../host/windows/tests/multiline/reflow/dense.rs)
after 4,096 copies of `Latin עברית كتب `. Submit W for layout and
request an 8 or 21 ms delay before X. Time from W through local
`GdiFlush` after X, including the delay. At 8 ms the median fell from
185.63 to 128.21 ms. At 21 ms it fell from 181.38 to 128.10 ms.
Repeat with 4,200 copies of `Transit رحلات ` and 5,200 copies of
`Lakes אגם `. All 48 delayed pairs improved. When both keys arrived
before submission, the median paired cost rose by 0.75 ms across
24 pairs. Check caret, text service hit, selection pixels and undo
against fresh layout. This reduces the cost of a superseded request.
A movement that needs the old rows can still require two full layouts.
After Up and Home, queued Ctrl+Backspace took a median of 189.46 ms
before the change and 189.21 ms after it across four pairs.

Repeat the delayed typing test with 4,681 copies of `Αθήνα תל אביב `,
5,900 of `Київ بيروت ` and 5,900 of `ქალაქი עיר `. Run the new build
second in pairs one and four. Over these 48 comparisons, median time
through flush fell from 156.18 to 115.96 ms. All delayed pairs improved.
When both keys arrived before submission the median rose from 78.59
to 80.14 ms. Check metrics and both caret sides at every UTF-16 offset,
including [a prefix outside the Basic Multilingual Plane](../host/windows/editor/tests/shaping/reference.rs).
`Öl ماء ` and `Latin עברית كتب ` both contain ASCII letters and
serve as controls.

Measure the same three affected texts eight times in one process,
alternating the two implementations after warmup. With cancellation
requested after 13 ms, the worker stopped early on all 24 trials and
previously ran to completion on all 24. With no cancellation the
median cost rose by 1.31 to 1.56 ms per layout.

Cancellation can arrive after the final check. Discard the
entire reply even if measurement succeeded or Undo restored the text.
Report errors from live requests as usual. [Hold the reply](../host/windows/editor/tests/shaping/worker.rs)
across an edit and Undo to check both cases.

[Submit W](../host/windows/tests/multiline/reflow/dense.rs) at the
paragraph end and immediately type X. Start at W and time through
`GdiFlush` after X. At 96, 120, 144 and 192 DPI, compare four
optimized pairs with the new editor first in pairs one and four.
On Windows 11 x64, across 64 pairs of mixed Latin, Hebrew and Arabic,
numbered Han districts, Hangul with emoji and English, the median
fell from 68.26 to 34.22 ms. For `Latin עברית كتب ` repeated
4,096 times it fell from 186.61 to 91.56 ms. Submission can precede
measurement. These times exclude desktop composition.

If a layout is missing on a new revision, wrapping width or DPI,
repaint before submitting text so a burst replaces obsolete requests.
Keep the previous text and report layout unavailable. Clear the system
caret before invalidating the field. On Windows 11, releasing it after
invalidation can leave the caret visible until the next draw, even
when Windows reports no owner. Notify TSF after paint. Stop
notifications before destroying the field.

The [reflow check](../host/windows/tests/multiline/reflow.rs) replaces
a character and changes width and DPI before the next paint. Compare the
final pixels and TSF hit with a fresh synchronous layout. Check adjacent
long paragraphs and a late result after replacing the entire document.
Leave a wrapped reply pending and request the same text as a single
line. Require a fresh layout even at the same revision, width and DPI.

After the worker completes a 65,538-unit paragraph, insert X and 🦊
in the adjacent short paragraph before consuming the reply. Test both
orders. Require the next paint to finish without another worker round
trip. Compare the caret, pixels and a text service hit in the long
paragraph with a fresh layout. A replacement in the long paragraph
that preserves its length but changes one letter must reject the reply.

Time the insertion through `GdiFlush`, including any wait for a second
layout. Alternate which build runs first. In four pairs on Windows 11
x64 build 26300, reusing the reply cut the median from 104.4 to 16.8 ms
with the long paragraph first and from 108.5 to 15.1 ms with it last.
The initial layout had already finished. These flush times cannot
establish the visual echo p95. Measure cold paste and edits within the
long paragraph separately.

[Repeat with two long paragraphs](../host/windows/tests/multiline/reflow/jumps.rs)
of 65,538 and 16,385 units. Type at the start of the second while
the first reply awaits paint. Check both paragraphs against fresh
layout. Repeat with another edit before paint, then with a narrower
wrap width. Only the width change should make the editor wait for
the first paragraph again. In four paired runs on the same machine,
the median time from the final insertion through flush fell from
117.6 to 28.6 ms for one edit and from 117.8 to 26.4 ms for two.
Both builds rewrapped both paragraphs after the width change.

Skip unmeasured paragraphs that qualify for the worker outside the clip.
Exclude line endings from the count. For scrolling, keep a measured
neighbor only when both the text and every decoration match. Skip
the style lookup for a hidden paragraph with no matching text.
Even one visible pixel requires the full paragraph.
When a key or a drag needs missing geometry, keep the selection
intact until the host measures the row and retries. A drag can
require synchronous layout. Clamping it to the last measured row
loses the movement.

An edit can turn a following paragraph into code without changing
its text. [Edit a fence](../host/windows/form/tests/desktop/device.rs)
above a measured paragraph of mixed Latin, Hebrew and Arabic text.
With the field one row high, paint the edit without waiting for
the hidden paragraph. Increase the height by one pixel. Withhold
the caret until the worker returns the new layout. Reveal the whole
second row and check that its pixels changed. Type a language name
after the opening fence and repeat the reveal. The paragraph stays
in code, so both paints must reuse its layout. Compare the caret,
selection bounds, visible ranges and pixels with a fresh layout at
96, 120, 144 and 192 DPI.

[Keep the field fixed](../host/windows/form/tests/desktop/device.rs)
and shrink the page until only the first row shows. For ordinary
paint, a long paragraph below the page can wait if the document
starts at the top of the field or the remaining hard lines must
fill the field. Otherwise measure it. A short last paragraph can
bring earlier rows back into view. Keep the full field height for
navigation and the wrap width for layout.

Repeat the fence edit and one-pixel reveal with the page clip at
all four scales. Compare the visible text rectangles as well as the
pixels. Start a scrolled field on its second paragraph. Give its
last paragraph enough width to fit on one line. With room for two
rows, defer the last paragraph until Down needs it. With room for
another half row, measure it before paint and show the bottom half
of the preceding row. Match a full layout for both caret positions
and the selection after Down.

[Clip the top of the field](../host/windows/form/tests/desktop/device.rs)
and edit the second paragraph before the first paint. A preceding
paragraph can wait if it ends above the visible area and the preceding
hard lines, at one row each, fill the space above the edit. Otherwise
measure it. When the first paragraph fits on one line, a field two
and a half rows high must move the second row up by half a row.

At all four scales, show only the last row of a two-row field. Check
the edit without waiting, then reveal one pixel or press Up. Both
need the preceding layout. Check the selection after Up. Compare
pixels, the caret, selection bounds, visible ranges and text rectangles
with a full layout on software and in the hardware field trial.
For a scroll or explicit reveal, keep the first row of the full
field available to anchor the reading position across a rewrap.
Reveal the last line with the selection at the start of the
document. Check that the hidden first line is measured and that
the selection stays put.

At a hard break, Right from the measured row enters the next paragraph
at its first visual position. Down from column zero does the same. Left
enters the last visual position of the previous paragraph. Apply the
[wrapped arrow rules](../host/windows/editor/src/tsf/viewport.rs) below.
Use the leading side at the start and the trailing side at the end.
For Left, require room for the last glyph and a clip covering the wrap
width within one pixel. Cross CRLF as one break. Preserve the anchor
with Shift and withhold screen geometry until paint.

[Compare the selection and side](../host/windows/tests/multiline.rs)
with a measured view at 96, 120, 144 and 192 DPI. Wait for Hebrew
letters, a combining sequence, a trailing space or an override.
In the mounted form, end a long paragraph in W and put enough short
rows after it to fill the field. Press Left from the first short
row and type 🦊 without an intervening paint. Require the insertion
immediately after W before the worker replies. Undo, cross the break
in both directions and repeat the insertion on measured text.
Compare the final caret and time the first edit through local flush.

An arrow or page key can be the first request for an unseen paragraph.
Queue the movement and following input on the active field. Request
one extra row in the direction of the arrow or one screen for a page
key. Use the same background worker as for a paste. Leave an unseen
long paragraph on the opposite side unmeasured. Check the edit target
before using the rows. If a character follows the arrow, keep the old
pixels until the edit succeeds or the field refuses it. Page movement
requires a painted view.

[Fill the clip](../host/windows/tests/multiline/reflow.rs) with short
lines above or below a 65,536-unit mixed-direction paragraph. At 96,
120, 144 and 192 DPI require Home and typing to paint without waiting
for that paragraph. Compare the caret, a text service hit and pixels
with a full layout. Expose one more pixel, hide the paragraph, edit
and scroll back. Compare arrow and drag selections at both edges.
Repeat the drag with nine pixels of the short row outside the clip.
Check the row under the pointer up to one line beyond the field.
In the [form](../host/windows/form/tests/desktop/services.rs), verify
the system caret before moving up into the pasted text and typing.
Place five visible lines between two unmeasured paragraphs. Compare
the selection and active end after each Shift+arrow and Shift+Page
movement with the fully measured view. Require a second request on
the opposite side. In the form, press Up into a hidden paragraph and
type Y without an intervening paint. Require both handlers to return
before the edit reaches the store. Verify the inserted range and
caret again after undo, Down, Up and typing Y on the measured text.

Time the editor from the first draw through Home, insertion of X and
`GdiFlush`. On Windows 11 x64 build 26300, one observation per edge
and scale took 85.68 to 99.41 ms when the editor measured the hidden
paragraph and 2.19 to 3.15 ms when it skipped that work. These samples
exclude document creation, key delivery and display refresh. They
establish no bound on editing inside the long paragraph.

When a visible neighbor still needs layout, retain the completed
rows of the pending view for Home, End and arrow keys. Their relative
positions survive a vertical shift of the whole view. Require the
current revision and no open composition. Discard the rows on the
next layout attempt or a geometry or font change. Keep screen hits,
page movement, the system caret and text service geometry tied to the
painted view. Wait when the motion would enter a missing row. Remember
the preferred column only when vertical movement succeeds. A failed
move can be retried at a different scale.

[Compare pending movement](../host/windows/tests/multiline/reflow.rs)
with a complete layout on both sides of a long neighbor, including
wrapped text, selection with Shift, a width change and a scale change.
Compare the final caret and pixels after insertion. At 96 DPI try
moving down into a missing paragraph. Retry at 192 DPI and compare
with a fresh movement there.

An arrow can cross a letter or digit when the caret is on its
[leading or trailing edge](https://learn.microsoft.com/en-us/windows/win32/api/dwrite/nf-dwrite-idwritetextlayout-hittesttextposition)
while its paragraph is still wrapping. From its leading edge, move
forward over the grapheme. From its trailing edge, move backward.
Both edges belong to the same grapheme even where its neighbor
wraps. Moving away can enter a different row or run.
[While the next paragraph wraps](../host/windows/tests/multiline/reflow.rs),
move Right over a Latin letter and require Down to wait for the rows.
Replace the document before the measurement returns. Its late arrival
must leave the replacement and its caret intact.

Apply this rule in wrapped and single-line fields. Check the shared
grapheme boundaries on both sides. Require a letter, digit or
consonant group as described below. Limit the grapheme to 64
UTF-16 units. For Latin, Greek, Cyrillic, Han and kana letters of
class L, Right enters from the leading edge. For Hebrew and
Arabic letters of class R or AL,
Left enters from that edge. [UAX #9 W3](https://www.unicode.org/reports/tr9/#W3)
turns AL into R. Under [I1](https://www.unicode.org/reports/tr9/#I1)
and [I2](https://www.unicode.org/reports/tr9/#I2), L ends at an even
level and R at an odd one. An isolate or embedding can change the
level while preserving this parity. A directional override can
change the letter's type. Wait for layout in that case. Preserve
the new edge and the selection anchor. Keep screen geometry
unavailable until paint.

For a [precomposed Hangul syllable](../host/windows/editor/src/tsf/edge.rs)
from U+AC00 through U+D7A3, move Right from its leading edge or Left
from its trailing edge. These syllables have [bidi class L](https://www.unicode.org/Public/UCD/latest/ucd/extracted/DerivedBidiClass.txt).
Require the syllable to fill the whole grapheme. A following jamo can
join even a syllable that already has a final consonant under
[UAX #29 GB7 and GB8](https://www.unicode.org/reports/tr29/#GB7).
Wait for layout on decomposed syllables, added jamo, marks and
directional overrides. Keep the rules for collapsing a selection
and crossing from a neighboring row unchanged.

For Devanagari and Bengali, Right crosses a whole grapheme from
its leading edge. Left returns from the trailing edge. A vowel sign
can appear to the left of its base, as in `कि` and `বি`. Keep it
with the base in both directions.

[Start with a consonant](../host/windows/editor/src/tsf/edge.rs)
in U+0900 through U+09FF. Allow one more consonant joined by a
virama under [UAX #29 GB9c](https://www.unicode.org/reports/tr29/#GB9c).
Allow one vowel sign (U+093E–094C or U+09BE–09CC), then one mark
from U+0901–0903 or U+0981–0983. Both are optional. Require the
same script throughout. Each character has class L or inherits L
under [UAX #9 W1](https://www.unicode.org/reports/tr9/#W1).
Wait for layout on longer conjuncts, join controls, a final virama
or additional marks. These rules apply only when stepping across
one grapheme. They cannot order the ends of a selection.

For a single ASCII, Arabic-Indic, extended Arabic-Indic or fullwidth
digit, move Right from the leading edge and Left from the trailing
edge. [W2](https://www.unicode.org/reports/tr9/#W2) and
[W7](https://www.unicode.org/reports/tr9/#W7) can change the digit's
type from EN to AN or L. All three types end at even levels under
I1 and I2. The digits can still be surrounded by right-to-left
text. Use the direction only to cross one digit from a known edge.
It does not establish which end of a selection appears first. Wait
for layout on directional overrides, marked digits and keycap emoji.

[UAX #9 W1](https://www.unicode.org/reports/tr9/#W1) gives
nonspacing marks the direction of the preceding letter. Accept
them on the left-to-right letters above. On Hebrew letters U+05D0
through U+05EA accept one mark from U+05B0 through U+05BC. On
Arabic letters U+0621 through U+063A and U+0641 through U+064A
accept one from U+064B through U+0652. Wait for layout on other
right-to-left combinations and on letters with joiners.

Direction alone cannot predict every trailing hit. At a width of
six pixels on Windows 11 x64, step left over alef with U+0301 and
then right. The painted caret stayed after the mark. Using direction
alone returned it to the start. [Require layout](../host/windows/tests/multiline/reflow.rs)
in this case and on shin with two identical vowel points.

[Compare both steps](../host/windows/tests/multiline/bidi.rs) with
painted text at four scales, with and without Shift. Check that a
step away from an interior edge still waits when the row is unknown.
In the [mounted form](../host/windows/form/tests/desktop/reflow.rs),
press Ctrl+Left after a paste to reach the last word. Move into the
first letter, select it with Shift and the opposite arrow, then type
X. Undo and repeat on painted rows. Require the same edit and caret
in English, Hebrew and Arabic. Repeat with a decomposed acute accent
in `école` and the first vowel marks in `סֵפֶר` and `كُتب`.
Undo must restore the exact sequence and select the entire letter.

On Windows 11 x64, paste a number and 4,096 copies of
`Latin עברית كتب ` followed by a word. Press Ctrl+Left. For
`draft`, press Right. For `كتب`, press Shift+Left. For `שלום`,
press Left then Shift+Right. Type X and time from paste through
GDI flush. Use four optimized build pairs, reversing the middle
two. Discard two of seven cycles per case and build.

The median fell from 177.5 to 89.4 ms over 60 pairs. All 60 edits
reached the form before a layout reply. Every caret matched. The
interval excludes physical input and display refresh. The final
layout still exceeds the 16 ms echo target.

[Compare both steps](../host/windows/tests/multiline/bidi.rs) in
`किताब`, `हिंदी`, `क्षिति`, `বিকেল`, `বাংলা` and `ক্তি`. Include
an adjacent right-to-left run and a word inside an isolate.
Check movement into a paragraph from both ends, including before
and after a CRLF.

In the [mounted form](../host/windows/form/tests/desktop/reflow.rs),
select the first grapheme of `किताब` or `বিকেল` with Ctrl+Left,
Right and Shift+Left. Type X, undo and repeat on painted text.
Require the same replacement range, selected text and caret.

On Windows 11 x64, compare 13,524 sequences with DirectWrite.
For each consonant, combine every allowed vowel sign and final
mark, including their absence. Also test every consonant pair
in the same script with a virama, with and without the short i
sign. Put each sequence between a Hebrew letter and `न` in groups
of up to 128 after 256 copies of `Latin עברית كتب `. Test widths
of 6, 31, 201 and 406 pixels at 96, 120, 144 and 192 DPI and
an unwrapped line at 320 pixels and 96 DPI. All 270,480 Right
and Left steps with and without Shift matched the painted range,
active end and caret side.

For timing, paste 4,096 copies of the same mixed text followed
by `किताब`, `বিকেল` or `हिंदी`. Replace the first grapheme as above.
For `বাংলা`, use Shift+Left alone to select the last one. Undo
each replacement. Run four optimized pairs with the new build
first in the middle two, then repeat with the order reversed.
Exclude the first two of seven cycles per launch.

All 160 replacements reached the form before the first paint after
paste, up from none. Median time from paste to delivery fell from
90.97 to 0.80 ms. Through GDI flush it fell from 189.82 to 93.37 ms.
Undo then had to lay out the original text. Its median through
flush rose from 5.71 to 95.50 ms. The caret rectangles and field
pixels after replacement and the selected text and pixels after
Undo agreed in every pair. The timings exclude physical input
and display refresh. Drawing still exceeds the 16 ms target.

The median sum of edit and Undo times through flush went from
195.50 to 189.62 ms. The same sum for a Latin letter went from
206.82 to 195.22 ms. For a Hangul syllable joined to a trailing
jamo it went from 200.68 to 190.28 ms. The Latin edit always went
through early. The joined syllable always waited. Both controls
varied more than the change in the combined time.

[Compare the two arrow steps](../host/windows/tests/multiline/bidi.rs)
with and without Shift in `서울` and `한국`. Test a syllable after a
Hebrew letter and inside a right-to-left isolate. Check the inward
step at both paragraph edges. [Require layout](../host/windows/tests/multiline/reflow.rs)
for a decomposed syllable, a trailing jamo, a tone mark and a
directional override. In the [form](../host/windows/form/tests/desktop/reflow.rs),
press Ctrl+Left, Right and Shift+Left after pasting each word at
the end of a long paragraph. Type X. Undo must restore and select
the first syllable. Repeat on painted rows and match the caret.

On Windows 11 x64, divide all 11,172 precomposed Hangul syllables
into groups of at most 512 in code point order. Put 256 copies of
`Latin עברית كتب ` before each group. At each syllable,
step Right and back with and without Shift. Use 6, 31, 201 and
406 pixels at 96, 120, 144 and 192 DPI respectively and one
unwrapped line at 320 pixels and 96 DPI. All 223,440 movements
matched the painted selection, active end and caret side.

For timing, paste 4,096 copies of the mixed text followed by `서울`
or `한국`. For `한글`, press Shift+Left alone to select the last syllable.
For `바다`, select the first syllable after 2,570 copies of
`GPU 렌더링 CPU 테스트 16 ms `. Type X in each case. Prefix each
paragraph with the case and cycle. Run four optimized pairs with
the new build first in the middle two, then reverse every pair
and time Undo separately. Exclude two of seven cycles per launch.

In all 160 pairs the edit reached the form before the first layout
reply, up from none. The median from paste to delivery fell from
86.66 to 0.79 ms and through local GDI flush from 177.40 to
90.05 ms. All replacement ranges, caret rectangles and field pixel
hashes matched. In separate controls, replacing the first letter of
`draft` always went through early. Replacing a final `가` joined to
U+11A8 always waited. Both controls also drew faster at the median,
by 15 and 22 ms in paired comparisons.

Undo now needs the original rows. In the second 80 pairs its median
through flush rose from 5.56 to 92.12 ms. The median sum of editing
and undoing was about 183 ms with either build. All restored ranges
and field pixel hashes matched. These times exclude display refresh.

In a single-line field the arrow can also move away from the
current edge between simple letters of the same strong direction.
Follow the direction of the run. At a field edge allow movement
into a left-to-right run. For this check require a single scalar of
grapheme break class Other on each occupied side of the caret.

For digits and punctuation require left-to-right bounds on both sides.
Scan past up to 64 printable ASCII characters or marks from the
[punctuation list](../host/windows/editor/src/tsf/edge.rs) in each direction
to a strong left-to-right letter or a field edge. Between these bounds [W7](https://www.unicode.org/reports/tr9/#W7)
resolves European numbers to L. A [bracket pair](https://www.unicode.org/reports/tr9/#N0)
crossing a bound encloses an L. A pair inside cannot enclose an R.
[N1](https://www.unicode.org/reports/tr9/#N1) resolves remaining neutrals
to L. Always shape the complete paragraph.

[In a wrapped field](../host/windows/tests/multiline/bidi.rs), Right
from the paragraph start or Left from its end can move over one whole
grapheme before layout. Use the document edge or a hard break. Exclude
positions inside CRLF. Keep the single-unit rule for graphic ASCII,
listed punctuation and Latin, Greek, Cyrillic, Han or kana letters
when crossing from a neighboring row. A final space or wide glyph can
fall outside the clip used for the hit from that row.

From the edge itself, also admit a space, a single precomposed Hangul
syllable, a regional indicator or flag pair, a neutral pictograph
sequence with joiners, skin tones or emoji presentation selectors, or
a Latin, Greek, Cyrillic, Han or kana letter with optional nonspacing
marks. Admit the same Devanagari and Bengali graphemes described
above. Limit this check to 64 UTF-16 units.
In the absence of explicit direction changes, a neutral at a
level-zero paragraph edge resolves to L under [N1 and N2](https://www.unicode.org/reports/tr9/#N2).
A [nonspacing mark](https://www.unicode.org/reports/tr9/#W1) follows
the direction of its base. Keep keycaps and unresolved clusters on
the measured path.

[Check all 95 printable ASCII characters](../host/windows/editor/tests/tsf.rs)
beside a Latin letter. Compare both keys with and without Shift at 96,
120, 144 and 192 DPI against a painted view, including inside a document.

[Paste a mixed paragraph](../host/windows/form/tests/desktop/reflow.rs)
ending in a space, a fox, a joined firefighter emoji, an accented e
or a flag. Press Left and type X. Require the edit before the first
layout reply. Undo, go to the end and repeat on painted text. Compare
the insertion offset and caret.

On Windows 11 x64, use 4,096 copies of `Latin עברית كتب ` before
each ending. Time the paste, Left and X through `GdiFlush`. Run four
pairs of optimized builds with the new build first in pairs one and
four. In each run discard the first cycle and measure three more.
Across 60 comparisons, the median fell from 177.36 to 93.18 ms.
Ending in W already took the shorter path and stayed near 93 ms.
The final paragraph still needs a full layout. These measurements
exclude physical input and display presentation.

In the mounted form paste a long mixed paragraph ending in `W`, `Done.`,
`v2.0`, `end)` or `東京。`. Press Left and type 🦊. Require the insertion
before the last character while layout is pending. Compare the caret
after undo and retyping with a painted movement. In a single line,
compare a trailing bracket with a run of 65 exclamation marks.

When a selection spans a hard break, Left collapses to its start and
Right to its end. The endpoints must be on different rows, whatever the
reading direction of their runs. While layout is pending, compare the
two paragraph numbers in the [live document](../host/windows/editor/src/tsf/viewport.rs)
before waiting for the rows. Keep the same wrap side as a painted
collapse. Keep geometry unavailable until paint. A break outside the
selection gives no information about which endpoint is farther right.

On one hard line the leading hit of the first selected scalar and
the trailing hit of the last can lie on the same row. In a paragraph
with implicit directions, a visible left-to-right letter at either endpoint
separates the hits in logical order. The letter stays at level zero
under [UAX #9 I1](https://www.unicode.org/reports/tr9/#I1), so [L2](https://www.unicode.org/reports/tr9/#L2)
cannot reverse a run across it. Wrapping can move the second hit to a
later row. Keep the leading edge for Left and the trailing edge for
Right, even at a soft wrap.

On painted text, compare horizontal positions first. If the last hit
is no farther right and its vertical position differs, check whether
the first selected row ends inside the selection. Fallback fonts can
put the hits at different heights on one row. For example, Left on
`𠮷い` must move to the start even if the first glyph sits lower.

Use the same Latin, Greek, Cyrillic, Han and kana letters as for an
inward arrow. Exclude a selection ending inside CRLF. If neither
endpoint qualifies, wait for the rows. [Compare both keys](../host/windows/tests/multiline/bidi.rs)
with painted text at 96, 120, 144 and 192 DPI in wrapped and single-line
fields. Check the selection, active end, wrap side and withheld
geometry. Keep both right-to-left endpoints, isolates and overrides
on the measured path.

[In the mounted form](../host/windows/form/tests/desktop/reflow.rs),
paste two long paragraphs with mixed directions. Select all with
Ctrl+A or extend back to the start with Ctrl+Shift+Home. Press Left or
Right and type X before the first layout reply. Check the edit, Undo
and the caret against the same keys on painted rows. Repeat within
one paragraph with a left-to-right letter at just one endpoint.
For a selection starting after a break with neither endpoint known,
require the arrow to wait.

On Windows 11 x64 run four pairs of optimized builds, reversing the
middle two. Paste a short line followed by 4,096 copies of
`Latin עברית كتب ` and a digit. Press Ctrl+A, Right and X. Measure
from paste through GDI flush. Discard two cycles, take the median of
six, then the median across runs. This fell from 177.3 to 91.4 ms.
With the long paragraph first and Left instead of Right, the short
last paragraph already supplied the active row. That case went from
90.3 to 91.1 ms. These intervals exclude physical input and display
presentation.

Repeat on a single paragraph of about 65,540 UTF-16 units. Put a
left-to-right word first, last or at both ends. Type X after Left
for the first case and Right for the others. Select backward with
Ctrl+Shift+Home for the second case. Across four pairs of builds,
discard the first two of seven cycles per case and build. The median
from paste through GDI flush fell from 176.7 to 89.0 ms across 60
pairs of edits. All 60 new edits reached the form before the first
layout reply. With two right-to-left endpoints or an explicit
override, all 40 waited. Their median went from 181.3 to 181.0 ms.
Every final caret matched. The 16 ms echo target remains open.

DirectWrite lays out each hard paragraph separately. For a step
before layout or a collapse within one paragraph, wait on U+2028,
U+2029 or an explicit override in that paragraph. Wait on embeddings
and isolates too, except when stepping into one strong letter from
its known edge. For a move into a missing row across a hard break,
check the destination paragraph.

Cache the presence of isolates and embeddings by paragraph number
and text revision. [Step into A](../host/windows/tests/multiline/bidi.rs)
in an unterminated right-to-left isolate containing `AB!`. Return
to its leading edge. Left at the end and Left on the selection AB
must still wait for layout. Wait on an unknown run or row, uncertain
selection order, open composition or uncertain cluster. Withhold
geometry until paint.

[Compare the middle paragraph](../host/windows/tests/multiline/bidi.rs)
with painted text between an override and an isolate. Move to each
neighbor without editing, then insert an override in the middle
paragraph. Require layout in all three cases. [Move Down from
column zero](../host/windows/tests/multiline/reflow.rs) into a paragraph
that starts with `(W`. A control in the destination must delay the
move. A control in an earlier paragraph must leave it available.
[Replace a letter and undo](../host/windows/form/tests/desktop/reflow.rs)
in English and Hebrew after a separate paragraph with a control.

On Windows 11 x64 repeat the Ctrl+Left replacement above with
4,096 copies of the mixed text before the word. Put an override
in the preceding paragraph for `draft` or an isolate there for
`עברית`. Use four pairs of optimized builds, reversing the middle
two. Discard two of seven cycles per case and build.

All 40 edits reached the form before layout, up from zero. Median
time from paste through GDI flush fell from 174.2 to 88.3 ms. With
16,384 plain 64-byte lines and 256 copies before `draft`, median
dispatch for the two arrows and X fell from 0.630 to 0.085 ms.
These timings exclude physical input and display refresh.

Repeat in one paragraph with an isolated number before the mixed
text, an open left-to-right isolate or an open right-to-left
embedding. Replace the first letter of `ירושלים` in the second
case and `draft` in the others. All 60 edits reached the form
before layout, up from zero. Across these pairs median time from
paste through GDI flush fell from 175.3 to 87.4 ms. At p95 it fell
from 202.7 to 95.6 ms. The two arrows and X took 0.137 ms to
dispatch at the median, up from 0.022 ms to queue them.

With an override around earlier text all 20 edits waited in both
builds. Without controls all 20 went through before layout in both
builds. All 100 paired caret rectangles matched. The long paragraph
still exceeds the 16 ms target.

Repeat with the marked letters in `école`, `סֵפֶר` and `كُتب`.
Open a left-to-right isolate before the mixed text in the Arabic
case. All 60 replacements reached the form before layout, up from
zero. Time from paste through GDI flush fell from 184.7 to
88.6 ms at the median and from 238.0 to 98.2 ms at p95.

With precomposed é all 20 edits went through early in both builds.
With a directional override on earlier text in the same paragraph,
all 20 waited in both builds. All 100 paired caret rectangles
matched. Both controls also ran about 10% faster, so the timings
include variation between runs. They exclude physical input and
display refresh.

Replace the first digit of `2048`, `٢٠٤٨`, `۲۰۴۸` or `２０４８` after the
same 4,096 copies. For Arabic-Indic digits open a right-to-left
isolate before the mixed text. Press Ctrl+Left, Right and Shift+Left,
then type X. Require Undo to restore the digit and its selection.

All 80 edits reached the form before layout, up from zero. Median
time from paste through GDI flush fell from 195.4 to 91.7 ms and
p95 from 245.9 to 96.1 ms. Median key dispatch rose from 0.261 to
0.336 ms. With `draft` all 20 edits went through early in both
builds. With an override around earlier text and `2048` at the
end, all 20 waited in both builds. Median times also fell by 12
and 17 ms in those controls. All 120 paired caret rectangles
matched. The long paragraph still exceeds 16 ms.

In plain fields, apply edits directly until a movement needs missing
geometry. Save that movement and subsequent keys in order. Include
UTF-16 units, Backspace, Delete, line breaks and keyboard history
commands. Record the repeat count and whether deletion is by word
when the key arrives. Record one Undo for Ctrl+Z and one Redo for
Ctrl+Y or Ctrl+Shift+Z per key message. Apply each in order, after
the preceding edits have reached the live store. Keep the original
focus binding and use the latest viewport. Check the revision,
selection, active end and wrap side before accepting more input or
resuming on paint. Retry the first pending key as each paragraph
arrives. In the [mounted form](../host/windows/form/tests/desktop/services.rs),
paste a 65,536-unit paragraph followed by a short one. In the short
paragraph press Home and Right twice, then type 🦊. Require the edit
before the first worker reply. With two long paragraphs require a
queued Home and character to take effect on the active paragraph's
reply while its neighbor is still pending.

When an edit follows queued keyboard movement, locate the edit
before painting. Arrows, Home and End can use completed rows. Word
and paragraph moves, Ctrl+Home, Ctrl+End and Select All use the live
text. A shortcut between a row move and a replacement must not
flash the unedited text or its selection. Check the remaining keys
against the new selection after each movement. Keep the previous
pixels and hide the caret while the new text wraps.
Keep those rows for undo. Withhold screen coordinates from text
services and publish no layout change until the field paints. If the
edit is refused, show the movement on the original text.

In the mounted form, paste 16,384 letters, press Home and type 🦊.
Sample the field before the worker starts and after the edit reaches
the app. Require the same pixels and no caret until the edited layout
arrives. Check the new pixels and caret, undo the two UTF-16 units
and require the caret at the line start without another worker
reply. Repeat with Up, Home and three Right presses in one message
before the emoji. Compare the insertion offset and caret before and
after undo with the same keys painted one at a time. Wrapping can place the caret on the next line.
In a full field, verify that a rejected insertion leaves Home visible.
Page keys still need a painted viewport.

In the [mounted field](../host/windows/form/tests/desktop/held.rs),
capture the field with the caret hidden. Show the caret and check
that the pixels change. Paste 4,096 repetitions of a numbered stop.
The field must match the capture with the caret hidden and have no
caret owner while it waits for paint. Press Home, hold Ctrl and Shift
and press Left, Right, End or Down. Type X. Check the
field pixels after each requested paint through delivery of the edit.
Keep the old pixels and withhold the caret and selection bounds
while the replacement wraps. Undo must restore the original text and
select the replaced range. Repeat on painted rows. Compare the edit,
caret and final pixels.

On Windows 11 x64, paste 4,096 copies of `Latin עברית كتب ` followed
by 32 copies of `ticket price `. Repeat the Left and End cases in
four pairs of optimized processes, reversing the middle two pairs.
Discard two of seven cycles per case and process. All 40 edits kept
the previous pixels while the replacement wrapped, up from zero.
With Shift+Right alone all 20 did so in both builds. With Ctrl+Shift+Home
the shortened text finished on the same paint in both builds.

All 80 pairs matched on the replacement range, final caret and field
pixels. For the Left and End shortcuts together, median time from
paste through GDI flush was 181.9 ms before and 180.8 ms after.
The 95th percentile rose from 238.5 to 240.7 ms. These times include
sampling the field around the edit. Home still needs the original
rows and the replacement still needs layout.

A text service can change the target while handling a notification
from a queued key. Check the target before replay and between keys.
Keep edits already applied, discard the remaining commands and signal
the refusal. Take fresh input at the new target. Use no such buffer
for the private field.

A UI Automation client can select a text range or replace a single-line
value outside a TSF lock. Count these calls and TSF write grants only
when they change the text revision, selection, active end, wrap side,
composition or conversion target. Compare the count across replay so
the host's own edits can advance the caret. Preserve the queue for
reads, unchanged selections and refused replacements.

Include the service change count in each saved input target. Two
completed requests can move the caret and restore it before the host
resumes. [Discard the pending drag, paste and queued typing](../host/windows/form/tests/desktop/actions.rs)
even when the final selection matches. [Reject a split character](../host/windows/editor/tests/tsf.rs)
if the two UTF-16 units arrived on opposite sides of these requests.

[Test the draft](../host/windows/form/tests/desktop/reflow.rs) on a separate
desktop. Paste a long paragraph, press Up and Home, then send two
presses of an edit key in one message and type 🦊. Check Backspace and
Delete with and without Ctrl, and Enter. No edit may reach the app before
the rows arrive. Compare both splices, the caret and two undo steps with
the same keys on painted rows. Switch fields with Tab while Delete and
Enter are pending. Require both edits in the original field. At the
length limit, a refused Enter must leave the caret where Home put it.

In a 16,384-unit paragraph, queue Home, X and Z. Move the caret from
a TSF callback during Home and require neither letter. Move it after
X and require only X. Repeat with Delete or Ctrl+Z in place of Z.
Type Y and check its insertion at the new caret. Changing only the
active end during Home must also stop replay. Reading the selection
or repeating it unchanged must allow both X and Z.

From the same notification, call the mounted [Text provider](../host/windows/src/field/control/access/range.rs)
to select the whole paragraph during Home. Require no edit. Select
the paragraph after X with Delete pending. Keep X and the painted
selection. In both cases, fresh Y must replace that selection. Selecting
the current caret after X must let Z through.

In a single line, queue Left, X and Z at a mixed-direction ending
that needs layout. After X, call the [Value provider](../host/windows/src/field/control/access.rs)
to set the value to `Trip`. Require X and the replacement in order
with no Z. Repeat with a line break in the replacement. Require
`E_INVALIDARG` and both letters at their original offsets.

After Up, Home and two Ctrl+Backspace presses in one message, press
Ctrl+Z, Ctrl+Y, Ctrl+Z and Ctrl+Shift+Z before the first repaint.
Require all five changes in order after the rows arrive. Compare each
range, replacement and final caret with the same keys on painted rows.
Send WM_UNDO during a queued Redo and require the complete sequence
before the call returns.

On Windows 11 x64, compare four pairs of optimized builds, running
the new build first in pairs one and four. Prefix 4,096 copies of
`Latin עברית كتب ` with a digit and a space. Append 30 copies of
`alpha beta `. After the queued word deletion, time from the first
Ctrl+Z to the return of the last shortcut and to local GDI flush.
With Undo alone, median dispatch fell from 93.98 to 0.005 ms and
time through flush rose from 93.99 to 95.47 ms. With all four
shortcuts, dispatch fell from 88.91 to 0.020 ms and time through
flush fell from 187.60 to 177.36 ms. The window can process input
while the worker lays out the original rows.

Finish pending input before switching focus, transferring text, handling
WM_UNDO or a menu command, submitting or processing a pointer gesture.
Resolve the selection before interpreting Shift+Delete as Cut.
At 64 commands or units, finish before buffering more. These
boundaries can require synchronous layout. In the [mounted form](../host/windows/form/tests/desktop/services.rs)
test Home followed immediately by typing, undo after a focus switch,
arrows and a surrogate pair during a focus switch and an independent TSF
selection. In an unbounded single-line input, paste a mixed-direction
paragraph, press Left and enter a supplementary character before the
layout arrives. At a final Latin letter and after `tail!` or `tail)`
verify the splice before paint. After 65 exclamation marks require
the key to wait. Undo must remove just the inserted character in each case.
Measure dispatch, the edit and time through paint separately.
A fast dispatch cannot qualify visual echo.

The [multiline check](../host/windows/tests/multiline.rs) uses the native
breaker as a reference. At 96 DPI, draw 20 rows of 64 bytes with two
styled ranges per row. Warm up with 20 changes and time 200 single-unit
replacements through `GdiFlush` on each document size. Require one new
paragraph layout per replacement and compare the styled pixels with a
fresh paint. The W2 timing bar still needs the shared breaker under D3.

Reuse a [software Direct2D target](https://learn.microsoft.com/en-us/windows/win32/api/d2d1/nf-d2d1-id2d1factory-createdcrendertarget)
and its backing bitmap. Hide the [system caret](../host/windows/editor/src/tsf/line/caret.rs)
before copying. [Flush GDI](https://learn.microsoft.com/en-us/windows/win32/api/wingdi/nf-wingdi-gdiflush)
before publishing its new position. [Check](../host/windows/editor/tests/tsf.rs)
the position during a copy, on failure, after a height change and on focus loss.
An edit retires geometry. A transform invalidates layout before the next
query. Test a real TSF composition and a hit on its glyph.

The optional `gpu-fields` trial shares one [hardware-only Direct2D
target](https://learn.microsoft.com/en-us/windows/win32/api/d2d1/ne-d2d1-d2d1_render_target_type)
among ordinary fields of a form. Create it on the first draw that needs
it. Bind the field's own bitmap, draw text and selection with the same
layout and finish the GDI copy before publishing geometry. Keep password
fields and placeholders on software. If initialization
or drawing fails, discard the [target and its brush](https://learn.microsoft.com/en-us/windows/win32/direct2d/render-targets-overview)
and repaint the whole field in software before publishing geometry.
A field holds only a weak reference to the target that painted its
pixels. Reuse neither pixels nor selection layers across targets.
If the target had completed a draw, allow one fresh attempt on the
next paint. If creation or the first draw fails, stay on software.

Use the visibility check for accessible text ranges to decide when
ordinary fields may acquire hardware. Paint on software while an
[ancestor is hidden](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-iswindowvisible)
or the [form is minimized](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-isiconic).
Release the shared hardware target on hide or minimize. Let Windows
send size and move messages through the [default window procedure](https://learn.microsoft.com/en-us/windows/win32/winmsg/wm-windowposchanged).
Keep only [the target’s factory](https://learn.microsoft.com/en-us/windows/win32/api/d2d1/nf-d2d1-id2d1resource-getfactory)
for the next visible hardware draw. Share it across the form.
Creating another factory on every restore delays the first frame.
In Letter on Windows 11 x64, using each field’s software factory
raised median private memory after hiding from 43 to 70 MiB.
Discard the idle factory on display and connection changes. A failed
first draw leaves the form on software across a hide and a restore.

[Paint both fields](../host/windows/form/tests/desktop/services.rs)
before showing Letter and again while hidden and minimized. Require
zero live field targets before and after each hidden paint. On each
restore, require hardware, the same selection and matching pixels.
Undo the edit after both cycles. For timing, alternate hide and
minimize. Measure from restore through the field update and GDI
flush. Read [private bytes](https://learn.microsoft.com/en-us/windows/win32/api/psapi/ns-psapi-process_memory_counters_ex)
after each hide. Discard two cycles per process and keep ten.
Run four build pairs, reversing the middle two. Check the selected
pixels after each sample. Releasing a field target does
not establish that the driver released a device. D4 still requires
process memory and reveal measurements on the utility shell.

In the trial, [subscribe](https://learn.microsoft.com/en-us/windows/win32/api/wtsapi32/nf-wtsapi32-wtsregistersessionnotification)
to connection changes for the window's session and unsubscribe before
destroying the window. On a [console or remote disconnect](https://learn.microsoft.com/en-us/windows/win32/termserv/wm-wtssession-change),
release the target and suspend hardware draws. On either connection
or a [display change](https://learn.microsoft.com/en-us/windows/win32/gdi/wm-displaychange)
while connected, retry hardware on demand. Invalidate screen geometry
until repaint. Preserve the document, selection, Undo and reading
position. Keep the software default. A [DC render target](https://learn.microsoft.com/en-us/windows/win32/direct2d/direct2d-and-gdi-interoperation-overview)
still copies the result back to the window.

[Compare](../host/windows/form/tests/desktop/device.rs) caret, selection,
visible ranges, screen rectangles, hits and every channel at 96, 120, 144
and 192 DPI. Allow up to 12 levels per channel for rasterization, 16
within the color emoji's rectangle and a total below one level per
32 pixels. Alternate the two painters on the same field for four pairs
of 100 timed replacements, including edits inside emphasis. Exclude
20 warmups per batch. Measure from the first UTF-16 unit through local
copy and caret placement.

[Hold the engine](../host/windows/tests/field.rs) until system input appears on
the desktop. Check Contract echoes in order. Time from the first UTF-16 unit
including both halves of a surrogate pair. Record first use separately, then
50 warm replacements per character spread across a refresh period. Measure
local flush and the first matching [desktop sample](../host/windows/tests/field/echo.rs).
Exclude the blinking caret and require each glyph to reject the other samples.
[Screen readback](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-getdc)
can take another refresh if it starts before the copy. Report when sampling
begins. These timings cannot establish scanout or qualify the presenter.

In the [mounted field](../host/windows/src/field/control.rs), keep edits,
selection, navigation, scrolling and replay inside the content clip. Repaint
the padding and border on focus changes and whenever validating an update
region, even for a key handled by TSF. It may cover a resize or scale change.

[Mark the inner stroke](../host/windows/form/tests/desktop/services.rs)
of the focused name field. Type A and require the mark to survive while
the caret advances. Deliver `WM_PAINT` and require the focus color to
return. Move focus away and back during resize. Check the inner stroke
and the caret again. Once the resized page places the field,
[deliver its pending paint](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-updatewindow).
The wider field must retain the caret rectangle measured just after
typing `AB` and the collapsed selection at offset 2. Undo the edit
and restore the original width. Require the initial rectangle and
offset 0.

Keep the two UTF-16 units of the emoji in separate input calls for
timing. Report the time spent waiting for the second unit separately
when diagnosing a slow edit.

With the [installed Japanese IME](../host/windows/tests/japanese.rs),
type か, convert it to カ with F7 and commit with Enter. Clear the mark
and underline. Escape during a second composition restores the text and pixels.
With the [Microsoft IME key template](https://support.microsoft.com/en-us/windows/hardware/input-devices/microsoft-japanese-ime),
select a committed カ in a scrolled note. Convert, F6 and Enter must yield か.
Keep each splice inside the selection and the first line clipped. Check the
screen rectangle and hit at each step. Repeat in a horizontally scrolled
input after moving left from the end and selecting カ with Shift+Left.
Keep the preceding word fixed and the field start clipped. One undo restores
the selection and pixels. Redo restores か.

Follow the [composition range](https://learn.microsoft.com/en-us/windows/win32/api/msctf/nf-msctf-itfcomposition-getrange)
when a service [moves its start](https://learn.microsoft.com/en-us/windows/win32/api/msctf/nf-msctf-itfcomposition-shiftstart).
Typing at either edge extends the mark. Adjacent replacements stay
outside it. Move endpoints beyond a splice by its change in length.
An endpoint inside the replaced text keeps its UTF-16 position up
to the new end. Preserve that position across edits. If it splits
a surrogate pair, expose only whole scalars inside the mark.
[Check the offsets](../host/windows/editor/tests/document.rs) when an
emoji covers an endpoint and when the next edit uncovers it.

[Convert 京 to 東京](../host/windows/tests/multiline/reflow/composition.rs)
in a wrapped note and narrow the mark to 京. Edit both neighbors,
then replace text across the mark. Compare the range with Windows
and hit the glyph. Ending the composition removes only its underline.
One Undo restores the original note.

After F7, focus a private input before Enter. End the mark, apply the private
input guard and keep further typing out of the original field. On return
with a one-unit limit, read the glyph through TSF and undo it as one group.
With a zero-unit limit, require one corrective splice, the original selection
and pixels, and empty history.

On Windows 11 at 100% scale, press Space twice after か. Find the candidate
[frame](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-windowfrompoint) below the TSF glyph rectangle.
Move the field 190 pixels right and 51 down. Require the frame to follow exactly.
Down changes the candidate, Up restores it and commit closes the frame.
Allow updates after key release and compare text independently of order.

[Repeat the conversion](../host/windows/tests/japanese.rs) at the start
of a single-line input containing 512 copies of `Latin עברית كتب `
(8,192 UTF-16 units). Wait for the layout worker to request a repaint
when the text is pending. Up must restore the first candidate and its
TSF glyph rectangle. Press F7 and Enter to commit カ, then undo and
redo the edit. On Windows 11 x64 at 96 DPI, Up measured the full
input before candidate reuse. Require zero new layouts on Up, Enter,
Undo and Redo.

Read the [display attributes](https://learn.microsoft.com/en-us/windows/win32/api/msctf/ns-msctf-tf_displayattribute)
in [OnEndEdit](https://learn.microsoft.com/en-us/windows/win32/api/msctf/nf-msctf-itftexteditsink-onendedit).
Underline the composition by one pixel and its [target clause](../host/windows/editor/src/tsf/conversion.rs)
by two. Convert きょうはいいてんきです with Space. Right and Left must move
the thick stroke without changing the text. Enter clears both strokes.

For a field with a UTF-16 length limit, retain the starting rope and
selection during composition. Track the untouched prefix and suffix
across every change, including moves of the marked range. If a commit
exceeds both the limit and the starting length, wait for the current
TSF lock to end. The service can still read the proposed text and set
its final caret after ending composition. Refuse further text changes
in that lock. Restore the original selection, active end and side of
the wrap with one compensating splice, then notify TSF.
[Check readback and selection in the same edit session](../host/windows/editor/tests/tsf.rs).
Verify the correction on both document sizes, then
commit past a one-unit limit with the Japanese IME and start another
composition. Test other input profiles, long paragraphs and
bidirectional reflow separately.

When composition starts, remember the visible row of the active end
if the painted selection still matches. Use the same line pitch as the
accessibility bounds. On rejection, put the active end back on that row.
If there was no matching view, bring the restored caret into view.

[Select twenty wrapped rows](../host/windows/tests/multiline/reflow/composition.rs)
in a mixed-direction note. Move the active end down one row and replace
the selection with 東京. Convert it to a string of 東京🦊 groups over the
UTF-16 limit. Rejection must preserve the visible ranges, selection
rectangles, TSF hit, pixels and Redo. Check at 96, 120, 144 and 192 DPI
and with a layout reply pending at 96 DPI. Without the saved row the
first visible offset moved from 7,148 to 7,200 at 96 DPI. Using the
glyph position directly moved the selection one pixel at 120 DPI.

In a single-line field, save the horizontal offset with the matching
painted selection. On rejection, restore that offset within the usual
bounds for the text and caret. Repeat the conversion with the last 12
and 104 characters of a long subject selected backwards. Move the active
end one character to the right before converting. At 96 DPI the longer
selection used to move the first visible offset from 688 to 689.
Check both lengths at all four scales.

On Windows 11, [open the emoji picker](https://support.microsoft.com/en-us/windows/hardware/input-devices/windows-keyboard-tips-and-tricks)
with Windows + period. [Search for a fox](../host/windows/tests/emoji.rs)
in the first pane. Switching tabs can move focus and lose a keystroke.
Wait for the focused search box to show the expected prefix before each
key. Once it shows `fox`, invoke a visible, enabled result through UI
Automation. To exclude GIFs, require an automation ID starting with
`item-Emoji-` and a name containing 🦊.

Search keys must stay in the picker. Replace a one-unit selection with
the two-unit emoji. At the limit, check one undo and redo. One unit over,
require the original pixels and selection with no undo entry.

The shell can replace a result while the test reads its properties.
On [`UIA_E_ELEMENTNOTAVAILABLE`](https://learn.microsoft.com/en-us/windows/win32/winauto/uiauto-error-codes)
during a lookup, find the control again within the same six-second
deadline. Send each key and invoke each action once. Propagate any
invocation error since the edit may already have taken effect. Check
dismissal against the picker window itself.

`exact3` commits to **one** text-editing architecture on Windows for all fields—plain inputs, decorated `textarea`s, and Markdown editors. Windowless RichEdit (`EXACT_INK_RICHEDIT`) is not carried; RichEdit is reopened only if a demonstrated requirement cannot be satisfied by the TSF path.

- **Window-thread live editing store and local echo (`LLP 1172.023` E13; `LLP 1172.023.000` §5; `LLP 1172.015` §1, E9):**
  - `ITextStoreACP::RequestLock` (`TS_LF_READ` / `TS_LF_READWRITE`) invokes `OnLockGranted` synchronously on the UI thread, where the input method calls `SetText` and immediately reads back `GetText` and `GetTextExt`. An immutable scene `Snapshot` cannot take synchronous writes, and waiting on the off-thread engine deadlocks or violates `LLP 1172` P2.
  - Therefore, the focused field's **live editing store** (UTF-16-indexed buffer projection, selection, active composition range/attributes, local caret/line layout cache, and undo stack) lives as a **window-thread-owned object**—registered as a named live-state owner in `LLP 1172.023.000` §5.
  - **Where shaping, breaking, and local echo run:** To keep local visual echo and `GetTextExt` live even when the engine thread is stalled, the live editing store updates the focused field's dirty line range on the UI thread using the shared `exact-text` line breaker (LLP 1186, LLP 1172.004 E1) over cached DirectWrite runs (`D3`) and hands the updated glyph runs directly to the presenter for the active field. If a run's initial DirectWrite shape is not yet ready during a synchronous query, `GetTextExt` returns `TS_E_NOLAYOUT` and emits `OnLayoutChange` as soon as the UI-thread shape lands—never waiting on an engine revision.
  - **Reconciliation with authored state:** Edits post edit transactions carrying `(displayed_revision, text_revision)` to the off-thread engine (`LLP 1172.015` E9). Authored engine writes respect `LLP 1172.015` E9's queued-edit and active-composition rules: no engine revision overwrites live composition or unacknowledged user edits.
  - **Locking and reentrancy:** Asynchronous `TS_LF_READ` → `TS_LF_READWRITE` upgrades enqueue cleanly; sink notifications (`OnTextChange`, `OnSelectionChange`, `OnLayoutChange`) fire only after the active lock releases (and with no mutable borrow held across the sink call), preventing nested `RequestLock` reentrancy.
  - **Admission (`LLP 1172.015` E9):** Classify TSF writes by **open composition state**, not by feature name (Windows voice dictation and the emoji panel frequently open a composition). Keystroke `beforeinput` and `maxlength` predicates compile to pure UI-thread checks over the snapshot. Active composition updates (`insertCompositionText`) are non-cancelable per Input Events Level 2; non-composition commits validate against the local predicate on commit or emit an immediate compensating `OnTextChange` rollback (verified in W2).
- **Displayed geometry and live edits.** The published frame carries the
  edit revision it paints. Only the focused store may advance it locally.
  TSF and UIA read text and selection at that live revision. Use geometry
  only when it belongs to that revision and the current transform. Otherwise
  report layout unavailable and notify after layout. A delayed frame or
  acknowledgment must never restore stale text, selection or composition.
  Check with the presenter stalled while focus and DPI change.
- **Secure entry.** The [password adapter](../host/windows/password/src/lib.rs)
  uses the same document, UTF-16 decoder and grapheme boundaries. Its budget
  is 360 counted lines for secure focus, masking and the password UIA provider.
  Only the app receives edit splices. Keep no undo or composition history.
  Suppress copy, cut and spelling. Send one bullet per grapheme to DirectWrite.
  Map selection endpoints to the same bullet positions. Test 24 and 192
  graphemes. The single-line trial scans the field once per projection.
  - On focus, save and clear the [TSF association](https://learn.microsoft.com/en-us/windows/win32/api/msctf/nf-msctf-itfthreadmgr-associatefocus)
    and the [IMM32 association](https://learn.microsoft.com/en-us/windows/win32/api/imm/nf-imm-immassociatecontext).
    An empty document manager can acquire a context on focus. Create a context
    without a text store and set both [keyboard disabled and empty context](https://learn.microsoft.com/en-us/windows/win32/tsf/predefined-compartments)
    before focusing it. Check the active window, document, context, both flags
    and the absence of an IMM32 context on every input unit. On failure refuse
    input and discard any pending surrogate. Restore the prior associations
    before handing focus to the next field.
  - The [UIA Edit provider](https://learn.microsoft.com/en-us/windows/win32/winauto/uiauto-supporteditcontroltype)
    receives only the authored label and window handle. Set `IsPassword` to
    true. Return `E_ACCESSDENIED` from both value getters. Withhold text
    ranges in this trial. An external client can receive an empty default
    string on a denied read. Compare with a native password control, then
    [disable default values](https://learn.microsoft.com/en-us/windows/win32/api/uiautomationclient/nf-uiautomationclient-iuiautomationelement-getcurrentpropertyvalueex)
    and require an unsupported property or access denial. No client may
    receive plaintext or bullets as the value.
  - The [desktop check](../host/windows/tests/secure.rs) mounts a compiled
    password field. Verify identical client pixels for distinct values of
    equal grapheme count, zero units read through TSF, unchanged clipboard
    sequence, separate-process UIA readback, refusal after a service switch
    and ordinary editing after blur. Verify the same properties in a mixed
    control tree before admitting secure fields in the runner.
- **Mixed fields in W2.** Compile [Profile](../host/windows/form/app.contract)
  at build time. The private editor also opens a compiled Contract form.
  With `apps`, [decode the supplied plan once](../host/windows/form/src/admit.rs).
  Inspect every node, including inactive branches. A text field selects
  form admission. Use the supplied URL for a routed form and require
  `/` for a form without routes. Never retry a rejected form as a
  general display. With no fields, keep the supplied URL and require
  the [display checks](../host/windows/src/lib.rs) from D1. Keep Profile
  exclusive to launches without a plan. Omit the general display from
  the default editor executable.

  [Check the article heading](../host/windows/form/tests/plans.rs) at
  `/read/navigation`, malformed bytes, an image, a supplied password field
  and an inactive editor. [Launch the same binary](../host/windows/form/tests/desktop/runner.rs)
  on a private Windows desktop. Open the deep link, replace Subject through
  UI Automation, close the draft and check that the old provider expires.
  Refuse the same URL on a form without routes before opening a window.

  In [Trip Journal](../host/windows/form/journal.contract), keep the
  field and button mounts across navigation. Use the shared router for
  the entry URL, submit, press and Back. Keep `/stop/Bay` as a deep link.
  Carry typed names in an encoded query value so a slash or `..` cannot
  change the path. Check that an empty name returns to the trip overview.
  Queue Alt+Left and Browser Back after pending edits. Ignore repeats.
  Keep the current selection, undo history and focus.
  [Hold a frame](../host/windows/form/tests/plans.rs)
  while submitting one stop and editing the next. From a second process,
  check that Back restores the heading and the same text provider still
  reports the selected draft.

  In [Packing List](../host/windows/form/packing.contract), an `if`
  can add or remove fields and buttons. Give each control its session,
  node and mount generation. Check that the displayed revision belongs
  to that mount. An edit can remove a control before its replacement
  reaches the screen. [Read the live generation](../host/linux/src/host/stage.rs)
  before dispatch, even while an earlier frame awaits presentation.
  Discard input for retired controls. [Remove and restore a field](../host/windows/form/tests/plans.rs)
  during a single held frame. Restore its last accepted value and start
  a new edit history.

  [Keep the windows](../host/windows/form/src/desktop.rs) of surviving
  controls, including their selection and undo history. End a departing
  field’s focus session, disconnect its automation provider and destroy
  its window. Put the new controls in reading order. If focus belonged
  to a removed control, give it to the control at the same position,
  the last remaining control or the window when none remain.
  [Hold a text range and a value provider](../host/windows/form/tests/desktop/runner.rs)
  across repeated replacements. Check that both expire, that Tab follows
  the new order and that Undo still works in a surviving field.
  Navigate to a preview with no controls and use Browser Back from the
  window. Require the returning field to regain focus with its draft.

  Keep the compiler out of the executable. The `host/windows/form`
  ceiling covers the executable, admission, field routing, clipboard,
  presentation and the adapter to the shared engine. Use a child window
  per field or button to exercise focus, hit testing and UIA reads.
  W3 still needs retained editing surfaces with shared clipping and stacking.
  - Use one admission path for embedded and supplied plans. Before creating
    a window, check the plan against the linked engine. Allow views,
    labels, plain fields and buttons in every branch. Reject a single-line
    input that starts with a carriage return or line feed anywhere in
    its value, including an [inactive input](../host/windows/form/tests/plans.rs).
    Check literals during admission and computed string state at engine
    startup, before publishing the first page. Only the combined
    runner admits conditional regions. Each editable field
    owns a distinct state slot. Its input action assigns the incoming text
    directly to that slot. A supplied single-line input or button may
    invoke a local action without arguments.
    [Check every submit and press body](../host/windows/form/src/admit.rs)
    after collecting all fields. Reject a write to any editor’s slot,
    including one declared later in the form. Reject other handlers,
    repeated rows, match regions and app services. Only the embedded Profile may
    use a password field during this trial.
  - Keep [read-only fields](../host/windows/form/pickup.contract)
    focusable. Accept a constant `readonly=true` with a string literal or
    a distinct string slot. Reject handlers on that field and any submit
    or press action that writes its slot. [Check selection and copy](../host/windows/form/tests/desktop/reflow.rs)
    and refuse changes before accessing the clipboard. Report
    [read-only status](https://learn.microsoft.com/en-us/windows/win32/api/textstor/ns-textstor-ts_status)
    to text services. Allow selection under a write lock, refuse
    composition and [reject text changes](../host/windows/editor/tests/tsf.rs)
    with `TS_E_READONLY`. Require the same policy in the UI Automation
    Value and Text patterns. [Check from a second process](../host/windows/form/tests/desktop/runner.rs)
    that a client can select both fields and cannot replace the code.
  - Publish the submit handler with the field (LLP 1211). Offer Enter to
    TSF first. Never submit from a composition, a locked store or an
    auto-repeat. Keep line breaks in a textarea. When the same field still
    has focus, post the submit after pending edits, with the field identity,
    displayed revision and local edit revision. End the typing group.
    [Hold a frame](../host/windows/form/tests/plans.rs), edit, submit and
    edit again. The review must show the submitted value while the field
    shows the newer draft. [Check on Windows](../host/windows/form/tests/desktop/actions.rs)
    that Undo restores the submitted text and focus stays in the field.
  - For this trial use a [native button](../host/windows/form/src/desktop/button.rs)
    with one constant caption. Let Windows handle Space, mouse input
    and UI Automation. Handle Enter once per key press. Create controls
    in reading order so Tab and Shift+Tab cross field and button boundaries.
    Accept [clicks](https://learn.microsoft.com/en-us/windows/win32/controls/bn-clicked)
    only from a mounted button. Queue its identity and displayed revision
    alongside edits. Reject stale identities, clipping and overlapping
    controls. Keep the shipping button design in D5.
  - Initialize ordinary fields from the first scene in reading order.
    Apply that text only at control creation. Check the mounted identities,
    field policies and bounds before handing a page to the presenter.
    [Test](../host/windows/form/tests/plans.rs) a two-field [draft](../host/windows/form/letter.contract)
    with nonempty values and no test IDs. Reject aliased writes, dynamic policies and invalid plans.
  - Give ordinary single-line fields a [Value provider](../host/windows/src/field/control/access.rs)
    in the window's [COM apartment](https://learn.microsoft.com/en-us/windows/win32/api/uiautomationcore/ne-uiautomationcore-provideroptions).
    Use the authored label and read both values from the live store.
    Refuse [replacements](https://learn.microsoft.com/en-us/windows/win32/api/uiautomationcore/nf-uiautomationcore-ivalueprovider-setvalue)
    over the UTF-16 limit, with line breaks, during a text service lock or
    during composition. Preserve selection on refusal. Group each accepted
    replacement as one undo step. Notify listeners after posting splices.
    Disconnect on teardown. Keep the private provider separate.
    [From another process](../host/windows/form/tests/mixed.rs) replace one
    letter with an emoji and 46 Japanese characters. Reject another unit
    and a line break. Observe the change and keyboard undo in the Contract
    preview and property events. Check the held pattern after focusing the
    private field and after exit. Match native focus in the draft. Reading
    Subject leaves focus in Message. SetValue moves it to Subject.
  - Report UI Automation keyboard focus and an [active caret](https://learn.microsoft.com/en-us/windows/win32/api/uiautomationcore/nf-uiautomationcore-itextprovider2-getcaretrange)
    only when the field has [thread focus](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-getfocus)
    and its root is the [foreground window](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-getforegroundwindow).
    Keep the caret range available in the background. On a separate
    desktop a native button and edit box both reported no keyboard
    focus even with the control focused on its own thread.
    [Select a read-only note](../host/windows/form/tests/desktop/reflow.rs)
    there, then Tab to an editable subject. At each stop check thread
    focus, both inactive flags and the live caret offset. In the
    [foreground draft](../host/windows/form/tests/mixed.rs) require focus
    to follow Tab and check the [active caret](../host/windows/form/tests/desktop/ranges.rs)
    at the selected range's end.
  - Expose [Text and Text2](../host/windows/src/field/control/access/range.rs)
    on ordinary fields. Use Edit for a single line and Document for multiple
    lines. Report text changes after posting edits and selection changes
    after paint. Keep the last reported selection while DirectWrite prepares
    rows for a queued key. A text service can move the active end in a
    layout callback. [Check the painted range](../host/windows/editor/src/tsf/viewport.rs),
    active end and side of a soft wrap against the live selection before
    sending the event. [Reject an intermediate view](../host/windows/tests/multiline/reflow.rs)
    even when the text revision matches. Allow one selection. Refuse
    selection changes during a text service lock or composition. Withhold
    all text patterns on private fields.
    While the live revision has no painted layout, report no
    [screen rectangles](https://learn.microsoft.com/en-us/windows/win32/api/uiautomationcore/nf-uiautomationcore-itextrangeprovider-getboundingrectangles)
    and one empty [visible range](https://learn.microsoft.com/en-us/windows/win32/api/uiautomationcore/nf-uiautomationcore-itextprovider-getvisibleranges)
    at the active end. The old pixels describe a different revision.
    Keep `TS_E_NOLAYOUT` for text services. [Hold a range](../host/windows/tests/multiline/reflow/dense.rs)
    on the last emoji through a pending insertion, undo and redo.
    Check its bounds before the edit and against fresh layout after paint.
  - Keep the full field for wrapping and navigation. Clip the
    [text service bounds](https://learn.microsoft.com/en-us/windows/win32/api/textstor/nf-textstor-itextstoreacp-gettextext),
    automation rectangles and system caret to the visible part of the
    field. Retire the caret when the child moves. [Scroll half a row](../host/windows/form/tests/desktop/reflow.rs)
    above the form and check that its text stays readable through
    automation. Scroll the entire field away and require zero screen
    bounds, no caret, no rectangles and one empty visible range.
  - Answer [IsOffscreen](https://learn.microsoft.com/en-us/windows/win32/winauto/uiauto-automation-element-propids)
    from the [field window](../host/windows/editor/src/tsf/line.rs).
    A field remains onscreen while any part of it intersects the
    client, even if only its border shows. Apply the same rule to
    password fields without reading their contents. [Check both providers](../host/windows/form/tests/desktop/reflow.rs)
    before and after scrolling. Minimize the form and require offscreen
    fields, no text rectangles and an empty visible range.
  - Expose the composition and target through [TextEdit](https://learn.microsoft.com/en-us/windows/win32/winauto/textedit-control-pattern).
    Send changed text before target notifications. [Check externally](../host/windows/form/tests/desktop/conversion.rs)
    for the final marked text on Enter and an empty string after
    canceling new input or rejecting a commit. A reconversion that
    restores existing text reports that text on dismissal and adds no
    Undo step. Compare only the [marked parts of each splice](../host/windows/editor/tests/tsf.rs)
    before and after the edit. Report a deletion as an empty change.
    Send no composition event for a change outside the mark.
  - Keep [range endpoints](../host/windows/editor/src/tsf/span.rs) in
    UTF-16 units. Each splice updates live endpoints, including on undo.
    The document grows at either end. An insertion at the edge of other
    ranges stays outside them. A collapsed caret follows inserted text.
    Never split a surrogate pair on a capped read. Reject endpoints from
    another field and disconnect held ranges when the field closes.

    Shift live ranges by the UTF-16 length of the splice. Reuse its
    endpoint before aligning the caret to a grapheme boundary. When
    [inserting a letter before a combining mark](../host/windows/editor/tests/tsf.rs),
    the caret crosses both characters but the mark moves by one unit.
    Verify its range through Undo and Redo.

    Reserve the slice’s UTF-16 length once for a [range read](../host/windows/editor/src/tsf/span.rs)
    or an immediate DirectWrite layout. Widen ASCII chunks directly.
    Encode other chunks as UTF-16. Substitute punctuation only for
    word segmentation. [Check every read limit](../host/windows/editor/tests/tsf.rs)
    across emoji, decimal separators, thin spaces and a line break.

    On Windows 11 x64, read 65,536 copies of `Do the next job ` and
    then the same number of `Latin עברית كتب `. Alternate full reads
    and half reads. After three warmups take the median of 21 full
    reads per process. Compare four pairs of optimized builds, reversing
    the order for the middle two. The median editor time fell from
    2.20 to 0.26 ms for English and from 2.37 to 1.05 ms for mixed text.

    Repeat the timing from a separate UI Automation client. Hold the
    document range for a 1 MiB train schedule. Use ASCII except for
    `Café stop 🚆` at byte offset 524,288. Check each result after
    timing it. For `GetText(-1)` the median fell from 6.08 to 4.32 ms.
    For `GetText(524299)` it fell from 3.53 to 2.81 ms. The capped
    read must stop before the train.
  - Follow the [Windows text range rules](https://learn.microsoft.com/en-us/windows/win32/winauto/uiauto-implementingtextandtextrange).
    Use the editor's character and word boundaries. Use visual lines
    where DirectWrite has laid out a paragraph and hard breaks elsewhere.
    Promote format to word and page to document. A [failed move](https://learn.microsoft.com/en-us/windows/win32/api/uiautomationcore/nf-uiautomationcore-itextrangeprovider-move)
    leaves both endpoints intact. Report the field’s read-only setting.
    Report hidden as false. For plain fields, report upright text,
    weight 400 and no strikethrough. Return the reserved unsupported
    value for attributes the field does not expose.
  - Read the [text attributes](https://learn.microsoft.com/en-us/windows/win32/winauto/uiauto-textattribute-ids)
    `IsItalic`, `FontWeight` and `StrikethroughStyle` from the
    [Markdown spans](../host/windows/editor/src/markdown.rs) DirectWrite
    paints. Return a Boolean for italics, an integer weight of 400 or
    700 and a [line style](https://learn.microsoft.com/en-us/windows/win32/api/uiautomationcore/ne-uiautomationcore-textdecorationlinestyle)
    of none or single. A caret takes the style immediately to its right.
    Hard breaks and the end of the document use the plain defaults.

    [Read](https://learn.microsoft.com/en-us/windows/win32/api/uiautomationcore/nf-uiautomationcore-itextrangeprovider-getattributevalue)
    each attribute independently. Return the reserved mixed value only
    when that attribute varies within the range. A bold heading stays
    bold across inline spans and changes of color.
    [Search](https://learn.microsoft.com/en-us/windows/win32/api/uiautomationcore/nf-uiautomationcore-itextrangeprovider-findattribute)
    from either end for the first continuous match, clipped to the
    requested range. An unavailable weight or line style has no match.
    Include offscreen text without moving the selection or requesting
    layout. Skip the remaining lines of a parsed group with no spans.
    A heading always reveals a [marker](../markdown/src/style.rs),
    even when its text contains no inline formatting. Check a caret
    separately because a plain position can itself be the match.

    [Keep a range](../host/windows/form/tests/desktop/actions.rs) on each
    word in `*future* ~~past~~ **now**`. Open a code fence above the line.
    All three ranges must report plain text. Check Undo and Redo against
    both the attributes and the painted row. From a
    [separate client](../host/windows/form/tests/desktop/runner.rs),
    find the first and last match for each style across 128 plain lines.
    Require a mixed value for each attribute on the whole draft.
  - For [FindText](https://learn.microsoft.com/en-us/windows/win32/api/uiautomationcore/nf-uiautomationcore-itextrangeprovider-findtext),
    start at the requested end of the range. Use
    [FindStringOrdinal](https://learn.microsoft.com/en-us/windows/win32/api/libloaderapi/nf-libloaderapi-findstringordinal)
    with the caller’s case preference. Return a live range at the
    first match in that direction, or null on a miss.

    For a term of length *n* in UTF-16 units, [check](../host/windows/editor/tests/tsf.rs)
    at most the larger of 4,096 and *n* possible starts per block.
    Overlap adjacent blocks by *n* − 1 units. This covers each start
    once and reads each unit at most twice, even for a long phrase.
    [Split a surrogate pair](../host/windows/form/tests/desktop/actions.rs)
    at the first block boundary in each direction. Select and replace
    the first match, then check both ranges after Undo.

    On Windows 11 x64, time the provider in a hidden form. Put
    `Needle` and two spaces at the start and two spaces and `Needle`
    at the end. Between them put 32,767 copies of `Latin עברית كتب `,
    `One only center ` and another 32,767 copies. Compare four pairs
    of optimized builds, reversing the order for the middle two.
    After three warmups take the 19th of 20 sorted times per search.
    The median p95 for `Needle` forward fell from 2,376 to 7.5 µs.
    For `needle` backward ignoring case it fell from 2,186 to 7.3 µs.
    For a missing `Nope` it fell from 2.49 to 2.03 ms forward and
    from 4.79 to 4.16 ms backward. These times exclude client calls
    across processes, painting and speech.
  - For a character move, [walk the requested distance](../host/windows/editor/src/lib.rs)
    in graphemes and return the signed count reached. An endpoint or
    collapsed range can reach the document end. A nonempty range needs
    a character at its destination. [Check both limits](../host/windows/form/tests/desktop/runner.rs)
    with the largest and smallest signed 32-bit counts in a field
    ending in 🦊. [Check](../host/windows/editor/tests/tsf.rs) partial
    steps from inside an accent or CRLF and a jump over two flags at
    the end of 2,048 pairs of regional indicators.

    On Windows 11 x64 build 26300 use a separate UI Automation client
    on a private desktop. Follow 4,095 copies of `Latin עברית كتب `
    with 14 copies of `a`. Collapse the range to the start. Time
    `MoveEndpointByUnit` for the end of the range 65,534 characters
    forward, then back. Check the count and text after each call.
    Compare four pairs of optimized builds, reversing the order for
    the middle two. Discard two warmups and take the 19th of 20 sorted
    times per direction. The median p95 fell from 62.18 to 0.92 ms
    forward and from 58.92 to 0.98 ms back. The interval covers the
    provider call from the client. It excludes painting and speech.

    For a word request, give the [editor](../host/windows/editor/src/tsf/word.rs)
    the signed count once. Share the walk with held Ctrl+Arrow. Return
    the number of steps actually taken in the requested direction.
    A range endpoint can reach the document end. A nonempty range needs
    a word there, so stop one step earlier, even at a final line break.
    [Check both limits](../host/windows/editor/tests/words.rs) of a signed
    32-bit count, an empty paragraph, CRLF, an accent and a surrogate pair.

    On the same 65,534-unit draft, [move both endpoints](../host/windows/src/field/control/access/range.rs)
    of a full range inward to select word 6,146 of 12,286. Move another
    full range to the last word and back to the first with the largest
    and smallest signed counts. Verify the counts and text. After timing,
    replace the selected word and undo. Run four optimized pairs, reversing
    the order in the middle two. Time the four moves and text checks
    together. Take the first time and the median of the next eight per
    launch, then the median across launches. With software painting the
    first sequence fell from 36.40 to 9.03 ms and repeats from 28.60
    to 0.39 ms. With D3D11 the first fell from 38.43 to 7.93 ms and
    repeats from 28.50 to 0.36 ms. These times exclude paint and speech.
  - [Check from another process](../host/windows/form/tests/desktop/ranges.rs)
    that scrolling a range leaves the caret in place. At 96 DPI the
    draft's 212-pixel field has 196 pixels between its insets. For 17
    rows at a 22-pixel pitch require eight full rectangles and one
    20-pixel rectangle. Count the line break with its text. Compare
    the last wrapped line with Shift+Home. Test selection, search,
    deletion and undo with a held range. Jump into a long offscreen
    paragraph with Ctrl+End, type and undo. At each selection event,
    sample the system caret before calling the provider. Require a caret
    in the focused field, a visible final character and a selection at
    the document end. Narrator qualification remains open.
  - Keep drafts and selection on the window thread. Apply splices in order
    to the corresponding Contract field on the engine thread. Reject foreign
    mounts, skipped or replayed edits and references to future frames.
    Each field owns its slot. Cache the last splice end in UTF-16 units
    and UTF-8 bytes. Find the first endpoint from there or the start,
    whichever is closer in UTF-16. For the second use the nearer of the
    cache and the first endpoint. Check order and both boundaries before
    joining UTF-8 slices. Reject [split emoji](../host/windows/form/tests/form.rs)
    even if the remaining halves pair. Keep the draft, cache and revision on refusal.
    On 2,048 and 16,384 lines of 64 bytes, [count](../host/windows/form/tests/edits/mod.rs)
    original scalars visited during position lookup. Append, delete the append,
    replace the last newline and append again. Require 0, 1, 1 and 0 visits.
    [Time](../host/windows/form/tests/form.rs) alternating emoji insertion and
    deletion near each end. Include the full string copy and Contract action.
    Present every ten edits outside the timed interval.
    Draw any revision released by acknowledgment without waiting for input.
    A delayed frame may reposition a field but cannot replace its draft or selection.
  - Allow one outstanding repaint. One flag records further damage and resize.
    Only the matching reply clears it. Finish each revision at its own size.
    Resample the viewport before the next request even after a mismatch.
  - Return `TRUE` for a [WM_UNICHAR](https://learn.microsoft.com/en-us/windows/win32/inputdev/wm-unichar)
    probe (`UNICODE_NOCHAR`). Leave the draft and any pending high
    surrogate intact.
    A focused field accepts a Unicode scalar through the same UTF-16
    decoder as [WM_CHAR](https://learn.microsoft.com/en-us/windows/win32/inputdev/wm-char).
    Ignore invalid scalars. Check the private field's input context
    on each UTF-16 unit.
    Join a surrogate pair only if the text revision, selection, active end,
    side of a wrap and composition range still match the first unit.
    Preserve the revision in the private field's masked view. [Replace two
    letters and reselect them](../host/windows/form/tests/desktop/actions.rs)
    between units. The second unit must leave the new selection intact,
    even when both masks look identical. [Check the same rule](../host/windows/editor/tests/tsf.rs)
    when a text service reverses the selection or rolls back an edit.
  - Take the repeat count from the low word of the message flags.
    Treat zero as a single press. Apply repeats to the completed character
    in one typing edit, including when navigation has to wait for layout.
    [Count the space freed by the selection](../host/windows/editor/src/lib.rs)
    and insert as many whole copies as fit. When none fit, preserve
    the selection and text. Test the name and private code fields with
    65,535 repeats and space for one UTF-16 unit. [Check](../host/windows/form/tests/desktop/held.rs)
    that a probe between surrogate halves preserves the character.
    After a queued Home, type X and two emoji. Undo must remove all
    five units after focus returns.
  - After each character message, take a ready reply without waiting. [Check](../host/windows/form/tests/desktop/services.rs)
    the old limit for that input and the new limit for the next one.
    Adjacent `WM_CHAR` messages for the same focused ordinary field can
    [share one redraw](../host/windows/src/field/control.rs).
    Post each edit in order. Stop [reading ahead](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-peekmessagew)
    after 32 UTF-16 units or 4 ms. Count the low word's repeats against
    that budget. Each additional copy completed by a low surrogate
    costs two units. Keep each message intact so one repeat still
    applies to one selection and one length limit. Return a repeat
    that would exceed the remaining budget to the pump. A first
    message of 32 units or more gets its own redraw.
    Recheck focus after each peek. Return other messages, including
    whole scalars and quit. Draw private input individually.
    [Split an emoji across draws](../host/windows/form/tests/desktop/held.rs).
    Check fifteen copies after the split, a repeat that fills the
    budget exactly, the next arrow and undo. [Observe events and the final caret](../host/windows/form/tests/desktop/ranges.rs) externally.
  - When the 256-event form channel fills, [hold later events](../host/windows/form/src/delivery.rs)
    in order on the window thread. Allow 16,384 slots including one for
    close and 16 MiB of string capacity in that backlog. End the preview
    on overflow or disconnect. Retry up to 64 events on every frame reply,
    even during close or after a skipped copy. Release storage on drain.
    [Check](../host/windows/form/tests/desktop/delivery.rs) both bounds and order
    through a partial drain. Hold a frame across 384 edits, resize, focus
    transfer and two close requests. Expect one close after all edits.
  - Treat [WM_CLOSE](https://learn.microsoft.com/en-us/windows/win32/winmsg/wm-close)
    as a request. It can arrive inside a text service notification or
    [while peeking](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-peekmessagew)
    at the next character. Stop taking input for this window. Back in
    the pump, finish the focused field's pending movement and edits
    before sending one close to the engine. Keep draining frame replies.
    [Wait for the worker thread and window messages](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-msgwaitformultipleobjectsex)
    so exit works even if a full queue refuses a final message.
    [Close a wrapped draft](../host/windows/form/tests/desktop/reflow.rs)
    after Home and an emoji, before the next paint. Request close again
    from the text service during replay. Require the complete emoji
    before close and exclude the character retrieved after the request.
  - On the [CPU presenter](../host/windows/form/src/desktop/paint.rs),
    read the window's client size and DPI after drawing offscreen and
    before copying the pixels. Skip the copy on a mismatch. Retire the
    engine revision and return an empty viewport in the reply. Only a
    copied frame that still fits can update the mounted fields. Otherwise
    request the current size if no repaint is pending.
    [Hold a page on the presenter](../host/windows/form/tests/desktop/held.rs).
    Widen the window, then test a scale mismatch at the same pixel size.
    Check the pixels and the reply. Return to the original size between
    a skipped copy and its reply. The skipped frame must still leave the
    field bounds alone. These two checks cannot make the final copy and
    a concurrent resize atomic.
  - During a separate presenter stall of at least 200 ms, measure desktop
    echo in the mounted name field with the [same samples](../host/windows/tests/field/echo.rs)
    as the isolated engine stall. Change focus and deliver a synthetic
    DPI notification before releasing the page. Verify the last glyph,
    the system caret, each queued splice and the final Contract label.
    A synthetic notification leaves a physical scale transition open.
  - In the private form use a Windows [shortcut menu](https://learn.microsoft.com/en-us/windows/win32/menurc/wm-contextmenu)
    for right-click, Shift+F10 and the menu key. Keep an existing selection
    when the pointer hits its text. Otherwise move the caret to the hit.
    Anchor keyboard requests to the selection or caret. Offer the same
    commands as the keyboard. Omit undo, redo, cut and copy on private
    fields. Disable unavailable commands. The [menu loop](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-trackpopupmenuex)
    can dispatch messages. Check focus, the field binding, live revision
    and selection again before applying a command. Cancel on any change.
    [Dismiss an active menu](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-endmenu)
    on close so the window pump can finish pending edits.
    W3 still qualifies the Forma menu and touch handles.
  - In an editable ordinary field with a constant `spellcheck=true`,
    offer corrections for one selected word of up to 64 UTF-16 units.
    Ask the [Windows spell checker](https://learn.microsoft.com/en-us/windows/win32/api/spellcheck/nn-spellcheck-ispellcheckerfactory)
    for the [active keyboard language](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-getkeyboardlayout)
    only when the menu opens. Keep up to five distinct
    [suggestions](https://learn.microsoft.com/en-us/windows/win32/api/spellcheck/nf-spellcheck-ispellchecker-suggest)
    that change the word and fit the field. Keep the ordinary menu
    available if the dictionary is missing. Check the edit target again
    after the lookup and after the choice. Replace the selection in
    [one undo step](../host/windows/form/tests/desktop/reflow.rs).
    Continuous spelling marks remain open for W3.
  - Offer **Reconvert** only for a nonempty ordinary selection. Ask the
    [system text service](https://learn.microsoft.com/en-us/windows/win32/api/ctffunc/nn-ctffunc-itffnreconversion)
    for a [convertible range](https://learn.microsoft.com/en-us/windows/win32/api/ctffunc/nf-ctffunc-itffnreconversion-queryrange).
    Require both permission and an exact match in UTF-16 units. Drop
    the range before showing the menu. Query again after the choice
    and repeat the focus and selection checks before [reconversion](https://learn.microsoft.com/en-us/windows/win32/api/ctffunc/nf-ctffunc-itffnreconversion-reconvert).
    [Select a syllable between emoji](../host/windows/form/tests/desktop/conversion.rs)
    from another process. Check the Menu key, Shift+F10, commit, Undo,
    Redo and dismissal after returning to the original reading.
  - While the field owns mouse capture, extend a drag beyond the left
    or right edge of an input or above or below a textarea. Use the
    latest pointer position on each timer tick. Preserve the anchor and
    stop at the document edge. Stop scrolling on reentry, release,
    cancellation, focus transfer or capture loss. A [canceled timer](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-killtimer)
    can leave a message behind. Give each new timer its own identifier.
  - [Finish the selection](../host/windows/form/tests/desktop/actions.rs)
    at the [button release position](https://learn.microsoft.com/en-us/windows/win32/inputdev/wm-lbuttonup)
    even if the last mouse move stopped short. Skip a repeated position
    so release at an edge cannot add a scroll step. For character and
    word drags, release capture if an edit or another selection takes
    over. [Check queued ticks](../host/windows/form/tests/desktop/services.rs)
    after the button lifts in both single-line and multiline fields.
  - Read Shift from the [button press](https://learn.microsoft.com/en-us/windows/win32/inputdev/wm-lbuttondown)
    even if the keyboard state changes while the field takes focus.
    Shift-click moves the active end and keeps the original anchor.
    In ordinary text, Shift-double-click extends to the far edge of
    the word. Once the pointer drags, include the whole word at the
    anchor. [Reverse across the anchor](../host/windows/form/tests/desktop/actions.rs)
    in both an input and a textarea, including a release after Shift
    lifts.
  - Double-clicking ordinary text selects a word. Keep capture while the
    second button press lasts. Extend by whole words and include the
    starting word when reversing direction. The private field keeps its
    single selection unit. [Test both directions](../host/windows/form/tests/desktop/services.rs)
    and check that the next single click restores character selection.
  - Publish Contract `maxlength` with the companion revision (LLP 1211
    D3), even when the limit is the only change. Count UTF-16 units after
    subtracting the selected range. An absent or negative limit permits
    any length the store can address. A lower limit preserves existing
    text and permits edits that leave it the same length or shorten it.
    Apply the limit to the private document before masking.
  - Reject an oversized insertion as a whole. Keep the selection, edit
    revision and history cursor. Use the same rule for [TSF insertion
    queries](https://learn.microsoft.com/en-us/windows/win32/api/textstor/nf-textstor-itextstoreacp-queryinsert)
    and writes. During composition allow marked updates, then check the
    current limit against the pre-composition length at commit. Test a
    [limit change during composition](../host/windows/editor/tests/document.rs)
    and [paste and typing at the last unit](../host/windows/form/tests/desktop/services.rs).
  - Give each ordinary field one [input scope](../host/windows/editor/src/tsf/scope.rs)
    through `GUID_PROP_INPUTSCOPE`. Default to `IS_DEFAULT` for an input and `IS_TEXT` for a textarea.
    Map literal `inputmode` values to [Windows scopes](https://learn.microsoft.com/en-us/windows/win32/api/inputscope/ne-inputscope-inputscope).
    Use digits for numeric or number, number for decimal, SMTP address for email,
    full telephone number for tel and the matching scopes for text, url and search.
    These [keyboard hints](https://learn.microsoft.com/en-us/windows/apps/design/input/use-input-scope-to-change-the-touch-keyboard)
    never filter edits. Refuse dynamic modes, unknown modes and `none` in the preview.
    Return a value on [request](https://learn.microsoft.com/en-us/windows/win32/api/textstor/nf-textstor-itextstoreacp-requestsupportedattrs)
    or for a positional query under a read lock. Retain only the scope and give each [reader](https://learn.microsoft.com/en-us/windows/win32/api/inputscope/nf-inputscope-itfinputscope-getinputscopes)
    its own array. Check TSF after changing [fields](../host/windows/form/contact.contract) and returning.
    Keep passwords outside TSF. Qualify voice and touch input separately.
  - Accept a literal `placeholder` on ordinary inputs and textareas in
    the [private form](../host/windows/form/letter.contract). Draw it
    with the empty field’s DirectWrite format only while the live store
    is empty and outside composition. Use the light `::placeholder`
    color from the same display revision (LLP 1211 D3) or `#58697a`.
    Redraw the whole field interior when the hint appears or disappears.
    Keep the authored name. Expose the hint as [HelpText](https://learn.microsoft.com/en-us/uwp/api/windows.ui.xaml.automation.automationproperties.helptext).
    The hint occupies no document positions. [Clear and undo](../host/windows/form/tests/mixed.rs)
    in both fields from a separate process. Check the hint pixels, empty
    text ranges, single-line value and restored text.
  - A service can edit the field without sending a key. After a TSF write
    lock, request a paint if the document, selection or marked range
    changed. A composition boundary outside the lock can also request a
    paint. Drain pending edits once before rendering. The [form check](../host/windows/form/tests/desktop/services.rs)
    writes through a real TSF edit session and changes the selection twice.
    Require one Contract edit, visible text, a visible selection and no
    repaint on the repeated selection.
  - Give the [Windows caret](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-createcaret)
    to the focused field. Position it from the same layout as the TSF
    range. Reserve the configured caret width in a scrolling input and
    let Windows control blinking. Hide the caret while copying pixels and
    release it during selection, when scrolled out of view and on blur.
    Verify ownership and geometry with [GetGUIThreadInfo](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-getguithreadinfo).
    Two equally masked values must give the same caret rectangle.
  - Draw [form labels](../host/windows/form/src/desktop/paint.rs) with DirectWrite on the CPU presenter thread.
    Resolve text roles with the neutral light palette. Preserve literal alpha. Clip single-line labels to the viewport and trim overflow with an ellipsis.
    [Check](../host/windows/form/tests/desktop/labels.rs) the background and [color glyphs](https://learn.microsoft.com/en-us/windows/win32/direct2d/color-fonts) at 150% scale.
    Show the name and only the presence of a code and notes. The [desktop check](../host/windows/form/tests/mixed.rs)
    verifies the app response, grapheme deletion, identical masks, pointer
    placement, splitting and joining lines and denied code reads across
    focus changes. Keep this executable separate from the plan runner
    until general field admission qualifies.
- **Undo and clipboard.** Exercise these commands in the private CPU
  form and repeat them on the integrated W3 presenter. The [history](../host/windows/editor/src/tsf/history.rs)
  belongs to one ordinary field. Group adjacent typing or deletion in
  one direction until movement, a selection change, a separate command
  or loss of focus. Treat a committed composition as one group and
  discard a canceled or refused composition. Replay the affected span
  as a new edit with a fresh revision. Restore the selection, active end
  and side of a wrap. A new edit discards redo.
  - Share unchanged rope leaves. Retain at most 128 groups and budget
    1,048,576 UTF-16 units across the old and new spans. If the latest
    edit alone exceeds that budget, retain only that group so the user
    can still undo it. [Check](../host/windows/editor/tests/history.rs)
    both limits, reversed selection, branch replacement and grouped
    deletion through a grapheme and a newline.
  - Use [Unicode clipboard text](https://learn.microsoft.com/en-us/windows/win32/dataxchg/standard-clipboard-formats)
    with a terminator and CRLF on export, LF in multiline fields and no
    hard breaks in single-line fields on paste. Bound each transfer to
    16 MiB including the terminator in this trial. Count the extra units
    for lone line breaks in the selection. Treat a CR and LF across
    two chunks as one line break. Select the [Unicode writer](../host/windows/src/clipboard.rs)
    with `clipboard-write` and the form's paste support with
    `clipboard-paste`. The form owns selection and cut. Write the chunks
    directly to the [Windows allocation](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setclipboarddata)
    before clearing the clipboard. Apply a cut only after a successful copy.
    On paste, look for the terminator within the limit. The [allocation size](https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-globalsize)
    can include padding. Validate UTF-16 while decoding into the result,
    before discarding line breaks. Delayed clipboard rendering can dispatch
    messages, so recheck focus, mount, revision and selection before
    replacing text. Check secure input associations around a private paste.
  - Run the [Unicode transfer test](../host/windows/form/tests/clipboard.rs)
    on its own noninteractive window station. Check the exact limit and a
    cut one unit over. A refusal must preserve the selection, document
    and clipboard sequence. Test a 1 MiB selection of Han characters
    and a 16 MiB selection of ASCII, each with two newlines and an emoji.
    For these cases, keep Rust allocation requests below 64 KiB for Copy
    and below the UTF-8 result length plus 64 KiB for Paste. Exclude
    the Windows block from these counts. On the interactive desktop,
    verify that copy, cut and undo on a selected code leave the mask and
    clipboard sequence unchanged. Test delayed rendering by moving
    the caret and changing focus before returning synthetic paste data.
    Neither case may publish a splice. Replace a selected two-unit emoji
    in the private field with a single letter. Require the same mask.
- **Incremental text buffer and complexity law:**
  - The editor uses a line-indexed rope with dirty-range invalidation. Work per edit scales with inserted text, invalidated shaping context, and propagated reflow/reparse until line breaks stabilize (`LLP 1172.004` E6)—not full-document rebuilds on unrelated lines.
  - Isolated single-line edits in a 1 MiB / 16,384-line decorated file serve as a concrete benchmark case alongside long-paragraph, bidi, newline, and Markdown propagation cases.
- **Markdown source editing.** The private `markdown` feature accepts
  `markup="markdown"` on an editable textarea. Keep syntax visible and
  pass the whole local source range to the [shared parser](../markdown/src/lib.rs).
  Text services, clipboard operations, Undo and UI Automation use the
  same UTF-16 positions. Draw markers, headings, emphasis, strikethrough,
  code and links with DirectWrite. Links stay inert.
  Collapsing syntax and replacing markers with controls need separate
  geometry and accessibility checks.
  - Ctrl+B and Ctrl+I toggle bold and italic. The field menu also
    offers inline code and strikethrough. In the same menu and on
    Ctrl+Shift+T, toggle task markers on the selected lines. Use
    Ctrl+Shift+Enter or the menu to check or uncheck the task at the
    start of the selection. Ignore held shortcuts. [Check the menu,
    keys and undo](../host/windows/form/tests/desktop/actions.rs)
    across paragraphs with emoji. Use the [shared formatting
    commands](../markdown/src/edit.rs) on the blocks covering the
    selection. Submit the changed span as one edit, including both
    delimiters. Preserve the selection on undo and redo. Ignore
    formatting during composition and refuse the whole edit when
    the markers would exceed the field limit.
  - In the document Format menu, offer heading levels 1 through 3,
    bulleted and numbered lists and block quotes. Apply the shared
    paragraph command to the selected lines. A heading or list can
    replace a task marker. Keep the selection and restore the full
    source, including check marks, on undo. Reuse the field's
    captured edit target. [Check each menu command and its undo](../host/windows/form/tests/desktop/actions.rs).
  - In Markdown documents, add next and previous heading to Search.
    Ctrl+Page Down and Ctrl+Page Up move from the active caret, skip
    its line and wrap once. Ignore key repeats. Use the [shared heading
    marker](../markdown/src/block.rs) for levels 1 through 6 outside
    quotes, fenced code and tables. Read the marker directly from the
    rope, including spaces and tabs across leaves. Stop before copying
    the title. [Check the live index after edits](../host/windows/editor/tests/markdown.rs).
    Reveal the heading with the caret after the marker. Keep the
    document and undo history intact. With no other heading, keep
    the selection and signal the miss as for Find.
  - In Search, offer Go to heading on Ctrl+G. Open the
    [native virtual list](../host/windows/form/src/desktop/outline.rs)
    at the active section. Keep the document editable after Escape.
    Use the same marker and destination as next and previous heading.
    Show the level, title, parent and line. Request [visible cells](https://learn.microsoft.com/en-us/windows/win32/controls/lvn-getdispinfo)
    on demand. Limit previews to 160 characters and replace controls
    and directional overrides with spaces.
    Build the [outline](../host/windows/editor/src/markdown.rs) from a
    shared snapshot off the UI thread. Retain only the title offset
    and parent for each heading. Check for cancellation every 256
    lines. Close on focus loss. Accept Enter or a double-click only
    for the original field, selection and revision outside composition.
    [Check cancellation, a stale selection, navigation and undo](../host/windows/form/tests/desktop/actions.rs).
  - On the first plain Enter at the end of a Markdown list item,
    apply the shared newline command to the current line alone.
    Continue bullets, unchecked tasks and numbering. Leave subsequent
    source untouched. An empty item loses its prefix. Keep the change
    and caret movement in one undo step. Skip fenced code and tables.
    [Bound the input](../host/windows/editor/tests/markdown.rs) to
    4,096 UTF-8 bytes before copying, excluding the line ending.
    Keep literal breaks for Shift+Enter, key repeats, selections,
    longer lines and a continuation that exceeds the field limit.
    Leave composition commits to the text service.
  - In a document build, Ctrl+F opens the Windows Find dialog for a
    multiline field. A single-line selection shorter than 512 UTF-16
    units supplies the initial query. Use the same bounded ordinal
    search as UI Automation. F3 and Shift+F3 repeat in either direction
    and wrap through the starting caret. Change only the selection.
    Each window owns the dialog and the query. Discard a result if the
    field has been replaced.
  - For a file-backed document, offer Find and Replace on the Search
    menu. Ctrl+H opens the native [Replace dialog](https://learn.microsoft.com/en-us/windows/win32/dlgbox/find-and-replace-dialog-boxes).
    Share the window's ordinal search, case option and query. Replace
    a matching selection and select the next original match, wrapping
    past the insertion. Otherwise find the next match without editing.
    Treat an empty replacement as deletion.
  - Count non-overlapping matches in the original note for Replace All.
    Bound both input and output to 131,072 UTF-16 units to limit work
    on the window thread and keep the edit within one undo group.
    Confirm the whole-note scope, file and count with No as the default.
    [Refuse partial results](../host/windows/form/tests/desktop/actions.rs).
    Recheck the dialog, field, selection, text service and revision
    after confirmation. Require the file's UTF-8 limit and a writable
    draft outside composition. [Commit the replacement and selection](../host/windows/editor/tests/history.rs)
    together and flush through the normal document save path.
  - Use the [same worker](../host/windows/editor/src/tsf/prepare.rs)
    and length thresholds as plain fields. Parse styles on the window
    thread. For each decorated range create a brush on the software
    target. In a Markdown build, interactive fields use a
    [multithreaded factory](https://learn.microsoft.com/en-us/windows/win32/direct2d/multi-threaded-direct2d-apps)
    for this target. The worker can then attach the brushes and font
    styles before measuring. Only the window draws or changes colors.
    Attaching the brushes after measurement made DirectWrite measure
    the same paragraph again on the window thread.
  - On hardware, pass decorated rows through the [DirectWrite
    renderer](../host/windows/editor/src/tsf/line/visible.rs) even on a
    full repaint. Each brush belongs to its target. Copy the current
    effect color to the device brush for one glyph run or strikethrough,
    then restore the default ink. If the renderer fails, discard the
    device and repaint the whole field in software. Keep the measured
    layout across display changes.
  - Both painters round the strikethrough edges and thickness to
    physical pixels, with at least one pixel of thickness. Fractional
    rectangles can differ at the ends. Check for a continuous stroke
    in the authored, selection and contrast colors at each scale.
  - Match both text and every decoration before accepting a layout.
    An edit above the paragraph can turn emphasis into code without
    changing a single letter in it. [Open a fence](../host/windows/form/tests/desktop/device.rs)
    after submitting the paragraph. Compare the first accepted
    paint, caret, selection and visible ranges with fresh layout at
    96, 120, 144 and 192 DPI. Repeat after Undo and Redo.
  - In the [mounted editor](../host/windows/form/tests/desktop/services.rs)
    paste a paragraph and immediately type W and X. Read the new
    source through UI Automation while geometry is unavailable.
    Check the final caret through Undo and Redo.
  - For timing, let the paste finish before typing W and X.
    Measure from delivery of W through the return from X and through
    the local GDI flush. Run four pairs of optimized builds on
    Windows 11 x64. Reverse order for the middle two pairs.
    Start each paragraph with a digit and a space, and end it with
    bold, italic and struck text followed by an emoji. Discard one
    warmup and keep eight trials per sample and build in each pair.

    | Repeated text | Copies | Dispatch on window, ms | Dispatch with worker, ms | Flush on window, ms | Flush with worker, ms |
    |---|---:|---:|---:|---:|---:|
    | `Latin עברית كتب ` | 4,096 | 183.81 | 1.62 | 183.83 | 95.69 |
    | `Walking through the park with friends. ` | 1,680 | 19.20 | 1.24 | 19.21 | 11.52 |
    | `**Bold** and *italic*, ~~gone~~. ` | 240 | 21.81 | 1.11 | 21.82 | 12.66 |

    These are medians over 32 trials on build 26300. Both intervals
    improved in every pair. The mixed paragraph still took 98.63 ms
    at p95 through flush. Keyboard hardware and presentation are
    outside both intervals.

  - In [formatted paragraphs](../host/windows/editor/tests/shaping/worker.rs)
    compare the worker with fresh DirectWrite layout. Check visual
    draw order, glyphs, faces, advances, offsets and both caret sides
    at each UTF-16 position. Start in bold, switch to italic, return
    to regular and end in bold. Include Japanese text, joined emoji
    and mixed Hebrew, Arabic and Latin letters.
  - On the [desktop](../host/windows/form/tests/desktop/device.rs)
    open and undo a code fence while layout is pending. Compare the
    first accepted pixels and selection at four scales. Append WX,
    wrap the last words onto another row and remove the inserted text.
    Ignoring brush identity left the wrong colors at 96 DPI.
  - Repeat the two-letter measurement above with and without the
    interactive font lookup and visible-run painter for styled text.
    Keep the same four build pairs and discard one warmup per sample
    and process. Take the median of the next four trials pooled
    across processes, 16 per build and sample. For the delayed edit,
    submit W for layout, request an 8 ms delay and type X. Include
    the delay in both times. All times end at the local GDI flush.

    | Repeated text | Copies | Full paint, ms | Visible runs, ms |
    |---|---:|---:|---:|
    | `👍👍🏾👍🏻❤️🎶🤝` | 352 | 879.18 | 23.61 |
    | `東京🦊大阪👩‍💻` | 448 | 766.89 | 28.40 |
    | `東京の電車と駅 ` | 640 | 42.09 | 15.80 |
    | Same, with `**駅** ` before the digit | 640 | 41.86 | 16.04 |
    | `A 東京駅 B 新宿駅 C 品川駅 ` | 320 | 20.85 | 11.97 |
    | `Latin עברית كتب ` | 4,096 | 97.05 | 93.98 |
    | Same, delayed | 4,096 | 181.81 | 128.27 |
    | `Walking through the park with friends. ` | 1,680 | 14.82 | 13.44 |
    | `**Bold** and *italic*, ~~gone~~. ` | 240 | 16.59 | 16.13 |

    Every paired emoji and Japanese trial improved. The last row
    improved in ten of sixteen trials. Long mixed paragraphs remain
    above the 16 ms target even before display refresh.

  - The [index](../host/windows/editor/src/markdown.rs) records a restart
    after a closing fence or a blank line outside fenced code.
    The [block parser](../markdown/src/block.rs) treats a line as blank
    if only Unicode whitespace remains after any quote prefixes. Use
    the same test when indexing the document and when deciding whether
    an edit can keep the breaks in a group. Count up to three spaces
    before each `>` and one optional space after it. Stop at 255 markers.
    Further markers belong to the text. Reparse a changed closing fence
    from the preceding restart, even when the replacement is blank.
    The opening fence can now put all following lines in code.
    Record both fences and every code line between them, including
    blank lines.
    Each fence ends a group. Each code line has a single style and
    needs no inline parse. On a replacement entirely inside
    code, check the resulting lines for a possible closing fence.
    If none can close the block, adjust the index for any split or
    join and keep the surrounding styles. Otherwise recheck from the
    preceding restart. A deletion alone can create a closing fence.
  - For more than 64 lines between restarts, check for explicit
    block markers. The [shared parser](../markdown/src/block.rs)
    recognizes headings, thematic breaks, footnote definitions and
    list items, including quote prefixes. If every full group of 32 lines
    has a marker, split before each marked line. This keeps sections
    under 64 lines even if two successive markers are at opposite
    ends of adjacent groups. Typing the first star to open emphasis
    can then leave the surrounding sections alone.
  - Otherwise try breaks every 32 lines. Reject a break if a line
    in any group starts with a quote marker after whitespace. A quote
    can change which paragraph the next line continues. Backslash
    escapes and links in angle brackets stop at a line break. Allow
    them, Windows paths and comparisons inside prose. Still require
    the parser to pair every possible bracket or delimiter for
    emphasis, strikethrough or inline code within its group.
    Apply the [inline rules](../markdown/src/inline.rs) to skip three
    literal characters. An underscore between two Unicode letters
    or numbers cannot start or end emphasis. Neither can a star with
    whitespace on both sides. Strikethrough requires two tildes.
    If the check fails, split only at explicit markers. A possible fence or
    table alignment line prevents both splits. A pipe in ordinary prose
    alone does not. Use the block parser to check fence indentation
    and backticks in the info string. When either kind of block is
    possible, [classify the lines](../markdown/src/block.rs) before
    scanning inline markup. A table row can contain an apparent
    opening fence. A code sample can contain an entire table.
  - [Compare styles](../host/windows/editor/tests/markdown.rs) with a
    full parse as edits turn literal characters into the two ends of
    a span 65 lines apart and back again. Include a star inside a word,
    where it can still mark emphasis. In a [1 MiB document](../host/windows/form/tests/desktop/device.rs)
    of 16,384 lines containing `*Report* for order_id: count * price ~20`,
    replace the first letter of the middle report. Require 32 lines
    of context, one new layout and the original pixels on restoration.
    On Windows 11 x64 at 96 DPI, run four pairs of optimized builds.
    Reverse the order in the middle two.
    Time 200 replacements per process after 20 warmups. The median
    of the four p95 times through GDI flush fell from 17.33 ms to
    0.68 ms. Building the index took 10.46 ms instead of 2.54 ms.
    Including the first draw, the median fell from 40.62 ms to
    34.82 ms. These measurements exclude display refresh.
    In eight separate pairs on emphasized lines without identifiers,
    the same edit measured 0.67 ms before and 0.73 ms after at p95.
  - Repeat the [edit and redraw check](../host/windows/form/tests/desktop/device.rs)
    with `*Report* at C:\reports\order_id if 0 < count && price > 2`
    on every line. Require the same 32-line context and a single
    new layout. Compare the pixels before the first edit, after it
    and after restoring the original letter.
    On Windows 11 x64, run two pairs in each build order.
    Replace the first letter of Report in the middle of 1 MiB.
    Take 200 timings after 20 warmups per run. The median p95 through
    GDI flush went from 20.52 to 0.71 ms as the context fell from
    16,385 lines to 32. The median cost of building the index rose
    from 2.19 to 9.92 ms. The first draw including that work took
    24.68 ms before and 16.70 ms after at the median. On the control
    without paths or comparisons, run first in each process, the
    median p95 went from 0.68 to 0.64 ms. Its median first draw
    went from 31.01 to 36.27 ms and varied in both directions.
    These figures exclude display refresh.
  - A table header and alignment line stay together. Give each data
    row its own layout group. [Style the cells](../markdown/src/style.rs)
    with the same inline parser used for the whole table. Delimiters
    cannot pair across cells. Keep these groups on a split or join
    within the data rows if each resulting line still contains a pipe.
    An escaped pipe counts for this purpose. Recheck the block when
    a row loses its last pipe, the line after the table gains one or
    the header or alignment line changes.
    [Compare with a full parse](../host/windows/editor/tests/markdown.rs)
    through each edit, including a row that becomes a code fence.
    In a [1 MiB table](../host/windows/form/tests/desktop/device.rs)
    of 16,384 lines at 96 DPI, replace one letter of the emphasized
    first cell on the middle row. Require one line of context, one
    new layout and identical pixels after restoring the letter.
    On Windows 11 x64 the 95th percentile through the GDI flush fell
    from 20.06 ms with 16,385 lines of context to 0.71 ms with one.
    Use the four paired runs below. These times exclude display refresh.
  - Apply the same grouping rules to prose before and after each
    table. A table ends inline spans on both sides. Keep the last
    prose group with the two header lines. If the first header line
    can also serve as an alignment line, a pipe on the preceding
    line can move the header up. Reclassify a deletion that crosses
    the alignment line. A row starting with tildes can become a
    code fence. [Compare with a full parse](../host/windows/editor/tests/markdown.rs)
    when adding and removing a pipe on either side and when deleting
    from a heading through the alignment line.
  - In a [1 MiB outline](../host/windows/form/tests/desktop/device.rs)
    with headings every eight lines and unfinished emphasis before
    each heading, start a three-line table at lines 4,096 and 12,288
    counting from zero. Start each data row with three tildes.
    Edit the first emphasized word after the middle heading. Require
    eight lines of context, one rebuilt layout and the original pixels
    after restoring the letter.
    At 96 DPI on Windows 11 x64, run four pairs of optimized builds,
    reversing the order in the middle two. Discard 20 warmups and
    time 200 edits per process through GDI flush. Reducing context
    from 8,191 lines to eight brought the median of the four p95
    times from 14.92 ms to 0.81 ms. A separate run with the other
    Markdown checks measured 2.43 ms at p95. These times exclude
    presentation. In four paired runs on macOS, the median cost of
    building the initial index rose from 1.67 ms to 2.31 ms. Time
    25 builds per process after five warmups and compare the medians
    of the process medians.
  - Group prose up to the opening fence using the usual rules for
    headings and independent groups. Inline spans end at the opener,
    so layout can stop there. Keep the preceding prose and
    the fence together in the edit index. An edit to the opener or a
    deletion across it can make the old closer open a new block.
  - In a heading, a run of backticks can mark inline code. Keep the
    heading weight under the inline color. Compare both with a full
    parse after replacing the heading with a fence indented by three
    spaces and back again.
    A code delimiter can include a padding space.
    Count only the backticks in that case. Two spaces could otherwise
    hide two unmatched markers and change the style of a later line.
    Each square bracket must belong to a complete link or image. A line
    ending stops a bare URL. Keep embeds with their surrounding text
    because a URL on its own can include different punctuation.
  - On a first-line edit include the preceding section in the check.
    Removing a marker can let emphasis cross the former boundary.
    Check through the last affected group and keep the next break.
    [Compare styles](../host/windows/editor/tests/markdown.rs) with
    a full parse after editing a heading, rule, footnote or task marker,
    splitting and joining items and introducing fences and tables.
    Test a word immediately after the hashes and a run of seven hashes.
    Neither starts a heading.
  - Recheck a single edited group and shift the remaining breaks if its
    boundaries still hold and it has at most 64 lines. Otherwise start at
    the preceding restart and continue until the new breaks
    agree with the old suffix or the file ends. An unmatched marker can
    require parsing a whole block. A fence can affect the rest of the file.
  - [Compare local emphasis](../host/windows/editor/tests/markdown.rs)
    with a full parse at every character boundary of a mixed sample.
    In 16,384 lines, join and split two paragraphs and check the exact
    context of each parse. On a [private desktop](../host/windows/form/tests/desktop/reflow.rs),
    open a fence above an unchanged word. Verify its pixels change and
    Undo and Redo recover each rendering. Read the full source through
    UI Automation at each step.
  - On the same desktop, [replace one letter](../host/windows/form/tests/desktop/device.rs)
    in the middle of 1 MiB of emphasized lines with no blank separators.
    Repeat with a link on the first line, then with inline code there.
    Enclose the text in a fenced code block for a fourth run.
    In a fifth run start each line with `- [ ] ` and edit the first
    emphasized letter. Check the style of the edited line. Its context
    covers at most 64 lines in ordinary text and one in this checklist
    and in code. DirectWrite rebuilds one line.
    Compare restored pixels with a fresh layout. Time 200 edits through
    the GDI flush after 20 warmups. This excludes display latency.
    Repeat in an outline with a heading every eight lines and
    unfinished emphasis on the last line of each section. Edit the
    first line after the middle heading. Require an eight-line context
    and one rebuilt line.
    On Windows 11 x64 at 96 DPI, compare four pairs of optimized
    builds. Reverse the order for the middle two pairs. Discard four
    warmups per run and pool 20 edits from each run per build. With
    the entire outline as context, p95 through the GDI flush was
    16.17 ms. With eight lines it was 0.66 ms. The separate 200-edit
    run measured 0.87 ms at p95 and restored the original pixels.
  - In another 1 MiB document, end each eight-line section with
    unfinished emphasis and a line of 62 spaces and CRLF. Edit the first
    emphasized word in the middle section. Without a restart on the
    indented line, the edit takes all 16,385 lines as context. Require
    eight lines, one rebuilt layout and the original pixels after
    restoring the letter. Compare against a full parse when a tab,
    nonbreaking space or em space separates an opener from a closer.
    Replacing that whitespace with U+200B or an emoji joins the text.
    Inside fenced code the blank line keeps the code style.
  - [Edit a quoted reply](../host/windows/editor/tests/markdown.rs)
    inside a list item. Replace the middle line with an empty quote
    and then add text. Compare each style with a full parse. Check
    nested quotes, the indentation and depth limits, zero-width space
    and a line containing only quote markers inside fenced code.
    In the [1 MiB edit](../host/windows/form/tests/desktop/device.rs),
    prefix each line with `> ` and end each eight-line reply with a
    quote marker, 61 spaces and CRLF. Require the same eight lines of
    context, one rebuilt layout and restored pixels. On Windows 11 x64
    at 96 DPI, using the four paired runs below, the 95th percentile
    fell from 18.63 ms with all 16,385 lines as context to 0.67 ms
    with eight. Timing ends at the GDI flush.
  - [Edit the opening fence](../host/windows/editor/tests/markdown.rs)
    after 80 two-line sections. Change its indentation and delimiter,
    then delete across the opener into code. Compare styles with a full
    parse, including an extra CR before a CRLF line ending.
    In the [1 MiB outline](../host/windows/form/tests/desktop/device.rs)
    enclose the final six lines of text in a fenced example. The middle
    edit still requires eight lines and one new layout. Using the four
    pairs below on Windows 11 x64 at 96 DPI, the 95th percentile through
    the GDI flush fell from 24.76 ms with 16,377 lines of context to
    0.67 ms with eight.
  - [Repeat the outline edit](../host/windows/form/tests/desktop/device.rs)
    with three backticks around two words in every heading. Keep eight
    lines of context and rebuild one layout. On Windows 11 x64 at 96 DPI,
    compare four pairs of optimized builds. Reverse order in the middle
    two pairs and measure 20 edits after four warmups in each process.
    From selecting the previous letter through replacement and GDI
    flush, the 76th of 80 sorted times fell from 27.09 to 0.72 ms.
    Editing between indented blank lines with the same method gave
    16.97 and 0.71 ms before and after recognizing whitespace. These
    measurements exclude input delivery and display refresh.
  - In 1 MiB with 4,064 fenced examples followed by a 128-line outline,
    edit a word between examples. Each example has one introductory
    line, an opening fence, one code line and a closing fence. Require
    two lines of context at the edit, eight in the middle of the outline
    and one rebuilt layout. Use the same paired timing and pixel checks.
    Compare styles to a full parse after deleting, shortening, replacing
    and restoring a closing fence. While a long paragraph is still
    waiting for layout, finish the closing fence above it. Compare the
    first paint, caret, selection and visible ranges with a fresh layout
    after the edit, Undo and Redo at 96, 120, 144 and 192 DPI.
- **Word and grapheme segmentation.** [Word movement](../host/windows/editor/src/tsf/word.rs)
  uses the [Windows ICU library](https://learn.microsoft.com/en-us/windows/win32/intl/international-components-for-unicode--icu-)
  on the current hard line. Intersect word boundaries with grapheme starts.
  Split identifiers at underscores and numbers at commas and periods,
  including fullwidth forms. Stop at Arabic decimal and thousands
  separators.
  Preserve apostrophes inside words. Group adjacent punctuation, starting
  a new group when narrow punctuation gives way to wide punctuation.
  Treat a Japanese middle dot as a separate stop.
  Stop at each tab, including consecutive tabs in pasted columns.
  Keep ordinary spaces, nonbreaking spaces and ideographic spaces with
  the preceding word. Group thin spaces, narrow nonbreaking spaces and
  other typographic gaps separately. Keep each substitution in the
  segmentation buffer the same UTF-16 length as the original text.
  Check selection, deletion in both directions and Undo between words.
  Arrows with Ctrl move between word starts. Use those stops for extending
  selection, deleting words and double-clicking.
  - At a soft wrap, the end of one row and the start of the next
    share a UTF-16 offset. Use the side reported by DirectWrite to
    [choose a word](../host/windows/tests/multiline.rs). Double-click
    past the last word on the first row, drag into the next row and
    return. Only the last word and its trailing space should remain
    selected. Keep the active end on the side of the selected text
    so Home stays on the same row, including after replacement and
    Undo. Check both drag directions at 96, 120, 144 and 192 DPI.
  - Treat the [WM_KEYDOWN](https://learn.microsoft.com/en-us/windows/win32/inputdev/wm-keydown)
    repeat count for Backspace or Delete as a single request against
    the text at dispatch. Count a selection as the first deletion.
    Extend the range by one grapheme per remaining press, or one word
    stop with Ctrl. Stop at the document edge. The private field counts
    as a single word. Keep Shift+Delete on a selection as a cut.
  - [Resolve the range](../host/windows/editor/src/lib.rs) before
    changing text. For Backspace, restart the grapheme iterator at a
    safe boundary before a block of preceding scalars. Count the starts
    up to the original position. If there are too few, keep counting
    from the preceding block. If there are too many, replay the final
    block to the requested start. This avoids storing the individual
    offsets or rescanning a run of regional indicators for every flag.
    [Check](../host/windows/editor/tests/document.rs) every selection
    in a mixed string in both directions and remove 32,767 of 32,768
    flags. [Compare Ctrl deletion](../host/windows/editor/tests/words.rs)
    with extending the selection across empty lines. Require one edit
    and [one undo](../host/windows/form/tests/desktop/held.rs) for a
    single message that deletes two graphemes in an ordinary field.
  - Keep at most one hard line of word offsets per store. Reuse the stops
    only at the same document revision and inside that line, including
    its end. Keep at most 65,536 offsets and no source text. Recompute
    after a dictionary failure. Check a same-length edit, undo, redo,
    deletion and crossing CRLF. On a long unchanged line, compare the
    first Ctrl+Left with 100 repeats, excluding paint. Require p95 of
    the repeats below a quarter of the median first move.
  - On a line longer than 4,096 UTF-16 units, give ICU the full
    line but [seek](https://unicode-org.github.io/icu-docs/apidoc/released/icu4c/ubrk_8h.html)
    to the boundary before the 2,048 units preceding the caret.
    Start at zero if closer. Restart grapheme segmentation independently.
    A punctuation run can start before this search. Accept a new group
    only after seeing its predecessor or the line start. Walk until the
    first stop at least 2,048 units past the caret or the line end.
    Repeat from the start if the search missed the preceding stop.
    Keep interior limits as destinations. Refill there before the next
    step because the next word might lie outside the saved stops.
    Use a full walk for kana dictionary joins and on a miss with over
    256 steps left in one request.
  - When preparing a line or block for ICU, widen ASCII bytes directly
    in each all-ASCII chunk of the rope. Encode other chunks as UTF-16.
    Apply the same punctuation and spacing rules to both. Check every
    unit of a single line for kana with a bitwise OR reduction so the
    compiler can test several units together. Preparing the buffer still
    takes linear time and one UTF-16 unit per input unit. A cache hit
    reuses the offsets and skips both scans.
  - [Compare both directions](../host/windows/editor/tests/words.rs)
    at each grapheme in a repeated mixed passage with the short version.
    Check the middle of 8,192 exclamation marks. Cross both limits
    while extending or moving a selection and delete through CRLF.
    Include 32,768 copies of `red a x ` in the repeat timing so that
    even a line with more than 65,536 stops can reuse nearby offsets.
    Put 2,048 copies of an ASCII identifier, number and tab on each
    side of a Japanese phrase. Repeat with emoji, thin spaces and tabs.
    Compare every move within the phrase in both directions with the
    phrase alone. Check word stops in the surrounding text.
  - On Windows 11 x64, start at the end of 65,536 copies of
    `Do the next job ` followed by `oak ash`. Time the first Ctrl+Left,
    eight more, one request for 65,535 leftward word steps, then five
    Ctrl+Backspaces from the end. Exclude paint. Discard one cycle and
    take the median of 13 cycles in each of four optimized pairs.
    Reverse build order in the middle two. At the median across runs,
    the first move fell from 18.54 to 1.52 ms and deletion from 18.37
    to 1.53 ms. The 95th percentile of the 104 further moves fell from
    18.66 ms to 0.4 µs. With 4,096 copies of `Latin עברית كتب ` and
    the same suffix, a request for 65,535 steps went from 0.3 µs to
    1.62 ms because the first move no longer saved the entire line.
  - Compare chunk preparation and kana detection with encoding every
    chunk as UTF-16 and stopping the scan at the first kana. Follow
    the same Windows 11 x64 protocol. For each cycle, return to the end
    after the large request and time each deletion separately. Use the
    median of 65 deletions per build in each pair. Check that the large
    request reaches the same offset and count and that each deletion
    leaves the caret at the same offset in both builds.
    On the long English line the first Ctrl+Left fell from 1.74 to
    0.46 ms and Ctrl+Backspace from 1.75 to 0.46 ms. Inserting accented
    text near the start and a joined emoji near the middle left the
    first move at 0.46 ms. On 65,536 copies of `Latin עברית كتب `,
    the first move fell from 1.89 to 1.68 ms. The large request rose
    from 25.34 to 25.67 ms.
  - With more than 256 steps left at a line start, give ICU a block
    of complete lines in the requested direction. Look at most 4,096
    Unicode scalars ahead or behind. Stop before a line containing kana
    until Windows confirms neutral rules. With a Japanese dictionary,
    keep giving it one line at a time. Use the ordinary line walk when
    no complete line fits. Never retain a block after the request.
    [Word break rules WB3 through WB3b](https://www.unicode.org/reports/tr29/#Word_Boundary_Rules)
    separate the lines. Count LF or CRLF as one step. Stop on both
    sides, including before indentation and between empty lines.
  - [Compare counted moves](../host/windows/editor/tests/words.rs)
    with individual steps through mixed scripts, blank lines, a Japanese
    line and a 4,500-letter word. Check both endpoints and expanded
    ranges. In an optimized build, require one request for 16,384 steps
    to take less than half the time of the individual steps in either
    direction on 4,096 lines of `Latin עברית كتب ` ending in CRLF.
    Use the fourth of eight sorted times after one warmup.
  - On Windows 11 x64, compare the first request on fresh stores with
    the same request using one ICU iterator per line. Request the largest
    magnitude in each direction and verify the actual count and offset.
    Use the same sample and timing method, excluding paint. In four pairs,
    reversing the order in the middle two, the median fell from 18.33 to
    1.99 ms forward and from 17.97 to 1.98 ms backward. On 64 copies of
    `本日は東京です` with CRLF, forward time went from 10.13 to 10.31 ms.
  - A language-neutral tokenizer can split Chinese and Thai text into
    individual characters. ICU supplies dictionary boundaries. On lines
    with kana, merge stops inside kana-bearing tokens returned by the
    [Japanese word segmenter](https://learn.microsoft.com/en-us/uwp/api/windows.data.text.wordssegmenter).
    For example, keep `今日は` together in `今日は東京です`. Release the document
    before calling WinRT. Recheck its revision, selection, direction and
    lock afterwards. If the segmenter is unavailable, retain the ICU stops.
    If [ResolvedLanguage](https://learn.microsoft.com/en-us/uwp/api/windows.data.text.wordssegmenter.resolvedlanguage)
    reports `und`, keep those stops without copying the line into WinRT.
    Language-neutral rules supply no Japanese dictionary joins.
  - Resolve the language once when opening the segmenter. After `und`,
    release it and remember the neutral result for this request.
    From the next line start ICU can group complete lines with kana
    even with 256 or fewer steps left. Scan at most one scalar per
    remaining step, up to 4,096 scalars. A failed lookup leaves the
    language unknown. Retry on the next kana line.
  - [Check the scan](../host/windows/editor/tests/words.rs) with neutral
    and unresolved rules in both directions. Compare grouped word
    moves with individual steps through four copies of the Japanese
    note, including expanded selections and counts beyond either end.
    On Windows 11 x64, compare four pairs of optimized builds on fresh
    stores. Reverse the order in the middle two pairs. Take the median
    of nine requests after one warmup, then the median across pairs.
    Check the final offset and count each time. Exclude paint.
  - To exercise neutral rules on a machine with a Japanese dictionary,
    request `und` in both test builds. For 720 steps on the note,
    the median fell from 0.781 to 0.224 ms forward and from 0.749 to
    0.226 ms backward. For 8,192 steps on 1,024 numbered lines,
    it fell from 5.87 to 1.45 ms forward and from 6.00 to 1.45 ms
    backward. With the installed dictionary, the note took 696 steps.
    Median time went from 3.77 to 3.72 ms forward and from 3.76 to
    3.70 ms backward.
  - Acquire the [activation factory](https://learn.microsoft.com/en-us/windows/win32/api/roapi/nf-roapi-rogetactivationfactory)
    for one [segmenter](../host/windows/editor/src/tsf/word/japanese.rs).
    Release both on the calling thread before
    [OLE shutdown](https://learn.microsoft.com/en-us/windows/win32/api/ole2/nf-ole2-oleuninitialize).
    A factory cached across apartments could outlive the first window.
    Within one navigation, deletion, selection or UI Automation request,
    open the segmenter on the first kana lookup. Reuse it for subsequent
    lines. Give it each line separately. After a failed call, discard the
    segmenter and retry on the next lookup. Never save it in the store.
    Recheck the document and selection after the last release as well
    as after each lookup. Reject stale results even if a callback restored
    the selection after changing the text.
  - [Compare grouped Japanese moves](../host/windows/editor/tests/words.rs)
    in both directions with individual key presses. Check the word
    count, deletion and Undo across blank lines and mixed scripts.
    Simulate failure to open, failure during use, selection movement
    during lookup and an edit during final release.
    Start a second editor on a new thread after the first exits. Require
    Ctrl+Right in `東京です` to stop after `東京` in both sessions.
    Cross two such lines separated by CRLF in five word steps each way.
    On the optimized Japanese test note with 120 nonempty lines, require
    a grouped request to take less than half the time of separate steps
    in either direction. Use the fourth of eight sorted times after
    one warmup.
  - On Windows 11 x64 with the Japanese dictionary, compare one
    segmenter per line with one per request in four optimized pairs.
    Reverse the order in the middle two. On fresh stores, request the
    largest signed movement in each direction and check the count and
    destination. Exclude paint. Take the median of four runs after a
    warmup, then the median across pairs. On 512 copies of eight short
    Japanese and mixed lines with CRLF, 18,944 steps fell from 652.38
    to 112.14 ms forward and from 649.25 to 110.64 ms backward. On
    1,024 distinct numbered lines, 11,264 steps fell from 172.60 to
    37.57 ms forward and from 172.08 to 37.89 ms backward.
    The first word step in `国際空港に到着` took 154.5 and 154.7 µs
    respectively. Use the median of 200 fresh stores after ten warmups
    per build in each pair.
  - Treat a password as one unit. Never send its value to either segmenter.
    Compare ordinary word stops against [Rich Edit](https://learn.microsoft.com/en-us/windows/win32/controls/em-findwordbreak)
    at every grapheme boundary in the [test corpus](../host/windows/editor/tests/words.rs).
    Create an empty control and insert the sample with
    [EM_REPLACESEL](https://learn.microsoft.com/en-us/windows/win32/controls/em-replacesel).
    Check the full text before comparing offsets. When the sample was
    the window title at creation, Rich Edit lost the leading 3 in
    `3 500 kg` in eight of 24 Windows 11 ARM64 processes.
    With Chinese and Japanese dictionaries installed, require agreement on
    all 766 movements, including both directions across tabs, thin spaces,
    Arabic numbers and fullwidth punctuation.
    On an English-only Windows 11 ARM64 image, Rich Edit stepped by
    character in the Chinese and Japanese samples.
    When Windows reports neutral rules for either language, check those
    native character steps and the editor's dictionary stops separately.
    Report the difference count. All other samples still require agreement.
    On Windows 11 ARM64 build 26200 the original 270-move test found
    44 differences with only English installed and none after adding
    basic Chinese and Japanese language support.
    Only the test creates a Rich Edit control. Use the same Windows
    [manifest](../host/windows/Exact.manifest) for the MSVC apps and the
    comparison. Omitting the Windows 10 compatibility declaration can
    change the reference control's Chinese and Japanese segmentation.
- **Windows editor capability and owner table (amends `LLP 1172.015` E8):**

| Editing capability | Windows owner / API | Stage |
|---|---|---|
| CJK IME composition, reconversion, candidate placement | TSF `ITextStoreACP` + `ITfContextOwnerCompositionSink` + local `exact-text`/DirectWrite bounds | CPU W2, integrated W3 |
| Win+H voice dictation, emoji panel, touch-keyboard prediction | TSF `ITextStoreACP` (classified by open composition state) + `InputScope` + UIA `TextPattern` | CPU W2, integrated W3 |
| Legacy IMM32 IME fallback | Default `DefWindowProcW` for `WM_IME_*` (no `winit` IMM32 subclassing) | M3 W3 |
| Undo grouping and clipboard | Window-thread live editing store + Win32 clipboard | M3 W3 |
| Spell check | Windows `ISpellCheckerFactory` (`spellcheck.h`) | M3 W3 |
| Password / secure entry | Shared editor secure mode: disabled TSF association (`ITfThreadMgr::AssociateFocus(NULL)`) + disabled IMM32 (`ImmAssociateContext(NULL)`), suppressed undo/spelling/copy, UIA `IsPassword = true` with error on `ValuePattern::Value` and withheld `TextPattern` plaintext | CPU W2, integrated W3 |
| System caret for Magnifier | `CreateCaret` / `SetCaretPos` synchronized with displayed caret | M3 W3 |
| Touch-keyboard invocation & occlusion inset | `IInputPaneInterop` / UIA focus + `LLP 1172.004` E2 visual viewport | M3 W3 |
| Context menu & touch selection handles | Forma-spec context menu + painted touch handles (qualified in W3) | M3 W3 |
| Password-manager / OS autofill parity | Documented Windows limit: Win32 apps without browser credentials rely on UIA/input scopes; declare supported scope explicitly in `LLP 1172.015` | M3 W3 |

### D3. DirectWrite on the CPU and production paths, gated by LLP 1172.004 step 16

**Preview comparison.** Give the [compiled-plan runner](../host/windows/README.md#try-native-labels-and-button-titles)
an opt-in [DirectWrite reference](../host/windows/src/labels.rs). Measure
and draw plain labels with the same family, size, weight, slant, direction,
whitespace and [word wrapping](https://learn.microsoft.com/en-us/windows/win32/api/dwrite/ne-dwrite-dwrite_word_wrapping).
Use the first run for a paragraph and center a single line on a button.
Read the first baseline and round the measured extent up to whole layout pixels.
Use [ink bounds](https://learn.microsoft.com/en-us/windows/win32/api/dwrite/ns-dwrite-dwrite_overhang_metrics)
with two pixels for rasterization. On the first software draw allocate a
256 KiB color bitmap and a 256 KiB readback buffer for the window. Use
1,024 × 64 tiles to draw a short centered line in an 800-pixel window
in one pass. Align the columns
to the window so moving a clip leaves the glyph origin unchanged.
Apply opacity to the premultiplied color and coverage together, inside the
inherited clip and before the next sibling. Refuse a failed measurement or draw
before publishing the frame or its targets.

Keep up to 32 recent DirectWrite layouts per window for labels of at most
256 UTF-8 bytes each. A scroll can reuse a label when the source text,
style, logical width and height, alignment and trimming all match.
For hidden overflow publish the padding clip even on a text node
without children. The desktop painter clips the label itself to that
edge and its ancestors. With visible overflow keep the ancestor clip
so glyphs can extend past the label.

For `text-overflow="ellipsis"` with `nowrap` or `pre`, set
[character trimming](https://learn.microsoft.com/en-us/windows/win32/api/dwrite/nf-dwrite-idwritetextformat-settrimming)
with a [DirectWrite ellipsis](https://learn.microsoft.com/en-us/windows/win32/api/dwrite/nf-dwrite-idwritefactory-createellipsistrimmingsign)
on the drawing layout. Leave intrinsic measurements unchanged. Compare
three copies of the same label at 100% and 200%. Only the middle
label requests an ellipsis. The first and last must match exactly.
Set alignment only on creation because a displayed frame can still hold
that layout. Recompute ink bounds, scale, placement, clip and color for
each draw. Compare repeated titles against a fresh paint after changing
the text, size, alignment, width or color. Check a centered field after
plain text with the same content, style and inner box.

For a host that owns its scene, create one `Labels` on the window thread.
Give its `platform()` to layout and its grid to the shared CPU painter
(LLP 1231 D3). Blend coverage as well as color over a system backdrop.
When a paragraph sets line height, measure and paint at that height.
Split added or removed leading equally above and below the natural line.
Include line height when reusing a layout. Two equal-sized boxes can
contain the same text with different line spacing.
Check a half-opaque red glyph on clear pixels and an opaque sibling over
that glyph. Call `check()` before presenting the frame.

[Check](../host/windows/tests/labels.rs) the globe, Hebrew label and Arabic
title, a click after wrapping at 150% scale, a rounded clip, half opacity
and an opaque sibling over the text. The preview uses DirectWrite's own
line breaks. Keep the bitmap default and the production gate below.
Mixed styles, authored fonts and kernel line breaks remain outside this comparison.

Use the ratio of physical to logical extent on each axis, including
rounding of the client size. Apply a [Direct2D transform](https://learn.microsoft.com/en-us/windows/win32/direct2d/direct2d-transforms-overview)
to the logical paragraph at the snapped physical origin. Subtract the
tile origin in physical pixels. Keep the two-pixel ink margin in that
space. Publish the inverse for pointer and wheel events only on success.
Check the first clickable column and the focus colors in a 401 × 299
client at 120 DPI. At 144 DPI check visible ink across two tile boundaries.
At 192 DPI require different heading pixels from a doubled bitmap.
Refuse a scale change once and verify that retry presents exactly once.
For the [desktop comparison](../host/windows/tests/desktop/mod.rs), use
the executable's plan bytes, route, text mode and client DPI. Sample
only changes larger than twice the allowed channel difference so
one pixel cannot match both states. Require exact bitmap colors.

Windows text uses DirectWrite beneath the kernel's line breaker (`LLP 1172.004` E6, E13), gated by `LLP 1172.004` step 16's shaping-contract qualification:

1. **System and bundled font discovery + fallback:** `IDWriteFactory6::GetSystemFontCollection` with `DWRITE_FONT_FAMILY_MODEL_TYPOGRAPHIC` (so variable families such as `Segoe UI Variable` resolve with `HasVariations() == true`; legacy WWS fallback where Factory6 is unavailable) + `IDWriteInMemoryFontFileLoader` (preserving `exact2`'s `host/ink/src/device/directwrite.rs:14` in-memory loader) + custom `IDWriteFontSet` + `IDWriteFontFallbackBuilder` spanning bundled and system fonts. Resolved font mappings cache per app keyed on font-collection identity and invalidate on `WM_FONTCHANGE`. Retires `exact2`'s static 26-script `fontique` fallback table.
2. **Shaping (`IDWriteTextAnalyzer`) and required step-16 qualification:**
   - DirectWrite exposes `DWRITE_SHAPING_TEXT_PROPERTIES::canBreakShapingAfter` (bit 2, `0x0004`, per UTF-16 position from `GetGlyphs`, whose `clusterMap` and `glyphIndices` stay in ascending logical order for both LTR and RTL runs). That bit is intra-run and does not supply cross-run context dependencies or distinguish safe-to-break from safe-to-concatenate; where those E6 facts are unavailable, the kernel reshapes the paragraph (`LLP 1172.004` E6).
   - Automatic `opsz` belongs only to `IDWriteTextFormat`/`IDWriteTextLayout`; with `IDWriteTextAnalyzer`, the host explicitly instances `IDWriteFontFace5` via `IDWriteFontResource::CreateFontFace` with resolved optical-size (`opsz`) and variation coordinates per size, keying shaped runs by face, size, variation axes, and measuring mode.
   - **Shaping probe and step 16.** The reference probe is at
     `a502d78770:trials/directwrite-shaping/`. Adapt its shaper to
     `exact_layout::Shaper`, map clusters to paragraph byte offsets, reverse
     glyph order for odd bidi levels, and use `exact_text::lines::Prepared`
     with the recorded words and fixed vertical metrics.
     On Windows x64 (NT 10.0.26300), this comparison at width zero covers
     271 paragraphs and all 17,220 reference opportunities. The two extra
     Thai breaks and three extra Burmese breaks match the five differences
     in `text/engine/tests/css_text_and_shaping.rs`. All seven edit probes
     match fresh shaping but each reshapes the whole paragraph twice.
     Recorded dictionary boundaries and fixed metrics qualify neither native
     fallback nor incremental editing.
   - **Live segmentation.** At 144, 320 and 572 DIPs, compare the first
     non-space source byte of every line in the same corpus. Use Segoe UI
     regular at 16 DIPs and each paragraph's locale and direction. Call
     the Windows ICU word iterator on the text requested by the breaker.
     On x64 build 26300 with ICU 72.1.0.4 this matched DirectWrite
     whole-word wrapping in 751 of 813 comparisons. Recorded words
     matched in 750. Only two Khmer layouts changed between the trials.
     Check the shared breaker's zero-width opportunities against
     [native cluster flags](https://learn.microsoft.com/en-us/windows/win32/api/dwrite/ns-dwrite-dwrite_cluster_metrics).
     In 60 of the 62 differences, including every Burmese and Thai case,
     one side used a break the other did not offer.
   - **Line ends.** For the two remaining cases, vary the width one
     [layout unit](../layout/unit/src/lib.rs) at a time. The following
     paragraph indices and UTF-8 offsets start at zero.
     In `ar-al-bukhala` paragraph 2, the line from byte 994 through
     the last visible glyph before byte 1075 measures 320.015625 DIPs.
     The shared fit rule accepts it at 320. DirectWrite first accepts
     it at 320.015625. Preserve the shared allowance.
     In `ja-kumo-no-ito` paragraph 6, the line starting at byte 93
     differs at 144 DIPs. Shaping only `でご` instead of `でございます`
     can widen `ご` at byte 123 by 0.796875 DIPs in Yu Gothic UI.
     The glyph ID stays the same. Check placement as well as identity
     when deciding whether a run can be reused at a break.
   - **Shape the requested context.** The [analyzer trial](../host/windows/editor/tests/shaping/run.rs)
     shapes the requested context in one resolved face, script and
     direction. Return only whole clusters in the target. Map the
     UTF-16 units back to paragraph bytes and reverse the glyphs at
     odd levels. Refuse a target that cuts a cluster. Publish neither
     break nor concatenation guarantees. With the first two letters
     of `بببب`, using the whole paragraph for an isolated request
     changes the last letter from final to medial. The same shortcut
     changes the width of `ご` above.
   - **Compare line ends after an edit.** [Append and remove](../host/windows/editor/tests/shaping/context.rs)
     `ざいます` after `でご`. At each integer width from 16 through
     80 DIPs, compare the line and trailing edge of each character
     with the [recorded browser ranges](../host/windows/editor/tests/shaping/yu-gothic-ui.txt).
     Use Yu Gothic UI Regular at 16 DIPs. In Chrome set `lang=ja`
     and `white-space: pre-wrap`. On Windows use the editor's default
     locale. Multiply font size and width by 1, 1.25, 1.5 and 2
     at one device pixel per CSS pixel. On x64 build 26300,
     the shared breaker matched Chrome 158 on all 260 layouts.
     Its 1,560 edges were within 0.014 device pixels. Require at
     most 0.02 and restore the original lines after removing the
     suffix. Native DirectWrite layout broke differently at 22,
     24 and 35 DIPs at each scale. At 25 DIPs and scale 1, both
     fit two letters. The native trailing hit was 23.6328125 pixels
     from the left edge, against 24.4375 in Chrome. Comparing line
     starts and visible ink alone misses this difference.
   - **Caret positions after wrapping.** For a plain left-aligned
     paragraph with base level zero, [use the visual clusters](../host/windows/editor/tests/shaping/caret.rs)
     and keep the source byte and side together. The trailing side
     at a soft wrap belongs to the previous row. Apply
     [UAX #9 L1](https://www.unicode.org/reports/tr9/#L1) to spaces
     at the end of the line. The paragraph run can still have odd
     level there. Read the advances used for drawing and group all
     glyphs of a cluster before choosing the nearer edge.
     [Insert and undo](../host/windows/editor/tests/shaping/keyboard.rs)
     through the Windows store. At 96, 120, 144 and 192 DPI compare
     the offset, side and row with native layout. Check positions
     within 0.02 device pixels. For a left-to-right trailing edge,
     measure the line in isolation. At 144 DIPs, wrap 48 copies of
     `Waving` in Segoe UI Regular at 16 DIPs. The second line ends
     in W before the next line's a. At 96 DPI the native paragraph
     gives 137.75 pixels. The line on its own, the shared breaker and
     Chrome 159 give 138.375. Check all four scales.
     On Windows x64 build 26300 eight points per row over 120,269
     rows matched native offsets and sides. Keeping the run direction
     instead of resetting spaces changed 70,320 hits without moving
     the caret. The 1,362 differences over 0.02 pixels fell at Japanese
     line ends. Check the last character's range in Chrome with
     Segoe UI followed by Yu Gothic UI. The largest difference from
     the shared edge was 0.013671875 pixels. Keep the trial separate
     until it handles the rest of the editor's geometry and meets the
     complete path requirement of step 16.
   - Use the same `text/engine` decisions for installed faces, glyph runs,
     caret geometry and line breaks on both presenters. Check real font
     metrics, missing glyphs, bidi carets and captured grayscale pixels
     at 100%, 125%, 150% and 200%. Run the 200-string LLP 1115 comparison
     and measure edit and width-change work against fresh layout. Repeat
     step 16 on the integrated production path. Test the editor through
     the E6 interface independently of selecting the shaper. If it fails, demonstrate a
     compatible alternative shaper through E6 with explicit variation axes
     and the E13 advance audit. Keep affected plans closed until one passes.
   - **Long runs.** On Windows x64 build 26300, with Segoe UI at 16 DIPs,
     [`GetGlyphs`](https://learn.microsoft.com/en-us/windows/win32/api/dwrite/nf-dwrite-idwritetextanalyzer-getglyphs)
     accepted 32,000 copies of `a` and returned `E_INVALIDARG` at 32,001.
     The [analyzer trial](../host/windows/editor/tests/shaping/run.rs)
     shapes one script, level and face at a time. Overlap calls by at
     least 512 UTF-16 units. Choose grapheme boundaries and join only
     where complete clusters inside the overlap agree on source ranges,
     glyphs, placement and text properties. Widen the cluster indices
     before combining the results. Reject a missing boundary or a mismatch.
     Repeat with limits of 32,000 and 24,001 to move the joins.
   - **Joining across draws.** [Compare](../host/windows/editor/tests/shaping.rs)
     the result with the glyphs and clusters from
     [native layout](https://learn.microsoft.com/en-us/windows/win32/api/dwrite/nf-dwrite-idwritetextrenderer-drawglyphrun).
     For 65,536 copies of Arabic beh, use a single 31-letter draw to
     identify initial, medial and final forms. On build 26300 the native
     layout restarts joining every 16,000 units. It changes eight glyphs
     inside lines both without wrapping and at 572 DIPs with the Notes
     format. The overlapping calls preserve the medial forms. Require
     this check on the final painted path. Matching the long native
     layout alone would preserve the error. The trial does not establish
     a universal context bound for E6.
   - **Cost of full reshaping.** Repeat `A paragraph with words العربية and spaces. `
     to fill 65,536 UTF-8 bytes, padding the remainder with `x`. Alternate
     one initial letter near the middle between A and B. Time one complete
     shape in an optimized build, discard four warmups and take observation
     38 of 40 sorted samples. The isolated adapter took 153 ms at p95.
     Reusing each fallback span's font face and indexing the runs reduced
     this to about 20 ms. This already exceeds the 16 ms echo budget,
     excluding layout and paint. Require bounded invalidation or a qualified
     fallback before coupling the editor cache to a shaper.
   - **Reuse after an edit.** Repeat that measurement with `A 東京の電車と駅 `
     and alternate inserting and removing B before the middle A. Reanalyze
     script, direction and breaks across the paragraph. Reuse only entire
     unchanged runs with matching face, axes, scale, script, direction and
     style. On Windows x64 build 26300, resolving fonts again took 140 ms
     p95 including shaping. Tracking the 256-unit UTF-16 blocks read by
     [font fallback](https://learn.microsoft.com/en-us/windows/win32/api/dwrite_2/nf-dwrite_2-idwritefontfallback-mapcharacters)
     and moving unaffected mappings with the text cut this to 9.6 ms.
     The result and cache retained 5.84 MB of Rust buffers. Keep this
     experiment isolated. Matching the text read does not establish that
     a changed position or remaining length preserves the mapping. Require
     fresh comparisons after edits and font changes, a memory bound and
     the E6 checks before using it for layout.
   - **Short font runs.** Asking for the entire remaining text at
     each font change can make the total length requested quadratic.
     In the [analyzer trial](../host/windows/editor/tests/shaping/spans.rs),
     keep the first four requests unchanged. A short prefix often
     precedes one long run. Then start with 32 UTF-16 units and extend
     to a grapheme boundary. When the mapping reaches the cut or stops
     one unit before it, quadruple the request from the same position.
     Stop growing at paragraph end. Reject zero and oversized replies.

     Within one analysis at fixed font options, direction and locale,
     keep at most 128 results for complete local sources of up to 64
     units. Both ends must be grapheme boundaries. Query each local
     source at offset zero. Match all its units before sharing a result.
     Use the paragraph source for larger requests and for a start
     inside a grapheme. Discard the cache at the end of the analysis.

     [Compare each mapping](../host/windows/editor/tests/shaping/reference.rs)
     with a full request at its original offset. Require the same range,
     scale and face, including agreement on missing fonts. Compare
     the final clusters, glyphs, placements and breaks after edits.
     On Windows 11 x64 build 26300, 2,013 shaping comparisons agreed.
     Across four scales, 119,528 line ranges and Home hits and 1,080
     sampled views matched native layout. These checks do not prove
     that removing context always preserves fallback. Keep this in
     the trial until step 16 qualifies it.

     At 96 DPI and 572 DIPs, measure from a known edit offset through
     software paint. Both paths reuse the previous paragraph. After
     four warmups, alternate inserting and removing X for 40 edits.
     Take the 38th sorted time in each run and the median across four
     paired runs. For 1,024 copies of `A 東京の電車と駅 ` between 東京 and
     W, p95 at the start of the last line fell from 52.32 to 5.37 ms.
     Joining the [recorded paragraphs](../text/engine/tests/breaks.txt)
     by language gives 4,800 UTF-16 units each. Midpoint edits fell
     from 175.67 to 27.92 ms in Japanese and 36.15 to 19.76 ms in
     Chinese. Both still exceed 16 ms before input delivery and
     presentation are counted.
   - **Identical font requests after an edit.** In the same trial,
     keep up to 2,048 complete local sources for the next analysis
     of one ordinary field. Retain only entries used in the latest
     analysis. Invalidate on a change of font collection, style,
     locale or direction, an empty field or a failed mapping. Never
     retain private text. The keys hold at most 256 KiB of UTF-16
     after an update. Allow for both tables during the update and
     measure the table storage and live font objects separately.

     Repeat the four paired prose runs with short requests on both
     paths. Keeping results across edits reduced p95 through software
     paint from 28.05 to 8.21 ms for Japanese and 19.87 to 7.28 ms
     for Chinese. This leaves the first layout, font changes, actual
     keyboard echo and the context checks in step 16 open.
   - **Repeated runs within a paragraph.** Recompute fallback, script,
     direction and breaks on every edit. Within one shape at fixed style
     and locale, keep up to 128 whole calls of at most 64 UTF-16 units.
     Match text, resolved face, scale, script, shape flags and level.
     Move each cluster to its new source range. Compare captured faces
     with [`IDWriteFontFace5::Equals`](https://learn.microsoft.com/en-us/windows/win32/api/dwrite_3/nf-dwrite_3-idwritefontface5-equals).
     Separate objects can describe the same face. On x64 build 26300,
     repeat `Latin עברית كتب ` 4,096 times and append `tail`. Alternate
     adding and removing 🦊 before the final letter. With the same p95
     method, reuse cut shaping from 54.1 to 7.6 ms. Numbering each
     Latin word from `L0000` to `L4095` raised that to 17.7 ms.
     Repeating `A 東京の電車と駅 ` 1,024 times took 56.0 ms with reuse.
     The isolated trial excludes wrapping and paint. Repetition alone
     cannot bound editing latency.
   - **Positioning a single line.** Check the origin of each draw and
     both [caret positions](https://learn.microsoft.com/en-us/windows/win32/api/dwrite/nf-dwrite-idwritetextlayout-hittesttextposition)
     of sampled clusters. Adding the advances across the line can
     reproduce `GetMetrics` while missing the painted end by hundreds
     of pixels. Accumulate advances within each draw and position the
     draws in visual order. For a right-to-left cluster, subtract the
     preceding advances from the origin, then subtract its width to
     get its left edge. Add the width back for its leading caret.
     Preserve that order of operations when comparing `f32` results.
     For a long English run, shape across draw boundaries and break
     the draws at the last space within 16,000 units. Verify these
     observed boundaries for the sample only.
   - **Paint comparison.** On x64 build 26300, use the shared bidi
     order and software Direct2D with grayscale antialiasing. Compare
     plain glyph runs and [color runs](https://learn.microsoft.com/en-us/windows/win32/directwrite/color-fonts-preview)
     with `DrawTextLayout`. Sample the start, middle and end of a
     scrolled line. Seven lines before and after inserting 🦊 at four
     scales matched on 17,592 caret checks and 392 pixel comparisons.
     At 96 DPI, time a fresh layout through painting the last 406 pixels,
     excluding presentation. With the same 40-pair method, p95 fell
     from 95.1 to 15.2 ms on the repeated mixed line and from 96.3 to
     25.9 ms on its numbered variant. It rose from 8.3 to 12.0 ms on
     the English line and from 115.4 to 123.4 ms on the Japanese line.
     Keep the trial separate. It omits wrapping, selection, decorated
     runs and edits inside a cluster.
   - **Wrapped editing.** Use Segoe UI at 16 DIPs, a left-to-right
     paragraph, preserved spaces and emergency wrapping. Give the shared
     breaker the advances and source clusters from a fresh shape of the
     whole paragraph. Compare the range of every line, the offset and
     side hit by Home and the pixels at the start, middle and end.
     Use eight copies of `Latin עברית كتب ` between `東京` and `W`.
     At 153 DIPs and 120 DPI, offering the rounded 191 pixels put Home
     on the last line at UTF-16 offset 114. Scaling the logical width
     plus the allowance put it at 129, on the trailing side.
   - **Fractional scale.** On x64 build 26300, sweep eight short
     paragraphs at each whole width from 144 through 572 DIPs and all
     four scales. Compare with layout at 16 DIPs scaled only for paint.
     Of 13,728 comparisons, the rounded native offer differed in 216.
     In 142 the final Home changed. Adding the scaled allowance after
     rounding left 202 differences. Scaling the logical offer including
     the allowance matched all 13,728. Include repeated spaces, Hebrew
     with digits, joining Arabic, unbroken English, Japanese and emoji.
   - **Time to paint after Home.** At 96 DPI and 572 DIPs, repeat the
     mixed phrase 4,096 times with the same prefix and suffix. Start
     with fresh layout, find Home on the last row, insert X, lay out
     again and draw the last seven rows with software Direct2D.
     In 40 alternating pairs after four warmups, p95 was 186 ms with
     native layout and 71 ms with the shared breaker. With 1,872
     copies of `A paragraph with words and spaces. ` it rose from
     14 to 45 ms. Exclude presentation and readback. Keep this adapter
     separate. Reading the original glyphs for an isolated range does
     not prove that the requested shaping context produces them.
   - **Reusing lines in the trial.** Shape the entire paragraph after
     each edit. Compare complete runs before the edit, including text,
     direction, script, faces, clusters, glyphs and positions. Replace
     the suffix from the first run that changed or contains the edit.
     Across seven paragraphs at four scales, check the original and
     four insertions and their reversals. All 117,036 line ranges and
     Home hits and 756 views matched DirectWrite on x64 build 26300.
     With the edit position already known, alternate inserting and
     removing X at the last Home position. In 40 pairs after four
     warmups, p95 through paint fell from 40.1 to 11.9 ms on the long
     mixed line and rose from 25.1 to 27.7 ms on English. Both paths
     use the shared breaker. Keep native layout in the app.
   - **Restarting inside an English run.** Extending the comparison
     through matching clusters still revisited all 936 English rows.
     The breaker needs a restart at a line boundary. In the trial,
     for level-zero ASCII runs over 256 bytes, give the breaker
     separate handles to the same face after each space that forms a
     complete cluster with `canBreakShapingAfter`. Keep the original
     glyphs. Compare complete clusters and placements before the edit
     in both full shapes. Stop at the preceding matching space. If
     eligibility changes, stop before that run to retire stale handles.
     With the same paired method, the English edit revisited three
     rows and took 10.7 ms p95 through paint against 25.6 ms for
     fresh layout. Across four scales, 192 edits crossing the length
     threshold or changing the text and script matched all 4,520
     native line ranges and Home hits and 576 views. Keep this
     experiment separate. It relies on shaping the whole paragraph
     on every edit and supplies no general concatenation guarantee.
   - **Cost of isolated requests.** Repeat the preceding comparison
     using the requested context for every partial run. For the
     first measured English insertion the shared breaker asked for
     36 partial runs with reuse and 936 with fresh layout. With the
     position known, p95 through software paint was 11.0 ms with
     reuse and 32.6 ms with fresh layout.
     The reused path still took 28.7 ms for the middle of the mixed
     paragraph and 61.9 ms for the Japanese edit. Full paragraph
     analysis and shaping still run after every edit. Keep the
     editor on native layout until step 16 passes.
   - **Reusing both sides of an edit.** Compare runs from each end
     after shaping the whole paragraph. For the suffix, shift source
     ranges by the edit delta and require the same text, analysis,
     face, axes, clusters, glyphs and placements. Inside a long
     ASCII run use the matching spaces described above. Keep the
     handles of unchanged spans when other spans move. The
     [repeated-word check](../host/windows/editor/tests/shaping/retained.rs)
     uses each preparation window's source range (LLP 1186 E9)
     to distinguish identical words. Check all six edits against
     fresh lines and native glyphs, advances and line starts.
     In the separate trial, all 119,528 line ranges and Home hits
     and 1,080 views matched native layout at four scales.
     For the first midpoint insertion the shared breaker visited
     three rows in the long mixed paragraph and two in English.
     In two paired runs through software paint at 96 DPI, English
     midpoint p95 fell from 32.2 to 11.1 ms and from 29.9 to 10.3 ms
     against prefix reuse. For 512 copies of `🦊a אב 12 z ` between
     `東京` and `W` at 320 DIPs, the changed lines did not converge
     early. Retries raised the first insertion from 1,564 to 3,454
     shape requests and p95 from 33.6 to 38.6 ms and from 21.0 to
     22.4 ms. The position was known in each pair. Keep the trial
     separate until the retry cost and step 16 are resolved.
   - **Bound repeated preparation.** Apply [LLP 1186 §5.6](1186-css-layoutng-and-unified-text-engine.rfc.md#56-edit-receipts-and-streamed-text-e9)
     to the same edit. Count the bytes in the edited document so
     a large paste contributes to the size of the next request.
     [Insert and remove](../host/windows/editor/tests/shaping/retained.rs)
     1,025 copies of `cat ` at word 26 of 128 in a 240 DIP field. Require
     at most two attempts for the paste. Check every line start, glyph
     and advance against native layout and every line against a fresh
     layout with the same font handles.
     On x64 build 26300 the midpoint emoji insertion visited 109 rows
     and made 2,236 shaping requests. The first insertion in each of
     the other nine workloads kept its row and request counts.
     Run four pairs, reversing order in the middle two. In each run
     measure 40 edits after four warmups at 96 DPI. The median of
     the four reflow p95s fell from 3.21 to 2.19 ms. This interval
     includes preparing and updating lines after verifying the font
     handles. It excludes the initial shape and painting. The median
     through software paint fell from 28.58 to 24.93 ms, but the
     prefix control also varied. The position was known. Keep the
     16 ms echo target open.
   - **Fallback after insertion.** At a native run boundary inside
     a grapheme, [try the mapped faces](../host/windows/editor/tests/shaping/spans.rs)
     in source order. Keep one run for the grapheme and require
     coverage of every scalar. Refuse the trial if none qualifies.
     Mapping X to Segoe UI and its Thai tone mark to Leelawadee UI
     splits a grapheme. Leelawadee UI covers both.
     Check the result for missing glyphs. Face coverage alone cannot
     establish joining or placement.
     [Compare the requested bytes](../host/windows/editor/tests/shaping/run.rs)
     before reusing the glyphs of an entire run. Removing hidden
     controls can leave an empty buffer. A virtual joiner can occupy
     the same offsets as different text. Shape these requests in their
     own buffers and let the engine restore the source offsets.
   - **Compare paragraph edits.** At 96 DPI, use Segoe UI at 16 DIPs,
     left-to-right base direction, empty locale, preserved spaces
     and emergency wrapping. In each of the 271 paragraphs above
     insert X at the grapheme boundary at or before the middle scalar
     and then remove it. At 144, 320 and 572 DIPs on x64 build 26300
     all 2,439 states matched fresh shared layout after mapping the
     retained handles. All 3,503 sampled views matched fresh software
     paint. Native DirectWrite matched the shared line starts in
     2,254 states. Final-row Home hits differed in 139.
     In Chrome 158 follow Segoe UI with Yu Gothic UI, Malgun Gothic,
     Leelawadee UI, Microsoft JhengHei UI, Nirmala UI, Myanmar Text,
     Segoe UI Emoji and Segoe UI Symbol, in that order.
     Compare the last rectangle of each scalar's range. After a
     visible soft hyphen the first rectangle can repeat the hyphen.
     With Windows ICU 72.1 the shared breaker matched 2,434 states.
     The five differences concern the Khmer break at byte 6,037 of
     paragraph 220, counting from zero. Supplying only Chrome's word
     boundaries to the shared breaker brought agreement to 2,439.
     Keep Windows ICU in the trial. Using token starts and ends
     from WordsSegmenter with `km-KH` gave 38 matches in 54 Khmer
     states against ICU's 49.
     Repeat at the scalar midpoint even when it splits a grapheme.
     This moves the insertion in 13 paragraphs. With the fallback list,
     Windows ICU matched 2,423 states and recorded words matched
     2,428. With only Segoe UI specified in Chrome, Windows ICU
     matched 1,444. Record fallback separately from wrapping.
     These comparisons leave glyph positions, other scales and the
     integrated step 16 checks open.
   - **Retry size on the corpus.** Count shaping calls for the 1,626
     insertions and removals at each of the two kinds of midpoint.
     Compare doubling, tripling, quadrupling and multiplying by six
     after a miss, all with the same limit on partial attempts.
     Quadrupling gave 55,594 calls at grapheme boundaries and 57,628
     at scalar boundaries, against 56,087 and 58,439 with the old
     line count rule. Multiplying by six saved 181 more calls at
     grapheme boundaries but cost 23 more at scalar boundaries and
     252 more for the midpoint emoji insertion. Keep four as the
     multiplier. Larger windows can prepare text past convergence.
     At 144 DIPs, removing X at the scalar midpoint of Khmer
     paragraph 220 needed 757 calls against 634. All four schedules
     incurred that increase. The result for every line and sampled
     view must agree with fresh layout regardless of retry size.
   - **Sustained typing.** [Insert 24 letters](../host/windows/editor/tests/shaping/retained.rs)
     by cycling through `Windows` inside the first word. Use Segoe UI
     at 16 px, a 22 px line height, 196 px width, left-to-right text,
     preserved spaces and `overflow-wrap: anywhere`. For each insertion
     compare every line and glyph with fresh shared layout. Compare
     [UTF-16 line starts](../host/windows/editor/tests/shaping/typing.txt)
     with the first character on each row in Chrome 159 at 96 DPI.
     Each row of the file describes one edit in test order.

     On Windows 11 x64 all 96 shared layouts matched Chrome. Native
     DirectWrite with emergency wrapping matched 58. With 140 copies
     of `Latin עברית كتب ` between `( ` and ` ) xyz`, insert at offset
     four. Scale the font size, line height and width by 1, 1.25, 1.5
     and 2, rounding the latter two to whole pixels. Against Chrome,
     the shared engine matched all 96 states and DirectWrite matched 44. A switch of
     engines during an edit can move the caret to another row.

   - **Repeated shaping requests in one edit.** During reflow the
     breaker can ask for the same word at many offsets. In the
     [analyzer trial](../host/windows/editor/tests/shaping/run.rs),
     keep up to 128 replies per edit, including retries. Admit a
     complete context of at most 64 UTF-8 bytes, 32 UTF-16 locale
     units and 128 glyphs. Require identical context text, analyzer,
     face, script analysis, direction, size and locale. The trial
     fixes all other shaping options. Keep relative UTF-16 clusters.
     [Check the target boundaries](../host/windows/editor/tests/shaping/context.rs)
     on every use, then emit the current byte offsets and font handle.
     Compare each line and glyph with a fresh layout without reuse.

     On Windows 11 x64, insert 44 letters as above at offset two,
     406 px wide at 96 DPI. Time the known edit through software
     paint, including full reflow when needed. Discard four edits
     and take the 38th of 40 sorted times. Run four pairs per text,
     with reuse first in the middle two. The table gives median p95
     in ms and the number of extra shaping calls saved per 40 edits.

     | Repeated text | Copies | Without reuse | With reuse | Calls saved |
     | --- | ---: | ---: | ---: | ---: |
     | `A paragraph with words and spaces. ` | 1,872 | 65.1 | 36.0 | 73,312 of 73,609 |
     | `Latin עברית كتب ` | 4,096 | 54.0 | 54.2 | 24 of 64 |
     | `A 東京の電車と駅 ` | 1,024 | 13.8 | 13.0 | 5,071 of 5,128 |

     All 1,056 edits matched fresh layout and the sampled pixels.
     Reuse helps when a long run splits into repeated words. In the
     mixed paragraph most requests already use whole runs. Measure
     paragraph analysis and line breaking there before widening the
     cache. These timings cover the isolated trial.

   - **Break storage during typing.** Use the same four pairs with
     shaping reuse in both builds. Compare the old full list with
     [direct storage of break points](1186-css-layoutng-and-unified-text-engine.rfc.md#56-edit-receipts-and-streamed-text-e9).
     Also replace each `Latin` with `L` and a four-digit zero-padded
     number from 0000 to 4095. The mixed paragraph must preserve
     line ranges and Home hits even when words differ across lines.
     Across 1,408 edits all lines and sampled views matched. Median
     p95 through software paint on Windows 11 x64 fell from 54.9 to
     52.4 ms for the repeated mixed text, 87.2 to 84.9 ms with
     numbered words and 37.2 to 34.7 ms for English. Japanese went
     from 14.1 to 13.1 ms with two slower pairs. The mixed text
     still needs faster reflow to meet the 16 ms echo target.

   - **Reflow after numbered words.** On the same numbered text,
     compare [two changes](1186-css-layoutng-and-unified-text-engine.rfc.md#56-edit-receipts-and-streamed-text-e9)
     independently. Run four rounds with each build in each position
     once. Limiting late retries alone brought median p95 from 80.7
     to 59.8 ms. Allowing a restart after the digits alone brought
     the median edit from 52.3 to 23.7 ms but raised p95 to 82.1 ms.

     Repeat the four pairs above with both changes. For numbered
     text the median fell from 52.4 to 23.8 ms and p95 from 80.9
     to 60.6 ms. Of 40 measured edits, 19 revisited fewer old lines
     and three revisited more. When a new restart failed to converge,
     the extra attempts cost those three edits about 6 to 8 ms each.
     The other p95 results changed little. Repeated mixed text went
     from 51.5 to 51.2 ms, English from 34.3 to 33.8 ms and Japanese
     from 12.3 to 12.0 ms. All 1,408 edits matched fresh layout and
     the sampled pixels. These are isolated Windows 11 x64 results.
     Keep native line breaking in the preview while the shared path
     still misses the 16 ms target.

   - **Recovering the old wraps.** A fixed quarter of the tail
     for all partial attempts can rule out a useful third attempt.
     In the [text corpus](../text/engine/tests/breaks.txt), start
     at each of 271 paragraphs and cycle through its section with
     spaces between paragraphs. Use at least 8,192 or 16,384 scalars
     on alternate starts. At widths of 20, 36, 54 and 82 em, insert
     and remove a letter, insert a word, replace three scalars with
     a Hebrew letter and insert a Han character. Compare every line
     with fresh layout. Against a half limit, a quarter increased
     preparation on 248 of 5,420 edits. The [decreasing budget](1186-css-layoutng-and-unified-text-engine.rfc.md#56-edit-receipts-and-streamed-text-e9)
     reduced the number of retained scalars prepared on 16 edits and
     increased it on none. Repeat from every fifth paragraph with
     at least 32,768 or 65,536 scalars at widths of 20, 42 and 78 em.
     Of 825 edits, 56 prepared fewer scalars and 11 prepared more.

     On Windows 11 x64, compare three builds in four rounds using
     the same typing samples. Reverse the half and decreasing limits
     in rounds two and four. Run the quarter limit last in the first
     two rounds and first in the other two. Report median p95 through
     software paint in ms.

     | Paragraph | Half | Quarter | Decreasing |
     |---|---:|---:|---:|
     | Mixed | 52.8 | 46.7 | 49.1 |
     | Numbered | 62.1 | 61.4 | 58.8 |
     | English | 34.8 | 30.5 | 32.1 |
     | Japanese | 12.4 | 11.3 | 12.3 |

     The decreasing budget saved 117 to 149 line visits on nine
     of 40 measured mixed edits against the half limit. Japanese
     visited the same lines. All 2,112 edits matched fresh layout
     and sampled pixels. The 16 ms input-to-present target remains
     open.

   - **Time to the first visible rows.** In the isolated trial use
     4,096 copies of the same mixed phrase at 406 px and 96 DPI.
     Insert 44 letters as above, starting at offset two. Keep full
     paragraph analysis. When [reflow needs another attempt](1186-css-layoutng-and-unified-text-engine.rfc.md#56-edit-receipts-and-streamed-text-e9),
     try drawing the viewport and neighboring rows before the last
     restart point reached. Finish reflow and compare the rows and
     pixels. Across five sequences including English and Japanese,
     all 52 early draws matched. In a separate pass discard unfinished
     edits when another letter arrives. Reapply all pending changes
     against the last complete revision. All 160 interrupted views
     matched fresh layout and the final documents agreed.

     In one optimized x64 run discard four edits and take observation
     38 of the remaining 40 sorted times. From the known edit position
     through software paint, p95 near the start was 54.8 ms for full
     completion and 14.4 ms for the first draw. The latter leaves
     little time for input, locating the edit and presentation. Measure
     the age of the last complete geometry during continuous typing.

     Keep early draws offscreen. A restart point permits another
     attempt. It does not prove that later input to the breaker cannot
     change earlier rows. Require agreement with fresh layout on ink
     bounds, bidirectional order, glyph positions, caret and hit tests
     before publication. Check brackets and isolates spanning the
     window and marks reaching it from outside. Paint, selection,
     text services and UI Automation must use one revision and the
     same geometry. Keep native layout in the app during this trial.

   - **Native layout after a last-row edit.** In the
     [DirectWrite trial](../host/windows/editor/tests/shaping/suffix.rs)
     preserve the text before the last visual row. Require spaces or
     single-unit Latin, Hebrew and Arabic letters in both versions.
     Exclude marks, brackets, direction controls and tabs. Look back
     nine to sixteen rows for a row starting with a letter after a
     space. Require another space before the edited row. Starting at
     the last row alone can miss a word moving to the previous row.

     Lay out the suffix with the original format and width. Shift its
     offsets and vertical origin into paragraph coordinates. Compare
     the combined rows with a fresh layout, including line metrics,
     visual run order, faces, positions, glyphs, clusters and bidi
     levels. Check both caret sides, pointer hits and selection
     rectangles across the boundary. At four widths from 144 to 572
     DIPs and four scales from 1 to 2, all 240 edits matched on
     Windows 11 x64 build 26300.

     In a separate sweep, compare the last seven rows of software
     pixels as well. Use twelve paragraphs, six edits, thirteen
     widths from 6 to 572 DIPs and the same scales. All 3,672
     accepted cases matched. The other 72 lacked a restart.

     At 406 DIPs and 96 DPI, append 44 letters and spaces by cycling
     through `Windows בית كتب ` after `draft`. Carry the combined row
     metrics into the next edit. Alternate order within four runs
     and reverse the order in runs two and three. Drop four warmups
     per run and report the median p95 in ms. Time the eligibility
     scan, layout, final caret and software drawing through GDI flush.
     Exclude input delivery, pixel readback and display refresh.

     | Text before the final word | Copies | Full | Suffix |
     | --- | ---: | ---: | ---: |
     | `Latin עברית كتب ` | 4,096 | 89.95 | 3.81 |
     | `L` and a cycling ASCII capital followed by ` עברית كتب ` | 4,096 | 87.83 | 3.54 |
     | `A paragraph with words and spaces ` | 1,928 | 8.17 | 2.32 |

     Across all 528 edits, the combined geometry and sampled pixels
     matched fresh layout.

   - **Sustained typing and undo.** Retain one original paragraph
     and only its current replacement suffix. The next restart can
     move earlier. Moving it later can expose stale draws in the
     original. In a field 144 DIPs wide, one such edit produced 364 runs
     where fresh layout produced 366. Rebuild on a change of width
     or format, a failed restart, or a suffix over 4,096 UTF-16
     units or 16 rows.

     In the native text store insert ` Windows`, ` בית` and ` كتب`
     sixteen times after 80 copies of the mixed phrase and `draft`.
     Undo all 48 insertions. On Windows 11 x64, 78 of the 96 edits
     reused rows. All matched fresh layout. Compare visible selection
     rectangles at the top, across the restart and at the bottom. In a
     separate software drawing run, vary the initial text across four
     paragraphs and the scale from 1 to 2. All 6,240 comparisons
     across five scroll offsets matched pixel for pixel.

     In the [single-paragraph trial](../host/windows/editor/tests/shaping/suffix.rs),
     check the font and characters once at full layout. Reserve room for
     4,096 more UTF-16 units and 16 row records. For an edit from the
     text store, require the same field generation, the next revision,
     no active composition and a splice in the last row. Search at most
     16 rows and 4,096 units back, reading one preceding space at the
     boundary. Check inserted units only until the ending would exceed
     its size limit. Reject a new layout with more than 16 rows.
     Update only the ending. Compare the whole prefix when taking
     a late worker reply.

     On Windows 11 x64, append 44 characters from the same cycle at
     406 DIPs and 96 DPI. Compare the previous whole-paragraph scan
     and copy with applying the edit. Reverse order for the middle
     two of four pairs. Drop four warmups and take the median p95
     in ms. Include the restart search, layout and row update. Exclude
     input, drawing and validation. Compare text and rows after each
     edit and check the last layout of each pair against DirectWrite.

     | Copies of `Latin עברית كتب ` before `draft` | Scan and copy | Apply edit |
     | ---: | ---: | ---: |
     | 128 | 0.43 | 0.37 |
     | 2,048 | 1.26 | 0.36 |
     | 4,096 | 2.16 | 0.38 |
     | 8,188 | 3.95 | 0.37 |

     In a separate run, vary the splice within the last row. Include
     deletions and replacements that leave part of a word on either
     side. Use widths of 31, 83.5, 144 and 406 DIPs at the four
     scales. Of 2,131 edits, 25 required full layout. All 2,106
     restarts matched fresh rows, draws, selection rectangles, point
     hits and carets.

     At 406 DIPs and 96 DPI start with 4,096 copies and `draft`.
     Append 512 units cycling through `Windows בית كتب `, then delete
     them one at a time. In 24 cycles a full rebuild on the 333rd
     insertion took 90.71 to 95.08 ms each time. The replacement
     suffix never exceeded 805 units. Private committed bytes at the
     end of each of the last six cycles ranged from 12.5 to 12.8 MB.

     In a separate trial start a background layout when an append
     grows the suffix to 13 rows. Allow one outstanding layout. Use it
     only if its text remains a prefix of the current text and its
     width and format still match. Rebuild its suffix for the current
     revision before using it. Reject a late result if the new suffix
     fails any restart or size check.

     Run four pairs, preparing ahead first in pairs two and three.
     Time eligibility, layout, the caret and software drawing
     through GDI flush.
     Include starting the worker and taking its result. Exclude input
     delivery, the comparison with fresh layout and display refresh.
     Report the median p95, the worst edit and the highest process
     memory sample after an edit.

     | Full layout | Median p95, ms | Worst, ms | Private MB |
     | --- | ---: | ---: | ---: |
     | On demand | 3.74 | 92.49 | 14.9 |
     | In advance | 3.83 | 5.07 | 18.4 |

     All eight background results matched fresh geometry and pixels.
     Preparing ahead removed the four stalls in this sample at the
     cost of two full layouts per cycle instead of one.

   - **Font context at a restart.** Resolve the requested family,
     weight, stretch and style in the format's collection. Keep the
     whole layout when the family is absent or the matching
     [font](https://learn.microsoft.com/en-us/windows/win32/api/dwrite/nn-dwrite-idwritefont)
     reports `IsSymbolFont`. A restart at a space can change the
     first draw even when all row lengths agree.

     On Windows 11 x64 build 26300, use 138 installed families at
     16 DIPs. For each family start with 15 paragraphs containing
     Latin, Hebrew and Arabic text, including uncommon letters and
     repeated spaces. Use widths of 42, 83.5, 144 and 190 DIPs.
     Append X or a space and `بيت`. Nine of 8,280 starting layouts
     had no restart. Without the font check, 74 accepted edits
     differed from fresh layout. All involved one of six symbol
     families. In 38 cases the number of draws differed. In 36 the
     counts matched but individual draws differed.

     With the [font check](../host/windows/editor/tests/shaping/suffix.rs),
     15,840 edits kept earlier rows and 702 used a full layout.
     All 16,542 matched fresh row metrics and draws, including
     visual order, face, clusters, glyphs, offsets and advances.

     In a wider [restart trial](../host/windows/editor/tests/shaping/suffix.rs)
     on Windows 11 x64, omit the character filter. Repeat each of
     42 samples to about 2,048 UTF-16 units and add `draft`. Use
     widths of 144 and 406 pixels at 96 DPI and 406 at 192 DPI.
     Extend the ending with `W`, then `X `, then `X`, stopping at
     the first difference from a fresh layout. Of 126 sequences,
     57 matched through all three edits. The first mismatch was a
     selection rectangle in 65, a caret in two, a pointer hit in one
     and a row in one. Keep the character filter in the trial.

     Keep partial layout offscreen. A space alone gives no general
     guarantee about a font's shaping context. Before use in a field,
     establish that earlier rows stay valid and check scrolling, text
     services and UI Automation against the same revision.

   - **Field geometry across a restart.** In a separate Windows 11
     x64 trial keep the original layout up to the restart and one
     replacement for the rest. Choose the layout by the character
     under the caret, including the trailing side of a soft wrap.
     For a pointer use the row under the point. Shift hits and
     selection boxes back to paragraph coordinates. Join the wrap
     offsets at the same position. Skip glyphs from the old layout
     on and after the first replacement row.

     [Compare the edited field](../host/windows/tests/multiline/reflow/dense.rs)
     with a fresh one at 96, 120, 144 and 192 DPI. Append a word in
     Hebrew, Arabic or English one character at a time. From the end,
     move a text range back by one to twenty lines. Select the
     paragraph. Scroll up twenty rows in pairs and back. Check
     visible ranges, selection rectangles, text service bounds and
     point hits, caret and pixels. All 252 scrolled views matched.
     Drawing the old ending as well changed the pixels. Omitting
     the offset shift moved the first visible range from 6,294 to
     160. Keeping just sixteen rows lost the seventeenth line move.

     Time 44 appends as in the last-row trial at 406 × 110 pixels
     and 96 DPI. Start each run with a fully measured paragraph.
     Include delivery to the text store, layout, painting, the window
     copy and GDI flush. Exclude physical input, display refresh and
     validation. Use four pairs of optimized builds, measuring reuse
     first in pairs one and four. Discard the first four appends of
     each run. Report the median of the four 95th percentiles in ms.

     | Paragraph before `draft` | Copies | Full | Reuse |
     | --- | ---: | ---: | ---: |
     | `Latin עברית كتب ` | 4,096 | 100.66 | 4.84 |
     | L and a cycling ASCII capital followed by ` עברית كتب ` | 4,096 | 104.09 | 4.55 |
     | `A paragraph with words and spaces ` | 1,928 | 10.03 | 2.56 |

     To check sustained typing, append 1,024 characters from the
     same cycle in the first and third paragraphs. Compare rebuilding
     when the ending exceeds sixteen rows with starting a replacement
     at thirteen. Use the existing layout worker with at most one job
     in flight. Accept a reply only for the same paragraph number,
     width, font generation and DPI with no decorations. Require its
     text to remain a prefix of the live text. Rebuild the ending for
     the current edit before using the reply.

     Over four more pairs, preparing ahead eliminated all eight
     waits for full layout in each paragraph. For mixed text, median
     p95 went from 5.18 to 5.14 ms and the slowest edit from 144.27 to
     9.19 ms. For English they went from 3.10 to 3.11 ms and 18.13 to
     5.85 ms. Each run used four background layouts per paragraph
     instead of two on demand.

     In a separate run append 512 characters to the mixed paragraph
     and delete the last 64 one at a time. After each of the 576
     edits, compare text, twenty backward line moves, visible ranges,
     the last character's text service hit, selection rectangles,
     caret and pixels with full layout. All matched, including the
     two edits that took a worker reply.

     On Windows 11 x64 compare a separate UI Automation client's
     text, selections, line moves, visible ranges and rectangles with
     full layout. Send 44 single characters and 404 in groups of four.
     All 145 checks matched as the join moved from 64,960 to 65,334.
     Select the twentieth row from the end, replace it and undo.

     Through [Windows text services](../host/windows/tests/multiline/reflow/composition.rs),
     replace the last three characters or twenty wrapped rows in one
     composition. Check the underline, hit and bounds, undo the edit
     and compare the redone pixels and selection with the committed
     view. Use English, Hebrew and Japanese at 96, 120, 144 and 192 DPI.

     In the field trial, interrupt drawing after the earlier rows.
     Clear the partial drawing, rebuild the full layout and check
     height and wrap offsets before adopting it. Keeping that layout
     for later paints reduced rebuilds from 564 to 72 for 72 edits.
     All 252 scrolled views matched fresh layout.

     Keep this path in the trial. [DirectWrite's shaping flag](https://learn.microsoft.com/en-us/windows/win32/api/dwrite/ns-dwrite-dwrite_shaping_text_properties)
     covers splitting a glyph request. It does not establish that an
     edit leaves earlier rows unchanged in a different paragraph
     layout. Before use in the preview, establish which earlier rows
     remain valid across fonts and systems. Check foreground input
     methods, Narrator, device loss and the memory cost of recovery.

   - **Retained memory.** At 572 DIPs and 96 DPI use 1,024 copies of
     the mixed phrase between `東京` and `W`. Change L to Z every
     24 phrases, moving forward 40 times. Read process
     [private committed bytes](https://learn.microsoft.com/en-us/windows/win32/api/psapi/ns-psapi-process_memory_counters_ex)
     after painting each edit. Keeping a whole preparation for each
     surviving line left 77.0 MB committed at the end. Keeping the
     line's edit boundaries (LLP 1186 E9) left 13.6 MB. In reverse
     order the readings were 20.2 and 12.9 MB. All 220 lines matched
     fresh layout in each run.
3. **Rasterization:**
   - **Ink candidate.** DirectWrite grayscale rasterization into Ink's `R8_UNORM` atlas, using `IDWriteGlyphRunAnalysis::GetAlphaBlendParams` (gamma/contrast) and matching measuring modes, qualified visually and in advances against DirectWrite output.
   - **Colour emoji (runtime capability detection):** Probe `IDWriteFactory8` and `IDWriteFontFace7::CreatePaintReader` via COM `QueryInterface` at runtime (`IDWriteFactory8::TranslateColorGlyphRun` with `DWRITE_PAINT_FEATURE_LEVEL_COLR_V1`), falling back cleanly to `IDWriteFactory4::TranslateColorGlyphRun` (COLRv0 / bitmap / SVG) and grayscale on Windows 10 1903+ and older Windows 11 builds. The COLRv1 paint-tree rasterizer cost and visual output are priced and verified against DirectWrite output (not advances alone).
   - **ClearType as a measured opt-in row:** Ink's coverage atlas is `R8_UNORM` and its swap chain is premultiplied (`exact2`'s `host/ink/src/device/d3d11/composition.rs:211-220`), so ClearType requires three-channel RGB coverage, dual-source blending, and provably opaque surfaces (excluding opacity groups, layer targets, and non-integer transforms). ClearType is not an M3 day-one requirement and enters only as a measured follow-up row.
4. **Pay for what you use (P9).** Verify that unused text backends are absent from the linked product.

### D4. D3D11 candidate, lazy GPU bounds, measured software-adapter arm, and split Spike W1

1. **Proposed hardware path and scoped `wgpu`/`naga` rule.** W1 evaluates `exact-ink` on D3D11 over `exact3`'s retained scene (`LLP 1172.023.006` D1–D3). `exact-ink` and the Windows UI host link **no `wgpu` or `naga`**, and any Windows app whose **generated reachability set** (current plan, data code, and declared update envelope; `LLP 1172.006` E8, `LLP 1172.014` E7) reaches no GPU canvas or game links neither (P9). Apps whose reachability set includes games or GPU canvases link the optional `gpu/` runtime (`LLP 1183` D0–D1) and compose via W1a's cross-device surface contract.
2. **Lazy GPU initialization and pre-registered warm-hidden bounds:**
   - **Cold-hidden:** A process launched `--login hidden` or running windowless creates **zero** D3D11 devices, swap chains, or GPU driver threads before a window is requested to show (formalizing `exact2`'s `prepare_window_painter`).
   - **Warm-hidden:** When a `keepRunning` window hides after being shown, transient render targets, back buffers, and unmounted canvas bitmaps release immediately. Before executing W1b, the W1b trial plan fixes explicit numeric rejection ceilings for cold-hidden private bytes, warm-hidden private bytes, and first-show / repeat-show p50 and p95 reveal latency on a named reference workload (resident utility shell at 100% and 150% DPI on the reference Windows 11 x64 machine). Retaining a trimmed D3D11 device (`IDXGIDevice3::Trim`) is chosen over full teardown only if it satisfies the fixed warm-hidden RAM ceiling and beats teardown on repeat-show p95 reveal latency.
3. **Software-adapter bar (mechanism measured, not prematurely locked):**
   - Trigger on measured adapter/presentation capability (`DXGI_ADAPTER_FLAG_SOFTWARE` or software-only sessions), not RDP status alone (GPU-accelerated RDP keeps D3D11). Define device-loss and RDP-reconnect recovery generations with explicit ownership of retired GPU resources.
   - Target **≤ 16 ms** per 64 KiB textarea redraw on a software adapter (one 60 Hz frame for smooth interactive typing), without locking a second shipped CPU renderer ahead of measurement. Spike W1b compares **Ink on WARP with damage-scissored presentation** (`LLP 1172.023.006` T4 B15, F27) against a damage-tracked CPU painter (explicitly pricing representation, supported effects, presentation API, island behavior, and P9 byte cost).
   - The Win32 tally can compare the same CPU pixels with `cargo build --release -p exact-windows --features warp`. The default build uses GDI. The trial creates a WARP device on the presenter thread at the first frame and attaches a retained DirectComposition visual. Exposure leaves that visual in place. A size change can reuse both buffers if the client fits, each dimension is at least half its allocation and at most 8 MiB of pixel capacity would remain unused across both buffers. Otherwise, allocate at the new extent. Upload only the live pixels and clip the visual to them so a smaller client keeps its scale. The engine may keep one retired CPU pixel allocation of at most 8 MiB and at most twice the live pixel count. When that allocation is too small, it can grow to the next power of two within the same limits. Release larger allocations. A removed or reset device releases the target before one retry of the same frame. A second loss or any other failure ends the turn without acknowledging that frame. Compare launch, idle memory, press and resize through desktop presentation at identical window sizes. This trial leaves shipping adapter selection open.
   - For a solid margin, use the same buffer for the unscaled foreground and a background pixel scaled to the client. A crop must include every differing pixel, two solid rows at the top and at least two columns. These protect the background from neighbouring samples at the far edge of a scaled pixel. Use a two by two upload for a solid frame that can supply it. Otherwise crop only when the upload would use at most half the client area. Keep the foreground explicitly above the backdrop. The full CPU frame remains the input and replay reference. Check the displayed pixels through resizes, restores and transitions to and from full coverage, including all four client edges.
   - Apply the physical stretch once to the DirectComposition root so the crop and its backdrop share the same origin and scale. Keep the transform and input map until the next successful present. Verify refusal, retry and queued input with `seeded_scale_retry_keeps_the_commands_and_retires_the_old_click`.
   - The optional `quads` tally measures a hardware D3D11 device. For an eligible frame (LLP 1231 D3), discard-map the instance buffer and submit one four-vertex strip per fill or bitmap cell in a single draw. Test whole pixel centres against the original corners. Keep the displayed commands for expose until presentation succeeds, including on a resize with no animation. Release the back buffer before resize. Other frames use the CPU upload. Recreate the pipeline with its device and report hardware or shader initialization failures to the caller.
   - Each strip in a draw uses the same viewport. Store its two scale factors
     once in the first eight bytes of the instance buffer. Bind that prefix
     with zero stride and read the remaining bytes in 40-byte steps. Keep
     the original rectangle and its clip in whole pixels. The vertex shader
     adds each origin to its extent before choosing the corner. Grow to the
     smaller of the next power of two and the next multiple of 64 instances.
     After growth, fewer than 64 slots are spare. Check both bindings, the
     allocation and the final fill on WARP
     (`seeded_instance_buffer_bounds_the_spare_space_after_growth`).
   - On the first batch with bitmap text, give the [strip shader](../host/windows/src/win32/quads.hlsl) an [immutable texture](https://learn.microsoft.com/en-us/windows/win32/api/d3d11/nf-d3d11-id3d11device-createtexture2d) of the shared strike. Each glyph has one texel per row of 16 bits, leftmost bit first. Keep the texture with the device. A negative radius carries the complemented glyph index. Divide the distance from the original cell origin by the integer scale and [load the row without filtering](https://learn.microsoft.com/en-us/windows/win32/direct3dhlsl/dx-graphics-hlsl-to-load). Discard unlit pixels. This trial uses the preview bitmap font. Native editing and D3 qualification still require DirectWrite.
   - [Read back](../host/windows/tests/shaders.rs) every BGRA pixel on WARP and on a hardware adapter. Match the CPU at 361 × 267 and 640 × 480 for Hello, the tally, a reading list article, clipped and overlapping text and every non-space character in the strike. Test the button’s outer and inner corners, fallback character and integer scaling. Reject an upload on these frames. An unsupported draw after a label must still replay that label (`seeded_hardware_batch_uses_no_cpu_surface_and_falls_back_completely`).
   - With both `directwrite` and `quads`, draw eligible D3 labels and fills
     in one [Direct2D pass](../host/windows/src/labels/hardware.rs). Send the
     immutable layouts to the presenter with the fills and retain both for
     expose. Use the same D3D11 device. [Bind the back buffer](https://learn.microsoft.com/en-us/windows/win32/api/d2d1_1/nf-d2d1_1-id2d1devicecontext-createbitmapfromdxgisurface%28idxgisurface_constd2d1_bitmap_properties1_id2d1bitmap1%29)
     for that pass and [detach it](https://learn.microsoft.com/en-us/windows/win32/api/d2d1_1/nf-d2d1_1-id2d1devicecontext-settarget)
     on success or failure before resizing. Retry a lost Direct2D target
     under the device-loss rule above. Frames with only native text still
     require no CPU pixels.
   - Compare the [readback](../host/windows/tests/shaders.rs) with software
     at 96, 120, 144 and 192 DPI, including an opaque sibling between
     clipped labels. Require opaque pixels. Allow at most 12 levels of
     difference per color channel and less than one level in total per
     hundred pixels for glyph coverage and blending. If either limit fails,
     report the DPI, total error and both pixel values at the first position
     with the largest channel difference. Require exact CPU pixels after
     focus inversion. Draw from a separate thread and
     [resize both buffers](https://learn.microsoft.com/en-us/windows/win32/api/dxgi/nf-dxgi-idxgiswapchain-resizebuffers)
     twice. These are preview checks. The W1a and W1b decisions remain open.
   - On static frames, reuse the presented control positions for simple scrolling rows under the bounds in LLP 1231 D3. Skip the editor check only when the painter has proved that every input row has no field. Compare the visible row steps and the following press against a full paint across jumps and reversals. After a failed presentation, keep the previous targets for retry (`seeded_clipped_rows_only_reuse_a_successful_static_presentation`).
   - For a Windows target built on Windows, compile the strip vertex and fill pixel programs from the same HLSL during the `quads` build. Embed both bytecode blobs and reuse them on device recovery. A failed compilation stops the build. Check both blobs against the executable and reject a runtime compiler import (`seeded_native_tally_embeds_both_shaders_without_runtime_compilation`). A build from another host retains runtime compilation with the same entry points and profiles. Compare the first two visible steps, frame gaps and resident memory on a 120 Hz display with 1,000 and 5,000 moving fills, six launches per build and count.
   - A nonempty hardware batch supplies the frame dimensions and clears the target on the device. Retain zero CPU pixel capacity for its ground, including on expose. An empty batch requires a complete checked upload. On a failed transition to an upload, keep the displayed commands for replay until presentation succeeds (`seeded_hardware_retries_a_mixed_frame_without_losing_the_old_batch`).
   - Choose the swap chain’s alpha mode once per window and keep it across device replacement. Both painters write opaque pixels. On hardware, declare premultiplied alpha when the window starts without an animation or an armed timer. This limits long gaps during rapid input. Ignore alpha for clocked windows to preserve steady animation, and for WARP. Check that the choice leaves the deadline intact (`seeded_animation_and_timer_keep_clocked_presentation`). Compare row arrival and the longest gap across 96 wheel events in each direction at 120 Hz. Check the same gaps during continuous animation.
   - A native app can supply the hardware tally with a presentation callback. Sample the current scene on the engine thread when it changes or the callback is due. Use elapsed window time and one map of effects for that sample only (LLP 1231 D3). A requested deadline must follow the sample time. Sleep until the earlier of that deadline and the engine timer. A minimized window waits for input or engine work. A callback that requests no further sample sleeps until the next scene change. Retain the displayed commands, targets and deadline until presentation succeeds. Test a missed deadline, a refused presentation, a translated button and a timer that would spin.
   - Use the shared painter’s displacement lookup (LLP 1231 D3). For consecutive node numbers, borrow the committed displacements and index them from the first number. Require each successor to exist without wrapping. A gap, duplicate or change in order takes the ordinary effect map. Check that an unbroken run leaves a fresh map at zero capacity and all lookups agree with the last entry for the node (`seeded_dense_offsets_borrow_only_unbroken_runs`).
   - With no supplied callback, the hardware tally can apply committed whole-pixel displacements to eligible Contract rows (LLP 1190 C9.2). A changed displacement wakes presentation even if no scene field changed. On fallback discard the offsets and draw the published layout. The Contract clock owns all deadlines.
4. **Split Spike W1 (requires M3 authorization).**
   - **W1a — Fixed island seam, present thread, and live resize:** `exact2` already presents through a DirectComposition swap chain (`exact2`'s `host/ink/src/device/d3d11/composition.rs:225`), and one visual cannot rounded-clip or z-order external native surfaces under painted UI. W1a qualifies:
     - real composition-hosted **`ICoreWebView2CompositionController`** (not a video stand-in): transformed input forwarding, focus traversal, rounded clipping, and UIA fragment parenting;
     - both zero-readback GPU canvas routes (`LLP 1172.023` E10, `LLP 1172.018` E3, serving `LLP 1183` D0–D1's optional game/GPU runtime): a child DirectComposition visual for a game's own swap chain, and a D3D12→D3D11 shared texture sampled by Ink;
     - dedicated present thread vs. UI-thread DirectComposition commit (Open Question 2), live-resize synchronization (`WM_ENTERSIZEMOVE`/`WM_EXITSIZEMOVE` + swap-chain resize), and DirectManipulation thread affinity / `SetContact` pointer-stream handoff.
   - **W1b — Measured composition & software-adapter fork:** Small focused seam probes followed by a composite fixture (running over a retained feeder) comparing:
     - **Default arm:** Single Ink DirectComposition visual + DirectManipulation in manual-update mode (providing scroll deltas to Ink's displayed visual sequence);
     - **Multi-visual arm:** Per-scroller/effect DirectComposition visuals (testing backdrop-blur sticky header feasibility, noting `IDCompositionDevice`/`Visual2`/`VirtualSurface` alone lack cross-visual backdrop sampling without `Windows.UI.Composition`);
     - **Software-adapter arm:** Ink-on-WARP with damage-scissored present vs. a damage-tracked CPU painter, alongside the pre-registered cold/warm-hidden memory and reveal-latency comparison.
   - **Displayed-frame single-owner law (`LLP 1172.023.006` T3):** Each scroll offset has exactly one owner per frame. Hit testing, TSF candidate bounds, and UIA bounds read that displayed visual sequence—never applying both compositor and feeder offsets.
   - **Rejection thresholds:** Both hardware composition arms must satisfy `LLP 1172.023` E2's 60 Hz fling CPU ceiling (`≤ 25 ms/s` process CPU) and `LLP 1172.023` E6's `≤ 160 MiB` peak working set on the reference Windows machine, alongside `LLP 1172.023.006` slice 6's `≤ 37 ms/s` target at 120 Hz. If the single-visual default arm misses those bars, the feeder is optimized first; multi-visual composition replaces single-visual Ink only if it clears those bars and beats single-visual Ink by ≥ 20% on 120 Hz fling CPU or reduces input-to-photon latency by ≥ 1 frame at equal or lower peak GPU memory without breaking displayed-frame hit testing, nested scrolling, virtualization, or interrupted gestures.
   - **M6 consequence:** If Linux's M6 GTK 4 probe passes and Ink serves Windows alone, price Windows-only rendering paths (including Direct2D, `LLP 1172.023.006` §4 M6) before locking a multi-device crate.

### D5. Per-control table (`LLP 1177` D6), OS-first Tier 1 tells, P9 optional linking, and scene-fed UI Automation

The optional `system-theme` feature follows the
[Windows app colour scheme](https://learn.microsoft.com/en-us/windows/apps/desktop/modernize/ui/apply-windows-themes).
Read the foreground colour at startup and on `ColorValuesChanged`.
Use light mode if the first read fails. Let the system draw the
title bar in the selected mode. The [watch](../host/windows/src/win32/theme.rs)
owns a subscription per window and holds only a weak reference to
its message sender. Publish the latest mode before waking the engine.
Each turn reads that mode, even if the input queue was full.
Repaint only on a change. Recheck opaque panels with the same palette
as the frame (LLP 1231 D3). A packaged display resolves Field and
FieldText at the editor node. Publish the dark colour pair with
the field bounds and focus. A colour change invalidates the retained
pixels even when geometry is unchanged. [Keep the draft](../host/windows/tests/window.rs)
and the mounted editor across changes.

1. **Preserve `LLP 1177` D6's per-control table:** Windows retains a per-control table rather than a platform-wide override. Because Windows lacks a lightweight windowless modern widget toolkit (Win32 `HWND`s carry legacy look and airspace limits; WinUI 3 XAML Islands require the ~54 MB Windows App Runtime), controls without a lightweight windowless system counterpart enter the table with Forma-spec painted controls (`LLP 1172.015` E15) as their candidate and `"no lightweight windowless system control"` as the reason, measured against a hand-built Fluent screen and the composition test. System dialogs (`IFileOpenDialog`/`IFileSaveDialog`, print, share), system tooltips (`TOOLTIPS_CLASS`), and owned top-level popup menus/flyouts stay open rows. A lightweight windowless OS control API or a failed `LLP 1115` comparison reverses any painted row.
2. **Order Windows fidelity by what real users hit first:**
   - **Tier 1 (M3 Windows gate):** Light/dark theme + dark title bar, system accent (`UISettings.GetColorValue`) + Fluent colour tokens, High Contrast (`SPI_GETHIGHCONTRAST` / `GetSysColor`), `UISettings.TextScaleFactor` + Fluent type ramp, reduced motion (`SPI_GETCLIENTAREAANIMATION`), reduced transparency (`UISettings.AdvancedEffectsEnabled`, registry fallback), scrollbar auto-hide (`UISettings.AutoHideScrollBars`, registry fallback), caret width/blink and double-click metrics, DirectWrite (`D3`), Mica, DirectManipulation inertia, TSF text editing (`D2`), focus rings + access keys/keyboard cues/system menu/context-menu key (`Shift+F10` / `VK_APPS`), owned top-level popups extending outside window bounds, single-instance handoff + file-open args, Explorer drag-in and drag-out, notification-area status icon + acrylic flyout, global shortcuts, `keepRunning`, desktop utility overlays (`LLP 1185.003` D5), Restart Manager + orderly teardown, and UI Automation. (Toast notifications couple to D6's AppUserModelID + Start shortcut registration.)
   - **Tier 2 (post-gate, consumer-driven):** Integrated title bar with Snap Layouts, `NavigationView` adaptive pane, declared menu bar row, and Fluent date/time picker zoom animations.
3. **Pay for what you use (P9):** Tray icon, global shortcuts, WebView2 hosting, and heavy text-editor services link only when the app's **generated reachability set** (plan, data code, and declared update envelope; `LLP 1172.006` E8, `LLP 1172.014` E7) reaches them.
4. **Incremental scene-fed UI Automation:** UI Automation updates derive from `exact3`'s scene change receipts, item-keyed identities (`LLP 1172.015` E3, E6, E7), the window-thread live editing store (`D2`), and the displayed scroll offset (`D4`). Conformance is checked semantically against a hand-built Fluent screen and ARIA-AT (internal scene layout nodes and UIA elements are not 1:1). Whether M3 Windows keeps `accesskit-windows` directly (dropping `accesskit_winit`) or writes a direct on-demand UIA provider over `Snapshot` is Open Question 1.

Use [TextScaleFactor](https://learn.microsoft.com/en-us/uwp/api/windows.ui.viewmanagement.uisettings.textscalefactor)
for form editors. Subscribe to [size changes](https://learn.microsoft.com/en-us/uwp/api/windows.ui.viewmanagement.uisettings.textscalefactorchanged)
per window. Acquire a fresh [activation factory](https://learn.microsoft.com/en-us/windows/win32/api/roapi/nf-roapi-rogetactivationfactory)
for that window. Release the factory and subscription before OLE
shuts down on its thread. A new window on another thread must be
able to subscribe after the first exits. Read the latest value on
the window thread. Keep it through page stalls and use it when
installing a delayed field.

In the fixed layouts, reduce vertical padding first. Reserve four
physical pixels for the focus borders and fit one 22 DIP row. Stop
enlarging the text if the next size would clip that row. Keep at least
the original font size. This fallback leaves the 200% gate open.

Scale the root font in shared layout independently of display DPI.
Use `rem` for field minima. In the [reservation](../host/windows/form/contact.contract),
give each paired column a minimum of eight `rem` so the longer label fits.
Wrap the columns in reading order when they no longer fit side by side.
Check the [layout](../host/windows/form/tests/plans.rs) at 145% with 403
DIPs left after the scrollbar appears. Keep the draft out of the
calculation. Let layout move the backgrounds, labels and native
controls by the same offset.

Allow one vertical scroll area covering the client. Reject overlapping
controls and controls that scrolling cannot fully reveal. Give the
[Windows scrollbar](https://learn.microsoft.com/en-us/windows/desktop/api/Winuser/nf-winuser-getscrollinfo)
the content and page heights in DIPs. Use the full tracking position
while dragging. Reveal the focused control on a focus change, edit
or caret movement. Measure from the displayed offset even if a scroll
is waiting for its frame. Leave motion within a multiline field to the
editor. For [ScrollIntoView](https://learn.microsoft.com/en-us/windows/win32/api/uiautomationcore/nf-uiautomationcore-itextrangeprovider-scrollintoview),
align the field and its text range to the requested edge within the
available scroll distance. Preserve focus, selection and draft.

Check the scale and scroll position with the client size and DPI before
copying pixels and again before placing children. A scrollbar can change
the client width. Reflow at the new width before installing controls.
[Traverse the reservation](../host/windows/form/tests/desktop/reflow.rs)
at 420 by 446 DIPs through 100%, 200%, 225% and back, including a
stalled frame. Give the field labels room to grow in `rem`. Reserve
nine `rem` for the guest prompt and let **Review** move to the next line.
Give the title and notice a minimum height and prevent the column
from shrinking either paragraph. With `white-space="pre-wrap"`,
use the [D3 measurement](../host/windows/src/labels.rs) and the same
DirectWrite format on the presenter. Keep the line width in DIPs
when snapping the origin to a physical pixel. [Check](../host/windows/form/tests/desktop/labels.rs)
the measured heights and ink on every line with 225% text at 125%
display scaling. Keep live summaries on one line so typing cannot
move the active control. When the form spans more than two screens,
Page Up and Page Down move by one client height within the scroll range.

Apply the same sizing to the other five [form previews](../host/windows/form/).
At 100% keep all fields on one page at 420 by 446 DIPs. At 200% and
225% check the initial label widths with DirectWrite. Include both
states of Packing and repeat at 225% with only 403 DIPs available.
In Profile, move the code field below the name before the longer
label runs out of room. Keep the password mount through reflow.
In Letter, start the subject preview at 1.375 `rem` so the example
fits at 225%. Keep both editors in place through an 80-character
subject edit. [Restore the original size](../host/windows/form/tests/plans.rs)
and require the same control identities and rectangles.

Use the [system message font](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-systemparametersinfofordpi)
for native buttons. For larger text, target a nine-point caption scaled
by the preference and DPI. Keep the system size as a minimum so a font
the system already enlarged does not scale twice. [Measure the caption](https://learn.microsoft.com/en-us/windows/win32/api/wingdi/nf-wingdi-gettextextentpoint32w)
in the candidate font and reduce the increase until it fits with four
DIPs on each side. Check both dimensions again when the box changes.
The plan must provide room for at least the system font.

[Change size with a selection](../host/windows/form/tests/desktop/reflow.rs)
and undo the edit. [Compare each painter](../host/windows/form/tests/desktop/device.rs)
with a fresh field at the same effective font size. Match the pixels,
system caret, selection, range bounds and pointer hits while keeping
the original physical wrap width.

For forms, read the [Windows high contrast setting](https://learn.microsoft.com/en-us/windows/win32/winauto/high-contrast-parameter)
at startup and on color, theme and settings changes. While active,
use `COLOR_WINDOW` for the page and fields. Use `COLOR_WINDOWTEXT` for
labels, hints, text, password bullets, composition marks and borders.
Keep a double border on the focused field and the system highlight
pair on selected text. Preserve color emoji and fully transparent
labels and hints. Leave button painting to Windows and forward
[system color changes](https://learn.microsoft.com/en-us/windows/win32/sysinfo/wm-syscolorchange).

The [page presenter](../host/windows/form/src/desktop/paint.rs) checks
the contrast pair alongside size and DPI before copying a frame.
[Live fields](../host/windows/editor/src/tsf/line.rs) discard ordinary
and selected pixels on a palette change. A color change alone leaves
the text, layout, focus and selection in place. Restore the authored
colors when contrast mode ends.

[Hold a frame](../host/windows/form/tests/desktop/reflow.rs) with the
right size and scale but a different palette. Require no window copy.
Switch between two contrast pairs with a selection and a visible hint.
Shrink, collapse and restore the selection, deliver a system color
change and compare both fields with their original pixels.
[Check page colors](../host/windows/form/tests/desktop/labels.rs)
including a transparent label. Qualify real theme switches and the
general display separately.

The minimum external-client example uses the guide in step 3. On Windows 11
x64 the bitmap runner exposes no descendants. A separate
`accesskit_windows` 0.35.3 prototype exposes six elements at
`/read/navigation`. A UI Automation client can read the article, invoke
Bookmark, follow Back to reading list, reopen the saved article and remove
the bookmark. The original button reference expires after navigation.
Require this behavior from either candidate. The prototype rebuilds a flat
tree and replaces identities on revision changes. It cannot establish
incremental cost, stable identity for surviving nodes or Narrator support.

### D6. Windows delivery, per-user packaging, unified CRT policy, Windows 10 floor, and durable-storage gate

The private [Notes document](../apps/notes/document/app.contract) uses
one fixed textarea. A build with `documents` can load a companion plan
named after the executable. [Accept](../host/windows/form/src/files.rs)
up to eight distinct Markdown paths from the launch arguments or the
Windows file picker. Check the count and extensions before opening
any note. Use the first path in the launching process and start
the same executable with one path per additional note. Each process
owns its window, edit history and file lock. [Check](../host/windows/form/tests/desktop/files.rs)
the single and multiple selection formats, duplicate arguments and
refusal before a partial launch. Only the chosen path can supply
each document. The plan has no file operations. Admit a regular UTF-8
Markdown file of at most 16 MiB without nulls, or a new path. Reject
another editor holding the same sidecar lock. Load the field before
its first frame and retain its mount across saves.

Treat one leading UTF-8 byte order mark as part of the file encoding.
Keep it out of the editor and preserve it on save, Save As and recovery.
Compare the complete file for conflicts and count the mark toward the
byte limit. If the body starts with a literal U+FEFF, write a mark
before it even when the original had none. In that case remove the
extra mark when the body no longer starts with U+FEFF.
[Check first-heading navigation, recovery and reopening](../host/windows/form/tests/document.rs).

Attach the native File menu only to a window with a document. Measure
the client area after attaching it. Give the field and its text service
first refusal on keys. For Open or Ctrl+O, start the same executable
without paths. For New or Ctrl+N, start it with only `--new`. Both
pickers run independently so the current window can keep saving and
handling errors. Cancel leaves the current document untouched.

New takes one unused name. On the document worker, share the
[creation path](../host/windows/form/src/document.rs) with Save As.
Acquire the lease, flush and publish an empty file without replacement,
verify its contents and keep the lease for editing. Refuse an occupied
name. Leave the new file in place even if the user types nothing.
[Check creation and a collision](../host/windows/form/tests/document.rs).

Save queues the same operation as Ctrl+S.
Close and Ctrl+W follow the window close path. [Check the menu, queued
edit and held close key](../host/windows/form/tests/desktop/actions.rs).

For a Markdown document, add Format to the menu bar. Share the
[field menu's captions, shortcuts and edit path](../host/windows/src/field/control/menu.rs).
Finish pending input when the menu opens. Require focus and a writable
selection outside composition. Bind the command to that edit target.
Cancel it if focus, selection or text changes before dispatch. Use
the existing undo and save paths for the edit.

The optional [format bar](../host/windows/form/src/desktop/toolbar.rs)
puts Bold, Italic and Code above the Markdown editor. Keep the single
document writer. These native buttons invoke field commands on the
window thread. Capture the mounted field and its edit target before
focus leaves for a button. Discard the target on deactivation. Restore
focus and check the target again before editing. An accessibility
client invoking a button while the field retains focus uses the current
selection. Hide trailing buttons that no longer fit at the selected
text size. Keep every command on the Format menu.

The [form worker](../host/windows/form/src/desktop/save.rs) starts a
400 ms timer at the first unsaved edit. Further edits share the deadline.
At the next opportunity, flush a sibling file, check the original content
and replace the file. Keep a displaced version if it changed during
replacement. A new file must still be absent. Only a successful write
acknowledges the field revision. Finish queued input before closing.
In a file-backed window, Ctrl+S queues a save behind pending input.
Give the text service first refusal and ignore held-key repeats.
On failure, pause automatic saves and keep the draft available for
copying. Retry on Ctrl+S or close with the same conflict checks.
Resume automatic saves after a successful retry. On a failed save
while editing, offer a new Markdown path. Keep the original lease
while the worker acquires the new lease, publishes the draft without
replacement and checks the saved text. Move the binding only on
success. Keep the field and undo history mounted. Autosave subsequent
edits to the new file. Cancellation and failure leave the original
binding paused. Discard requires an explicit choice.

For File → Save As or Ctrl+Shift+S, finish pending input and use the
same picker and verified move. An earlier autosave can still reach
the original. On cancellation or a refused destination, keep the
original lease and any pending deadline. If the original write also
failed, keep autosave paused and offer another name after a collision.

The picker runs a nested message loop. Keep processing display replies
and defer any save warning until cancellation or the worker's ordered
reply to Save As. A successful move retires the warning. Publish the
reply before an overdue checkpoint can replace it. [Check both save
states, undo and the held shortcut](../host/windows/form/tests/desktop/actions.rs).

[Check](../host/windows/form/tests/document.rs) Unicode edits, restart,
a second writer, conflicting content and invalid input. [Hold the file
open](../host/windows/form/tests/desktop/actions.rs) across Ctrl+S,
release it, edit again and retry in place. A process exit
can lose work since the last successful save. Collection storage, power
loss and signed update qualification remain open.

1. **Durable-storage gate and opt-in update store (`LLP 1172.014` E1, E9; `LLP 1115.004` D15):**
   - Qualify durable storage on Windows (atomic renames under antivirus/indexer locks, crash recovery) before enabling an update store.
   - An absent `deploy.store.windows` means no update store and zero updater bytes. Requesting a store level the Windows host cannot satisfy fails at **bake time** naming `app.json` (fixing the runtime-only refusal at `exact2` audit pin `9c0431fd5`, `host/windows/src/window.rs:197`).
2. **Per-user installer, desktop identity, and scoped self-updater (`LLP 1172.014` E4, E7; `LLP 1185.003` D5):**
   - **Installer and desktop identity:** Signed per-user `%LOCALAPPDATA%` installer (no elevation; registers the app's `AppUserModelID` and Start-menu shortcut for taskbar grouping and toast notifications, with optional sparse MSIX identity on Windows 10 2004+ for share target / WNS; full MSIX is not mandatory) coordinating graceful app shutdown via Restart Manager (`D1`).
   - **Scoped self-updater (`direct` profile only):** Updating the host binary or runtime uses versioned side-by-side install directories, atomic activation/relaunch, and rollback bound to `LLP 1172.014` E4's persisted-state compatibility rule. Binary self-update is permitted **only under the `direct` distribution profile** (`LLP 1172.014` E7, `LLP 1185.003` D5—never for Store/MSIX or enterprise-managed distributions) and links as an **opt-in P9 unit** (zero self-updater bytes when outside `direct` or not reached by the generated reachability set). Restart Manager coordinates installer shutdown and does not replace a running binary.
   - Sign both executables and installers; qualify downloaded installation under default Windows security (SmartScreen / Smart App Control), noting that code signing is required but does not by itself establish reputation.
3. **Unified CRT policy from the complete native artifact closure:**
   - Do not split CRT linkage by app source language (which would fragment `LLP 1177.002`'s shared prebuilt catalogue). Derive one linkage and packaging policy from the complete native artifact closure (Rust crates, WebView2 loader, ibex3 when selected): link the in-box **Universal CRT dynamically** (present on all Windows 10/11 systems) and link VC++ runtime components statically where all linked artifacts agree, or ship verified app-local CRT DLLs inside the installer—with a strict rule that no CRT-owned allocation crosses a module/DLL boundary. Audit both normal and delay-loaded DLL imports and verify clean-VM launch on Windows 10 (floor) and Windows 11 (x64 and ARM64) without Visual C++ Redistributable installed.
4. **Windows 10 1903+ capability-degrade table:** Features introduced above Windows 10 1903 detect capability at runtime and degrade cleanly without crashing or refusing launch:

| Feature | Windows 11 / newer build | Windows 10 1903+ degrade path |
|---|---|---|
| DWM Mica (`DWMWA_SYSTEMBACKDROP_TYPE`) | Mica backdrop (Win11 22H2+) | Solid Fluent surface or acrylic tint fallback |
| Snap Layouts (`HTMAXBUTTON`) | Native Snap Layout flyout (Win11) | Standard maximize caption behavior |
| Dark title bar (`DWMWA_USE_IMMERSIVE_DARK_MODE`) | Documented attribute `20` (Win11 build 22000+) | Standard caption on Windows 10 1903+ |
| COLRv1 colour emoji (`IDWriteFactory8` + `CreatePaintReader`) | Paint-tree colour glyphs via QI | `IDWriteFactory4` COLRv0 / bitmap / grayscale fallback |
| `Segoe UI Variable` | Variable optical-size family (Win11) | `Segoe UI` system fallback via `IDWriteFontFallback` |
| Sparse MSIX identity | External-location package (Win10 2004+) | Unpackaged `%LOCALAPPDATA%` install + AUMID/Start shortcut |
| WebView2 runtime | In-box on Win11 | Runtime detection + bootstrapper/clear refusal when absent |

5. **Binary hygiene:** Generated reachability (`LLP 1172.006` E8) strips `wgpu`/`naga` (when no GPU canvas or game is in the generated reachability set), self-updater code (when outside `direct` or unused), unused TLS/timezone tables, and the agent harness from production Windows binaries. Executable icons and the Common Controls v6 + per-monitor DPI v2 application manifest link by default for all Windows apps.

### D7. Native Windows MSVC CI by capability class and M3 platform order

For remote trials [reuse one SSH connection per batch](1197.001-reusing-ssh-for-windows-tests.research.md).
Keep waits on the Windows host. Check for completed results after a
disconnect before starting another desktop run.

Record separate results for tests on a private desktop and tests that
require foreground input. A signed-in session can run the former even
when Windows denies a [foreground request](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setforegroundwindow).
Before sending input, [check](../host/windows/form/tests/mixed.rs)
that the root is active and in the foreground and its thread has
focus on the intended field.

If the draft times out waiting for Subject focus, compare a stock
Win32 edit box on the same kind of runner. Give its top-level window
the same eight seconds to reach the foreground while dispatching
messages. On Windows 11 ARM64 a hosted runner reported
[`UserInteractive`](https://learn.microsoft.com/en-us/dotnet/api/system.environment.userinteractive)
and passed the private desktop tests. The draft timed out. On a second
runner the stock window was active and the edit box had thread focus,
but Windows denied foreground activation. Keep the foreground check
open until the draft itself passes on an unlocked desktop.

1. **Native Windows MSVC verification, started ahead of W1/W2:** Add native Windows MSVC verification units inside `exact3`'s asynchronous hourly tier (`1177/hourly-3600s`), declaring three explicit capability classes (recording any unavailable capability explicitly in the qualification receipt rather than silently skipping):
   - **`windows-msvc-build` (x64 & ARM64 VMs; starts with the CPU preview):** `x86_64-pc-windows-msvc` and `aarch64-pc-windows-msvc` builds, unit and integration tests, the D3 DirectWrite probe, and CRLF/path/backslash/file-lock hygiene tests; software-adapter (WARP) smoke joins once `exact-ink` is carried at M3.
   - **`windows-interactive-desktop` (unlocked interactive desktop session; disposable Windows 11 and Windows 10 floor VMs):** Real windowed lifecycle drive (first frame, DPI change, hide/show, cancelled shutdown, `ENDSESSION_CLOSEAPP` driven through the Restart Manager API, Windows 10 capability-degrade smoke), out-of-process UI Automation client (`LLP 1172.015` E4), and installed IME / TSF qualification.
   - **`windows-hardware-gpu` (physical GPU host):** D3D11 timing, Mica, DirectManipulation, cold/warm hidden memory, reveal latency, and fling bars.
2. **M3 platform order (`macOS → Android → Windows → Linux`) and bounded M6:** Windows precedes Linux in `LLP 1177` M3. Linux's M6 GTK 4 GSK vs. Ink probe runs as a **bounded post-M2 trial (capped at five engineering days / one calendar week) before M3 painted presenter work locks**. If a Linux desktop machine is unavailable within that window, M6 records an unavailable-machine receipt, **Windows M3 proceeds on schedule**, and Linux remains provisional until the probe runs.

## 2. Execution and exit criteria

1. **Prove the CPU preview.** Run `cargo test -p exact-windows` on both MSVC
   architectures. On an interactive desktop also run
   `cargo test -p exact-windows --test window presented_hello_and_tally -- --ignored`.
   Observe Hello, tally pixels 0 → 1 → 0, a solid button changing color,
   navigation from a deep link and clean exit. Repeat with `--features warp`
   and `--features quads`. Compare the visible client with the CPU reference.
   Sample the edges away from the rounded corners of the desktop window.
   On a dedicated unlocked desktop also run
   `cargo test -p exact-windows --test window system_input_and_capture -- --ignored`.
   Check the child owns the hit point and receives focus before sending keys.
   Posted messages and synthetic scaling cover regressions only. Report
   cross-compilation, native execution, desktop and hardware separately.
2. **Establish admission and ownership (D1).** Test inactive fields and
   unsupported sources at load. Bind the same capability decision to the
   build before distributing an app. Establish `ExactApp` before adding
   app services. Verify distinct session IDs, independent navigation,
   sibling wakes for shared changes and teardown. Define the published
   frame interface independently of the painter. Decide the UIA provider
   with the external-client prototype in §4. Exercise stale input, capture,
   keyboard navigation and a real move between monitors at different DPI.
3. **Install a reading list, then add durable writes.** Keep installation
   trials private until W4 passes. Use
   [the Windows guide](../host/windows/tests/reading-list.contract) for
   offline navigation and a bookmark that lasts one session. Launch the
   GUI executable through the current user's Start menu shortcut. Verify
   the loaded CRT path, reject a mismatched plan before activation, change
   the article heading and compare the original pixels after rollback.
   Remove the shortcut and version directories. Test without elevation.
   A local file swap leaves signed update and recovery checks open.
   Open a deep link, read the article and go Back with the keyboard and
   Narrator. Require native read-only text at device resolution, contrast
   and text scale checks. Test the installer and CRT closure on clean
   machines. Qualify storage under interruption and file locks before
   enabling writes. Fetch articles over HTTP, mark one for offline use
   through a TypeScript action on ibex3 and restart offline. Reconnect,
   verify one durable effect and reject an unsupported update. Close one
   of two sessions during a delayed reply and repeat the D1 ownership
   checks. Compare bytes, startup and idle work with Hello. Record native
   D7 results for the exact revision and each missing capability.
4. **Prove shaping and editing.** Measure the CPU software redraw and
   fling bars at 100% and 200% before investing in a CPU delivery path.
   Run D3 with real metrics, live segmentation, the 200 strings and
   incremental edit comparisons from 64 bytes to 64 KiB in Latin, Arabic,
   Indic and CJK text. Resolve the E6 contract before building the shared
   production layout cache. Start W2 with one focused field and secure
   entry, then exercise the D2 matrix under separate engine and presenter
   stalls.
   Require the decorated-file edit under 2 ms p95 and visual echo within
   16 ms p95. Keep fields closed until their checks pass. Test store
   behavior independently of the renderer. Verify final echo, geometry
   and editor integration on the selected presenter in W3.
5. **After M3 authorization, qualify the renderer.** Run bounded M6 (D7).
   Verify a buildable source and measure the retained feeder before relying
   on Ink. If only Windows needs it, compare a Windows-only Direct2D path
   on that feeder before committing to the carry. Price lines and release
   bytes as well as W1b results. Establish thread affinity and live resize
   first. A product without islands can start W3 integration during the
   island trials. W3 cannot exit until W1 and W2 pass in full.
   W1a must pass real WebView2, both canvas routes, modal loops, present
   affinity, live resize and DirectManipulation.
   A deferred canvas route keeps W1 open. W1b must pass both composition
   arms, cold and warm hidden bounds, reveal and WARP versus CPU (D4).
6. **Integrate W3.** Repeat step 16, W2 and the application, accessibility
   and input checks on the selected presenter. Complete every W3 row of
   the D2 capability table here. Verify shared multi-window
   state, OLE drag and drop, Fluent chrome and the D5 control table.
7. **Deliver W4.** Require durable storage, compatible content OTA, signed
   per-user installation, prebuilt packs, clean Windows 10 floor and 11
   x64 and ARM64 launches, direct-profile update and rollback and all D7
   verification. Unavailable machines or signing leave their checks open.
   Windows 1.0 stays conditional under LLP 1209.010 D3.

## 3. Not taken

- **Presenting Windows UI controls through WinUI 3 / XAML (~54 MB Windows App Runtime) or Win32 `HWND` trees (legacy look and airspace walls).**
- **Assuming a renderer is available.** Verify the carry and price its alternatives under D4 before adoption.
- **Keeping `winit` or `accesskit_winit` in the Windows UI host.** Dropped under D1.
- **Linking `wgpu` or `naga` into `exact-ink` or Windows apps whose generated reachability set reaches no GPU canvas or game.** Refused under D4 and D6 (`LLP 1172.023.006` T3; optional `gpu/` stays governed by `LLP 1183` D0–D1).
- **Maintaining two parallel Windows text-editing engines (windowless RichEdit alongside a painted editor).** One TSF-backed editor serves all Windows fields (D2).
- **Mandatory full MSIX packaging or shipping binary self-updates outside the `direct` distribution profile.** Per-user installer with optional sparse MSIX identity and opt-in `direct` self-updater are the defaults (D6).
- **Pixel-cloning every WinUI 3 picker before Tier 1 OS tells and delivery land.** Deferred to Tier 2 (D5).

## 4. Open questions

1. **UIA layer (D5):** Should the host use `accesskit-windows` directly (without `accesskit_winit`, fed by revision-checked deltas + live editor state) or build a direct on-demand UIA provider over `Snapshot` (matching `LLP 1172.015` E3/E7's pull model, eliminating run-node floods and foreign-fragment patches, keeping `accesskit-windows` as a differential oracle during W3, and moving Linux in `LLP 1172.023` step 9 to `GtkAccessible`)? Decide via a bounded prototype in step 2 covering UIA reentrancy (`exact2`'s `vendor/accesskit-windows/src/adapter.rs:585`-class hazards), text-range lifetimes, patterns, events, virtualization, embedded WebView2 fragment parenting, secure password masking, and Narrator conformance—not line count alone.
2. **Dedicated present thread vs. UI-thread D3D11 commit (D1; assigned to W1a):** Does W1a confirm clean DirectComposition commits and live-resize synchronization from a dedicated render thread (preserving `LLP 1172.023` E14 without modal-loop stalls), or do UI-thread commit constraints require a modal-loop timer pump and an explicit E14 amendment?

## 5. How we know

| Decision | Bar / Verification | Seeded failure check |
|---|---|---|
| D1 (Direct Win32 carrier) | 0 `winit`/`accesskit_winit` crates in the Windows UI host; `OleInitialize` STA verified with OLE drop + WebView2 + TSF; zero borrows across outbound Win32/COM/UIA/OLE calls and zero Rust unwinding across `extern "system"` (`panic = "abort"` in release, caught at boundary in debug/test); `WM_QUERYENDSESSION` answers synchronously without engine wait (registering `ShutdownBlockReasonCreate` on veto, never blocking `ENDSESSION_CRITICAL`); `WM_ENDSESSION(FALSE)` cancels cleanly; standard `WM_ENDSESSION(TRUE)` finishes bounded flush before returning and `ENDSESSION_CLOSEAPP` exits 0; `GetPointerInfoHistory` / DirectManipulation handoff matches flick velocity; core carrier ≤ 1,200 lines + fixed per-adapter ceilings | Hold a mutable borrow across `ShowWindow`/`SetFocus` in `WM_ENDSESSION`, drop `WM_ENDSESSION`, or block `WM_QUERYENDSESSION` on engine turn → seeded reentrancy or interactive shutdown test fails |
| D2 (TSF live editing) | Local keystroke-to-present echo ≤ 16 ms p95 even under a 200 ms engine stall; isolated 1-char edit + incremental `exact-text`/DirectWrite layout update (excluding GPU swap wait) in a 1 MiB / 16,384-line decorated textarea < 2 ms p95 on reference Windows 11 x64 desktop (100% DPI), plus bounded long-paragraph/bidi/Markdown reflow; W2 passes with stalled off-thread engine across CJK IMEs, reconversion, `GetTextExt`, refused edits, Win+H dictation, touch prediction, emoji panel, secure password mode, word-break parity, and callback reentry | Trigger full-buffer reshape on isolated edit, block `RequestLock` on engine, or expose password plaintext through TSF, IMM32, or UIA (`ValuePattern`/`TextPattern`) → W2 fails |
| D3 (DirectWrite end-to-end) | D3 shaping probe (nonzero exit on error) + complete step-16 painted-path timing and 200-string `LLP 1115` comparison pass on `IDWriteTextAnalyzer` (or D3 qualifies an alternative shaper over DirectWrite discovery/rasterization with E13's advance audit and explicit axis mapping); once passed, 0 `parley`/`swash`/`fontique` symbols in Windows release ledger; Devanagari (`रि`), CJK, Arabic, bundled custom fonts, explicit-axis `Segoe UI Variable` (via `IDWriteFactory6` typographic collection), and runtime-QI COLRv1 colour emoji match DirectWrite output visually and within ≤ 0.02 device-px advance drift | Drop explicit axis instancing, mis-read `canBreakShapingAfter` bit 2, or drop bundled-font fallback → step-16 / fixture fails |
| D4 (Ink / lazy GPU / W1) | 0 `wgpu`/`naga` symbols in `exact-ink` and in Windows apps whose generated reachability set reaches no GPU canvas or game; cold-hidden (`--login hidden`) creates 0 GPU devices/driver threads before first show; pre-registered W1b numeric ceilings for cold-hidden RAM, warm-hidden RAM, and first/repeat-show p50 & p95 reveal latency hold on reference Windows 11 x64 desktop (100% & 150% DPI); software-adapter 64 KiB textarea redraw ≤ 16 ms (mechanism chosen by W1b); 60 Hz fling ≤ 25 ms/s process CPU (`LLP 1172.023` E2), ≤ 160 MiB peak (`LLP 1172.023` E6), and ≤ 37 ms/s at 120 Hz (`LLP 1172.023.006` slice 6); W1a passes real WebView2 + both GPU canvas handover routes | Eagerly create D3D11 device on hidden launch or double-apply scroll offset → hidden-memory or tap-hit-test gate fails |
| D5 (D6 table + OS tells + UIA) | Every Windows control has a table row with reason and measurement; external UIA client matches hand-built Fluent reference / ARIA-AT semantics (`aria-level`, dialogs, `ScrollPattern`, `TextPattern`, WebView2 fragment); theme, accent, High Contrast, 200% `TextScaleFactor`, reduced motion, `AdvancedEffectsEnabled`, and `AutoHideScrollBars` apply live; unused tray/hotkey/WebView2/editor modules outside generated reachability leave 0 release bytes | Drop `ScrollPattern` or scan all labels per click → external UIA / cost gate fails |
| D6 (Delivery, OS floor & hygiene) | Durable storage passes crash/antivirus-lock qualification before update store enables; declaring `host.windows` with an unsupported `deploy.store.windows` fails at bake time naming `app.json`; clean Windows 10 (1903+ floor, verifying degrade table) and Windows 11 x64/ARM64 VMs without VC++ Redistributable launch both Rust-only and TypeScript/ibex3 builds, install per user (with AUMID/Start shortcut), and complete a `direct`-profile side-by-side update + rollback round trip with 0 self-updater bytes outside `direct` | Break unified CRT closure, allow unsupported store level past bake, or link self-updater outside `direct` → clean-VM or bake test fails |
| D7 (MSVC CI & order) | Native `windows-msvc-build` runs ahead of W1/W2; `windows-interactive-desktop` (Win10 + Win11) and `windows-hardware-gpu` report explicit capability receipts within `1177/hourly-3600s`; `LLP 1177` M3 and `README.md` list Windows ahead of Linux; M6 runs within its one-week post-M2 cap with explicit Windows-proceeds fallback | Break `ENDSESSION_CLOSEAPP` or introduce backslash glob bug → native Windows lane fails |
