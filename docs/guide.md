# gannet guide

Pick what you want to do. Each page is short and stands on its own. New to gannet? The
[README](../README.md) says what it is and how to install it.

## Copy files

| I want to… | Page |
| --- | --- |
| Set up a copy, choose files, use filters, copy to several drives, or move files | [Copying files](guide/copying.md) |
| Follow, pause, resume or cancel a transfer | [Following transfers](guide/transfers.md) |
| Save a list of checksums, or check files against one | [Checksum lists](guide/checksums.md) |
| Find out whether a copy is the same as the original, also one made without gannet | [Compare two folders](guide/comparing.md) |
| <a id="paste-with-gannet"></a>Copy from the right-click menu or with a shortcut | [Copy and paste with gannet](guide/paste.md) |
| <a id="copying-from-the-command-line"></a>Use the terminal | [Command line](guide/command-line.md) |

## Connect PCs

| I want to… | Page |
| --- | --- |
| Send files to another PC, fetch files from one, share folders, or trust a PC | [Copying between PCs](guide/between-pcs.md) |
| <a id="encryption"></a>Know who can read along, or turn encryption off | [Encryption](guide/encryption.md) |

## Set up gannet

| I want to… | Page |
| --- | --- |
| <a id="linux"></a><a id="macos"></a><a id="windows"></a>Run gannet on a server, or on a PC without a screen | [Running gannet headless](guide/headless.md) |
| Start gannet at login, quit it, or keep the PC awake | [Running in the background](guide/background.md) |
| <a id="settings-and-who-may-use-the-agent"></a>Change settings, or let other accounts use gannet | [Settings](guide/settings.md) |
| Update gannet, or check a download | [Updating](guide/updating.md) |

## Get help

| I want to… | Page |
| --- | --- |
| <a id="open-the-ports-by-hand"></a>Find out why PCs don't see each other, or open the firewall | [Troubleshooting](guide/troubleshooting.md) |
| Ask a question or report a problem | [Issues on GitHub](https://github.com/maghofer/gannet/issues) |

## Words used in this guide

- **Agent:** the part of gannet that does the copying. It runs in the background, so
  copies go on when you close the window.
- **Transfer** or **job:** one copy, move or check. The window says transfer, the command
  line says job.
- **Source** and **target:** where files are copied from, and where they go.
- **Shared folder:** a folder on this PC that other PCs may copy from. The command line
  and the settings file call it an *export*.
- **Read back:** reading a finished file from the target again, to check what the disk
  stored.
