# Command line

[← Guide](../guide.md)

`gannet` controls the same agent as the window, so a copy you start in the terminal shows
up in the window too.

**On this page:** [Before you start](#before-you-start) · [Examples](#examples) · [All
commands](#all-commands) · [`gannet copy`](#gannet-copy) · [Filters](#filters) · [Pause,
resume, cancel](#pause-resume-cancel) · [Decide about existing
files](#decide-about-existing-files) · [Exit codes](#exit-codes) · [Running the agent by
hand](#running-the-agent-by-hand)

## Before you start

- The agent has to run. The window starts it, and it can also [start at
  login](background.md#start-at-login) or [with the PC](headless.md).
- With the AppImage, put its file name in front: `./gannet-….AppImage gannet copy …`
- `gannet --help` lists all commands, and `gannet copy --help` all options of one.

## Examples

```sh
# Copy a folder and check what the disk stored
gannet copy D:\scans\reel1 --dest E:\archive --verify

# Several files and folders at once
gannet copy D:\scans\reel1 E:\take2.mov --dest Y:\incoming

# To two drives at once
gannet copy D:\scans\reel1 --dest E:\archive --dest F:\archive

# Only some frames, without proxies
gannet copy D:\scans\reel1 --dest E:\archive --frames 1000-1999 --exclude 'proxy/**'

# From another PC
gannet copy --from scanner:7700 --src scans/reel1 --dest E:\incoming\reel1
```

A folder arrives under its own name. Running the same copy again resumes it.

## All commands

| Copies and jobs | What it does |
| --- | --- |
| `gannet copy` | Copy or move files. [Options below.](#gannet-copy) |
| `gannet jobs` | List the jobs |
| `gannet watch ID` | Follow a job until it ends |
| `gannet pause ID` | Pause a job |
| `gannet start-next ID` | Let a job that waits [in the queue](transfers.md#the-queue) start before the others |
| `gannet resume ID…` | Continue one or more jobs |
| `gannet cancel ID` | Stop a job and delete its unfinished files |
| `gannet resolve ID` | [Decide about existing files](#decide-about-existing-files) |
| `gannet leave-out ID` | Give up one target of a [move to several](copying.md#moving) |
| `gannet report ID` | Print the report of a finished job, as JSON |

| Checksums | What it does |
| --- | --- |
| `gannet checksums ID` | [Save a checksum list](checksums.md#save-a-list) of a finished job |
| `gannet check LIST` | [Check files against a list](checksums.md#check-files-against-a-list) |
| `gannet compare ORIGINAL COPY` | [Compare two folders](comparing.md) by their contents |

| Other PCs | What it does |
| --- | --- |
| `gannet nearby` | List known PCs; `add` and `remove` an address |
| `gannet send PATH --to PC` | [Send files](between-pcs.md#send-files) |
| `gannet offers` | List what was sent to and from this PC |
| `gannet accept`, `decline` | [Take or refuse](between-pcs.md#receive-files) what another PC sends |
| `gannet unsend NAME` | Take back what you sent |
| `gannet ls --from HOST:PORT` | List what another PC shares |
| `gannet trust` | List [trusted PCs](between-pcs.md#trust-a-pc); `add`, `accept`, `decline`, `ask`, `remove` |

| This PC | What it does |
| --- | --- |
| `gannet info` | Version, name, settings file and shared folders |
| `gannet receive-folder [PATH]` | Show or change where received files go |
| `gannet update` | [Update a PC without a screen](headless.md#update) (Linux, macOS) |

## `gannet copy`

| Option | In the window | What it does |
| --- | --- | --- |
| `--dest FOLDER` | **To** | The target. Repeat it for [several targets](copying.md#several-targets). |
| `--from HOST:PORT` `--src SHARE/PATH` | **From** › **Device** | Copy from another PC |
| `--move` | **Move** | Delete the originals afterwards. Add `--verify`, which the window does by itself. |
| `--verify` | **Read back** | Read every file from the target again and check it |
| `--on-conflict POLICY` | **If files exist** | `skip-identical` (default), `overwrite`, `skip`, `rename` or `ask`. [What they mean.](copying.md#if-files-exist) |
| `--compare-hash` | **Compare by contents** | Compare existing files by their contents |
| `--save-checksums` | **Save checksums** | Save a [checksum list](checksums.md) |
| `--keep-created` | **Keep created time** | Copy creation times, on Windows targets. Off without this option, unlike in the window. |
| `--keep-attributes` | **Keep attributes** | Copy attributes or permissions. Off without this option, unlike in the window. |
| `--no-auto-resume` | **Auto-resume** off | Don't continue by itself after a restart or a lost connection |
| `--streams N` | | Use this many connections. gannet picks a number if you leave this out. |
| `--detach` | | Print the job's ID and return at once |

## Filters

| Option | What is copied |
| --- | --- |
| `--include PATTERN` | Only files that match, such as `'*.dpx'` or `'reel1/**'` |
| `--exclude PATTERN` | Everything but these. Wins over `--include`. |
| `--frames RANGE` | Only these frames: `1000-1999`, `1000-`, `-1999` or `1500` |
| `--keep-other-files` | With `--frames`: also files that aren't image sequences, such as sound |
| `--min-size`, `--max-size` | Only files of this size: `500`, `10M`, `1.5G` |
| `--newer-than`, `--older-than` | Only files changed since or before: `2026-12-01`, `2026-12-01T14:30` (UTC), or an age such as `7d` |

`--include` and `--exclude` can be repeated. Patterns without `/` match the file's name,
and upper and lower case don't matter. How filters treat [empty
folders](copying.md#filters).

## Pause, resume, cancel

```sh
gannet jobs          # find the ID
gannet pause 12      # keeps unfinished files
gannet resume 12     # goes on, also in the middle of a large file
gannet cancel 12     # deletes unfinished files; finished ones stay
```

With several targets, each one is a job with its own ID. `gannet resume 12 13` continues
two of them together, so that the source is read only once.

## Decide about existing files

After a copy with `--on-conflict ask`, `gannet` lists the files that exist and differ.
Choose for all of them, or for single ones with `--path`:

```sh
gannet resolve 12 --overwrite
gannet resolve 12 --skip
gannet resolve 12 --rename --path notes.txt    # the path as gannet listed it
```

## Exit codes

| Command | 0 | 1 | 2 |
| --- | --- | --- | --- |
| `copy` | Everything is copied and verified | Files failed, changed or wait for a decision | The copy failed, or was stopped before its end |
| `check` | Every file in the list is OK | Some are not | The check did not get to its end |
| `compare` | The copy has every file, with the same contents | It does not, or there are no files | The comparison did not get to its end |
| `checksums` | Every file is in the list | Some were left out, each is named | |

Things that [can't be copied](copying.md#what-is-not-copied), such as links, and missing
frames are named, but `copy` still ends with 0.

More on using gannet in scripts is in [Using gannet from scripts](../scripting.md).

## Running the agent by hand

You don't need this if the window or a [service](headless.md) starts the agent. For a
quick test, or to share a folder for one run only:

```sh
gannet-agent --listen 0.0.0.0:7700 --export scans=D:\scans
```

- `--listen` and `--export` win over the settings file for this run.
- A folder shared this way is open to everyone on the network.
- Ctrl+C stops the agent. Copies continue at its next start.
- `gannet-agent --help` lists the other options, such as `--state-dir`, `--config` and
  `--api`.
- `gannet --api PATH` and `gannet-gui --api PATH` talk to an agent on another pipe or
  socket.
