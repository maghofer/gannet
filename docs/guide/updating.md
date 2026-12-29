# Updating

[← Guide](../guide.md)

The window shows a line at the top when there is a new version. Click **Update** there or
in **Settings** under **Updates and about**.

| How you installed gannet | How to update |
| --- | --- |
| Windows installer, for one account | **Update** |
| AppImage | **Update** |
| Linux or macOS, with `gannet-agent service install` | [`gannet update`](headless.md#update) |
| Anything else: `.zip`, `.tar.gz`, `.dmg`, Windows for all users, Windows service, AppImage in a read-only folder | The window links to the download |

## What happens to running copies

gannet downloads the new version while copies go on.

- **Windows:** the installer waits until nothing is copied in either direction, no other
  PC is connected, and nothing waits for your answer. Then the window closes and opens
  again as the new version. Your choices from Setup stay.
- **AppImage:** the window closes and opens again at once. Copies go on in the agent,
  which is replaced when nothing is copied any more. The file keeps its place and name, so
  links to it still work. A new version that doesn't start on your system replaces
  nothing.

## When gannet looks for updates

The window asks GitHub for the newest release a few seconds after it opens, and then once
a day. It sends nothing about you or your files; GitHub sees your address, as with any
request.

- **Settings** has the switch to turn this off, and **Check now**, which also says why a
  look failed.
- If you close the line about a new version, it stays away until the next one.
- The agent never looks. `gannet` looks only when you run `gannet update`.

## Is the download genuine?

gannet installs a download only if its checksum is in the release's list, and that list is
signed with gannet's release key. The key is not on GitHub. So someone who can change the
releases there still can't get another program installed this way. It does not protect
against a change to the source code before a release is built.

**To check a download yourself:**

1. Download the file, `SHA256SUMS.txt` and `SHA256SUMS.txt.minisig` from the release, and
   [`release.pub`](../../crates/gannet-update/release.pub).
2. Check the list with [minisign](https://jedisct1.github.io/minisign/):

   ```sh
   minisign -V -p release.pub -m SHA256SUMS.txt
   ```

3. Compare the file's SHA-256 checksum with the one in the list.

## The Windows installer in scripts

The installer and the uninstaller stop the agent, but ask first if that would interrupt
something. The installer can also wait until nothing would be.

| Option | What it does |
| --- | --- |
| `/SILENT`, `/VERYSILENT` | Run without questions. If something would be interrupted, nothing is changed and the exit code is 7 (uninstaller: 1). |
| `/STOPCOPIES` | Go ahead anyway. Copies continue at the agent's next start. |
| `/OPENWINDOW` | Open the window at the end. |
