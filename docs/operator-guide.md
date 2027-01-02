# Sela operator guide and recovery runbook

This guide is for volunteers who run a church service with Sela on Windows.
It covers daily use, then what to do when something goes wrong.

> **Sela is a technical preview. None of it is qualified for a real service
> yet.** Hold a full rehearsal before you rely on it: the same computer, the
> same projector, the same schedule and the same media. Keep another way to
> show the words ready. This guide makes no promise about speed or about any
> particular hardware.

Sela aims to follow EasyWorship's layout, but many rules are still Sela's own
best guess and may change. This guide describes Sela only. It does not claim
that any behavior matches EasyWorship.

Three words used below. The **profile** is the folder that holds your songs,
media, schedules and settings; the default is `%LOCALAPPDATA%\sela`. The
**audience output** is the full-screen picture on the projector. **Focus** is
where the keyboard is working now; the focused control has a pale blue
background.

## Install and first run

There is no public download yet. The installer is built locally and is not
signed. Get `Sela-<version>-win64-setup.exe` from the person who looks after
Sela at your church.

1. Run the installer. Windows may warn you because the file is not signed.
2. Follow the wizard. It needs no administrator rights. The default folder is
   `%LOCALAPPDATA%\Programs\Sela`. The Start menu entry is always added. The
   desktop shortcut is optional.
3. On the last page, choose to start Sela, or start it from the Start menu.

A console window opens with Sela and shows its log. Leave it open.

On first start the title bar says `Sela — Technical preview` and Songs is
empty. To change the language, open **Edit › Options...**, stay on **Main
Output** and **General**, choose under **Language** and press **OK**.

Only one Sela can use a profile at a time. A second copy shows **Sela is
already running** and closes without changing anything. Switch to the first
window.

To upgrade, back up first, then run the newer installer. It reuses your
profile. Upgrades are not qualified yet. To uninstall, use Windows Settings,
Apps. The uninstaller never deletes your profile, schedules or backups.

## The main window

| Area | What it is |
| --- | --- |
| Menu bar | **File**, **Edit**, **Live**, **Profiles**, **View**, **Help** |
| Toolbar, left | **New ▾**, **Open**, **Save** |
| Toolbar, right | **Go Live**, **Logo**, **Black**, **Clear**, **Live ○ Off** |
| **Schedule** pane | The running order, with **Up**, **Down**, **Remove** |
| **Preview** pane | Slides of the selected item. The audience never sees it |
| **Live** pane | What is on the audience output, with **‹ Previous**, **Next ›** |
| **Resources** | Tabs **Songs**, **Scriptures**, **Media**, **Presentations**, **Themes**. At the right of the tabs: **Quit · Ctrl+Q**, **Reset layout**, warnings, and an arrow that folds the area away |

Drag the thin lines between panes to resize them. **Reset layout** restores
the sizes. Sela remembers the layout and the window position.

**Slides or text.** A small slide in Preview or Live looks like the audience
output: same font, size, place, background and shape. Press **Text** in the
header of the pane to read the words instead: each slide has its Verse or Chorus
label in a colored bar above its text. Press **Slides** to go back. Each pane keeps its own choice. Clicks and keys work the same in
both. A line too long for the pane ends in "…"; the slide itself is complete.

**Three views.** Choose one in the **View** menu. Sela starts in it again:

| View | Good for |
| --- | --- |
| **Preview and Live** | Checking slides in one pane while the other is live |
| **Preview and Live Combined** | One large pane. Select an item to see it, then **click a slide to send it** |
| **Live with Resource Preview** | Trying songs and themes at the lower right while Live stays large. **+** adds, **▶** goes live |

> In **Preview and Live Combined** one click on a slide reaches the audience. The title of the
> pane says **Preview** while its item is not live yet.

To run the whole schedule from one list, choose **Preview and Live Combined**, press the view
button above the Schedule and choose **Contiguous**. `Right` then goes on to the next item.

**Dark.** **View › Interface Color › Dark** makes all windows of Sela dark. The audience and
the stage do not change.

Some controls are shown but not built yet. They are grey and do nothing:
**Web** and **Remote** in the toolbar (hidden in a narrow window) and the grey sections and tabs in **Options**. There is no remote control.

| Menu | Rows that work | Grey rows |
| --- | --- | --- |
| **File** | **Song...**, **Schedule**, **Open Schedule**, **Open Recent** list, **Save Schedule**, **Save Schedule As...**, **Export Standalone Schedule...**, **Close Schedule**, **Songs…**, **Song Folder…**, **EasyWorship Library…**, **Exit** | **Reports and Printing ▸** |
| **Edit** | **Cut**, **Copy**, **Paste**, **Delete**, **Select All**, **Options...** | |
| **Live** | **Go Live**, **Show Logo on Live Output**, **Black on Live Output**, **Clear Text on Live Output**, **Show Live Output**, **Show Stage Output**, **Stage Message…**, **Go Back** | |
| **Profiles** | One row per profile, **Profiles Manager...**, **Back Up Profile...**, **Restore Profile...**; under **Utilities ▸**: **Reset Songs to Default Theme**, **Rebuild Search Keys**, **Clear Thumbnail Cache** | **Add/Remove Demo Data...** |
| **View** | **Preview and Live**, **Preview and Live Combined**, **Live with Resource Preview**, **Interface Color ▸**, **Preview as Text**, **Live as Text** | |
| **Help** | **Troubleshooting Logs ▸**, **About Sela...** | **Sela Help**, **Show Getting Started...**, **Check for Updates...**, **Background Helper** |

Some rows depend on the moment. **Show Logo on Live Output** needs a logo.
**Export Standalone Schedule...** needs schedule items. **Open Recent** needs a
schedule saved or opened before. The stage rows need Foldback. **Go Back** needs a
presentation that something else took the place of.

## Display setup

