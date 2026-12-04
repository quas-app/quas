## Install

1. Download `Quas-…-universal.dmg` below. It runs on Apple silicon and Intel Macs.
2. Open it and drag Quas to Applications.
3. Quas is not signed by an Apple Developer ID yet, so macOS stops it the first time. Open it once, then go to System Settings › Privacy & Security and choose **Open Anyway** next to the message about Quas. Or, in Terminal:

   ```sh
   xattr -dr com.apple.quarantine /Applications/Quas.app
   ```
