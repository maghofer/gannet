<div align="center">

![gannet: the name beside a drawing of a gannet's face](docs/images/banner.png)

**gannet copies files and folders on one PC, or directly between PCs on your network,
and&nbsp;checks&nbsp;every&nbsp;file&nbsp;it&nbsp;copies.**

It is made for large amounts of data: terabytes of footage, long image sequences,
very&nbsp;large&nbsp;single&nbsp;files.

[Installation](#installation) &nbsp;·&nbsp;
[Guide](docs/guide.md) &nbsp;·&nbsp;
[Copy between PCs](docs/guide/between-pcs.md) &nbsp;·&nbsp;
[Command line](docs/guide/command-line.md) &nbsp;·&nbsp;
[Troubleshooting](docs/guide/troubleshooting.md) &nbsp;·&nbsp;
[Releases](https://github.com/maghofer/gannet/releases)

[![Latest release](https://img.shields.io/github/v/release/maghofer/gannet?style=flat-square)](https://github.com/maghofer/gannet/releases)
[![Tests](https://img.shields.io/github/actions/workflow/status/maghofer/gannet/ci.yml?branch=main&label=tests&style=flat-square)](https://github.com/maghofer/gannet/actions/workflows/ci.yml)
[![MIT OR Apache-2.0 Licensed](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-brightgreen.svg?style=flat-square)](#license)

![The gannet window with a running copy and two finished ones](docs/images/window.png)

</div>

## What it does

- **Verifies every file.** Each file is hashed at the source and again on arrival. It
  gets its real name only when both hashes match.
- **Tries failed files again.** If a file doesn't pass the check, the rest is still copied,
  and gannet tries that file once more at the end. It names the files that needed a second
  try, and those that failed twice, with the reason. **Retry failed** copies the failed
  ones again.
- **Continues after an interruption.** After a lost connection, a crash or a restart,
  gannet carries on where it stopped, also in the middle of a file.
- **Copies to several targets at once.** The source is read only once, and every target
  is verified by itself. If one is full or unplugged, the others go on.
- **Saves and checks checksum lists.** gannet writes the checksums of a copy to a text
  file that `xxh128sum` can read. **Check files** (`gannet check`) compares files with
  such a list, and also takes lists from `md5sum`, `sha1sum` and `sha256sum`.
- **Compares two folders.** gannet reads both and names each file that differs or is
  missing in the copy (`gannet compare`). This also works for copies made with Explorer,
  robocopy or rsync.
- **Says what is missing.** gannet names the files a copy has to leave out, with the
  reason, and warns about missing frames in image sequences.
- **Finds your other PCs.** PCs that are visible on the same network find each other, and
  PCs you trust are also found over a VPN, at the addresses they had before. If two PCs
  share more than one connection, gannet takes the fastest: cable first, then Wi-Fi, and
  a VPN last.
- **Encrypts copies between PCs.** This is on from the start. Copies cross the network in
  the clear only if you turn it off at both PCs.

Data goes straight from one PC to the other, without a server, a cloud or an account.

The window and the command line control the same copies. These run in the background
agent, so they go on when you close the window. The PC does not go to sleep by itself
while files are copied. While the window is open, a notice tells you when a copy has
ended, including copies from or to another PC.

## What it does not do

- **It does not sync.** gannet copies in one direction, when you ask. It does not watch
  folders or delete files that are gone at the source.
- **It does not replace a backup program.** It keeps no versions and no history of your
  files.
- **It does not clone disks.** File contents and modification times are always copied,
  creation times and basic attributes where the target can store them. Access control
  lists, symbolic links, and the times and attributes of folders are not.
- **No phone app**, so if you mainly send photos from your phone, LocalSend is the better
  choice.

gannet is an early version.

## Requirements

- **Windows** on x64.
- **Linux** on x64. The builds are made on Ubuntu 22.04. The window needs Wayland or X11,
  and a Vulkan driver.
- **macOS** 12 or newer on Apple silicon. Nobody has tried this build on a Mac yet.

For a copy between two PCs, gannet has to run on both.

## Installation

Download gannet from the [releases page](https://github.com/maghofer/gannet/releases).

**Windows:** run `gannet-…-windows-x86_64-setup.exe`. Unless you untick them, it also
adds the `gannet` command to PATH, starts gannet's background agent when you log in, and
puts **Copy with gannet…** and **Paste with gannet** in the right-click menu of files
and folders. To run gannet
without installing it, unpack the `.zip` and open `gannet-gui.exe`.

**Linux:** make the AppImage executable and open it:

```sh
chmod +x gannet-*-linux-x86_64.AppImage
./gannet-*-linux-x86_64.AppImage
```

The `.tar.gz` has the same programs as separate files.

**macOS:** open the `.dmg`, or unpack the `.tar.gz`.

> [!NOTE]
> The Windows and macOS builds are not code-signed, so the system may warn you or refuse
> to open them the first time. You can
> [check a download yourself](docs/guide/updating.md#is-the-download-genuine) with the
> signed list of checksums on each release.

**On a PC without a screen** (Linux, macOS), unpack the `.tar.gz` and run
`./gannet-agent service install` in its folder. gannet then starts with the PC, and no
terminal has to stay open. [Running gannet headless](docs/guide/headless.md) has the rest, also
for Windows.

**From source**, with the Rust toolchain that `rust-toolchain.toml` names and, on Linux,
[these packages](docs/development.md#build-and-test):

```sh
cargo build --release -p gannet-gui -p gannet-agent -p gannet-cli
```

## Configuration

Copies on one PC need no configuration. To send files to another PC, or to let it copy
from yours, switch on **Visible to other PCs** in **Devices**, on both PCs
for sending. These copies are encrypted, which needs gannet 0.9.0 or newer on both PCs.

A firewall must let TCP port 7700 through, and UDP port 5353 for the PCs to find each
other. On Linux, the window tells you if firewalld or ufw may be in the way, and offers to
open the ports. You can also [do it by hand](docs/guide/troubleshooting.md#open-the-firewall).

**Settings** in the window holds the rest. `gannet info` shows where the settings file is.

## Quick start

**In the window:** click **New transfer**, add files or folders under **From** and a
folder under **To**, and click **Start copy**. The transfer says **Verified** once every file
is in place.

![Setting up a copy: what to copy, where to, and its options](docs/images/new-transfer.png)

**On the command line**, this copies a folder and reads the copy back from the disk to
check it:

```powershell
gannet copy D:\scans\reel1 --dest E:\archive --verify
```

> [!WARNING]
> A file that is already at the target is skipped if its size and modification time are
> the same, and replaced if they differ. `--on-conflict skip` never touches existing
> files, `rename` keeps both, and `ask` leaves the decision to you. In the window, this
> is **If files exist**.

Copy to two drives at once:

```powershell
gannet copy D:\scans\reel1 --dest E:\archive --dest F:\archive
```

See the PCs nearby and send one of them a folder, or fetch a folder that another PC
shares:

```powershell
gannet nearby
gannet send D:\scans\reel1 --to "Scanner room"
gannet copy --from scanner:7700 --src scans/reel1 --dest E:\incoming\reel1
```

The command line needs the agent, which the window starts if none is running. With the
AppImage, put its file name in front: `./gannet-….AppImage gannet nearby`.
`gannet --help` lists all commands.

## How a file is verified

1. **The sender hashes the file as it reads it**, with
   [XXH3-128](https://github.com/Cyan4973/xxHash), and checks its size and modification
   time before and after. A file that changes meanwhile is fetched once more. If it
   changes again, it is reported and not saved.
2. **The receiver writes to a temporary file**, `name.partial`, and computes its own hash
   of the bytes that arrive.
3. **Size and hash are compared.** If either differs, the temporary file is deleted and
   the file is copied once more at the end. If it fails again, it is reported as failed.
4. **With read back on** (`--verify`, or **Read back** in the window), the file is read
   from the target again and hashed a third time. This bypasses the PC's file cache where
   the platform allows it.
5. **The file gets its real name** once its data has been flushed to the target.

So a file with its real name is complete and matched its source. Anything still called
`.partial` is not finished.

**Use read back for anything you cannot replace.** Without it, gannet has checked what
arrived, but not what the disk stored. Read back can catch damage from a faulty disk,
cable or controller, and costs one extra read of every file. It has a limit: a network
share or a disk may answer from its own memory, and gannet cannot see that.

**The hash finds accidental damage.** XXH3-128 is not a cryptographic hash and does not
protect against someone who alters data on purpose.

## How it stays safe

**Interruptions.** gannet writes every step of every file to a journal. On the next
start, it compares the journal with the disk and hashes files again where the journal
alone cannot settle it. A file that was partly copied continues from its last
checkpoint, which gannet makes about every 10 seconds, and the final hash still covers
the whole file. On a share, gannet does not wait for the server's disks at each
checkpoint, only at the end of the file. If the server itself crashed and lost data, the
hash shows it, and running the copy again fetches the file from the start. The tests
simulate a crash and a power loss after every single operation, and check that no
incomplete file ever has its real name.

**Moving.** **Move** (`--move`) works for files on this PC. An original is deleted only
when nothing in the copy failed, its own copy was verified and is still there, and the
original has not changed since. With several targets, every target must have its copies
first, unless you leave out one that failed. The window switches read back on when you
choose **Move**. On the command line, add `--verify`.

**Files that are left out.** Links, unreadable files and names that Windows does not
allow are skipped, on Linux too. The window names them before you start, and the log and
the report do afterwards. Look at that list before you delete a source.

**Who can read your files.** Other PCs cannot see yours until you make it visible. They
can then read only the folders you share and the files you send them. A folder you share
in the window is for trusted PCs unless you open it to everyone. A folder shared with
`--export`, or added to the settings file without an audience, is open to everyone on the
network.

**Who can send you files.** What another PC sends waits until you accept it. From a PC
you trust, it goes straight to your receive folder, unless you choose to be asked.

**Who is on the other end.** Each PC has its own Ed25519 key. To trust each other, both
PCs show the same six-digit code and a person confirms it. After that, the keys are
checked at the start of every connection. This stops a PC that pretends to be another
one. Without encryption, it does not stop someone who can read or change the traffic on
your network.

**Who can read along.** The **Encryption** switch in Devices sends everything
between PCs through TLS 1.3. It is on by default. When one of two PCs has it on, copies
between them are encrypted, and that PC refuses any other connection. A PC with gannet
0.8.0 or older therefore can't connect to it. When the two PCs trust each other, nobody on
the way can read or change what is copied. Encryption costs processor time, but hardly any
speed on common networks. Turn it off only on wired networks you fully trust. Copies are
then unencrypted if the other PC has it off too ([details](docs/guide/encryption.md)).

## Documentation

- The [guide](docs/guide.md) has a short page for each task: copying, checksum lists, other
  PCs, the command line, settings, gannet without a screen, and troubleshooting.
- [Using gannet from scripts](docs/scripting.md) shows how to paste with gannet from a
  keyboard shortcut or a file manager's menu on Linux, and how to copy in a script.
- The [development notes](docs/development.md) cover the crates, the build and the
  release steps.
- The [releases page](https://github.com/maghofer/gannet/releases) says what changed in
  each version.

## Testing

```sh
cargo test --workspace
```

## Upgrading

The window asks GitHub for the newest release when it opens and once a day after that. It
sends nothing about you or your files, and you can switch it off in **Settings**.

**Update** installs the new version if gannet came with the Windows installer (for one
account) or as an AppImage. It accepts only a download whose checksum is in the release's
list, signed with gannet's own key, and it does not interrupt a copy. Any other gannet
shows a link to the download instead.

On a Linux PC or Mac without a screen, `gannet update` does the same, if gannet was set up with
`gannet-agent service install`. Running copies stop briefly and then continue.

## License

[Apache 2.0](LICENSE-APACHE) or [MIT](LICENSE-MIT), at your option.
