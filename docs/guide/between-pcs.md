# Copying between PCs

[← Guide](../guide.md)

gannet copies straight from one PC to the other, without a server or an account. It has to
run on both.

**On this page:** [Get ready](#get-ready) · [Send files](#send-files) · [Receive
files](#receive-files) · [Share folders](#share-folders) · [Fetch files](#fetch-files) ·
[Trust a PC](#trust-a-pc) · [Other networks and VPNs](#other-networks-and-vpns) · [Which
connection gannet takes](#which-connection-gannet-takes) · [Names and
keys](#names-and-keys)

![The Devices tab: this PC with its shared folders on the left, the other PCs on the right](../images/devices.png)

## Get ready

1. Open the **Devices** tab and switch on **Visible to other PCs**.
2. Do the same on the other PC.
3. If the PCs don't find each other, look at the
   [firewall](troubleshooting.md#open-the-firewall).

The bottom of the window says **Visible** or **Hidden** on every tab. Hidden PCs can still
fetch files from others, but can't send or share any. Turning the switch off doesn't stop
copies that already run.

## Send files

1. In **Devices**, click **Send…** beside the other PC and choose files or a folder. You
   can also drop files onto the PC.
2. Someone there [accepts](#receive-files) them. If that PC trusts yours, it usually
   accepts by itself.

What you sent is listed in **Transfers**. **Take back** withdraws it while it is not
copied yet. Only that PC can copy the files, within 24 hours. The copy carries on after
either PC restarts.

```sh
gannet send D:\scans\reel1 --to "Scanner room"
gannet offers              # what you sent, and what others sent you
gannet unsend reel1        # take it back
```

Repeat `--to` to send to several PCs.

## Receive files

What another PC sends waits in **Transfers**. Select it and choose:

- **Accept:** copies it to your receive folder, into a folder named after the sending PC.
- **Accept to…:** asks for another folder.
- **Decline:** says no.

**Your receive folder** is `Downloads/gannet` at first. Under **Received files** in
**Devices**, **Change…** picks another one, and **Ask every time** makes gannet ask for
each transfer.

```sh
gannet accept                      # or: gannet accept "Scanner room" --dest E:\incoming
gannet decline
gannet receive-folder E:\incoming  # without a folder, it shows the current one
```

## Share folders

Other PCs can copy from the folders you share, without asking you each time. They can't
change anything in them.

1. In **Devices**, click **Add folder…** under **Shared folders**.
2. Choose who may see it:

| Choice | Who can copy from it |
| --- | --- |
| **Trusted PCs** | PCs you [trust](#trust-a-pc). New folders start with this. |
| **Chosen PCs** | Only the PCs you pick. |
| **Everyone** | Anyone on the network. |

> [!WARNING]
> A folder shared with `--export`, or added to the [settings file](settings.md#the-settings-file)
> without an audience, is open to everyone on the network. `gannet info` marks the folders
> that are not.

## Fetch files

1. In **Devices**, click **Copy from…** beside the other PC. A new transfer opens.
2. Click **Browse…** and pick from the folders that PC shares.
3. Choose a target and start.

A transfer copies from one PC at a time. A folder with more than about 50,000 files can
only be copied whole.

```sh
gannet ls --from scanner:7700                # the folders it shares
gannet ls --from scanner:7700 scans/reel1    # what is in one
gannet copy --from scanner:7700 --src scans/reel1 --dest E:\incoming\reel1
```

The command puts what is *in* `reel1` into the target. The window keeps the folder's own
name.

## Trust a PC

PCs that trust each other recognize each other by their keys. What a trusted PC sends
lands in your receive folder without asking, and it can see the folders you share with
trusted PCs.

1. Click **Trust…** beside the other PC.
2. Both PCs show a six-digit code. Compare them.
3. On the other PC, click **Accept** if the codes are the same.

To be asked anyway before a trusted PC's files are copied, choose **Ask me first** beside
**What it sends**.

```sh
gannet trust add "Scanner room"      # on one PC
gannet trust accept                  # on the other, after comparing the code
gannet trust                         # trusted PCs and open requests
gannet trust ask "Scanner room"      # ask before taking its files; --off stops that
gannet trust remove "Scanner room"
```

## Other networks and VPNs

PCs find each other by themselves only within one network (one subnet). To reach another
one:

- In **Devices**, click **Add by address…** and type its address, such as
  `192.168.5.20:7700`.
- Or run `gannet nearby add 192.168.5.20:7700`. `gannet nearby` lists all known PCs, and
  `gannet nearby remove` forgets an address.

**PCs you trust** are also looked for at the addresses they had before. Over a VPN, they
show up about 15 seconds after it connects at the latest. A PC that isn't trusted shows
only its two words there, not its name.

**Sending over a VPN** needs a connection in both directions, because the receiving PC
fetches the files. Some VPN routers don't allow that.

## Which connection gannet takes

If two PCs share more than one connection, gannet takes the fastest:

1. cable, within one network
2. connections through a router, and Wi-Fi
3. VPNs and virtual switches

Among cables, the slower of the two network cards counts. If the PC doesn't answer on one
connection within a second, gannet tries the next, also when it reconnects after an
interruption. The transfer's log says which connection it uses, and its speed.

- An address you type, as in `gannet copy --from 192.168.1.20:7700`, is used as it is.
- On macOS, gannet can't tell the speeds, so it tries the addresses in the order it found
  them.

## Names and keys

- Each PC makes a **key** when gannet first starts. The key gives it a two-word name, such
  as "Wise Cherry", and a short code. These are the same on every PC that sees it.
- **Rename…** in **Devices** gives your PC a name of its own. The two words stay beside
  it.
- The key is the file `identity.key` in the [state
  folder](settings.md#where-gannet-keeps-its-files). Keep it: without it, the PC is a new
  device to the others, and trust has to be set up again.
- Both PCs prove their keys at the start of every connection, so another PC with the same
  address is not mistaken for one you trust.
