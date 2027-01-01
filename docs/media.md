# Media backend

Sela decodes video and audio by running a bundled LGPL FFmpeg as child
processes (`ffmpeg.exe` and `ffprobe.exe`), never by linking FFmpeg. This
note records the decisions for the FFmpeg base of M2-01/M2-02. The research
behind them is the mission note `research/ffmpeg-audio.md` (2026-10-07).

Status (media-core, 2026-10-22): the locator, the build check, the input
argument rules, the fetch scripts, startup availability with its warning,
ffprobe metadata and the supervised decoder are implemented and tested on
Linux against the real pinned build (`src/media/`, `tests/media_decode.rs`,
`src/tests/media_backend.rs`, `scripts/media-backend-x11.py`). M2-01 and
M2-02 are **implemented-unqualified** for this slice (Windows, hardware and
EasyWorship checks open).

Status (video-playback, 2026-10-23): videos are shown. Profile videos,
video slide and song-master backgrounds, renderer playback with the
first-frame gate, the Live transport and the Media tab's Videos list are
described in [Video backgrounds and playback](#video-backgrounds-and-playback-m2-02-m2-03-m2-05-basic).
Implemented and tested on Linux (GPUI, unit, GPU and
`scripts/video-x11.py`); Windows, hardware, audio and EasyWorship checks
are open, so M2-02, M2-03 and M2-05 stay **implemented-unqualified**.

## Pinned build

| | Windows (installer and Windows development) | Linux (development) |
| --- | --- | --- |
| Source | BtbN/FFmpeg-Builds, `win64-lgpl-shared`, release branch 8.1 | same, `linux64-lgpl-shared` |
| Tag | `autobuild-2026-09-30-13-08` (a month-end build, kept two years) | same |
| Asset | `ffmpeg-n8.1.3-9-g29e619e767-win64-lgpl-shared-8.1.zip` | `ffmpeg-n8.1.3-9-g29e619e767-linux64-lgpl-shared-8.1.tar.xz` |
| Size | 80,733,362 bytes | 65,590,572 bytes |
| SHA-256 | `3e47bda1607740550141e37c0e49d1e5182b34699f15adfd137ee266d346811a` | `d4d7b6936f492c0b866b1cb4a29a1bbae09d6a064b4ec4eb90c95bed7969535a` |
| Version string | `n8.1.3-9-g29e619e767` | `n8.1.3-9-g29e619e767-20260930` (adds `--extra-version`) |
| License | LGPL-3.0-or-later (`--enable-version3`, no `--enable-gpl`, no `--enable-nonfree`) | same |
| Dev folder | `.amp/in/ffmpeg/n8.1.3-lgpl/` (`PINNED_ID`) | same |

Both hashes match the release's own `checksums.sha256` (read 2026-10-22).
The Linux build finds its shared libraries through `RPATH $ORIGIN/../lib`,
so the unpacked folder runs in place.

## Fetch scripts (VAL-MEDIA-004)

`scripts/fetch-ffmpeg` (bash; `--platform linux64|win64`, `--dest DIR`,
`--keep-archive`, `--force`) and `scripts/fetch-ffmpeg.ps1` (PowerShell;
`-Platform`, `-Dest`, `-KeepArchive`, `-Force`) share the pins above:

1. Download the asset with curl or `Invoke-WebRequest` into a temporary
   folder next to the destination. `SELA_FFMPEG_BASE_URL` replaces the
   download folder (a mirror or `file://` in tests; the PowerShell script
   copies a `file://` source itself, since PowerShell 7's `Invoke-WebRequest`
   refuses that scheme); the pins still apply. Usage mistakes (a flag without
   its value, an unknown flag or platform) exit 2 in both scripts; the
   PowerShell script parses its own arguments because a `param()` binding
   error exits 1.
2. Refuse unless the size and then the SHA-256 match; nothing is unpacked
   on a mismatch (exit 1).
3. Unpack, check the `<asset>/bin` layout, write `SELA-PIN.txt` (source
   URL, tag, asset, size, SHA-256, version, license, FFmpeg commit) and
   move the folder into place, replacing an older copy.
4. A destination whose `SELA-PIN.txt` already matches is left alone
   (exit 0), so the scripts are cheap to re-run.

The default destination is the development folder the locator reads in
debug builds. It is under `.amp/in/`, which git ignores: binaries are never
committed. The Windows installer (M1-16, [install.md](install.md)) ships
the build's `ffmpeg.exe`, `ffprobe.exe` and DLLs as
`<install dir>\ffmpeg\bin`, checked against
`installer/ffmpeg-win64-lgpl.sha256`, with the notices below.

Checked on Linux: a fresh fetch (6 s), the idempotent re-run, a 1,000-byte
download (size mismatch, exit 1, nothing unpacked), a right-sized zero file
(SHA-256 mismatch, exit 1, nothing unpacked) and an unknown platform
(exit 2). The pinned Windows download was verified on 2026-10-30.

## Lookup order

`candidates` builds the list and `locate_with` walks it. The first candidate
that passes every check wins. A refused candidate is recorded and the next one
is tried.

| Order | Source | Directory | When |
| --- | --- | --- | --- |
| 1 | `Source::Env` | `SELA_FFMPEG_DIR` | set and not empty |
| 2 | `Source::Install` | `<exe dir>\ffmpeg\bin` | always |
| 3 | `Source::Dev` | `<checkout>\.amp\in\ffmpeg\n8.1.3-lgpl\bin` | debug builds only, unless `SELA_FFMPEG_NO_DEV_COPY=1` |

- PATH is never searched. A PATH copy could be a GPL build, or a different
  version than the one Sela ships and tests.
- The dev folder comes from `CARGO_MANIFEST_DIR` at build time, not from the
  executable's location, because `CARGO_TARGET_DIR` may be outside the
  checkout.
- A relative `SELA_FFMPEG_DIR` is refused (`Refusal::RelativeDir`) without
  looking inside it. Otherwise the executable that runs would depend on the
  directory Sela was started from.
- `Located` carries the earlier refusals, so a refused `SELA_FFMPEG_DIR` can
  still be reported when a later candidate is used. `NotFound` lists every
  candidate with its reason, in lookup order.

Checks per candidate, in order:

1. The directory is absolute.
2. `ffmpeg.exe` and `ffprobe.exe` are both files. `ffprobe` is only checked
   for presence and, on Windows, for a PE header: both come from the same
   build.
3. On Windows, neither file is started unless it has a PE header (`MZ` with
   `e_lfanew` pointing at `PE\0\0`). Windows hands any other file to its
   16-bit loader, which raises a system "Unsupported 16-Bit Application"
   dialog instead of failing the spawn. The header check needs no FFI, and a
   refused file is a `Refusal::Probe` like one that fails to start.
4. `ffmpeg -hide_banner -buildconf` and `ffmpeg -hide_banner -version` run and
   exit successfully.
5. The build configuration passes the license check below.
6. `-version` prints an `ffmpeg version <token>` line. The token is
   `Located::version`.

Each probe command has stdin and stderr set to null, `CREATE_NO_WINDOW` on
Windows, at most 64 KiB of stdout (`PROBE_OUTPUT_LIMIT`) and 5 s from spawn to
exit (`PROBE_TIMEOUT`). A child that overruns either bound is killed and
reaped. `locate()` can therefore block for up to about 10 s per candidate, so
callers must run it on a worker thread, never on the UI thread or the live
frame path.

## Build license check

`check_buildconf` reads the `-buildconf` output (the one-line `configuration:`
of `-version` output works too). Flags are matched as whole
whitespace-separated words.

| Output | Result |
| --- | --- |
| No `configuration:` section | `Refusal::Unrecognized` (not FFmpeg's output) |
| Contains `--enable-nonfree` | `Refusal::Nonfree` |
| Contains `--enable-gpl` | `Refusal::Gpl` |
| Neither flag (`--enable-version3` is fine) | accepted |

Nonfree is checked first because it also makes the binary
non-redistributable. Each refusal's message names the flag.

## Decoder input arguments

`input_args(path)` returns the leading `ffmpeg` arguments, and callers append
the output options:

```
-nostdin -hide_banner -protocol_whitelist file -i <path>
```

`-protocol_whitelist file` stops a playlist or concat file inside a local file
from opening a network URL or another protocol. These are `ffmpeg` arguments.
`ffprobe` has no `-nostdin` and needs its own builder when a caller needs one.

Only absolute local file paths are accepted:

| Input | Result |
| --- | --- |
| `C:\Media\clip.mp4` | accepted |
| `\\?\C:\Media\clip.mp4` | accepted |
| `http://...`, `file:...`, `concat:...`, `pipe:0`, any `scheme:` of two or more characters | `InputRefused::Url` |
| `clip.mp4`, `..\clip.mp4`, `C:clip.mp4`, `\Media\clip.mp4`, empty | `InputRefused::Relative` |
| `\\server\share\...`, `//server/share/...`, `\\?\UNC\...` | `InputRefused::Network` |
| `\\.\...`, `\\?\Volume{...}\...`, `\\?\GLOBALROOT\...` | `InputRefused::Device` |

The scheme test follows FFmpeg's own `url_find_protocol`. A single letter
before `:` is a drive, which FFmpeg also opens as a file.

`\\?\C:\` paths are accepted because `std::fs::canonicalize` returns them and
FFmpeg's file protocol opens them unchanged. `\\.\` paths are refused even
when they name a drive, since the same prefix also reaches pipes and devices.

Known gap: a mapped network drive or a `subst` drive looks like a local drive
letter and is accepted. Detecting it needs `GetDriveTypeW`, which is open.

## Redistribution obligations

From the research note, for LGPLv3 and FFmpeg's legal checklist. They belong
to the installer (M1-16) and the third-party notices. Since the installer
slice (2026-10-29, [install.md](install.md)) items 1, 2 (files) and 5 are
met: the installer ships the binaries unmodified, `LICENSE.txt`,
`GPL-3.0.txt` and a generated `README-FFmpeg.txt` with the version,
`-buildconf` output, BtbN tag URL, archive SHA-256, per-file hashes and the
source pointer. Open: the About/notices screen of item 2, the source or
written offer of item 3 (owner decision) and the bundled library notices of
item 4 (M5-07).

1. Ship FFmpeg unmodified as separate executables and DLLs, so the user can
   replace them.
2. Install `LICENSE.txt` (LGPLv3), the GPLv3 text it incorporates, and a
   `README-FFmpeg.txt` with the version, the `-buildconf` output, the BtbN
   source and tag URL and the SHA-256. Show the same in an About or
   third-party notices screen.
3. Provide the corresponding source: FFmpeg commit `29e619e767` on
   `release/8.1` and BtbN's build scripts, alongside the download or through
   a written offer valid for 3 years. Mirroring the zip and the source tarball
   in a Sela-controlled location needs the owner's authorization.
4. Generate notices for the bundled dependency libraries (dav1d, libvpx,
   libaom, opus, mp3lame, openh264, harfbuzz, fontconfig, libxml2, zlib and
   others), which carry their own BSD, MIT, LGPL and ISC terms.
5. Do not present FFmpeg as Sela's own code, and do not use the FFmpeg logo or
   name to suggest endorsement.

## Patent caveat

H.264, HEVC, AAC, AC-3/E-AC-3, VC-1 and MPEG-2 may be patent-encumbered in
some jurisdictions. The LGPL grants no patent license, and FFmpeg's legal page
tells distributors to consult counsel. Record this as a known risk in the
release notes and the third-party notices. Prefer VP9, AV1 and Opus in any
sample media Sela provides, and do not ship encoding as a feature. A custom
build without those decoders, relying on Windows Media Foundation instead, has
not been evaluated.

## Startup availability (VAL-MEDIA-001/002/003)

`src/operator/media_backend.rs` (operator) and `src/media/backend.rs`
(framework-free):

- The operator starts `ffmpeg::locate` once, on its own thread
  (`sela-media-locate`), when its window opens. The answer arrives over a
  channel that the 16 ms operator poll reads; nothing on the UI thread waits
  for it. `SettingsConfig::media_locator` injects it (`None` skips the check;
  tests inject fakes, `main` passes the real `locate`).
- The result is logged once on stderr: `sela: media: FFmpeg <version>
  accepted from the <source> (<dir>)`, plus every refused earlier candidate,
  or `sela: media: FFmpeg unavailable (<reason>): <candidates and reasons>`.
- When FFmpeg is unusable the Resources status row shows an amber dot and
  "Video and audio unavailable: …" (AccessKit role Status, id
  `media-unavailable`, its text as the accessible name; EN and ID strings).
  In a narrow header it shrinks and truncates (the output line too) so the
  header controls keep their size; the accessible name keeps the full text
  (GPUI test `the_longest_warning_fits_the_minimum_window_without_squeezing_controls`:
  Indonesian nonfree text at 720x440).
  The reason shown is the most actionable one, whatever the lookup order:
  nonfree build, then GPL build, then a copy that did not run, then nothing
  found (`backend::Unavailable::of`).
- Nothing else depends on it. Songs, images, Live output, Go Live and
  Black/Clear/Logo work the same while locating and without FFmpeg (GPUI test
  and the x11 run below).
- Sela-only behavior: EasyWorship has no separate decoder to report, so no
  EW8-OBS applies to the warning itself.
- `Operator::media_tools()` hands the accepted executables to the
  video-playback stream.

## Media metadata (ffprobe)

`media::probe::probe(ffprobe, path, timeout)` runs `ffprobe -hide_banner
-loglevel error -protocol_whitelist file -print_format json -show_format
-show_streams -i <path>` as a supervised child (10 s, 1 MiB of JSON, stderr
tail kept) and `probe::parse` turns the JSON into `MediaInfo`: container,
duration, the first video stream that is not cover art (codec, coded size,
display size after sample aspect and quarter-turn rotation, average rate,
a variable-rate hint) and the first audio stream. A video stream without a
codec name is `UnsupportedCodec` (an unknown tag such as `SELA`).

## Decoder (M2-02)

`media::decode::Decoder` is the video source handle the compositor or a
preparation worker consumes. It has no GPUI types.

```rust
let decoder = Decoder::start(&tools, path, DecodeOptions {
    fit: Fit::Exact(cue_extent),      // or Fit::Source / Fit::Within(max)
    queue_frames: 4,                  // frames held at once, 1..=16, lowered to fit frame_budget
    frame_budget: 128 << 20,          // bytes of frames held by the decoder (enforced)
    stall_timeout: Duration::from_secs(5),
    max_frames: None,                 // Some(1) for a poster frame
    content_id: None,                 // None: a fresh process-unique ContentVersion::id
    ..Default::default()
});
// UI thread / frame path: never blocks.
while let Some(event) = decoder.try_next() { /* Opened, Frame, End, Failed */ }
// A cue background without copying pixels:
let background: PreparedBackground = frame.background();
drop(decoder); // cancels: the ffmpeg tree is killed at once
```

`first_frame(&tools, path, extent, timeout)` is the blocking poster-frame
helper for workers (thumbnails, failed first-frame preparation). Its own
`timeout` passing first is `TimedOut(timeout)` (whatever was slow: probe,
start or decode); `Stalled` stays the decoder watchdog's verdict.

How it works:

1. `start` returns at once. A supervisor thread (`sela-decoder`) checks the
   path (`input_args` rules), runs ffprobe, picks the output size and sends
   `Opened { info, extent, queue_frames, content_id }` (`queue_frames` as
   applied after the budget).
2. It starts `ffmpeg -loglevel info -nostats -nostdin -hide_banner
   -protocol_whitelist file -i <path> -map 0:<video> -an -sn -dn -vf
   scale=W:H:flags=bicubic,setsar=1[,pad=...],format=rgba,showinfo=checksum=0
   -fps_mode passthrough -f rawvideo -pix_fmt rgba pipe:1` in its own kill
   domain (`media::process::Supervised`: a new process group killed with
   `SIGKILL` on Unix; a Job Object with `KILL_ON_JOB_CLOSE` and
   `CREATE_NO_WINDOW` on Windows). The Job Object also ends the tree when
   Sela itself dies, and on Linux the child gets `PR_SET_PDEATHSIG(SIGKILL)`
   (set in a `pre_exec` hook; it follows the spawning thread, which owns the
   decode or probe until the child is reaped). macOS has no parent-death
   signal, so there a child blocked on a slow read, or a hanging ffprobe,
   outlives a crashed Sela (open gap, backlog M2-02).
3. `showinfo`, last in the chain, prints each output frame's number,
   timestamp, duration and size on stderr before the frame's bytes reach
   stdout. A stderr thread parses those lines (bounded line length, last 32
   other lines kept for errors); the supervisor reads exactly `W×H×4` bytes
   per frame into a fresh `Arc<[u8]>` and pairs it with its line.
   `-fps_mode passthrough` keeps variable frame rate: no frame is duplicated
   or dropped, and each keeps its own time.
4. Timestamps are relative to the first frame and strictly increasing. A
   missing (`NOPTS`), repeated or backwards timestamp becomes the previous
   one plus the frame's duration (or 1/rate, or 1/30 s) with
   `VideoFrame::repaired` set.
5. The decoder holds at most `Opened::queue_frames` decoded frames at once,
   counting the one being filled and those queued for the consumer:
   `min(queue_frames clamped to 1..=16, frame_budget / frame bytes)`. A
   frame's buffer is allocated only after a slot is free, and a slot frees
   when the consumer takes the frame (`try_next`/`next_timeout`), so held
   bytes never exceed `frame_budget` (`Decoder::buffered_frames` reports the
   count). While no slot is free the supervisor stops reading, the pipe
   fills and FFmpeg stops (backpressure). Frames the consumer has taken are
   its own memory. A frame larger than `frame_budget` is refused
   (`TooLarge`); sides above 8192 are shrunk. Example: the defaults (4
   frames, four 4K frames of budget) on an 8K source hold one 132.7 MB frame.
   After the frame loop stops (end, limit, consumer gone, bad frame) the
   supervisor drops its frame-line receiver, so the stderr thread drains
   stderr to its end instead of waiting on a full line queue.
6. A watchdog thread kills FFmpeg when it produced nothing (no byte, no
   line) for `stall_timeout` while the supervisor was waiting on it. Time
   blocked on a full queue never counts.
7. Exactly one terminal event follows the frames: `End { frames, limited }`
   or `Failed(MediaError)`. Dropping the decoder kills the tree without
   waiting; its threads end on their own and send nothing more.

Failure handling (all in `tests/media_decode.rs` unless noted):

| Case | Result |
| --- | --- |
| Relative path, URL, UNC or device path | `Input(..)` before any child starts |
| File missing | `Missing` |
| Not media (random bytes) | `Corrupt("Invalid data found when processing input")` |
| Unknown codec tag (FFV1 renamed `SELA` in AVI) | `UnsupportedCodec`, no `Opened`, no frame |
| Audio only | `NoVideo` |
| Truncated file | the frames that decode, then `End` or `Failed`, never a hang |
| Header only | `Failed`, no frame (failed first-frame preparation) |
| ffprobe hangs | `ProbeTimedOut` at the probe timeout; `start` still returned at once |
| ffmpeg silent (fake that sleeps) | `Stalled` at the stall timeout; the child is gone |
| ffmpeg killed from outside | `Crashed("ffmpeg signal: 9 (SIGKILL)")` after the frames already read |
| Consumer stops reading for 4× the stall timeout | FFmpeg held (still running), then all 60 frames, no stall |
| `queue_frames: 8` with a budget of two frames, consumer not reading | `Opened::queue_frames == 2`, never more than 2 frames held, then all 60 frames |
| 1x1 frames, `max_frames: Some(2)`, hundreds of frame lines pending | `End { frames: 2, limited: true }`, no hang |
| `first_frame` deadline passes during a hanging probe | `TimedOut(timeout)` |
| Two decoders with default options | different `ContentVersion::id`s |
| Decoder dropped mid-stream | the ffmpeg process is gone within the bound; `drop` takes < 100 ms |
| Crafted local HLS playlist or ffconcat naming `http://127.0.0.1:<port>` (VAL-MEDIA-038) | `ProtocolRefused`, and a listener on that port saw no connection |

VAL-MEDIA-038 finding: FFmpeg 8.1's own `file` protocol already limits what
a local file may open to `file,crypto,data`, so the crafted playlists are
refused even without Sela's flag (checked by removing
`-protocol_whitelist file` from both argument builders: the runtime test
still passed). Sela's flag stays as defense in depth (it also refuses
`crypto:` and `data:`), and the unit test
`absolute_local_paths_get_the_local_only_flags_before_the_input` guards it.

