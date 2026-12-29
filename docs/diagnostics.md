# Diagnostics and support reports (M5-05)

Sela keeps a small local log and can build one support report. Nothing is sent
anywhere: there is no telemetry and no upload. The operator reads the report
in a preview and decides whether to save it, and only then whether to send it
to anyone.

## What is written

All files live in `<profile>/Logs/` of the profile Sela started with; switching
to another profile (M1-12b) does not move them.

| File | Written by | Bound |
| --- | --- | --- |
| `sela.log`, `sela.1.log`, `sela.2.log` | operator, `sela-log` thread | 512 KiB per file, three files; a line is cut at 2 KiB |
| `audience.log`, `audience.1.log` | audience renderer, as its stderr | one file per run; the run before is kept |
| `stage.log`, `stage.1.log` | stage renderer, as its stderr | as above |
| `last-panic.txt` | panic hook of the operator | 32 KiB, replaced by the next panic |
| `audience.pid`, `stage.pid` | output supervisor | the process id and session epoch of the last renderer that connected |

`diagnostics::note` never blocks. The queue holds 256 lines. A full queue drops
the line and counts it, and a failed write is counted too. Both counts appear
in the report. A failed write closes the file, and the next line opens it
again, so a log recovers after a full disk without a restart.

Log lines record events and error text. They must never carry lyrics, song or
schedule text, or notes. A new `note` call has to keep to that rule, because
redaction cannot recognize lyrics.

The renderers do not have a size bound of their own: they print a few startup
lines, one line per rejected video cue and at most one timing line a minute,
and a new run starts a new file.

### Frame timing lines

`src/audience/timing.rs` counts in fixed memory and hands a finished line to
the `audience-log` thread, so the frame path never writes a file. A line looks
like this (wrapped here):

```text
audience timing over 60 s: 1690 changes shown, average 2.5 ms, longest 55.9 ms,
1 late, 0 without a surface; 2 cues prepared, average 67.2 ms, longest 114.5 ms;
1687 video gaps, average 33.4 ms, longest 719.9 ms, 4 frames skipped
```

- A change is a new cue, mask, video frame, clock minute or window size. Its
  time runs from when the event loop has it to when the frame is handed to the
  system. Late is more than 33.3 ms, two frames at 60 Hz.
- "Without a surface" counts redraws while the window was hidden, or its
  surface was outdated or timed out. They are tried again.
- A cue's preparation includes text, images and a video's first frame, and
  counts refused cues too.
- A video gap is the time between two shown frames of a playing video. A pause
  does not count; a restart does. Skipped frames were decoded too late to show.

A minute with a late change, a missing surface or a skipped frame gives a line
when it ends. Calm running gives one every ten minutes, and an idle output
none. A renderer that ends by itself, such as after a lost device, writes its
last numbers. Turning Live output off ends the process at once, so numbers
since the last line are lost.

These are not display times: the system can still hold or drop a frame.

### Why renderers write to a file and not to a pipe

The audience output has to keep showing the scene after the operator dies. A
pipe to the operator would break at that moment, and `eprintln!` panics when
stderr fails. So the child's stderr is a file the operator opens for it
(`diagnostics::child_log`), and renderer code calls
`diagnostics::stderr_line`, which ignores a failed write such as a full disk.
Use `stderr_line` for any new renderer diagnostic. The file also keeps
reporting after the operator is gone, which is when it matters most.

### A renderer left behind

A renderer keeps its scene when the operator dies, so it can also outlive the
service: a video and its sound go on with no controller. The next session reads
the old id from `<name>.pid`, starts its own renderer, and ends the old one once
the new one has connected, so the projector never shows the desktop between
them. A new renderer that fails leaves the old one showing.

The old process is ended only if it has that id **and** that session's epoch on
its command line (`output::previous`). Ids are recycled, and the operator and
every renderer share an image name, so anything less could end the running
audience output. The file is never cleared: a stale record simply matches
nothing. Quitting without turning Live output on leaves the old renderer running.

### Panics

