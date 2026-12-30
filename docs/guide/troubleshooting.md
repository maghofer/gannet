# Troubleshooting

[← Guide](../guide.md)

**On this page:** [Another PC doesn't show up](#another-pc-doesnt-show-up) · [Open the
firewall](#open-the-firewall) · [Older versions of gannet](#older-versions-of-gannet) ·
[Other problems](#other-problems) · [Find the log](#find-the-log)

## Another PC doesn't show up

Check these in order:

1. gannet runs on both PCs.
2. **Visible to other PCs** is on, on the PC that is missing.
3. The [firewall](#open-the-firewall) on that PC lets gannet through.
4. Both PCs are in the same network. If not, or over a VPN, [add the PC by its
   address](between-pcs.md#other-networks-and-vpns).
5. On a Mac with macOS 15 or newer, gannet is allowed in System Settings › Privacy &
   Security › Local Network.

If the PC shows up but can't be reached, the firewall is the most likely cause.

## Open the firewall

| Port | What for |
| --- | --- |
| TCP 7700 | Copies, offers and requests to trust |
| UDP 5353 (mDNS) | So that PCs find each other |

If you changed the port under **Network and access**, use that one in place of 7700.

On Windows and macOS, allow gannet in the system's own firewall if that blocks it.

### Linux, in the window

While this PC is visible, gannet looks for firewalld and ufw. If one may be in the way,
**Devices** and new transfers to another PC say so:

- **Open the ports…** asks for an administrator's password and adds the rules for good.
- **Copy the commands** puts the same commands on the clipboard, to run in a terminal.

<details>
<summary><b>If the notice doesn't go away, or the button doesn't work</b></summary>

- ufw shows its rules only to administrators, so gannet can't see whether the ports are
  already open. If they are, close the notice.
- On some systems, firewalld doesn't answer without a password either. gannet then reads
  the zone files in `/etc/firewalld/zones`, if it may.
- The button needs a program that asks for passwords (a polkit agent). GNOME, KDE and
  COSMIC have one; a plain window manager may not.
- With firewalld, the rules go into the zones that this PC's network cards are in.
- The rules stay when you turn **Visible to other PCs** off. The agent and the `gannet`
  command never change the firewall.

</details>

### Linux, by hand

With firewalld (Fedora, RHEL, openSUSE):

```sh
sudo firewall-cmd --permanent --add-port=7700/tcp
sudo firewall-cmd --permanent --add-service=mdns
sudo firewall-cmd --reload
```

With ufw (Ubuntu, Debian), if `sudo ufw status` says active:

```sh
sudo ufw allow 7700/tcp
sudo ufw allow 5353/udp
```

## Older versions of gannet

It is best to have the same version on both PCs. With an older one, some things don't
work:

| If one PC has | This is missing |
| --- | --- |
| 0.10.6 or older | Whether the source or the network [limits the speed](transfers.md#what-limits-the-speed). |
| 0.8.0 or older | Encryption. A PC that has encryption on, which is the default, refuses the connection. Update the older PC, or turn [encryption](encryption.md) off on the newer one. |
| 0.7.0 or older | The names of files that were left out (only their number is known), missing frames in what another PC sent, and whether a copy failed on the other PC. The connection is chosen by the speed of only one PC's network cards. |
| 0.5.1 or older | Empty folders. Lists of a shared folder end after 5,000 files. |

## Other problems

| What you see | What it means |
| --- | --- |
| "This account may not use the agent" | The agent runs as another account. An administrator can [let yours in](settings.md#who-may-use-gannet). |
| "limited by the source", "… network" or "… target" | That part of the copy is [the slow one](transfers.md#what-limits-the-speed). |
| A target says it "sets the pace" | It is the slowest target, and the others wait for it. |
| A file is still called `.partial` | It is not finished. [Resume](transfers.md#pause-cancel-and-delete) the transfer. |
| A transfer stays **Queued** | It waits for another one that uses the same disk. **Start next** moves it up in [the queue](transfers.md#the-queue). |
| The agent doesn't start after a change to `allowed_users` | A name in the list [doesn't exist](settings.md#who-may-use-gannet). |

## Find the log

Each transfer has its own **Log** in the window. The agent's log is here:

| System | Log |
| --- | --- |
| Linux, started at login or with `service install` | `journalctl --user -u gannet-agent` |
| Linux, with its own account | `journalctl -u gannet-agent` |
| macOS | `~/Library/Logs/gannet-agent.log` |
| Windows service | `%ProgramData%\gannet\logs\agent.log` |

For anything else, or if this page didn't help, [open an
issue](https://github.com/maghofer/gannet/issues).
