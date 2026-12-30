# Following transfers

[← Guide](../guide.md)

The **Transfers** tab has a row for each transfer. Below the table is the one you
selected, with its speed, files and log.

**On this page:** [Pause, cancel and delete](#pause-cancel-and-delete) · [The
queue](#the-queue) · [After an interruption](#after-an-interruption) · [If files
fail](#if-files-fail) · [What the lower part shows](#what-the-lower-part-shows) · [What
limits the speed](#what-limits-the-speed) · [Transfers to several
targets](#transfers-to-several-targets) · [Notices](#notices) · [Keys](#keys)

![The gannet window with a running copy and two finished ones](../images/window.png)

## Pause, cancel and delete

| Button | Copied files | Unfinished files | Can go on later? |
| --- | --- | --- | --- |
| **Pause** | Stay | Stay | Yes, also in the middle of a large file |
| **Cancel** | Stay | Deleted | Yes, but unfinished files start over |
| **Delete** (from the list) | Stay | Deleted | No |

- **Resume** continues a transfer that was paused, cancelled, interrupted or failed. It
  copies only what is not verified yet.
- An unfinished file is called `name.partial`. A file with its real name is always
  complete.
- **Clear finished** and **Clear all** empty the list. gannet asks first if a transfer
  isn't finished. **Undo** brings the rows back for a few seconds.

## The queue

Transfers on one PC that would slow each other down run one after another. The others wait
as **Queued**:

| Disk | What waits |
| --- | --- |
| Hard disk | Everything that uses it: copies from it, copies to it and checks |
| SSD, share | Copies to it and checks. Several copies can read from it at once. |

A queued transfer says what it waits for, such as "2nd in line for E:\".

- **Start next** puts it before the others that wait. What runs goes on.
- To let it start right away, also pause the one that runs. After **Resume**, that one is
  last in line.

On a Mac, and with some USB drives, gannet can't tell a hard disk from an SSD and treats it
as an SSD.

## After an interruption

After a lost connection, a crash or a restart, the copy goes on by itself, unless you
turned **Auto-resume** off. Large files continue from their last checkpoint, which gannet
makes about every 10 seconds.

You can also run the same copy again at any time. Files that are done are skipped, and
files that are missing at the target are copied again. What happens to files that were
changed there is your choice under [If files exist](copying.md#if-files-exist).

## If files fail

A file that can't be copied or doesn't pass the check doesn't stop the others. gannet
tries it once more at the end of the copy. When the copy has ended, **Details** names:

- **Failed:** files that failed twice, with the reason, such as "hash mismatch".
- **Copied and verified on the second try:** files that are fine now, with the reason why
  the first try failed. If this happens often, a disk, a cable or the network may be
  faulty.

If one of these lists has more than 8 files, **Details** says how many had which reason.

What you can do:

- **Retry failed** copies only the failed files again. In the terminal, it is
  `gannet resume ID`.
- **Show in Files** lists every failed file. It is there when **Details** names only some.
- **Copy list** puts all files and reasons on the clipboard, for a message or a
  spreadsheet.

A damaged file is deleted, so it never stays at the target under its real name. A file
that keeps changing while it is copied is listed as **Changed during the copy**, and not
tried again at the end.

## What the lower part shows

- **Speed graph.** Its scale fits most of the copy. A short burst that was much faster
  runs out of the top, and **peak** says how fast it was.
- **Files.** Each file on its way has a bar. With **Read back** on, the bar turns green
  while the file is read again. **Needs a look** shows only files with a problem.
- **Details.** What needs a decision comes first. Below it are the result and, beside it,
  the options the transfer was started with.
- **Log.** Says when each file was in place and how long it took. It groups the frames of
  a sequence by the thousand, and other files after the first 30. Files that took 5
  seconds or more always have a line of their own.

## What limits the speed

While files are copied, the line with the speed also names the slow part, once one is
clearly slower than the rest. The other parts wait for it, so only a change there makes
the copy faster.

| It says | The slow part is |
| --- | --- |
| **limited by the source** | Reading the files. With many small files, that is mostly finding and opening them. |
| **limited by the network** | The connection between the two PCs, such as Wi-Fi or a slow port. |
| **limited by the target** | Writing the files. Of [several targets](copying.md#several-targets), the slowest says "sets the pace". |

- It says nothing if no part stands out, or if the copy has only just begun.
- A network share counts as source or target, together with the network to it.
- In a copy from another PC, both PCs need a gannet newer than 0.10.6 to name the source
  or the network.

In the terminal, `gannet copy` shows it as `limit: source`, `limit: network` or
`limit: target`.

## Transfers to several targets

A transfer to [several targets](copying.md#several-targets) is one row, such as "3
targets, 1 failed". It says **Verified** only once all targets are.

The lower part lists the targets, each with its progress, speed, time and free space, and
its own **Pause**, **Cancel** and **Resume**. Click a target to see its files, details
and log.

The buttons above the table are about all targets together. **Open folder** opens the
selected one.

## Notices

gannet tells you when a copy has ended, also with a notice from the system while the
window is not in front. This includes copies from and to other PCs.

- Copies of one kind that run at the same time give one notice, after the last one.
- There is no notice for a transfer you paused or cancelled, or while gannet still tries
  to get a lost connection back.

## Keys

On a Mac, use Cmd in place of Ctrl.

| Key | What it does |
| --- | --- |
| Ctrl+N | New transfer |
| Ctrl+Enter | Start the transfer you are setting up |
| Ctrl+click, Shift+click, Ctrl+A | Select several transfers |
| Delete | Take the selected transfers out of the list |
| Enter or double click | Open the lower part |
| Escape | Close the lower part |
| Ctrl+\ | Open or close the lower part |
| Alt+Up, Alt+Down | Select another target of the transfer |
| Ctrl+, | Settings |
