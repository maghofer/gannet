# Running in the background

[← Guide](../guide.md)

gannet has two parts. The **window** shows what is going on. The **agent** does the
copying in the background, so copies go on when you close the window.

This page is about a PC you log in to. For servers, see [Running gannet
headless](headless.md).

## Start at login

The window starts the agent when it is needed. If the agent starts when you log in, other
PCs can reach this one without the window, and copies continue after a restart.

Switch on **Start when I log in** in **Settings** under **Background**. On Windows, Setup
has the same choice, ticked at first. On Linux and macOS, it is off at first.

<details>
<summary><b>Linux: files, log and good to know</b></summary>

- The switch adds a systemd unit, `~/.config/systemd/user/gannet-agent.service`. No
  administrator's password is needed.
- **Turn the switch off before you delete gannet.** The agent of an AppImage is a copy in
  `~/.local/share/gannet`, which would still start.
- A unit with that name that you wrote yourself is only turned on and off, not changed.
- Without systemd, gannet uses an entry in `~/.config/autostart`. Desktops start what is
  in there; a plain window manager may not.
- To start the agent before you log in, run `sudo loginctl enable-linger $USER`.
- The log: `journalctl --user -u gannet-agent`.

</details>

<details>
<summary><b>macOS: files, log and good to know</b></summary>

This has only had short tests on one of GitHub's Macs, none on a Mac in use.

- gannet has to be in Applications, not on the disk image.
- The switch writes `~/Library/LaunchAgents/io.github.maghofer.gannet.agent.plist`. **Turn
  it off before you delete gannet.**
- From macOS 13 on, gannet is also listed in System Settings › General › Login Items. If
  it is off there, the agent doesn't start, although gannet's switch still shows on.
- From macOS 15 on, macOS asks whether gannet may find devices on your local network.
  Allow it, or gannet can't reach other PCs. You can change this in System Settings ›
  Privacy & Security › Local Network.
- The log: `~/Library/Logs/gannet-agent.log`.

</details>

## Quit gannet

Closing the window doesn't stop the agent. To stop it, click **Quit gannet** in
**Settings** under **Background**. gannet asks first if this interrupts something.

- Copies to this PC go on when gannet starts again. Those with **Auto-resume** off wait
  for you to resume them.
- On a Mac, the button is called **Quit and stop the agent**. **Quit gannet** in the menu
  bar (Cmd+Q) only closes the window.
- An agent that runs as a Windows service is started and stopped by Windows.

## Sleep

While files are copied or checked, the PC doesn't go to sleep by itself. The screen may
still turn off. This also counts when another PC copies from this one, but not for
transfers that only wait.

To turn this off, use **Keep this PC awake** in **Settings** under **Background**.

| System | What still puts the PC to sleep |
| --- | --- |
| Windows | Closing the lid or choosing Sleep. A laptop with Modern Standby on battery also goes to sleep, five minutes later than it is set to. |
| Linux | Usually closing the lid. Choosing Suspend may be refused, or ask first. Some desktops may still suspend by themselves. |
| macOS | Closing the lid or choosing Sleep. |

A copy that was interrupted by sleep goes on when the PC wakes up.

On Linux, gannet uses a systemd inhibitor lock, which `systemd-inhibit --list` shows. An
agent that runs as a system service may only be allowed to hold off systemd's own idle
action. On macOS, gannet uses `caffeinate -i`. If the system refuses, the agent's log says
so.

## Only one window

Starting gannet again brings its window to the front. Some Linux desktops only highlight
it in the panel.

- `gannet-gui --job ID` opens the window at that transfer.
- `gannet-gui --api PATH` always opens a window of its own, for an agent on another pipe
  or socket. The right-click menu does not reach it.