A service needs a second display. With one monitor, see
[One monitor](#one-monitor).

1. Connect the projector and set Windows to extend the desktop, not duplicate
   it.
2. Open **Edit › Options...** and stay on **Main Output** and **General**.
3. Under **Output monitor**, keep **Default (first non-primary monitor)** or
   choose a monitor. Avoid a row marked primary: the output would cover your
   operator window.
4. Press **OK**.
5. Press **Live ○ Off** in the toolbar. The Live pane shows "Starting live
   output…", then "Live output" with the size. The button says **Live ● On**.

To have step 5 done for you, tick **Show live screen on startup** under
**Advanced** in Options.

The output starts empty. Nothing shows until you go live. If Live output is on
when you change the monitor, Sela restarts the output, so go live again. If a
saved monitor is missing, the status row says so and Sela uses the first
non-primary monitor.

### When the picture does not fit the screen

Both are under **Main Output** and **General** in Options.

If the projector or TV cuts off the edges, type how many pixels to leave free
under **Screen margins**. Press **OK**: Live output stays on, and the slide
becomes smaller with black around it. A background video that repeats begins
again, so do this before the service.

If the output should cover only part of a screen, or several screens, choose
**Custom Position** under **Output monitor** and type **Left**, **Top**,
**Width** and **Height**. They count from the top left of the main monitor, so a
second monitor to the right of a 1920 pixels wide one starts at 1920. Sela
restarts the output, so go live again.

### One monitor

With one monitor, or with a projector that duplicates it, the output shares the
screen with Sela.

1. Press **Live ○ Off**. Nothing covers Sela yet. The Live pane shows
   "Ctrl+Space: output on this monitor".
2. Press `Ctrl+Space`. The output covers the whole screen.
3. Press `Ctrl+Space` again to return to Sela.

The keys keep working while the output is in front: slides, **Black**,
**Clear**, **Logo**. So does everything else you type, and you do not see it, so
return to Sela before you search or edit. A click on the output does nothing. If
the output hangs in front, press `Ctrl+Space`: it is closed after three seconds.
If `Ctrl+Space` does nothing, another program has the keyboard: press `Alt+Tab`
to return to Sela first. If Sela itself hangs, end it in the Windows Task Manager
(`Ctrl+Shift+Esc`); the output closes with it.

If you connect a projector later, turn Live off and on: the output then opens
there, or has the right size if the projector duplicates the monitor. If "Ctrl+Space: output on this monitor" appears although a projector is
connected, Windows does not extend the desktop to it.

**Main Output › General** ends with **Default Font**, for words that have no font
from their slide, their theme or the Song Font. Songs and Bible verses use it.

**Main Output › Song** begins with **Song Layout**:

- **Song Font** is for songs only and comes before the Default Font. What a theme
  or a slide says itself still comes first.
- **Show Verse/Chorus Label** writes the label of a slide, such as "Verse 1", above
  its words. **Label Font** sets its font, color and underline, and its size beside
  the words. A long part that Sela splits has its label on the first slide only.

Each button opens its choices under it: font, size, color, style, outline, shadow,
margins and capitals. **Automatic** says nothing, so the next font in line is used. **Reset**
makes all of them automatic again; the label stays underlined. Preview changes with
**OK**. Press **Go Live** to send the new look; until then Live stays as it is.
The editors do not show these fonts.

**Main Output › Presentations** has **Title Font**, **Subtitle Font** and **Content
Font**, for the boxes of a presentation. Content Font is also for Scripture boxes.
What you changed in a slide, its Masters or its theme stays. The Default Font is
used after them, without its size, vertical place and margins. A text box that you
added yourself keeps its own look.

The tab **Format** sets **Capitals**: as written, the first letter of each line, or
all letters. In Song Font you can also tick **Capitalize the first letter of these
words** and type words such as Tuhan, Yesus, Mu, with commas between them. Only
what is shown changes, not the song. Bible text follows Capitals of the Default Font
and never the list of words.

**Word wrap** in the same tab breaks a long line in two, so the letters can be larger. It is
off at first. The song keeps its lines, and Bible text is always wrapped.

**Position** makes the words Superscript or Subscript, and **Opacity** lets the background be
seen through them. Under **Outline**, **Outer** is around the letters, **Inner** inside them and
**Center** half and half; **Join** sets the corners: Round, Bevel (cut) or Miter (sharp).

Choose a fixed size with care: a song with too many lines for it cannot go live,
as with a fixed size in a theme.

**Main Output › Song** also holds **Copyright Info**. **Display Copyright
Information** draws the strip under songs that have copyright text. **Show on
first displayed slide only** limits it to one slide. **License Info** adds your
license text, such as a CCLI license number, as a further line. **Copyright Font**
sets the font of the strip; it is never larger than 72. Changes apply
from the next slide sent to Live.

**Main Output › Alerts** sets the look of [alerts](#alerts).

## Songs and importing

Click a song in **Songs** to see it in **Preview**.

> **Careful:** a double-click on a Songs row sends the song straight to Live
> when Live output is on: the slide chosen in Preview if the song is already
> there, else the first one.

| Task | How |
| --- | --- |
| Search | Type at least two characters in the box under the list. It looks in titles, lyrics, slide labels, authors, copyright, license, administrator and song number. `Esc` clears it |
| Select several | Ctrl+click, Shift+click, or `Ctrl+A` in the list |
| New song | **+ New Song**, or **New Song** in the **New ▾** menu |
| Other actions | Right-click a row, or press `Shift+F10`, for **New Song…**, **Edit Song…**, **Delete**, **Update items in Schedule**, **Sort by ▸**, **Refresh** |
| Delete | Answer **Yes** or **No**. Schedules that use the song keep their copy and Live does not change |

**Collections.** The tree beside the list groups songs, for example by season.
A song can be in several collections, and stays in **All Songs**.

| Task | How |
| --- | --- |
| New collection or folder | **+** under the tree. A folder holds collections and other folders, and shows all their songs |
| Put songs in | Select them in the list and drag them onto the collection |
| Take a song out | Open the collection, select the song, press `Delete`. It stays in the library unless you check **Permanently delete from the library** |
| Fill by rules | Double-click the collection and turn on **Match**, for example **Words** contains "Christmas". New songs that match join by themselves |
| Rename or delete | Right-click the row. Deleting a folder deletes the collections in it, never the songs |
| Search inside | Select the collection, then type in the search box |

To import files, open **File** and use a row under **Import**: **Songs…** for
files, **Song Folder…** for folders (three levels deep). Sela reads OpenLyrics,
OpenSong and ChordPro. One import holds at most 500 files. Each must be UTF-8
text under 1 MiB. Chords are removed.

1. Choose the files. The **Import Songs** dialog lists each one. Nothing is
   saved yet.
2. Read the warnings on each row and the summary line.
3. For each row choose **Import**, **Skip**, **Import as copy** or **Replace**.
   **All duplicates** sets one choice on every duplicate.
4. Press **Import (n)**, or **Cancel** to leave without changes.

**Replace** drops that song's slide formatting and backgrounds, and the file's
order replaces its arrangements. Schedules keep their copy. An import never
touches Live. Finish or cancel an import before you quit.

To import from EasyWorship, close EasyWorship, choose **EasyWorship Library…**
and pick the EasyWorship folder, its Default profile folder, or the folder that
holds `Songs.db` and `SongWords.db`. Then review as above. Sela works on a
private copy and does not change your EasyWorship files. It takes 500 songs per
run, so run it again for the rest. It has only been tested on made-up
libraries, so check a sample of songs. Sela does not read EasyWorship schedules
or packages.

## Song editor basics

**Edit Song…** and **+ New Song** open the editor in its own window. The title
field is at the top left.

| Part | What it does |
| --- | --- |
| **Words** | One row per slide, with a label cell (Verse 1, Chorus) and a lyrics cell. `Enter` starts a new line. `Ctrl+Enter` splits the slide at the cursor. `Backspace` at the start of an unlabeled slide joins it to the one before. **+** adds a slide. **−** removes one, unless an arrangement uses it |
| **Slides** | Thumbnails of each slide |
| **Arrangement** | The order slides play in: **New**, **Add slide**, **Move up**, **Move down**, **Remove**, **Make active**, **Next arrangement**. The first arrangement is the active one |
| **Inspector** | **Authors**, **Copyright**, **License identifier**, **Administrator**, **Song number (CCLI)** |
| **Library** | Saved songs, with **Duplicate**, **Delete**, **Discard edits** |
| **Format** | A pane with **Text** and **Slide** tabs for font, size, color, alignment, outline, shadow and background. A change applies to the current slide |

`Ctrl+A` in Words selects every slide, so a format change applies to all of
them. Typing then replaces the whole song. **Undo** brings it back. The right
side shows the slide as the audience would see it. A section too long for one
slide is split, and the footer says how many slides it makes.

**Apply** (or `Ctrl+S`) saves and stays open. **OK** saves and closes.
**Cancel** closes. With unsaved edits it asks "Save changes before closing?"
with **Yes**, **No** and **Cancel**.

> **Answer that prompt straight away.** While it is open the main window
> ignores all input, including Black and the other safety controls.

**Text**, **Scripture**, **Shape** and **Media** in the toolbar put things on a slide
([how](#put-text-boxes-verses-shapes-pictures-and-videos-on-a-slide)). **Animate** and
**Presentation** are not built. The tick box "Apply changes to items in
schedule" does nothing yet. Use **Update items in Schedule** instead.

## Schedule

| Task | How |
| --- | --- |
| Add | Select songs and press **Add to Schedule**, or drag them onto the pane. A song dropped on a row goes before it. A schedule holds at most 32 items |
| Select | Click a row, or use `Up` and `Down`. Ctrl+click and Shift+click select several. Preview follows. The audience output does not change |
| Reorder | Drag rows, or use **Up** and **Down**. `Esc` cancels a drag |
| Move by one | Right-click a row and choose **Move Item Up** or **Move Item Down** |
| Copy | Right-click a row and choose **Duplicate Item**. Or use **Copy** or **Cut** in the **Edit** menu, select another row and press `Ctrl+V`: the items go after it |
| Name or note | Right-click a row and choose **Edit Title...** or **Edit Note...**. The note stands under the title. Both are for you: the audience sees neither. Empty the title to get the song's own back |
| Change the words for this service only | Right-click a row and choose **Edit Item...**. For Bible verses, pick a verse and type its words; the Bible stays as it is. The library song and other copies in the schedule stay as they are. A slide that is live changes with the next **Go Live**. Scripture cannot be edited this way yet |
| Change the background | Drop an image or a video from **Media** on the middle of a song's row, or on one slide in Preview. Only this item changes. With `Ctrl` held it becomes a slide after the words |
| Change the look | Drop a theme from **Themes** on a row, or on one slide in Preview |
| Get later corrections of the library song | An item whose words, background or slides you changed here is a song of its own: **Update items in Schedule** passes it by. Use **Check Schedule for changes…** and choose **Update Schedule** for it. An item that only follows another theme is still updated |
| See and use its slides | Press the arrow of a row, or `Right`. A click shows a slide in Preview, a double-click sends it live. Drop an image, a video or a theme on one slide to change only that one |
| Larger or smaller pictures | The view button above the list, or right-click and **View** |
| Add from a file | The **⋯** button above the list, then **Add Item**: the items of another schedule, an empty presentation, PowerPoint or media |
| Make a presentation with words | **New ▾**, then **New Presentation**. See [Presentations](#presentations) |
| Make one of pictures and videos | Drop an image or a video from **Media** on the middle of a row with one. Or select several such rows, right-click and choose **Combine into Presentation**. Dragging a row onto another with `Ctrl` held does the same. See [playlists](#play-images-and-videos-one-after-another) |
| Remove | **Remove**, or right-click and choose **Remove From Schedule**. Sela asks first, with **Remove** and **Keep** |
| Save | **Save** or `Ctrl+S`. The first save asks for a name. The default folder is `Schedules` in the profile. **Save Schedule As...** switches to the new file |
| Open | **Open**, `Ctrl+O` or **Open Recent**. With unsaved changes Sela asks first, with **Save**, **Don't Save**, **Cancel** |
| Start empty | **Close Schedule**, or **New Schedule** in the **New ▾** menu |

> **Careful:** `Ctrl+Delete` removes the selected items without asking. `Ctrl+C`
> on a row is **Clear**, not Copy: it takes the words off the screen.

The pane shows "Unsaved" until you save. Removing the live item does not change
the audience output. The Live pane then says "Live item is no longer in the
schedule".

**Files need attention.** When you open a schedule, Sela checks its images,
videos, fonts and logo. If something is wrong this dialog opens. **Locate…**
points at the original file, and Sela accepts only the exact same file.
**Close** leaves the dialog. **Review files** in the Schedule pane reopens it.

**Update items.** A schedule item keeps the song as it was when you added it.
Editing the song later does not change the schedule. To bring edits in:

1. Right-click any row in **Songs**.
2. Choose **Update items in Schedule**.
3. Review the old and new text, then press **Update** or **Cancel**.

If nothing changed, Sela says "Schedule items are up to date". Live keeps its
slide until the next Go Live.

**Check Schedule for changes.** This is for a schedule from another computer, and for
words you changed with **Edit Item...** that the library should keep. Right-click a row
and choose **Check Schedule for changes…**. Sela also opens it by itself when a schedule
you open has songs that differ from your library. While something is live it only says so
under the Schedule. For each item choose:

- **Add to Library** or **Replace in Library**: the library gets the item's version.
- **Update Schedule**: the item gets the library's version.
- **Do Nothing**: both stay as they are.

**Compare** shows both versions side by side; a dot marks the slides that differ. Then
press **Import**. With **Import only lyrics for songs** the library keeps its own title,
authors, backgrounds and fonts. Live keeps its slide until the next Go Live.

When the row says "The library has another ...", the two only share a title. Choose
**Replace in Library** only if they are the same song.

**Arrangements.** When the selected item's song has several arrangements,
Preview shows an "Arrangement" button with the name. Each press moves this item
to the next one. Other items and Live do not change.

## Themes

A theme sets the font, text color, margins, background and whether the
copyright strip shows. A slide's own settings win over the theme. In the
**Themes** tab, select a theme and use the buttons at the bottom:

| Button | What it does |
| --- | --- |
| **New Theme**, **Edit…** | Open the Theme Editor: the Format pane, margins, **Reset Look**, **Apply**, **OK**, **Cancel** |
| **Duplicate** | Copy a theme. **Default (built-in)** cannot be edited or deleted, so duplicate it to make your own |
| **Delete** | Becomes **Confirm Delete**. Press again to delete |
| **Set as Default** | Use it for songs, scriptures or presentations with no theme of their own |
| **Apply to Song** | Style the songs selected in the **Songs** tab, or the song or presentation in Preview |
| **Apply to Item** | Style the selected schedule items |
| **Item: Song Theme** | Return selected items to their song's theme. A presentation that had a theme of its own before **Apply to Item** does not get that one back: choose it again, or add the presentation once more |

To try a theme, select a song or a schedule item and double-click the theme: Preview
shows it at once. A schedule item keeps it. A song from the library only wears it until you
select something else; **Go Live** and **Add to Schedule** use it as you see it.

Rows show warnings such as a missing font or low contrast. A theme action never
changes Live. The new look appears at the next Go Live.

Songs, scriptures and presentations each have themes of their own: choose the kind at the left
of the list. **Set as Default** then dresses every Bible verse, or every new presentation, that
has no look of its own. What is already in the schedule keeps the look it has. To change
verses for one service, drop a theme or a picture on them in the [Schedule](#schedule), or on
one of their slides.

To make a theme from a picture or a video, right-click it in **Media** and choose **Copy to
Song Theme**, **Copy to Scripture Theme** or **Copy to Presentation Theme**.

## Scriptures

How verses look on the output is set in **Edit > Options > Main Output > Scripture**:
verse numbers, the reference and its place, a slide for each verse, and the smallest
letters before Sela begins another slide. Raise that size for fewer and larger lines.
The words, the verse numbers and the reference each have a font, a style and a color
there; numbers and reference also have a size beside the words. A scripture theme with a
font or color of its own keeps it for the words.
What is on the output stays until the next **Go Live**.

If you never show verses, clear **Enable support for displaying scriptures** at the top of
that page: the **Scriptures** tab goes away. Verses already in a schedule still work.

The first time you open the tab it shows "Preparing Bibles…". KJV and WEB are
included. Pick a translation in the left column.

1. Keep **Reference** and type a reference such as `John 3:16-18`, or choose
   **Keyword** and type at least two characters.
2. While you type a book name, `Tab` takes the first suggestion. `Esc` clears
   the box.
3. Click a verse. Shift+click selects a range. Ctrl+click adds or removes one
   verse. In the list, `Up`, `Down`, `Shift+Up`, `Shift+Down`, `Home`, `End`
   and `Ctrl+A` also work.
4. The selection appears in Preview. Press **Go Live**, or `Page Down` from the
   list, or double-click a verse.
5. To keep it for later, press **Add to Schedule**.

These forms work: `John 3`, `John 3-4`, `John 3:16`, `John 3:16-18`,
`John 3:16-4:2`, `John 3 16 18`, `1 Cor 13:4`. These do not: `John 3:16,18`,
`I Corinthians 13`. In **Keyword**, words in quotes are searched as one phrase. For a one-chapter book, write `Jude 1:5`.

Each slide shows its reference and translation at the bottom. A schedule item
keeps its verses even if the translation file later changes. **Import Bible…**
reads one OSIS, USFX or Zefania XML file. Sela marks an imported translation as
restricted, because it cannot know the rights.

The short name of a translation stands beside its verses, as in "John 3:16 (TB)". To
change that of an imported one, right-click it and choose **Short Name…**. Items
already in the schedule keep the old name; add them again to change it.

## Media: images and videos

The **Media** tab has **Videos** and **Images** in its left column. Files are
copied into the profile. Originals stay where they are.

- **Import image…** and **Import video…** add files. Choose as many as you like, or
  drop them on the list from a file manager. Images are PNG or JPEG. A photo that is
  too big is shrunk to fit the output. Sela checks that it can play each video.
- The footer counts the files and names any that could not be added, with the reason.
- **Cancel** stops an import. Files that are already in stay.
- **Use As Logo Background**, or a right-click on an image, sets the logo.

| Task | How |
| --- | --- |
| Preview | Click a picture, or move with the arrow keys |
| Go live | Double-click a picture, or use **Go Live** after a click |
| Add to the schedule | Press **Add to Schedule**, or drag the picture onto the Schedule pane |
| Find a file | Type part of its name in the field under the pictures |

The pictures in the list are cut to one shape. On Live the whole picture shows, with black around it if its shape differs from the
screen's. A video plays once and stays on its last frame. **Go Live** again plays it
from the start.

**Collections.** The tree under **Videos** and **Images** groups files, as in
[Songs](#songs-and-importing). One collection can hold images and videos.

| Task | How |
| --- | --- |
| New collection or folder | **+** under the tree |
| Put a file in | Drag its picture from **Images** or **Videos** onto the collection |
| Take a file out | Open the collection, select the file, press `Delete`. The file stays in the profile |
| Fill by rules | Double-click the collection and turn on **Match**, for example **Title** contains "Christmas". **In these media types** limits it to images or videos |

To delete a file, open **Images** or **Videos**, right-click it and choose **Delete**, or
press `Delete`. Sela first
tells you which songs, presentations and themes show it, and whether the open schedule
does. Afterwards a background is black in its place, and a picture on a slide is left out. The file that is live and the logo cannot be deleted.
**Open File Location** shows the file in its folder. **Refresh** reads the folder again.

To give a file its own name, right-click it, choose **Edit Image Properties…** or **Edit
Video Properties…** and type a **Title**. The file on the disk keeps its name. The same
window sets how it is shown when you send it live from here:

| Setting | What it does |
| --- | --- |
| **Aspect Ratio** | **Maintain** shows the whole picture, **Zoom** fills the screen and cuts the edges, **Stretch** fills it and distorts |
| **Repeating** | **On** plays a video again and again. **Off** plays it once |
| **Start Position**, **End Position** | Only this part of a video plays. Type a time, such as `1:05`, or use the arrows. The picture shows that place. **Reset** is the whole video |
| **Volume**, **Mute** | How loud this video is. The volume under Live still changes everything |

What is live or in the schedule stays as it was. Add the file again to use the new settings.

To use a file behind the words of a song for one service, drop it on the song in the
[Schedule](#schedule). To keep it with the song in the library, follow the steps
below. A theme has the same background controls.

1. In the Song Editor, press **Format** and open the **Slide** tab.
2. In **BACKGROUND**, open the fill menu and choose **Media Fill**. **Color
   Fill** and **None** are there too. **Master** follows the song master.
3. Press **Select Media…**, pick **Videos** or **Images**, and choose a file.
   **Import…** adds a new one.
4. Set **Aspect Ratio** to **Maintain**, **Stretch** or **Zoom**. For a video,
   set **Repeating**.

**Edit Slide Layouts** sets a background for the whole song.

### Put text boxes, verses, shapes, pictures and videos on a slide

1. In the Song Editor press **Text** for a text box and type its words, or press **Shape**
   and choose one from the list. Type in the list to search it. For a picture or a video press
   **Media**, pick **Images** or **Videos** and choose a file, or **Import…** a new one. A slide
   can have one video, besides a video behind it.
   For Bible verses press **Scripture**, choose the translation at the left and type a reference
   such as John 3:16-18, or words to look for. `Shift` and `Ctrl` select several verses. `Enter` or
   a double-click adds them as a text box, or drag them onto the slide.
2. Drag it to its place. The eight handles change its size, the round one turns it, and the
   yellow point, on some shapes, changes the form. Hold `Shift` to keep a drag straight, the
   proportions, or steps of 15 degrees.
3. In the Format pane, **Style** has the fill, border, shadow, reflection and opacity, **Text**
   the font, and **Arrange** the order, the place and size in numbers, and **Lock**. A picture
   or a video has **Media** instead of **Text**: there you replace the file or set its **Aspect
   Ratio**, and for a video **Repeating** and **Volume**. A video begins when its slide goes live.
4. Double-click an element to change its words. Press `Esc` when you are done.

To put a shape, a picture or a video behind the words of the song, choose **Arrange**, then **Back**. **Clear** hides
the elements together with the words. **Edit Slide Layouts** cannot have elements yet.

### Put a logo or a text on every slide

1. In the **Themes** tab press **New Theme**, or choose a theme and press **Edit…**.
2. Press **Text**, **Shape**, **Scripture** or **Media**, as on a slide, and drag the element to
   its place. For a video that should go on from slide to slide, turn **Repeating** on.
3. Press **OK**. Every song and every Bible verse with this theme has it, from the next Go Live on.
   Items that are already in the Schedule keep the theme as it was: drop it on them again. That
   takes away what their slides had of their own, also the choice below.

One slide can do without it: open the song in the Song Editor, choose the slide, press **Format**,
open the **Slide** tab and turn off **Text boxes, shapes and media**.

### Play images and videos one after another

Use this for announcements before the service, or a row of videos.

1. Add the images and videos to the Schedule.
2. Select them with Ctrl+click, right-click and choose **Combine into Presentation**. They
   become one item, and its window opens. **Edit Item…** in the same menu opens it
   again later.
3. Choose a slide, then how it advances:

| **Advance** | What happens |
| --- | --- |
| **On Click** | The slide stays until you go to another one |
| **Automatic** | A video plays to its end, then the next slide follows after the delay. An image stays for the delay |
| **Fixed Duration** | The next slide follows after the delay, even if the video still plays |

4. **Use for All Images** or **Use for All Videos** gives the others the same time.
5. Turn on **Loop Presentation** to start again after the last slide, until you send
   something else live. **Loop Slide** keeps one slide on until you go to another; its video plays
   again and again.
6. Press **OK**, then **Go Live** as usual.

A slide always stays at least one second, unless a video ends sooner. You can still press **Next ›** and
**‹ Previous**, or click a slide; its time starts from there. Black, Clear and Logo do not
stop the time. A file that cannot be shown is skipped after a second.

To add one more file later, drag it from **Media** onto the item or onto Preview. What is
live keeps the slides it has until the next **Go Live**.

### Video and sound on Live

- Preview shows a video's first frame. Only Live plays it.
- While a video plays, a row under the Live pane has buttons for **Pause** or
  **Play** and **Restart**, and shows where the video is. Rest the pointer on a button
  to see its name.
- A video of its own, from the Media tab, also has **Stop**, a slider and the time
  left. Drag the slider and let go: the audience sees the new place only then. A
  paused video stays paused. **Stop** goes back to the first picture and waits.
- **Next ›** to a slide with the same video keeps it playing. A slide with
  another background stops it.
- Sound goes to the Windows default output device. The speaker and the slider beside
  **‹ Previous** set how loud videos play; click the speaker to mute. In a narrow
  window only the speaker is left. Sela starts at full volume each time. It has no
  audio-only items. Sound has not been checked on real speakers.
- An amber dot on the speaker means the video has sound that nobody hears. Rest the
  pointer on it to read why.
- Black, Clear and Logo do not stop a video or its sound. Press **Pause** or the
  speaker for silence.

## Presentations

The **Presentations** tab holds presentations you write in Sela, and PowerPoint files as still
pictures of their slides.

### Write one

1. Press **New…** in the tab, or choose **New Presentation** in **New ▾**. Give it a title.
2. Type the title and the subtitle of the first slide in **Words**. `Down` goes to the next field.
3. Press **+**, or `Ctrl+Enter`, for another slide with a title and content.
4. To change what a slide has room for, choose **Theme ▾**: **Title**, **Title & Content**,
   **Content Only**, **Blank** or **Scripture**. The words stay.
5. On a **Scripture** slide, double-click the box, find the verses and press Enter.
6. Press **OK**. It is in the tab.

**Text**, **Scripture**, **Shape**, **Media** and **Format** work as in the Song Editor: move a box by
dragging it, and style the chosen one in **Format**. An empty box is not on the screen. Words in a
text box you add with **Text** are only on the slide, not in **Words** and not on the stage display.

To give all slides another look, choose **Theme ▾** and press a theme under **More Themes**. The
presentation keeps that theme, also when you change the theme later. A new presentation starts with
the default theme for presentations. To make one, choose **Presentations** in the **Themes** tab and
press **New Theme**: its title and content each have a look and a place of their own.

**Apply to Song** and **Apply to Item** in the **Themes** tab give a presentation another theme too. What
you changed under **Masters** goes with the old theme, unless that was **Default (built-in)**.

To change something for all slides of this presentation only, open **Masters**, beside **Slides**. The **Master** is for the
whole presentation, and each one below it is for the slides of one kind. Choose one, then set its
background, style or move its boxes, or add a logo. The slides follow, except in what you changed
on a slide itself.

To let slides go on by themselves, press **Animate**, choose **Fixed Duration** and type the time in
**Delay**. **Use for All Slides** gives the others the same time; on the **Master** it is for every slide
that has no time of its own. For announcements before the service, also press **Presentation** and
turn on **Loop Presentation**. A slide with **Loop Slide** stays until you go to another one. All of
this works for songs too: `Ctrl+A` in **Words** selects all slides.

To change one, select it and press **Edit…**, or right-click it and choose **Edit
Presentation…**. The Schedule keeps the version it had: use **Update items in Schedule**. For one service only, choose **Edit
Item…** in the Schedule.

### Import from PowerPoint

Importing needs Microsoft PowerPoint on this computer. Showing does not:
once imported, the slides live in your profile.

> **What you lose:** animations, transitions, video and audio. Everything on a
> slide appears at once, and a video shows only its poster picture. Check the
> deck at your rehearsal.

1. Save the deck in PowerPoint first. The import reads the saved file.
2. In the tab, press **Import…** and choose a `.pptx`, `.ppsx`, `.ppt` or `.pps`
   file. PowerPoint works unseen. This can take a while.
3. Read the review. It gives the slide count and how many slides lose their
   animations or their video or audio. Hidden slides are left out.
4. Press **Import**, or **Cancel** to leave without changes.

A deck can show up to 128 slides, and a password-protected file is refused.
Sela will not quit during an import: press **Cancel** first.

| Task | How |
| --- | --- |
| Preview | Click a row |
| Go live | Double-click a row, or use **Go Live** after a click |
| Add to the schedule | Press **Add to Schedule**, or drag the row onto the Schedule pane |
| Remove | Press **Delete**, then **Yes**. Schedules that use the deck keep it |

Step through one like a song, with **Next ›** and **‹ Previous**. The stage
display shows the words of a slide you wrote. Of a PowerPoint slide it shows the name and slide
number, but not the picture. The pictures of a PowerPoint file cannot be edited: change it in
PowerPoint and import it again. **Edit…** can put text and shapes on them.

## Going live

1. Press **Live ○ Off** and wait for "Live output" and the size in the status
   row.
2. Select an item. Click a Preview slide to choose where to start.
3. Press **Go Live** or `Page Down`.

You can also double-click a Preview slide, a Songs row or a schedule item, or
choose **Live › Go Live**. If Live output is off, Sela says "Turn on
Live output first". `Page Down` in the Songs list moves in the list and does
not go live. Keyboard focus then moves to the Live pane, except after a
double-click on a Preview slide.

**The Schedule moves on by itself.** When a schedule item goes live, the next
one is selected and shown in Preview, so `Page Down` again sends it. The last
item stays selected. Sending a library song or double-clicking a Preview slide
does not move the Schedule.

To keep the Schedule on the item you sent, open **Edit › Options...**, choose
**Advanced** and clear **Advance Schedule after Go Live is pressed**. `Page Down`
then sends the same item again until you pick another one.

| Do this | To |
| --- | --- |
| **Next ›**, **‹ Previous**, `Right`, `Left` | Step one slide. They stop at the ends of the item |
| Click a Live slide | Send that slide |
| `Home`, `End` | Send the first or last slide of the live item |
| `N` or `Space`, `P` or `Backspace` with focus in the Live pane | Step one slide forward, or back |
| `Page Down` | Send what Preview shows: the next schedule item, unless you picked something else or turned the advance off |
| `Page Up` with focus in the Live pane | Send the schedule item before the live one, from its first slide |
| A label key, such as `V` `2` `Enter` | Jump to that slide (see "Keyboard reference") |
| `Down`, `Up` | Pick the next item for Preview. Live does not change |

> **Watch your focus.** `Left`, `Right`, `Home` and `End` do not move Live while
> focus is on a Songs or Schedule row or a Preview slide. Press **Next ›** or click a Live slide.

**Leave a presentation and come back.** When you send a scripture or a song while a
presentation is live, a **Go Back** button appears at the top of Live. It returns to the slide
you left. **Live › Go Back** does the same.

**Trust the Live pane.** It shows what the output has confirmed:

- A red border on a slide and `● Live` on the schedule row mean the output
  confirmed it. The border moves when the audience sees the new slide, so while
  a slide is on its way the border stays on the old one.
- "✕ Failed: the slide was not applied" means the audience keeps what it had.

Editing a song or theme never changes Live. The new version shows at the next
Go Live. **Normalize text size across slides** in the Songs footer uses one
text size for the whole item. It applies to Live at once and resets when Sela
restarts.

### Choose how slides change

Slides blend into each other in half a second. To change that, open **Edit ›
Options...**, choose **Main Output** and then **Transitions**. Pick a row and set how
it changes; the small picture plays it.

| Row | Used when |
| --- | --- |
| **Slide Transition** | One slide or item replaces another |
| **Black Transition**, **Clear Transition**, **Logo Transition** | That button goes on or off |

- **None** changes at once.
- **Ease In** starts slowly and **Ease Out** ends slowly.
- **Lock background when possible** keeps a shared background still and moves only
  the words.
- You never have to wait for a transition. A new slide, or **Black**, goes on from what
  is on the screen at that moment.
- The stage display always changes at once.

## Safety controls: Black, Clear, Logo

| Control | Keys | What the audience sees |
| --- | --- | --- |
| **Black** | `B`, `.`, `Ctrl+B` | A black screen |
| **Clear** | `Ctrl+C` | The background without the text |
| **Logo** | `Ctrl+L` | Your logo image |

The same commands are in the **Live** menu.

- Press once for on and again for off.
- Black and Logo replace each other. Clear works together with either.
- They stay on through Go Live, **Next ›** and **‹ Previous**, so you can
  prepare the next slide under Black, then press **Black** to reveal it.
- A single click on a Live slide sends it and keeps the mask on. A double-click
  sends it and turns all masks off.
- They stay on if you turn Live output off and on. They do not survive
  restarting Sela.
- They do not touch the stage display, a playing video or its sound.

**Set a logo first.** On the **Media** tab, select an image under **Images** and
press **Use As Logo Background**. The logo fills the screen. If its shape differs
from the screen's, the edges are cut off, so use an image as wide as the screen,
such as 1920×1080, and keep words away from the edges. Until a logo is set,
**Logo** is grey. While a logo is being prepared, Sela covers the output with
Black.

**Read the button.** Plain means off. An amber outline means the change is on
its way, or waiting for Live output. Pale red means the output confirmed it.

**When the keys do not work.** Show keys are ignored in these cases:

- Focus is in a text field. `B` types a letter and `Ctrl+C` copies. Press the
  toolbar **Black** button instead.
- A menu or a dialog such as **Options** is open. Press `Esc` first. A dialog
  blocks the toolbar as well.
- The Song Editor's close prompt is open. Answer it first.

## Alerts

**Alerts** in the toolbar opens a small panel. Alerts show over the slide on the
audience output, so Live output must be on. Slides, Black and the other controls
keep working while the panel is open. `Esc` or **Alerts** closes it.

| Task | How |
| --- | --- |
| Call a parent | Type a number or name in **Nursery Alert** and press `Enter` or **Add**. It shows in a corner for one minute |
| Take a call away | Press the **✕** beside it |
| Send a message | **Message Alert › Add simple message alert…**, type one line, press **OK**. It crosses the screen three times |
| Send a prepared message | Pick its name under **Message Alert** |
| Show it more or fewer times | Select it, then **+** or **−** |
| Change the order | **Priority** starts the selected message now. **Next** starts the one after it |
| Stop messages for a moment | **Hide**, then **Show**. Nursery calls stay |

- Nobody sees what you type until you press **Add** or **OK**.
- A red dot on **Alerts** means something is up or waiting.
- Black covers alerts and stops their time. They stay over Clear and Logo.
- They end when you turn Live output off, or if the output is lost, and do not
  come back.
- At most 8 calls of 12 characters and 8 messages of 200 characters at a time.
- **∞** beside a message means it stays until you press its **✕**.
- The stage display never shows them. For the band, use a stage message.

### Prepare messages before the service

1. Open **Alerts**, then **Message Alert › Create/Edit alert template…**.
2. Press **+**, give it a name and type the message.
3. Choose its font, color and style. The black strip shows how it will look.
4. Choose a **Display Method**: **Static** stands still, **Scrolling** crosses the
   screen, and **Scroll when needed** moves only when the line is too long.
5. Choose how often it shows, or **Until removed**, and press **OK**.

**Tokens** puts something into the message that changes. **Add…** makes one and
places it at the cursor; the pencil changes or deletes it.

| Type | Shows |
| --- | --- |
| Text | What you type each time you use the message, such as a license plate |
| Clock | The time of day |
| Countdown to Service Start, Service End or either | The time left to your nearest service |
| Countdown to Specific Time | The time left until, say, 10:00 |
| Countdown Timer | A countdown that starts when you show the message |

For “Service starts in 05:00”, add a countdown, choose **Static** and set the count
to **Until a token expires**. The message goes away at zero. With **Allow Overrun**
the time goes on below zero, and the message stays until you remove it.

**Countdowns to a service** need your weekly times. Enter them once in **Edit ›
Options… › Service Intervals**: press **Add Service Interval**, then choose the day
and the start and stop time. The countdown to the end begins 15 minutes before it,
or at a third of the service if that is longer.

Changing or deleting a template does not touch a message that is already up.

Colors, opacity, place, speed and the time a call stays are in **Edit ›
Options… › Main Output › Alerts**. A change reaches alerts that are already up.

## Before every service

1. Turn on the projector. Check **Options** if the monitor changed.
2. Open the schedule. Fix anything in **Files need attention**.
3. Press **Live ○ Off**, then **Black**.
4. Send one slide of every item under Black, and watch the Live pane.
5. Test **Black**, **Clear** and **Logo**, and any video with sound.
6. Save the schedule and make a backup.
7. Stop the computer sleeping. Sela's behavior after sleep is not checked.

## Keyboard reference

"Show keys" work unless focus is in a text field, or a menu or dialog is open.

| Keys | Action | Where |
| --- | --- | --- |
| `B`, `.`, `Ctrl+B` | Black on or off | Show keys |
| `Ctrl+C` | Clear on or off | Show keys |
| `Ctrl+L` | Logo on or off | Show keys |
| `Page Down` | Go Live | Show keys, not in the Songs list |
| `3` `Enter` | Send slide 3 of the live item. Any number works | Not on a Songs or Schedule row |
| `Ctrl+N` | Open **Alerts**, ready to type a nursery call | Main window, also in a text field |
| `Ctrl+M` | Write a message for the audience | Main window, also in a text field |
| `Ctrl+F` | Write a message for the stage | Main window, with Foldback on |
| `Ctrl+Space` | Show the output on this monitor, or return to Sela | Every Sela window, with [one monitor](#one-monitor) |
| `Ctrl+S`, `Ctrl+O` | Save, open schedule | Show keys |
| `Down`, `Up` | Next or previous schedule item | Show keys, not in the Songs or verse list or on a Preview slide |
| `Shift+Down`, `Shift+Up` | Extend the Schedule selection | Show keys, not in the Songs or verse list |
| `Ctrl+Delete` | Remove the selected items, no question | Show keys |
| `Ctrl+X`, `Ctrl+V`, `Ctrl+A` | Cut, paste, select all items | Schedule row |
| `Ctrl+Q` | Quit (asks if unsaved) | Main window. In the Song Editor it closes that window |
| `Right`, `Left` | Next or previous Live slide | Not on a Songs or Schedule row or a Preview slide |
| `Right`, `Left` | Open or close the slides of an item | Schedule row |
| `N`, `Space` | Next Live slide | Live pane |
| `P`, `Backspace` | Previous Live slide | Live pane |
| `Home`, `End` | First or last Live slide | Not on a Songs or Schedule row or a Preview slide |
| `Home`, `End` | First or last slide in Preview | Preview slide |
| `Page Up` | The schedule item before the live one goes live | Live pane |
| `Home`, `End` | First or last item | Schedule row |
| `Up`, `Down` | Move the Preview selection | Preview slide |
| `Enter`, `Space` | Select the row or slide | Schedule row, Preview slide, Songs row |
| `Tab`, `Shift+Tab` | Next or previous control | Main window, and inside a dialog |
| `Enter`, `Space` | Press the focused button | Main window, dialogs |
| `Esc` | Cancel a dialog, close a menu, cancel a row drag | Main window |
| `Ctrl+Shift+A` | Show or hide the assistant | Main window |
| `Alt+F`, `E`, `L`, `P`, `V`, `H` | Open a menu | Main window, also in a text field |
| `Up`, `Down`, `Tab`, `Shift+Tab` | Move in a menu | Open menu |
| `Left`, `Right` | Next menu. In the song menu, open or close **Sort by ▸** | Open menu |
| `Left`, `Right`, `Up`, `Down` | Change a row's choice | **Import Songs** |
| `Page Up`, `Page Down` | Scroll the report | **Troubleshooting Logs** |
| `Up`, `Down`, `Page Up`, `Page Down` | Move in the list | Songs list |
| `Home`, `End`, `Ctrl+Home`, `Ctrl+End` | First or last song | Songs list |
| `Shift` with `Up`, `Down`, `Home`, `End` | Extend the selection | Songs list |
| `Ctrl+A` | Select all songs | Songs list |
| `Delete` | Ask to delete the song | Songs list |
| `Shift+F10`, Menu key | Open the row menu | Songs list, collections, Media, Schedule |
| `Up`, `Down` | Select the row above or below | Collections |
| `Right`, `Left` | Open or close a folder | Collections |
| `Delete` | Ask to delete the collection or folder | Collections |
| `Esc` | Clear the box | Search and reference boxes |
| `Ctrl+A`, `Ctrl+C`, `Ctrl+X`, `Ctrl+V` | Select all, copy, cut, paste | Text fields |
| `Ctrl+Z`, `Ctrl+Shift+Z` | Undo, redo | Text fields, Song Editor |
| Arrows, `Shift`+arrows, `Home`, `End` | Move, select | Text fields |
| `Ctrl+S` | Save the song | Song Editor |
| `Ctrl+Enter` | Split the slide at the cursor | Song Editor, lyrics |
| `Ctrl+A` | Select every slide | Song Editor, Words or Slides |
| Arrows, `Shift`+arrows | Move the element by 10 pixels, by 1 | Song Editor, element of the slide |
| `Enter`, `Esc` | Write its words, leave it | Song Editor, element of the slide |
| `Delete` | Remove it | Song Editor, element of the slide |
| `Ctrl+C`, `Ctrl+X`, `Ctrl+V` | Copy, cut, paste it | Song Editor, element of the slide |

**Label keys** act on the live item and work wherever `Right` works. Press the
letter, an optional number, then `Enter`, without a long pause.
`V` `2` `Enter` jumps to Verse 2. `C` `Enter` jumps to the first Chorus. With Bible
verses live, `S` `1` `6` `Enter` jumps to verse 16.

| Key | Label | Key | Label |
| --- | --- | --- | --- |
| `V` | Verse | `I` | Intro |
| `C` | Chorus | `E` | Ending |
| `R` | Pre-Chorus | `T` | Tag |
| `Shift+B` | Bridge | `M` | Misc |
| `S` | Bible verse | | |

Change the letters under **Edit › Options... › Slide Labels**. The table there also
sets the color of each label in the slide lists and the Song Editor:

1. Press **Add Label** and type a name, such as Reff. Leave out the number: "Reff 2"
   follows the row Reff.
2. Choose its **Color**, **Text** and **Shortcut**. **Automatic** is Sela's own color.
3. Press **OK**.

`B`, `N` and `P` already do something on Live, so as the key of a label they need
`Shift`. **Any other label** is for names that are not in the table. **Reset** brings
the first table back. When you import songs from EasyWorship, the names in the table
are also recognized as labels.

## Stage display

Options calls this **Foldback**. It shows singers the current slide, the next
slide and a clock.

1. Open **Edit › Options...** and choose **Foldback**.
2. Tick **Enable support for Foldback Output**.
3. Under **Foldback monitor**, keep the Automatic row or choose a monitor. **Custom
   Position** lets you type where the picture is, in pixels of the whole desktop.
4. Under **Stage content**, set **Show next slide**.
5. If the stage screen cuts off the edges, type **Screen margins**. They change the
   stage while it is on, and never the audience output.
6. On the **Alerts and Clocks** tab, choose the corner and format of the clock.
7. Press **OK**.

The stage starts and stops with Live output. Automatic needs a monitor that is
neither primary nor the audience's. If there is none, the Live pane says "No
free monitor for the stage output; choose one in Options › Foldback". After an
item's last slide the stage shows the next item's title, then "End of
schedule".

The stage can also count down to the next service, and near its end to the end.
Add your services under **Options… › Service Intervals**, then tick **Enable
Service Interval** on the **Alerts and Clocks** tab. The corner is blank from the
start of a service until its last 15 minutes (or last third, if that is longer).
Tick **Allow Overrun** to see how long ago it began instead. The clock and the
service interval never share a corner: choose a taken one and they swap.

To send a private note, choose **Live › Stage Message…**, type one line of up
to 160 characters and press **Show on Stage**. **Clear Message** removes it. The
audience never sees it.

**Live › Show Stage Output** stops or starts only the stage, while Live output
is on. If the Live pane says "Stage output lost", choose it once to restart the
stage. A lost stage does not affect the audience output.

## Assistant

The assistant does things in Sela when you ask in your own words: "add this
hymn, four lines a slide", "make every song's text yellow", "put Psalm 23 after
the second song". It needs the internet and your own key from an AI provider,
which bills you for its use. A local server such as Ollama needs neither.

1. Press **Assistant** in the toolbar, or `Ctrl+Shift+A`.
2. Choose a provider. Copy your key on its website, then press **Paste key**.
3. Press **List models** and choose one. Press **Done**.
4. Write what you want and press `Enter`. `Shift+Enter` starts a new line.

> **Careful:** the assistant acts at once and does not ask first. It can also
> change Live, and a song it deletes is gone. Watch what it lists, press
> **Stop** or `Esc` to end it, and try it before the service, not during it.

- Messages you send while it works wait. **Send now** lets the next one in
  sooner. **History** has your last chats.
- What you write and what it reads in Sela goes to the provider you chose.
- Lyrics search needs no key. For web search, Claude needs nothing more; for
  other providers paste a Brave Search key.
- Check the words of a song it found. You still need the right to show it (see
  "Rights and licensing").

## Profiles

Use a second profile when another team needs its own songs, schedules and
settings on the same computer. The **Profiles** menu lists them, with a check
mark on the open one. Choose another to switch: Sela asks about an unsaved
schedule, then shows the other songs and an empty schedule. The audience sees
nothing of it. Preview and Live keep what they show.

**Profiles › Profiles Manager...** changes the list.

- **New** asks for a name and opens the new, empty profile. Clear **Start using
  this profile when finished** to stay where you are.
- **Edit...** renames a profile. Its folder keeps the old name.
- **−** takes a profile off the list. Its songs and files stay in the folder
  shown under **Location**. Sela cannot delete the open profile. For the one
  it started with, restart Sela in another profile first.

## Backup, restore and portable bundles

**Profiles › Utilities ▸** has three tools for the open profile:

- **Reset Songs to Default Theme** asks first. Every song in the library then loses its own
  theme, backgrounds and text settings. Words, picture slides and presentations stay, and so do
  the Schedule and Live. Back up the profile before you use it.
- **Rebuild Search Keys** makes the search index again, for a song the search does not find.
- **Clear Thumbnail Cache** makes the small pictures again. Your media files stay.

**Back up** before every upgrade, and often. Choose **Profiles › Back Up
Profile...**, save the `.selabackup` file on another drive if you can, and read
the result. It lists anything skipped.

A backup holds songs, settings, the logo choice, images, videos, schedules in
the profile and imported Bibles. It leaves out autosave copies and the built-in
KJV and WEB, which Sela recreates. A video over 1 GiB, or videos past 2 GiB in
total, are skipped. Unsaved changes and schedules saved outside the profile are
not in it.

**Restore** never replaces anything. It makes a new profile folder.

1. Choose **Profiles › Restore Profile...** and pick the backup.
2. Type a name for a new folder.
3. Read the result. It gives the name of the new profile.
4. Choose that name in the **Profiles** menu.

If the result shows an `--operator-library` path instead, close Sela and start
it with that path (see runbook D, step 7).

**Move a service to another computer.** Choose **File › Export Standalone
Schedule...** and save the `.selapackage` file. Your schedule stays as it was.
On the other computer, open it with **File › Open Schedule** and read the
report. It says what was added, what is missing and which fonts that computer
needs. The package carries the schedule's songs, themes, images and videos,
with the same video limits as a backup. It never carries fonts, and it leaves
out scripture from imported Bibles.

## Autosave and recovery

Sela autosaves the open schedule into `Recovery` in the profile, a few seconds
after each change. Your schedule file does not change until you save. Autosave
covers the schedule only, not an open Song Editor.

| Line under the Schedule list | Meaning |
| --- | --- |
| "Unsaved changes are autosaved" | Your unsaved edits are protected |
| "Autosave failed: … Sela retries every 30 seconds." | They are not protected. Sela keeps trying |
| "Autosave is off: …" | No autosave for this run |

After a crash, Sela asks **Recover the unsaved schedule?** (see runbook E).
Copies stay in `Recovery` until newer ones replace them. There is no other way
to browse them.

## Troubleshooting

Choose **Help › Troubleshooting Logs ▸**. It opens a dialog, not a submenu.
Wait for "Reading the logs…" to finish, read the report, press **Save Report…**
to save a `.txt` file, then **Close**. Nothing leaves the computer unless you
send the file. Lyrics, notes, file paths and your account name are left out. A
bare file name can still appear.

| You see | What to do |
| --- | --- |
| "Turn on Live output first" | Press **Live ○ Off** |
| "Select a song to preview first" | Select a song or schedule item |
| "… is not on screen yet; use Go Live first" | Use Go Live. **Next ›** has no slide to step from |
| The red border stays on the old slide | The new one is not up yet. Wait; the current slide stays up |
| "… output state unknown · turn Live off and on" | See runbook A |
| "No logo set · Media → select an image → Use As Logo Background" | Set a logo |
| "Video and audio unavailable: …" | See runbook B |
| "Font ‘…’ is not installed (…); DejaVu Sans is used instead" | Install the font and reopen the schedule |
| "“…” was saved by a newer version of Sela" | Update Sela on this computer |
| "“…” is damaged or is not a Sela schedule file." | Open another copy. The open schedule is unchanged |

## Recovery runbooks

The rules for all of these:

- Protect the audience first. Press **Black** if the picture could be wrong.
- Do not quit in a hurry. Closing Sela or turning Live output off closes the
  audience window, and the projector then shows the Windows desktop on that
  monitor. Use the projector's own blank button first if it has one.
- Save a report after the service and pass it on.

None of this has been tried in a real service. Practice it at your rehearsal.

### A. Projector or monitor lost during a service

Sela may not notice a dead cable. "Live output" can stay normal while the
projector is dark, so trust the room as well as the screen.

1. Keep Sela open. Press **Black**.
2. Check the projector's power, its input and the cable.
3. Check that Windows still extends the desktop to that display.
4. If the picture returns and the status row looks normal, go to step 7.
5. If the Live pane shows "⚠ Disconnected from the audience output", or the
   picture stays away, press **Live ● On** to turn it off, then press it again.
   **Black** stays on. A running stage restarts too.
6. Wait for "Live output" and the size. The new output is empty.
7. Select the right slide and press **Go Live**.
8. Check the Live pane, then press **Black** to reveal the slide.

### B. Media fails to play

1. If the picture on screen is wrong, press **Black**. If it is fine, leave it.
2. If **Go Live with a missing file?** opens, press **Cancel**. The audience
   keeps the current scene. **Go Live anyway** shows the slide without it, on black if it was the
   background.
3. If the Live pane says "Last cue not shown: …", the audience kept the previous
   slide. Move on with **Next ›** or another item.
4. If it says "Video stopped; the last picture stays. Restart to try again",
   press **Restart**. If that fails, go live with another slide.
5. If there is no sound, look at the speaker beside **‹ Previous**: red means
   muted, an amber dot means Sela has no sound output. Then check that the Windows
   default output device is connected and not muted, then the sound desk.
6. If the status row says "Video and audio unavailable: …", carry on. Songs,
   images, Live output and the safety controls still work. A video slide asks
   first, as in step 2.
7. After the service, fix missing files with **Review files** and **Locate…**.
   For the FFmpeg warning, reinstall Sela. `sela.exe --media-check` in a console
   prints why FFmpeg was refused.

### C. Disk full

You may see "Autosave failed: the disk is full. …", "Could not save “…” (…). It
stays unsaved.", "Storage is full. Free space and retry; your draft is
retained." or "The disk is full; free some space, then try again".

1. Keep presenting. File work runs apart from Live output.
2. Do not quit. Your unsaved schedule may exist only in Sela.
3. Choose **File › Save Schedule As...** and save to a USB stick or other drive.
4. Free space: delete files you do not need and empty the Recycle Bin. Delete
   nothing inside `%LOCALAPPDATA%\sela`.
5. Wait up to 30 seconds. The autosave failure line should go away.
6. Retry what failed. In the Song Editor press **Apply**. Your draft is kept.

### D. Corrupt profile

If only settings are damaged, the status row says "Settings file was unreadable;
using defaults. The old file was kept as settings.txt.bad." Your songs are safe.
Set **Options** again.

If the library is damaged, Resources shows "Song library unavailable (…)", or
the editor says "Library is corrupt. Preserve the original and restore a
known-good backup."

1. If people are watching, leave the slide up or press **Black**.
2. Try **File › Save Schedule As...** to another drive. It may fail.
3. Blank the projector, then choose **File › Exit**.
4. Copy the whole `%LOCALAPPDATA%\sela` folder somewhere safe. Delete nothing.
5. If you have no backup, go to step 8.
6. Start Sela and restore the backup into a new folder.
7. Close Sela. Press `Win+R` and run the line below with the path from the
   result. Then go to step 11.

   ```text
   "%LOCALAPPDATA%\Programs\Sela\sela.exe" --operator-library "PATH"
   ```

8. In File Explorer, rename `%LOCALAPPDATA%\sela` to `sela-damaged`.
9. Start Sela. It makes a new, empty profile.
10. Open your schedule from `sela-damaged\Schedules`, or a `.selapackage`. The
    songs travel inside the file, but they do not appear in Songs.
11. In **Files need attention**, use **Locate…** and pick the files in the old
    `Resources\Images` and `Resources\Videos` folders.
12. Set the logo and **Options** again, then run "Before every service".

### E. Unexpected shutdown

If only Sela stopped, the audience output should keep its last slide. If the
computer stopped, the projector loses the picture.

1. Blank the projector if the old slide is wrong for the moment.
2. Start the computer if needed, then start Sela. If it says **Sela is already
   running**, switch to the open window.
3. At **Recover the unsaved schedule?**, read every line, then press **Restore**.
   It has focus, so `Enter` works. If the prompt says the file was saved again
   later, the file may be newer: press **Don't Restore** and open the file.
4. If the heading is **Unsaved changes were lost**, press **OK** and open your
   last saved schedule. If no prompt appears, use **Open Recent**.
5. Deal with **Files need attention** if it opens.
6. If the Schedule pane shows "Unsaved", press **Save**.
7. Nothing has gone to the audience. Masks are off and Live is empty.
8. Press **Black**. The Live pane says "Mask armed". Then press **Live ○ Off**.
   If the old slide was still showing, it stays until the new output is ready,
   and Sela then ends the old output. A video left playing stops at that moment.
9. Select the slide, press **Go Live**, check the Live pane, then press **Black**
   to reveal it.
10. Reopen any song you were editing. Unsaved editor drafts are not recovered.

## Rights and licensing

- **Sela** is free software under the GNU AGPL 3.0 or later, with no warranty.
  **Help › About Sela...** says so too. See `LICENSE` in the install folder. Other parts are listed in `THIRD-PARTY-NOTICES` there.
- **FFmpeg** is included as a separate LGPL build (LGPL-3.0-or-later) in the
  `ffmpeg` folder, with its license and build details. Some video and audio
  formats may be covered by patents in some countries. The LGPL grants no patent
  license.
- **Bundled Bibles:** the KJV and WEB are public domain, except that the KJV is
  under Crown patent in the United Kingdom. The name "World English Bible" is
  reserved for faithful copies.
- **Song lyrics remain the church's responsibility.** Sela checks no license
  and reports nothing to any licensing body. **License Info** only prints the
  text you type. You need the right to project, store and share each song.
- **Imported Bibles** are yours to clear. Sela marks them restricted and leaves
  them out of a `.selapackage`. A `.selaschedule` file and a profile backup
  still hold their text, so share those with care.
- **Images, videos and fonts** are yours to clear too. Sela never copies font
  files into a package or backup.

## Supported formats

| Kind | Supported | Notes |
| --- | --- | --- |
| Song files | OpenLyrics and OpenSong (`.xml`, or no extension), ChordPro (`.cho`, `.chopro`, `.chordpro`, `.crd`, `.pro`) | UTF-8, 1 MiB each, 500 per import |
| EasyWorship | A folder with `Songs.db` and `SongWords.db` | 256 MiB per file, 500 songs per run |
| Bibles | OSIS, USFX, Zefania XML | 48 MiB, 66 books kept |
| Images | PNG, JPEG | No GIF, BMP, TIFF, WebP or animated images |
| Videos | `.mp4`, `.m4v`, `.mov`, `.mkv`, `.webm`, `.avi`, `.mpg`, `.mpeg` | 16 GiB. The file must be one FFmpeg can play |
| Presentations | `.pptx`, `.ppsx`, `.ppt`, `.pps` | Needs PowerPoint to import. Still pictures only. 1 GiB, 128 shown slides |
| Sela files | `.selaschedule`, `.selapackage`, `.selabackup` | A newer Sela's files are refused with a message |

Not supported yet: PDF files, plain text lyrics, SongSelect files, OpenSong
sets, EasyWorship schedules, audio-only items and network or streaming sources.

The installer targets 64-bit Windows 10 and 11. No platform, graphics card,
projector or video format is qualified yet.

## Not verified from the code

These could not be confirmed by reading the code, or depend on Windows or
hardware. Please check them.

- **Screenshots:** this guide has none. The app was not run for this guide, so
  no step here has been executed. Everything comes from the source and docs.
- SmartScreen's wording and buttons for the unsigned installer.
- Whether closing the console window ends Sela and its outputs.
- Where the audience window goes when its display is unplugged, and whether
  Sela reports it. Hotplug, sleep and resume are untested (PP-DSP-02).
- After a crash, the handover from the old audience window to the new one on
  real displays (PP-OUT-01). If you quit without turning Live output on, the old
  window stays; only Task Manager closes it.
- Whether the audience keeps its last slide on Windows after the operator is
  killed (PP-DIAG-03).
- Whether **Restart** reopens a sound device that failed.
- The Windows steps: extending the desktop, the default sound device, `Win+R`.
- Starting Sela with `--operator-library` from `Win+R`, and using **Restore
  Profile...** while the library is damaged. Both follow from the code only.
- Renaming the profile in runbook D. It follows from the code only. Moving a
  restored profile into the default folder was left out.
- Real full-disk behavior. Only fakes have tested it (PP-AUTO-07).
- Sound on real speakers, volume and audio sync (M2-04).
- Which video codecs play on a given computer.
- The EasyWorship import against a real library (PP-EWL items).
- A rehearsal by a second operator using only this guide (M5-08).
- The Presentations steps with a deck open in PowerPoint (PP-PRES-03), and how
  long an import takes on an older computer.
- The fill menu's name in the Slide tab. Its button shows the current fill.
