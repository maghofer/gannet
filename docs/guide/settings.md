# Settings

[← Guide](../guide.md)

![Settings, with its categories on the left](../images/settings.png)

## In the window

| Category | What you find there |
| --- | --- |
| **New transfers** | The [options](copying.md#options) new transfers start with |
| **Appearance** | The accent color, the [window background](#window-background), and the smooth speed graph. Turn the graph's setting off on a slow PC. |
| **Background** | [Start at login, keep the PC awake, quit gannet](background.md) |
| **Windows** | [The right-click menu and the paste shortcut](paste.md) (only on Windows) |
| **Network and access** | The address gannet listens on, and [who may use it](#who-may-use-gannet) |
| **Updates and about** | [Updates](updating.md), the version, and where the settings file and the log are |

Every switch applies at once. Only **Network and access** has a **Save** button, once you
have typed something. gannet says so if a change needs a restart.

The name of this PC, its shared folders, the receive folder and encryption are in
**Devices**. See [Copying between PCs](between-pcs.md).

## Window background

Under **Appearance** you choose what lies behind the window's contents:

| Choice | What you see | Where |
| --- | --- | --- |
| **Solid** | gannet's plain dark gray | Everywhere |
| **Color** | A soft gradient in the accent color | Everywhere |
| **Mica**, **Mica Alt** | The colors of your wallpaper; Mica Alt shows more of them | Windows 11 (22H2 or later) |
| **Blur** | What is behind the window, blurred | Windows, Mac, and Linux desktops that offer it on Wayland |

**Where it shows** is the whole window, or only its frame, with the transfers on plain gray.
**Tint** is how much of gannet's gray lies over it.

## The settings file

Most people never need it. It is useful on a [PC without a screen](headless.md).
`gannet info` shows where it is, and gannet reads it when the agent starts.

```toml
name = "Scanner room"
listen = "0.0.0.0:7700"
receive_folder = 'E:\incoming'
allowed_users = ['DOMAIN\operator']

[exports]
scans = 'D:\scans'
grading = 'D:\grading'

[audiences]
scans = "trusted"
```

| Setting | What it does | Without it |
| --- | --- | --- |
| `name` | The name other PCs see | The two-word name |
| `listen` | Address and port for other PCs | This PC only receives |
| `visible` | `false` hides this PC and keeps the address | Visible if `listen` is set |
| `encrypt` | `false` allows [unencrypted copies](encryption.md) | On |
| `keep_awake` | `false` lets the PC [go to sleep](background.md#sleep) during copies | On |
| `receive_folder` | Where received files go | `Downloads/gannet` |
| `ask_receive_folder` | `true` asks for a folder each time; `gannet accept` then needs `--dest` | Off |
| `allowed_users` | [Who else may use gannet](#who-may-use-gannet) on this PC | Only you and administrators |
| `[exports]` | Shared folders, as `name = 'path'` | None |
| `[audiences]` | Who may see each shared folder: `"trusted"`, `"anyone"`, or a list of keys (fingerprints) | **Open to everyone** on the network |

In the example, `scans` is for trusted PCs, and `grading` is open to everyone.

`--listen` and `--export` on the agent's command line win over the file for that run.
`--config` names another file.

## Who may use gannet

This is about accounts **on this PC**. Other PCs can never control gannet here.

At first, only the account that gannet runs as and administrators can use it. To let
others in, add them in **Settings** under **Network and access**, or to `allowed_users`:

| System | What to write |
| --- | --- |
| Windows | Accounts: `NAME`, `DOMAIN\NAME`, `.\NAME`, or a SID |
| Linux, macOS | One group: `group:NAME` |

- Changes take effect when the agent starts again.
- A name that doesn't exist keeps the agent from starting, with an error.
- Someone who isn't on the list is told to ask an administrator.

<details>
<summary><b>How this is enforced</b></summary>

The window and `gannet` talk to the agent through a named pipe on Windows, or a Unix
socket.

- On Windows, the pipe is open only to the accounts on the list, SYSTEM and
  administrators. It refuses logons over the network.
- On Linux and macOS, the socket has the mode `0600`, or `0660` with the group.
- The agent checks each connection again against the same list.

</details>

## Where gannet keeps its files

| What | Windows | Linux and macOS |
| --- | --- | --- |
| Agent's state folder | `%LOCALAPPDATA%\gannet` | `~/.local/state/gannet` |
| Window's own files | `%LOCALAPPDATA%\gannet\gui` | `~/.local/state/gannet/gui` |

A [Windows service](headless.md#windows-service) or a [server
account](headless.md#linux-server-with-its-own-account) uses another state folder.

| File | What is in it |
| --- | --- |
| `settings.toml` | The settings above |
| `identity.key` | This PC's [key](between-pcs.md#names-and-keys). Keep it. |
| `trusted.toml` | The PCs you trust, and up to eight earlier addresses for each |
| `devices.toml` | PCs you added by address |
| `drops.toml` | Files you sent that are not copied yet |
| `gui/favorites.txt` | Your favorites, one path per line |
| `gui/recent-peers.txt` | PCs you recently copied from |
| `gui/prefs.txt` | The window's place and size, and the folders you last picked in |