Provisional format matrix (software decode, this build; not advertised to
operators until the video-playback stream and Windows/hardware runs qualify
it): containers MP4/MOV, Matroska/WebM, AVI; video H.264 (FFmpeg's native
decoder), HEVC, VP8, VP9 (libvpx and native), AV1 (dav1d), MPEG-4 Part 2,
MPEG-2, ProRes, MJPEG, FFV1. Only FFV1 (generated clips) has been decoded
here. Hardware decode, 4K/60 performance and memory per resolution are not
measured.

Not used: hardware decode, seeking (M2-03), a frame pool. Audio is a
separate decode (`media::audio`, video-playback; "Audio of video
backgrounds" below). Looping is `DecodeOptions::looping` (video-playback). Each frame allocates its buffer; pooling waits for a
profile showing it matters.

## Images and videos as items (M2-06)

A row of the Media tab becomes an item through `src/operator/resources/media_items.rs`:

1. A worker (`sela-media-items`, latest wins) pins the file's bytes, as the Song
   Editor does, and makes a song of one slide without text. The file is its
   background: `Aspect::Maintain`, and a video with Repeating off (EW8-OBS-098).
2. `Repository::import_hidden` stores the song. It is never listed or searched, and
   its id comes from its content, so the same file is stored once.
3. What was asked for follows: Preview, Go Live, or a Schedule row at the drop.

Schedule files, bundles, autosave, the file checks and the stage therefore treat it
as a song with a background, and their formats are unchanged.

- Preview and Go Live give way to a newer selection. Go Live pressed before Preview
  shows the clicked row waits for it, so the item before it never goes on screen.
- Going live again with the video on screen restarts it. The renderer keeps a
  video that two cues share running, which is right for slides over one background.
- Clear leaves the picture on screen, because to the renderer it is a background
  (open, PP-MED-03).

### Playlists

EasyWorship has no playlist of files. It makes a presentation out of them and times its
slides (EW8-OBS-105/106), and so does Sela.

- `src/deck.rs`: a deck is a song whose slides are only images and videos, as an imported
  PowerPoint file is. `join` puts several into one of at most 128 slides.
- `src/timing.rs`: Advance, Delay and Loop Slide of a slide, and `Shown`, which counts its time. Time
  is passed in, so the rules are tested without waiting.
- A slide with Loop Slide is followed by itself (`Item::follows`); if its words need several pages
  and it has a delay, by the next page and then the first. Its video repeats when nothing is to be
  waited for, else it plays to its end, or for the fixed time, and begins again after the delay. A
  picture just stays.
- `src/operator/playlist.rs` sends the next slide from the operator's poll, through the
  same call as Next. There is no timer that could go off late. The time belongs to the
  request whose slide the renderer acknowledged, so any other slide starts a new one.
- Nothing follows by itself while a cue, a held Go Live or a file check is on its way.
- The renderer reports where a video is. Its end starts the delay; an end reported while the
  same file is being opened again does not count. A paused video holds the time.
- A video that two slides share plays on from one to the next, but once its end was waited for it
  begins again on the next. So it does when the operator goes to a slide that waits for the end
  of a video that is over. Another part of the file, or a video among the elements of another
  slide, is opened anew, and the one before stays at its end until then.
- A looped slide with nothing to begin again is not sent again.
- A slide without words or elements whose file is gone (black), or a slide that the renderer
  could not open (the slide before it stays) is passed after one second, whatever its delay.
  A slide that cannot even be prepared ends the show, and the Live pane says why.
- Only a Go Live whose row is still selected holds the show.
- While Edit Presentation… is open, files dropped on an item wait and join what it saves.
- Masks do not stop the time (best guess).
- Changing the item in the Schedule stores a new song. Live keeps the slides it has.
- A file dropped on an item with words is its background, or with Ctrl its last slide
  ([themes](themes.md#on-an-item-or-a-slide-m1-09b-2026-12-29)).

## Video backgrounds and playback (M2-02, M2-03, M2-05 basic)

video-playback stream, 2026-10-23. EasyWorship sources: EW8-OBS-032 (Slide
pane: Media Fill, Aspect Ratio, Repeating, Volume), EW8-OBS-038/039 (Media
Fill and Select Media… with Videos first), SRC-10 (Repeating loops "until you
stop it or until you go live to something else"). Everything else below is
an UNOBSERVED best guess listed in reference-observations.md ("Video
playback best guesses") and parity-pending.md (Stream: video-playback).

### Model and profile videos

- `background::Fill::Video { video: VideoRef, repeat }`: a Media Fill whose
  media is a profile video (codec tag 4 in the background codec: name, byte
  length u64, 32-byte fingerprint, repeat byte). The editor shows it as
  "Media Fill" like an image (EW8-OBS-038). New video fills repeat; the
  Slide pane's Repeating button turns it off (play once, hold the last
  frame). Aspect Ratio applies as for images: Zoom covers and crops
  (`decode::Fit::Cover`), Stretch distorts (`Fit::Stretch`), Maintain
  letterboxes (`Fit::Exact`), all to the cue's exact extent in FFmpeg's
  scaler.
- `src/videos.rs` (no GPUI): videos are copied (managed, like images) into
  `<profile>/Resources/Videos/`, names `*.mp4|m4v|mov|mkv|webm|avi|mpg|mpeg`
  (the provisional format matrix), at most 4,096 listed, 16 GiB per file.
  Import probes the chosen file with ffprobe first (no video stream, unknown
  codec or damage refuses it with a reason), copies it in 1 MiB chunks
  (cancellable, a dot-prefixed temporary, hard link to the final name so an
  existing video is never replaced), then checks the copy's fingerprint.
  Same name with other bytes gets "name (2).mp4"; identical bytes are
  reused.
- Pinning: `VideoRef` holds the name, the length and a SHA-256 over a tag,
  the length and the first and last MiB (`videos::fingerprint`). A video of
  gigabytes is not hashed whole; a change only in the middle is not noticed
  (documented limit). `videos::verify` reads at most 2 MiB.
- Schema: no SQLite schema change (backgrounds are codec blobs);
  `.selaschedule` version 6 is written only when an item holds a video
  background (`schedule_file::VIDEO_VERSION`), and version 7 only when one has a clip
  (`CLIP_VERSION`), version 8 only when a slide is timed or an item loops, so an older Sela says
  "newer" instead of "damaged". A library opened by a Sela before video
  reports a song with a video background as damaged (no shipped release
  predates this; no schema marker was added).

### From Go Live to the audience

1. Operator (`src/operator/video.rs`): a video slide's pin is checked off the
   UI thread by `videos::Checker` (latest-wins list: a deferred cue, the live
   slide, the previewed slide and their neighbours). While a check or the
   FFmpeg lookup is still running, the cue is deferred ("Preparing
   background…") and the live scene stays. Every video cue (Go Live, Next,
   Previous, a re-cue after a surface change) uses only a check whose file
   read started after that cue was asked for (`videos::Checked::fresh_for`,
   `VideoState::cue_request`): an older answer, even a successful one from
   a minute earlier, is dropped and the pin is read again, because the
   renderer opens the file only when the cue arrives (review round 1: a
   cached check let a deleted file reach the renderer, which refused it
   with no warning, and let replaced bytes play). The cost is one check
   (at most 2 MiB read, on the checker thread) plus one 16 ms poll per
   video cue. A missing, changed or unreadable file, or no usable FFmpeg,
   substitutes black behind the text with the warning "Background video
   ‘NAME’ is missing; showing black" — but never without asking: a Go Live
   whose slide (or its song master) pins a missing, changed or unreadable
   video first opens the Go Live missing-file dialog, which lists the image
   and video problems together (at most four names, then "and N more") and
   only goes live on "Go Live anyway"; Cancel keeps the current scene
   (`src/operator/assets.rs` `hold_go_live_for_check`, the M2-02 close-out).
   With no usable FFmpeg a file-fine video is listed as unavailable. The
   schedule preflight report lists video rows beside the image rows of each
   item (masters, slides and theme snapshots), and its Locate… repairs a
   missing video with `videos::relink` (name and pin checked, streamed
   copy, existing name never replaced). A Go Live never waits behind a
   queued relink of a large video: submitting the Go Live check cancels it
   (`preflight::Worker`'s `go_live` counter). A file removed
   between that check and the renderer's open is still refused by the
   first-frame gate (RenderFailed; the live scene stays).
2. Wire: background tag 2 in the version-2 command body: content version,
   aspect, repeat, the clip (10 bytes), the absolute UTF-8 path (at most 4,096
   bytes). `scene::VideoSource::is_valid` applies `ffmpeg::input_args` rules
   on both ends; this is the first path that crosses the pipe (decision: the
   renderer decodes the video itself, in its own process, rather than
   receiving frames over the pipe; it still never opens the file in-process,
   only its supervised FFmpeg child does).
3. Renderer (`src/audience/video.rs`): the preparation worker primes the
   video: a `Decoder` (Fit for the aspect, `-stream_loop -1` when repeating,
   at most 4 frames held) must deliver its first frame before the cue's
   deadline less 150 ms; the frame is uploaded into a texture the
   composition samples. Failure (no FFmpeg in the renderer, missing,
   damaged, unsupported, too slow) rejects the cue (RenderFailed) and the
   live scene stays. A primed video stands on its first frame until its
   scene is applied, then a `audience-video` thread presents frames at their
   timestamps (late frames are skipped to the newest one due), writes each
   into the texture (`queue.write_texture` plus an empty submit, so staging
   never piles up) and wakes the event loop; the redraw only encodes a pass
   over existing bindings. The renderer locates FFmpeg itself at start
   (`audience-media-locate`, same rules and environment as the operator;
   the stage renderer does not).
4. A later slide of the same song over the same video shares the running
   playback (`video::Registry`, keyed by path, aspect, repeat, clip, extent and
   version), so Next keeps the video running; a slide with another
   background drops it, which kills its FFmpeg child without waiting.

### A video on a slide

A video among the elements of a slide (M4-01a) goes the same way: the pin is checked for the
cue, and its first frame is on a texture before the cue is accepted. A cue has at most two
videos, the background and this one (`audience::Videos`), each with its own decoder, clock and
sound. It differs in this:

- It is decoded in the size of its box on the output (`scene::Film.extent`), and the bars of
  Maintain are clear (`decode::Fit::Clear`).
- One that repeats goes on over the next slide that has the same file in the same size with the
  same settings, as the video of a theme does on all its slides, unless the file was written again
  meanwhile (`audience::file_version`). Any other begins again on another slide, also when both have
  the same file: its key has the version of the cue. The same slide sent again goes on playing.
- One that was paused stays paused on the next slide while it has the controls there, and plays
  where they are for a background.
- An Automatic slide does not wait for the end of one that repeats, nor of such a video behind
  words. Pause holds the slide.
- When it cannot be played the slide goes live without it, and a message names it. A background
  turns black instead. A file with a valid pin that the renderer cannot open, since it is
  damaged or not ready in 3 seconds, makes it refuse the cue; the operator then sends the same
  slide once more without the video (`Operator::retry_without_film`). After two slides
  that were only taken without the same file, the next slides of that item go out without it at once; another item, a
  new output, or a fresh list of the videos tries it again (`VideoState::refused_film`). A new surface tries it with
  the video again. A damaged background still leaves the slide before it on the output.
- The transport in Live is for the background when the slide has both, and for this one when it
  has no other. A timed slide waits for the same one. Both ask what the cue had, not what the
  slide has (`Presented`), since a video may be left out or lie wholly beside the slide.
- One that has ended begins again when its slide is sent again by the loop, a time or Go Live.
- Nothing in Live pauses this one while there is a background video, and Clear hides it but does
  not silence it.

### A part of a video, and its own volume

Set per file (EW8-OBS-104, `playback::Clip`, 2026-12-29) and carried by the item made
from it.

- The renderer counts from the start of the part. Its position, its length and a Seek are
  all of the part, so the operator's row, slider and time left need no rule of their own.
  Only what goes to FFmpeg counts from the start of the file (`video::Source`,
  `Sound::decode`): `-ss` and `-t` before the input. `-t 0` means no limit to FFmpeg, so
  the place behind the part is never opened.
- `-stream_loop` cannot repeat a part (see `-ss` below). The next round is a second decoder,
  started 2 s before this one ends (`AHEAD`), which waits with four frames. The media clock
  runs on over the rounds and the frames of a round are moved by what the rounds before it
  took. Measured on Linux with a 20 fps clip: the picture changed 48 to 50 ms after the last
  one at three loop points, which is one frame.
- The sound of such a video is one FFmpeg run after another into the same ring, whose 500 ms
  cover the start of the next. `apad` with `-t` after the input makes every round exactly
  as long as the part, so picture and sound do not drift apart.
- Without a known length and without an End Position the part cannot be timed. It is then
  played again as by Restart, with a short stop at the end.
- The volume of a file multiplies the output's own, in the callback. A file that is muted or
  at 0 opens no output, and its sound is not decoded.
- Shortest part: 1 s. The dialog and both ends of the wire refuse less.

### Transport, masks and reports

- `playback::MediaAction` Play, Pause, Restart, Stop and Seek travel as wire kind 8 MEDIA on
  the Transport lane (lane byte 2, M2-03), never waiting for a slide in
  preparation. A mask never waits for a transport command and the reverse:
  each lane has its own slot, a mask wanted in the same pump is sent first,
  and the renderer applies a mask ahead of transport accepted before it
  (a transport command never passes a slide); see
  [delivery.md](delivery.md#m2-03--transport-lane-safety-lane-2026-10-29).
  The renderer applies them to the applied scene's video and acknowledges
  Applied; with no video applied it answers RenderFailed.
- Restart, Stop, Seek and Play after the end open the decoder again at a place, on
  the playback thread (bounded 5 s), with `-ss` before the input for picture and
  sound; the picture before it stays until the new one is there. Commands that arrive
  meanwhile add up (`playback::Wanted`): the last place and the last Play or Pause
  win, so a Pause right after a Seek keeps the place. A Seek keeps a playing video
  playing and never starts one that stands still. Behind the last frame, where only
  sound goes on, the video has ended and the picture stays.
- Only a video that plays once can seek. `-ss` with `-stream_loop -1` gives wrong
  timestamps at the loop point (FFmpeg 8.1: the next pass repeats times already used), and EW shows no player for a background (EW8-OBS-099).
  The renderer refuses a Seek for a repeating video or one of unknown length.
- `playback::Timeline` is the media clock (fake-clock unit tests). Masks
  never touch it: under Black and Logo the video runs on, Clear shows it
  without text, lifting the mask shows the current position (best guess,
  EW8-OBS-006 unobserved).
- Reports: the renderer offers wire kind 9 STATUS (scene version, state,
  presented frame time, duration) on a change of state and every 250 ms
  while playing, through a one-slot latest-wins status slot of the pipe
  writer, never in a receipt's queue slot. A repeating video reports its
  place in the clip. `output::Supervisor::media_status` returns it only for
  the confirmed live scene.
- Live pane: a transport row (`video-transport`: Play/Pause `video-play-pause`
  with its toggle state, Restart `video-restart`, status `video-position`) shows
  while the acknowledged live slide plays a video; never for a substituted or refused
  one. A video that plays once also has Stop (`video-stop`), a position slider
  (`video-seek`) and the time left. The times are the renderer's report, not the
  request; screen readers get the whole line, "Playing · 0:03 / 0:08". A video that
  failed says so in the row.
- The slider sends its place when it is released, so the audience never sees the way,
  and shows that place until the renderer reports being near it (at most 5 s). A
  release while another slide is on its way is dropped. Clicking or dragging a slider
  never takes the keyboard focus: arrow keys and a remote keep changing slides. With
  the focus from Tab, arrows move it by 5 s (`src/operator/slider.rs`).
  The buttons are the only route: EW media
  shortcuts are unobserved (PP-VP-07), so no GPUI actions or keys are
  defined for them until a shortcut is observed (the unbound actions of the
  first slice were removed as dead code in review round 1).
  Preview never plays a video: its tiles show the first frame that plays.

### Thumbnails and caches (M2-05 basic)

- `videos::Lookups<K, V>`: one worker thread per purpose with a latest-wins
  wanted list (scrolling or switching items never queues stale work), at
  most two finished replies ahead of the UI, and in-flight deduplication
  (a key being worked is never queued again by a newer list; the operator
  asks only for keys it has not cached).
  `Thumbnailer` decodes poster frames (the first frame, `Fit` by aspect) one
  FFmpeg child at a time; `Checker` verifies pins.
- `videos::Lru`: least recently used values with a byte budget and an entry
  cap. Pictures: 32 MiB / 256 entries (`THUMB_BUDGET`, `THUMB_ENTRIES`);
  pin checks: 32 entries. Keys carry the identity (a listed file's name,
  length and mtime; a pin's fingerprint), so a changed file gets new keys;
  a rescan of the Videos folder drops posters of files that changed or left
  (and releases their GPUI atlas sprites) and clears the pin checks. A slide
  poster follows its pin's checks: a check that fails drops the poster (the
  tile no longer shows a clip that is gone or replaced), a check that passes
  drops a failed ("none") poster so it is made again; a rescan also retries
  failed slide posters. Opening Media › Videos rescans, so videos imported
  from the Song Editor appear without a restart.
- Priority: the live video is decoded in the renderer process by its own
  child, so posters never delay it; the operator wants posters for the
  previewed and live items' tiles first, then the Media tab's tiles in view
  (the rows its list drew last), then up to 16 tiles past
  each edge, at most 64 (`WANTED_PICTURES`): scrolling moves that window, and
  pictures already made stay in the LRU. Next-cue preload, GPU
  budgets and the shared preparation scheduler of M2-05 are open.
- Pictures of images (`images::thumbnails`, 2026-12-29) are made on a thread of their
  own, so they need no FFmpeg and never wait for a video's poster. They share the
  cache, the wanted list and the size (`videos::THUMB`, 288x162, two pixels per logical
  pixel of a tile).
- Upstream GPUI patterns (zed-industries/zed at the pinned
  `a84689073d296dfd39987bc7dd478e43ef76d83a`, Apache-2.0 for `crates/gpui`):
  posters are `gpui::img(Arc<RenderImage>)` (`crates/gpui/src/elements/img.rs`);
  evicted posters are released with `App::drop_image(image, None)`
  (`crates/gpui/src/app.rs:2983`, which visits only windows not being
  updated, so it is called from the poll task outside any window update,
  as in docs/themes.md); the rows in view come
  from the range `uniform_list` asks for (`crates/gpui/src/elements/uniform_list.rs`);
  the category buttons use the `accesskit::Role`
  `TabList`/`Tab` roles through `InteractiveElement::role`
  (`crates/gpui/src/elements/div.rs`). Only public GPUI API is used; no Zed
  application code was copied.

### Media tab and editor

- Media tab sidebar: Videos and Images categories (`media-category-videos`,
  `media-category-images`, AccessKit tabs; Images stays the first view, as
  before). Both lists share a footer: Import…, Cancel while files come in, Add to
  Schedule, Use As Logo Background for images, and a status line (`media-message`).
- Files are tiles (EW8-OBS-101, `resources/media_grid.rs`, 2026-12-29): a 144x81 picture
  that fills its frame, and the name without its extension (EW8-OBS-039). The picture
  is cut to the frame; Preview shows the whole of it. A file whose picture cannot be
  made keeps an empty frame. `video-N` and `image-N` count the tiles shown.
- One search field under both lists finds names that contain the words typed, ignoring
  case and punctuation (`title_key`, as for duplicate songs). It stays when the other
  category is opened. The list is filtered in memory; no worker is asked.
- Only the rows in view are drawn (`uniform_list`, a row of tiles per item), as in Songs.
  The grid is one stop for Tab: the selected tile, or the first in view. The arrow keys
  go from tile to tile and Preview follows; the list keeps the keys when a focused tile
  is scrolled away. Drawing the window took 13.6 ms with 300 images and 49 ms with 1,000
  while every tile was drawn; it takes 1.9 ms with 24 to 4,000 now (median of 20, release
  build, headless GPUI test window, 4-core Linux orb; not a GPU or display measurement).
- Preview shows a tile's picture at once and the exact one when it is ready. Without it
  the slide was black for 0.1 s (1920x1080) to 0.3 s (2560x1440) after each step. A
  missing or replaced file is still black.
- Collections (EW8-OBS-102, 2026-12-29): a tree of folders and collections under Videos
  and Images, with the menus and dialogs of [song collections](storage.md#media-collections-schema-13-m2-06).
  A collection shows its images and videos together, by title. A tile is dragged onto a
  collection to put it in. Rules look in the title, the file name or both, among all files,
  images or videos; a file that comes in later joins by itself. Delete in a collection
  without rules asks to take the file out of it, and in every other list to delete the
  file. An import, or a click on Videos or Images, leaves the collection.
- Properties (EW8-OBS-103, `resources/media_properties.rs`, 2026-12-29): Edit Video
  Properties… and Edit Image Properties… in a tile's menu set its title, Aspect Ratio and,
  for a video, Repeating. The picture shows the choice at once. The title is used in the
  list, its order, the search, rules, messages, the Schedule and Select Media… of the Song
  Editor; the search still finds the file name too. The settings are for the file as an
  item of its own: a background keeps the settings of its slide. They are read when a file
  goes to Preview, Live or the Schedule, so what is already there stays as it is.
  Shift+F10 or the Menu key opens the menu of the focused tile.
- A video also has Start Position, End Position, Volume and Mute there (EW8-OBS-104). End
  Position shows the length of the file, which ffprobe reads when the dialog opens. A time
  is typed as `5`, `1:05` or `00:01:05.50`; the arrows and Up and Down add or take a second.
  The picture shows the frame at the end that was changed last. Reset is the whole video.
- Import takes several files at once (M2-06, 2026-12-29), from the file dialog or
  dropped from a file manager anywhere on the list. `media_files::MediaFiles` hands
  them one by one to the image or video worker, by extension, and keeps at most 4,096
  waiting. A file that is refused stops no other. The footer counts "Importing 3 of 12",
  then "Imported 11 of 12 files", and names the first four that were refused with the
  reason. Cancel ends the one in flight and drops the rest; those already stored stay.
  Files of only one kind open that kind's list. A folder is refused as an unknown type.
- Deleting (EW8-OBS-100): Delete in a row's right-click menu, or the Delete key. The
  library names what shows the file now (`Repository::media_users`: current songs and
  presentations, themes, and the items of the open schedule at their own revisions),
  and Yes waits for that answer. The file on Live and the logo in use are refused, also
  if the file goes live behind the dialog. What still names a deleted file shows black
  with the usual warning, and Locate… brings the file back.
- Song Editor Slide pane: Select Media… has Videos and Images categories
  (`media-videos`, `media-images`); it opens on the chosen media's category,
  else Videos (EW8-OBS-039 lists Videos first). A video fill shows its
  poster and name, Aspect Ratio and Repeating (EW8-OBS-032). Editor
  previews and theme thumbnails show the poster frame.
- Select Media… › Import… runs one import at a time on a background
  thread (a second one is refused with "Another import is still
  finishing"), shows "Importing NAME…" in the editor status line, and turns
  its row (`media-import`, AccessKit menu item) into Cancel import while a
  video copies; Cancel sets the flag the copy polls between 1 MiB chunks
  ("Import cancelled; nothing was added"). The import's guard
  (`format_pane::MediaImport`) cancels on drop, so closing the editor stops
  its copy. An image import is short and is only shown, not cancellable.

### Audio of video backgrounds (M2-04 feasible part)

- A background video with an audio stream (ffprobe reports one) gets an
  audio output in the renderer process; a silent video opens none. The
  playback thread opens it after the first-frame gate, so a slow device
  never delays a cue's acceptance.
- `media::audio::AudioDecoder` runs a second supervised FFmpeg child that
  decodes the first audio stream to interleaved `f32le` at the output's
  rate and channel count (`-vn -sn -dn -ac -ar`, `-stream_loop -1` before
  the input when Repeating), pushing into a bounded single-producer,
  single-consumer `SampleRing` (500 ms; the decoder waits for room, so a
  stalled output never grows memory). A failure leaves the video playing,
  silent, reported as "Sound failed".
- The output (`audience::audio::Output`) follows the video's media clock:
  the playback thread stores "playing" and the video position (in frames)
  in atomics; the output callback (`render`) uses only atomics and the ring
  (no lock, allocation or I/O) and keeps the consumed-frame count within
  40 ms of the video (`sync_step`: further behind skips ahead, further
  ahead plays silence). The video is the master clock. Pause and the end of
  a play-once video silence it; another place stops the old decode, empties the
  ring and decodes from there. Masks never mute it (best guess,
  EW8-OBS-006 unobserved; EW8-OBS-VP-13).
- Devices: on Windows the default output device through `cpal` 0.18.2
  (WASAPI shared mode, `f32` at the device's mix rate and channels), the
  stream kept on its own thread. Elsewhere, or when no device opens, a null
  output consumes the samples in real time, so the clock and the decoder
  behave the same; the report says so. No ALSA/PulseAudio/CoreAudio output
  is built (Linux and macOS are development targets here).
- Reports: wire kind 9 STATUS carries an audio byte (none, playing, no
  device, failed; docs/delivery.md). "No sound output" and "Sound failed; the video
  plays on silently" show as an amber dot on the speaker, with the words in its hint;
  the line for screen readers has them too.
- Volume and Mute (2026-12-29, EW8-OBS-099): a speaker (`output-mute`) and a slider
  (`output-volume`) beside Previous and Next, for any slide. A Live pane under 290 px
  keeps only the speaker. `playback::Level` goes to the renderer as a MEDIA action
  with a slot of its own in `Supervisor`, so moving the slider never replaces a Pause
  still to be sent. All outputs of the renderer read one atomic gain, so the next
  video starts at the same level. The callback reaches a new gain over one buffer; a
  jump would click. Gain is the square of the percentage (best guess).
- The level belongs to the run of Sela: turning Live off and on keeps it, a new start
  is at 100 % and not muted, so a forgotten Mute does not silence next Sunday. Moving
  the slider ends Mute. EW's rules for both are unobserved (PP-VP-07).
- Not done: volume per file and per background (EW8-OBS-032 Volume), fades, routing to a chosen
  device, audio-only items and background audio playlists, device unplug
  and sample-rate change handling beyond "Sound failed", resampling drift
  over hours, and any measured A/V offset on real speakers. None of the
  M2-04 qualification (actual speakers or capture measurement) has run.

### Measurements (this VM only)

Debug build, 4 vCPU cloud container, lavapipe software Vulkan, Xvfb,
`scripts/video-x11.py` on `:123`, 624x351 audience window, VP9 640x360
30 fps clip: Go Live to the first audience change 159-418 ms across runs
(capture polling included); while playing, the audience process used 48%
of one CPU and its FFmpeg child 7% (2 s sample), audience RSS 131 MiB.
With the clip's 440 Hz Opus tone (null output): audience 47%, picture
decoder 7.5%, sound decoder 0.5%, audience RSS 133 MiB.
Outside Sela, the pinned FFmpeg decodes a 1080p30 VP9 clip to RGBA at
about 140 frames/s on this VM. None of this is a frame pacing, GPU, 1080p60
or hardware claim (M2-08).

### Tests

- U: `background::tests` (video fill codec), `playback::tests` (clock,
  commands, clock text), `videos::tests` (names, list, fingerprint, verify,
  LRU, latest-wins worker; import, refusals, cancel and real posters with
  FFmpeg), `transport::tests` (video tag, MEDIA, STATUS, status slot),
  `media::decode::tests` (cover/stretch chains, `-stream_loop`),
  `media::audio::tests` (ring order and wrap across threads, sync steps,
  audio arguments, a real tone decoded at 440 Hz, a missing input fails),
  `audience::audio::tests` (silence while paused or flushed, skip ahead and
  wait, whole frames, a new gain without a jump, the null output's real-time rate),
  `schedule_file::tests` (version 6), fuzz strategies for video fills and the
  new frames.
- I: `tests/media_decode.rs` (`cover_and_stretch_fill_the_cue_extent_without_bars`,
  `looping_continues_past_the_end_with_increasing_timestamps`),
  `tests/output_process.rs` (`media_commands_need_a_scene_and_the_status_follows_the_live_scene`,
  `a_mask_is_applied_while_a_transport_command_awaits_its_receipt`,
  `a_new_volume_needs_no_video_and_never_replaces_a_transport_command`).
- R (real GPU adapter, lavapipe here; skipped without one unless
  `SELA_REQUIRE_GPU=1`): `audience::video::tests` (primed first frame, start,
  pause, play, restart, loop; shared playback; play once and end; failures
  before the first frame; going to a place while paused, playing and ended, behind
  the picture, and Stop; a tone's audio follows the clock, pauses, restarts and counts
  on from another place, a silent clip opens no output).
- GPUI: `tests::safety_lane::black_during_a_held_pause_is_lit_on_its_own_receipt`
  (M2-03 transport lane, fake renderer holding each transport receipt);
  `tests::video_assets` (5: preflight lists missing videos of masters
  and theme snapshots and Locate… restores them; locate refusals reach an
  Indonesian operator in Indonesian; Go Live on a missing video asks and
  Cancel keeps the scene; without FFmpeg Go Live asks before showing black;
  a full check queue holds a video Go Live until the check answers),
  `tests::video_playback` (10, the transport row's sound note; review
  round 1 added `a_video_replaced_or_deleted_after_it_played_is_caught_on_the_next_go_live`
  and `videos_list_posters_follow_the_rows_scrolled_into_view`, and the
  Media-tab rescan in `the_media_tab_lists_videos_by_name_and_imports_off_the_ui_thread`),
  `song_library::tests::select_media_videos_sets_a_repeating_video_fill_that_saves`,
  `song_library::tests::select_media_video_import_is_one_at_a_time_shown_and_cancellable`
  and `song_library::tests::a_cancelled_select_media_video_import_leaves_no_file`
  (real FFmpeg).
- N: `scripts/video-x11.py` (PASS on `:123`); `scripts/video-windows.py`
  passed on 2026-11-07 (row 33). See PP-VP-12/13 for GPU and audio checks.

### Open

- Audio qualification on real speakers (M2-04, PP-VP-13), volume
  (EW8-OBS-032 Volume), mute, fades, device routing, audio-only items.
- Seek and a position slider; a start position; videos as logo (SRC-10 "Set
  as Logo Background"); videos as schedule items of their own; the Videos
  list context menu (delete, rename, relink; the preflight report's Locate…
  already repairs videos).
- Resizing the audience or changing its margins begins a background video that
  repeats again (the new extent is a new playback). One that plays once goes on
  from its place, and one that is paused or has ended stays so.
- Next-cue preload, GPU memory budgets, hardware decode, 1080p60 and 4K
  pacing (M2-05, M2-08); the EasyWorship observations PP-VP-01..13.

## Native checks

- Linux: `python3 scripts/media-backend-x11.py --display :115` (attach to
  `python3 scripts/native_x11.py serve --display :115`): PASS. Run "with"
  (development copy accepted, no warning), "gpl" (`SELA_FFMPEG_DIR=/usr/bin`,
  Ubuntu's GPL build, plus `SELA_FFMPEG_NO_DEV_COPY=1`: warning, then Live
  output, Go Live and Ctrl+B on the real audience), "missing" and
  "narrow-id" (Indonesian GPL warning at 720x440: truncated inside the window,
  header buttons unchanged; hovering the warning and the output line shows
  each one's full text in a hint).
- Windows: `scripts/media-backend-windows.py` (adds the console-window check
  and runs `tests/media_decode.rs` on Windows, which exercises the Job
  Object) passed on 2026-11-07 for accepted and missing builds, including
  23 decoder tests. The GPL option was skipped. The pinned Windows
  download passed on 2026-10-30. PowerShell 7.4.6 on Linux covered download,
  reuse and usage errors. Verify the Windows PowerShell 5.1 cases separately
  (PP-MC-03).
- Narrow window: at 720x440 the Live output line and the warning truncate;
  hovering either shows its full text in a hint (`StatusHint`; GPUI test
  `hovering_truncated_status_items_shows_their_full_text`, x11 run
  "narrow-id").

## Open

- Windows: fetch-ffmpeg.ps1, media-backend-windows.py, the Job Object kill
  and `CREATE_NO_WINDOW` (VAL-MEDIA-030/031) on a real Windows machine.
- Mapped network and `subst` drives look local (`GetDriveTypeW` needed).
- Decoder memory limit inside the Job Object (`JOB_OBJECT_LIMIT_PROCESS_MEMORY`)
  is not set: untested limits could break legitimate decodes.
- Preload, audio, the format matrix on hardware, notices in the installer
  and an About screen (playback, the video background and the Go Live gate
  are in "Video backgrounds and playback").
