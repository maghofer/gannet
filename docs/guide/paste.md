# Copy and paste with gannet

[← Guide](../guide.md)

Start a copy from your file manager, without opening gannet first. Ctrl+V stays as it is,
so you choose each time which of the two copies.

## On Windows

| Way | What you do | What happens |
| --- | --- | --- |
| **Copy with gannet…** | Right-click files or folders | gannet opens with a new transfer. You choose the target. |
| **Paste with gannet** | Copy files with Ctrl+C, then right-click a folder, a drive or the empty space in one | gannet copies them there. |
| **Ctrl+Shift+V** | Copy files with Ctrl+C, then press the keys in the open folder | gannet copies them there. |

**The menu entries** are added by the installer. **Settings** turns each on and off under
**Windows**, and an update leaves your choice. In Explorer on Windows 11, they are under
**Show more options**; Shift+right-click goes there directly. Other file managers that
show the entries of other programs have them too.

**The shortcut** is off at first. Turn on **Paste with a shortcut** in **Settings** under
**Windows**. The button beside the switch takes other keys.

- It works in Explorer, on the desktop and in [Arke](https://github.com/Koimsurai/Arke).
  Everywhere else, the keys do what they always did.
- In a place that is no folder, such as This PC, gannet opens and asks for the target.

## On Linux

There is a command for it, which you can put on a key or in your file manager's menu:

```sh
gannet-gui --paste /mnt/archive/reels
```

[Using gannet from scripts, shortcuts and file managers](../scripting.md) shows how, for
GNOME, KDE, COSMIC, Cinnamon and Xfce.

## While it copies

- **No window opens.** If the copy takes longer than two seconds, an icon beside the clock
  shows how far it is. A click on it opens gannet.
- **Nothing is replaced without asking.** Files that are already there and differ stay as
  they are. gannet opens when the rest is copied, and asks. It also opens if something
  failed.
- **Cut files are moved.** After Ctrl+X, gannet reads the copies back and then deletes the
  originals. Within one drive, Ctrl+V is faster, as it only renames.
- Otherwise, the copy uses the options that new transfers start with.
