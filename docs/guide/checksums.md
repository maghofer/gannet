# Checksum lists

[← Guide](../guide.md)

A checksum list is a small text file with a checksum for each file. With it, you can check
later whether the files are still what they were, also without gannet.

## Save a list

- **For every copy:** tick **Save checksums** in the new transfer. gannet saves the list
  by itself when the files are in place.
- **For a finished copy:** choose **Save checksums…** in the transfer's menu or in the
  lower part. **Change folder…** picks another place for the list.

```sh
gannet copy D:\scans\reel1 --dest E:\archive --save-checksums
gannet checksums 12               # the list of job 12
gannet checksums 12 --out D:\lists\reel1.xxh128
```

| What you copied | Where the list goes |
| --- | --- |
| One folder, `reel1` | Into the copied folder: `E:\archive\reel1\reel1.xxh128` |
| One file, `take2.mov` | Beside it: `E:\archive\take2.mov.xxh128` |
| Several files or folders | Into the target, named after it: `E:\archive\archive.xxh128` |

It holds XXH3-128 checksums, in the format of `xxh128sum`.

**What is in the list:** every file that is in place, with the checksum the copy was
verified with. gannet names what it leaves out:

- files that failed, conflicts, and files that were kept as they were
- files that are gone or were changed since the copy

**Good to know**

- Files that were already there and skipped are read once for the list. Others are not
  read again.
- gannet never replaces a list. If there is one with the same content, it stays. Next to a
  different one, **Save checksums** in a new transfer writes `reel1 (2).xxh128`.
- A copy that is paused, cancelled or waits for your decision on existing files gets its
  list once it has ended.
- With **Move**, the list is saved before an original is deleted.
- If the list can't be written, the copy still counts as done, with a warning.
- With `--out`, the paths in the list start at the job's target folder if the list is not
  saved above the files.
- If the same copy ran several times, the latest run has the list.

## Check files against a list

1. Click **Check files**, then **With a checksum list…**, and choose the list.
2. gannet looks for the files in the list's folder. **Change folder…** picks another one.
3. Click **Start**.

```sh
gannet check E:\archive\reel1\reel1.xxh128
gannet check E:\archive\reel1\reel1.xxh128 --dir F:\archive\reel1
```

gannet reads each file from the disk, not from the system's cache, and changes nothing.

| Result | Meaning |
| --- | --- |
| **OK** | The file has the checksum in the list. |
| **Changed** | It has another one. |
| **Missing** | It is not there. |
| **Unreadable** | It is there, but reading it failed. |
| **Not checked** | gannet can't use this line: an unknown kind of checksum, a line it can't read, or a path that leads out of the folder. |

Files in the folder that the list doesn't have are counted too, but are not a problem.

A check is a transfer like any other: it waits for others on the same disk and goes on
when you close the window. You can cancel it, but not pause it. If the agent stops, the
check starts over when it runs again. **Check again…** repeats it.

Without a list, you can [compare the files with the originals](comparing.md).

## Lists from other programs

gannet also reads lists made by:

- `xxhsum` (XXH64, XXH3 and XXH128)
- `md5sum`, `sha1sum` and `sha256sum`

Both styles work, `<checksum>  <file>` and the one with `--tag`, from Windows or Unix.

Checksums with 32 digits may be MD5 or XXH128. If neither the list's name nor its lines
say which, a file may fit either.

To check gannet's lists without gannet, run this in the folder the list is in:

```sh
xxh128sum -c reel1.xxh128
```
