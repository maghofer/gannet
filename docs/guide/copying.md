# Copying files

[← Guide](../guide.md)

This page is about the window. The same options exist on the [command
line](command-line.md#gannet-copy).

**On this page:** [Your first copy](#your-first-copy) · [Choosing
files](#choosing-files) · [Choosing targets](#choosing-targets) · [Options](#options) ·
[If files exist](#if-files-exist) · [Filters](#filters) · [Several
targets](#several-targets) · [Moving](#moving) · [What is not
copied](#what-is-not-copied) · [Missing frames](#missing-frames)

## Your first copy

1. Click **New transfer**.
2. Under **From**, click **Add…** and pick files or folders. You can also drag them in.
3. Under **To**, click **Add…** and pick a folder.
4. Click **Start copy**.

The transfer says **Verified** once every file is in place and checked.

![Setting up a copy: what to copy, where to, and its options](../images/new-transfer.png)

The line at the bottom of **From** says how much is copied. The one at the bottom of
**To** says where it arrives and whether it fits.

To copy from or to another PC, switch **From** or **To** to **Device**. See [Copying
between PCs](between-pcs.md).

## Choosing files

**Dragging.** Files dropped onto **From** or **To** go there. Dropped onto the table
above, they start a new transfer. While you drag, your favorites show up: drop files onto
one to copy them there at once.

**The picker.** Everything that asks for a folder opens gannet's own picker. On its left
are your favorites, your folders and the drives with their free space. The frames of an
image sequence are one row, and the arrow beside it takes them apart. Type to filter what
is shown.

| Key | In the picker |
| --- | --- |
| Enter | Open a folder, or take files |
| Ctrl+Enter | Take what is selected, or the open folder if nothing is |
| Backspace | Go up |
| Alt+Left, Alt+Right | Go back, go forward |
| Ctrl+V | Go to a path you copied |
| Ctrl+L | Type a path; `\\server` lists the shares of a server |
| Ctrl+H | Show hidden files |
| F5 | Read the folder again |

On a Mac, use Cmd in place of Ctrl, and Cmd+[ and Cmd+] to go back and forward.

If a network share does not answer, you can open another folder meanwhile.

## Choosing targets

**Favorites** lists the folders you copy to often, with their free space.

- The star beside a target adds it to the favorites, or takes it out.
- A click on a favorite makes it the target. A tick adds it to the other targets.

You can also paste a path into the window with Ctrl+V.

## Options

| Option | What it does | At first |
| --- | --- | --- |
| **Copy** or **Move** | Move deletes the originals afterwards. See [Moving](#moving). | Copy |
| **If files exist** | What happens to files that are already at the target. [See below.](#if-files-exist) | Skip identical |
| **Read back** | Reads every file from the target again and checks it. Takes longer. Use it for anything you can't replace. | Off, on for Move |
| **Compare by contents** | Finds out whether files are the same by reading both, not by size and time. Takes longer. | Off |
| **Save checksums** | Saves a [checksum list](checksums.md) beside the files. | Off |
| **Keep created time** | Copies creation times too, on Windows targets. Modification times are always copied. | On |
| **Keep attributes** | Copies read-only, hidden and other attributes, or permissions between Linux and macOS PCs. Only for files: a hidden folder arrives visible. | On |
| **Auto-resume** | Continues the copy by itself after a restart or a lost connection. | On |

Some file systems and network shares can't store creation times or attributes. The files
are copied all the same, and **Log** says which ones went without.

**Save as default** makes every new transfer start with these options. You can also set
them in **Settings** under **New transfers**.

## If files exist

| Choice | Same size and time | Different |
| --- | --- | --- |
| **Skip identical** | Skipped | Replaced |
| **Replace** | Replaced | Replaced |
| **Skip** | Left alone | Left alone |
| **Rename** | Skipped | Copied; the old file becomes `name (old).ext` |
| **Ask** | Skipped | Left alone and listed, and you decide |

These rules also cover files that gannet copied earlier and that were changed at the
target since. gannet notices a change by the file's size or time.

## Filters

**Files & Filters…** under **From** shows the folders as a tree. Untick what you don't
want, or leave files out by:

- name or type, with patterns such as `*.dpx`
- size
- modification date, on this PC's clock
- frame range, under **Advanced**

This also works when the target is another PC: that PC is offered only the rest.

**Empty folders** are copied too, so a prepared folder structure arrives complete. An
empty folder is left out if:

- you untick it,
- a pattern excludes it, or
- you only include certain names and it doesn't match them.

Frame range, size and date don't affect empty folders. A folder that has files, but none
that the filters keep, is not created.

## Several targets

Add more than one folder under **To** to copy to all of them at the same time. gannet
reads the files only once. Each target is verified by itself and has its own log and
report.

- **The slowest target sets the pace.** The window marks it with "sets the pace".
- **A target that fails doesn't stop the others.** This goes for one that is full,
  unplugged, or takes nothing for 30 seconds while the others wait.
- **gannet tries such a target again by itself** for about an hour, if **Auto-resume** is
  on. It continues once there is room again, or once the folder is back. **Stop trying**
  ends this.
- **If a target may be too full,** gannet asks at the start whether to leave it out until
  there is room.

On one PC, the copy starts when the disks of all its targets are free.

Not possible: the same folder twice, or a target inside a folder that is copied. Two
folders on the same disk work, but the disk then has to write everything twice.

How the window shows such a transfer is under [Following
transfers](transfers.md#transfers-to-several-targets).

## Moving

**Move** works for files on this PC. It copies first and deletes the originals at the end.
gannet deletes an original only if:

- nothing in the copy failed,
- its own copy was verified, and
- the original has not changed since.

Then it deletes the folders that this left empty, and the empty folders that are at the
target too. Originals that gannet did not copy stay, such as files it skipped because they
were already there. The transfer names them.

**With several targets,** all originals stay until every target is done, with nothing
failed, changed or waiting for a decision. gannet then deletes each original that every
target has a verified copy of. If a target failed, is paused or has no room, you can:

- **Resume** it, or
- **Leave out…** that target. The originals are then deleted without a copy there.

## What is not copied

Some things can't be copied, and gannet tells you which:

- links
- files and folders that can't be read
- names that don't work on every system

You see them before the start, in the new transfer and in **Files & Filters…**, and
afterwards in the transfer's status and log. Look at that list before you delete a source.

Files whose names differ only in upper and lower case are copied, with a warning: Windows
and macOS can't keep both.

## Missing frames

gannet warns if an image sequence lacks frames, for each folder:
`2 frames missing: 1100, 1200`. The copy goes on.

- A sequence is ten or more image files (`.dpx`, `.exr`, `.tif` and others) that differ
  only in their number, with no more gaps than frames.
- Frames that you filter out or untick are not missing. With a frame range, only the
  frames in it count.
- Files you add one by one are not checked.
- gannet can't know about frames missing before the first or after the last one.
