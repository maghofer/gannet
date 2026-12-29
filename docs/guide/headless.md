# Running gannet headless

[← Guide](../guide.md)

For servers and PCs without a screen: gannet starts with the PC, before anyone logs in,
and you control it from the terminal, for example over SSH.

**On this page:** [Linux and macOS](#linux-and-macos) · [First steps](#first-steps) ·
[Update](#update) · [Stop, start, remove](#stop-start-remove) · [Notes for
Linux](#notes-for-linux) · [Notes for macOS](#notes-for-macos) · [Windows
service](#windows-service) · [Linux server with its own
account](#linux-server-with-its-own-account)

## Linux and macOS

1. Download the `.tar.gz` for your system from the [releases
   page](https://github.com/maghofer/gannet/releases) with `curl -LO`.
2. Unpack it.
3. In the unpacked folder, run this **without `sudo`**:

```sh
./gannet-agent service install
```

gannet now runs, and starts with the PC. The command prints:

- the name other PCs see
- where received files go
- where the settings and the log are
- on Linux, how to open the ports if firewalld or ufw is on

gannet runs as your account, so the files it copies belong to you. Settings that are
already there stay.

| Option | What it does |
| --- | --- |
| `--receive-folder PATH` | Where received files go. Without it, `gannet` in your home folder. |
| `--listen 0.0.0.0:7711` | Use another port than 7700. |

> [!NOTE]
> On macOS, this has only had short tests on one of GitHub's Macs, none on a Mac in use.
> Please [tell us](https://github.com/maghofer/gannet/issues) what works and what doesn't.

## First steps

**Trust another PC,** so that what it sends arrives without asking. Nobody sits at this PC
to accept it:

```sh
gannet nearby                      # the PCs it sees
gannet trust add "Scanner room"    # shows a six-digit code; accept it on the other PC
```

If the other PC asks this one instead, compare the code and run `gannet trust accept`.

**Choose where received files go:**

```sh
gannet receive-folder /data/incoming
```

**Share a folder:** add it to the [settings file](settings.md#the-settings-file), whose
place `gannet info` shows. Then restart gannet with `gannet-agent service stop` and
`gannet-agent service start`.

```toml
[exports]
scans = "/data/scans"

[audiences]
scans = "trusted"
```

**Copy something:** see [Command line](command-line.md).

## Update

```sh
gannet update            # download the newest version and install it
gannet update --check    # only say whether there is one
```

Running copies stop briefly and go on by themselves, except those started with
`--no-auto-resume`. gannet [checks the download](updating.md#is-the-download-genuine)
before it installs it, and asks GitHub only when you run one of these commands.

**From 0.10.2 or older, or without internet access:** unpack the new version and run
`./gannet-agent service install` in its folder.

## Stop, start, remove

```sh
gannet-agent service status
gannet-agent service stop
gannet-agent service start
gannet-agent service uninstall
```

- After a change to the settings file, use `stop` and `start`.
- Copies that run when gannet stops continue at its next start.
- `uninstall` keeps the programs, the settings and what was received. It says how to
  delete the programs.

## Notes for Linux

| What | Where |
| --- | --- |
| Log | `journalctl --user -u gannet-agent` |
| Programs | `~/.local/bin` (for root, `/usr/local/bin`) |
| systemd unit | `~/.config/systemd/user/gannet-agent.service` |

- It needs systemd, which most distributions use.
- The command turns on lingering for your account (`loginctl enable-linger`), which starts
  your units with the PC. Without polkit, `sudo` asks for a password for that.
- If you had written a unit with that name yourself, it is kept as
  `gannet-agent.service.old`.

## Notes for macOS

| What | Where |
| --- | --- |
| Log | `~/Library/Logs/gannet-agent.log` |
| Programs | `/usr/local/bin` |
| launchd file | `/Library/LaunchDaemons/io.github.maghofer.gannet.daemon.plist` |

macOS may keep gannet from disks, folders and the network without saying so:

- **External disks, network shares, Desktop, Documents or Downloads:** add
  `/usr/local/bin/gannet-agent` in System Settings › Privacy & Security › Full Disk
  Access. This may be needed again after an update.
- **Other PCs can't be found or reached (macOS 15 or newer):** macOS may block the local
  network. On macOS 15.5 or newer, Apple describes [a
  setting](https://developer.apple.com/documentation/technotes/tn3179-understanding-local-network-privacy#macOS-considerations)
  that allows a network for all programs.
- **The download is blocked:** gannet isn't signed, and macOS may block programs
  downloaded with a browser. Use `curl -LO`.

Also good to know:

- The command asks for an administrator's password by itself.
- With FileVault on, the Mac waits for a password after it starts, and gannet with it.
- The command turns **Start when I log in** off, as only one agent can run per account.
  Leave it off.

## Windows service

From an administrator prompt:

```powershell
gannet-agent service install --listen 0.0.0.0:7700        # asks for your password
gannet-agent service start
```

The service starts with Windows, shortly after the rest, and starts again if it crashes.

**Which account it runs as**

| Option | Account |
| --- | --- |
| none | Yours. Windows keeps the password. |
| `--user .\name` | Another one. `--password-file PATH` reads its password from a file. |
| `--local-system` | SYSTEM, without a password. Your account may still use gannet. |

The account gets the right to "log on as a service".

**Where things are**

| What | Where |
| --- | --- |
| Settings and state | `%ProgramData%\gannet`, or the folder given with `--state-dir` |
| Log | `logs\agent.log` in that folder: five files, 10 MB each |
| Errors | Also in Windows' Application Event Log, source `gannet-agent` |

- Options of the agent, such as `--listen`, `--export` and `--state-dir`, go after
  `install`.
- `gannet-agent service stop`, `start`, `status` and `uninstall` do what they say.
  Uninstalling keeps the state folder.
- `gannet update` doesn't exist on Windows, and the window's **Update** doesn't install
  over a service. To update, stop the service, replace the programs with those of the [new
  version](https://github.com/maghofer/gannet/releases), and start it again.

## Linux server with its own account

To run gannet as a `gannet` system user, use the systemd unit
`contrib/gannet-agent.service`, which is also in the `.tar.gz`. The steps are written at
its top.

| What | Where |
| --- | --- |
| Settings and state | `/var/lib/gannet` |
| Socket | `/run/gannet/gannet-agent.sock` |
| Log | `journalctl -u gannet-agent` |

- Tell `gannet` where the socket is: `gannet --api /run/gannet/gannet-agent.sock jobs`.
- To let people use it, add `group:gannet` to
  [`allowed_users`](settings.md#who-may-use-gannet) and the people to that group.
- gannet can only copy where the `gannet` user may write. The unit also keeps the home
  folders and the system read-only.