A panic in the operator process leaves `last-panic.txt` with the time, thread
name, location and backtrace. The panic message is left out, since a message
can quote the text being handled. The default hook still prints it to stderr.

A renderer's panic prints its thread and location to its log, also without the
message (`diagnostics::quiet_panics`).

### An unclean end

Autosave already marks a clean close (`autosave::Startup::unclean`), so there is
no second marker. An unclean start adds a log line and sets `previous run` in
the report. Sela reapplies nothing to the audience at startup: Live stays empty
until the operator goes live, and the schedule returns only through the
Recovery prompt (M1-12).

## The report

Help › Troubleshooting Logs opens a preview of the exact text. Save Report…
writes those same bytes as a `.txt` file through a temporary file and a rename,
so a failed save leaves nothing behind. Reading and redaction run on a
background thread; the dialog shows "Reading the logs…" until then. Page Up and
Page Down scroll the preview while the buttons keep focus. The report text is
in English; only the dialog is localized.

The report holds:

- the Sela version, OS and architecture;
- display sizes and positions;
- each output's connection state and delivery counters, which include the
  renderer's `Connected` extent and capabilities;
- FFmpeg availability and autosave health;
- whether the previous run ended cleanly, and the log's drop and failure counts;
- the last panic note, each renderer log (16 KiB: the first 2 KiB, with the
  monitor and adapter, and the end) and the operator log (last 64 KiB).

The graphics adapter is in `audience.log`: the renderer prints it at startup.

`Snapshot` has no field for song, schedule or scripture content, so that text
can reach a report only through a log line, which the rule above forbids.

### Redaction

`Redaction::apply` runs over the whole text, in this order:

1. The profile folder becomes `<profile>` and the home folder `<home>`, in the
   three spellings logs use: as is, with `/`, and with the doubled `\\` of
   `{:?}`. Case is ignored.
2. Whatever follows such a tag as a path becomes `…`, and every other absolute
   path becomes `<path>`: drive paths, UNC paths and Unix paths.
3. The account name becomes `<user>` and the computer name `<computer>`, as
   whole words of at least three characters.

A path can hold spaces, so a path runs to a double quote, a pipe, a closing
single quote, a `: ` or the end of the line. This may cost the rest of a line,
which is the safe side of the trade.

Known limits:

- A bare file name with no folder, such as `sermon.mp4`, stays.
- A relative path stays.
- A `file://server/share` address stays. Nothing logs one today.
- An account name of one or two characters stays, since it would match inside
  ordinary words.
- Case folding is ASCII only, so a non-ASCII account name matches only in the
  spelling the environment gives.

## Collecting hardware evidence

For a qualification run, keep one folder per run with these items. The
[run order](parity-pending.md#windows-script-run-order) names the scripts, and
[native testing](native-testing.md) has their prerequisites.

1. The Windows build, the GPU and driver version, each display's size, scale
   and refresh rate, and how each one is connected.
2. The commit of the build (`SOURCE.txt` in an install, `git rev-parse HEAD` in
   a checkout), and `sela.exe --media-check` output.
3. A saved support report from the end of the run. `audience.log` in it names
   the adapter and monitor the renderer used.
4. The script's `summary.json` and captures.
5. For pacing, a run with `SELA_FRAME_LOG=<file>` set, which logs operator
   renders only. For the audience output, read the timing lines in
   `audience.log`. A camera on the physical display stays the evidence for what
   the audience saw.
6. What was not checked, and why.

The report is redacted, so the fixture names in it are not proof of what ran.
Keep the run's own notes beside it.

## Not built

- Queue, cache and GPU memory in the report. The opt-in `SELA_FRAME_LOG` stays
  a developer tool.
- A warning in the operator window when the output runs late: the numbers are
  only in the log.
- A live diagnostics view: the report is a snapshot taken when the dialog
  opens.
- A crash dump of a native fault. A fault that is not a Rust panic leaves only
  the unclean mark.
- Lines of the editor process, which has no log (`--edit`).
- EasyWorship's Troubleshooting Logs row is a submenu whose items are
  unobserved (PP-DIAG-01). Sela keeps the row's name and opens this dialog.
