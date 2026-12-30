# Compare two folders

[← Guide](../guide.md)

gannet can check whether a copy still has the same contents as the original. It copies
nothing and needs no checksum list, so it also works for copies you made with Explorer,
robocopy, rsync or another program.

## Compare

1. Click **Check files** and choose **Compare two folders…**.
2. Choose the folder with the originals under **Original**, and its copy under **Copy**.
   Choose the two folders that match each other: `D:\scans\reel1` and
   `E:\archive\reel1`, not `E:\archive`.
3. Click **Compare**.

```sh
gannet compare D:\scans\reel1 E:\archive\reel1
```

gannet reads each file from both disks, not from the system's cache, and changes nothing.

| Result | Meaning |
| --- | --- |
| **The same** | The copy has the same contents. |
| **Different** | The contents differ. The line below says how: another size, or another checksum. |
| **Missing** | The file is not in the copy. |
| **Unreadable** | One of the two files can't be read. |
| **Not checked** | The original is a link and the copy is a file, or it is nothing gannet can read. |
| **Only in the copy** | The original doesn't have this file. It is counted, but is not a problem. |

To find files that are only in one of the folders, look at **Missing** and **Only in the
copy**. To count extra files as a problem, compare the other way round.

## Good to know

- Files of different size are not read, because they can't be the same.
- If the two folders are on different disks, both are read at the same time. The
  comparison takes about as long as reading the slower one.
- Size and speed count each file once, although gannet reads it twice.
- Dates, attributes and empty folders are not compared. Neither are files the system
  makes by itself: `Thumbs.db`, `desktop.ini` and `.DS_Store`.
- Two links are the same if they lead to the same place.
- Both folders have to be on this PC, on a drive or on a network share it can open.
- It is a transfer like any other: it waits for others on the same disks and goes on when
  you close the window. You can cancel it, but not pause it. **Compare again…** repeats
  it.

To check later whether files have changed, without the original, use a
[checksum list](checksums.md).
