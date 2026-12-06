<!-- DRAFT: review and rewrite in your own words before the first release. -->

# @TAG@ (test build, pre-release)

> This software is not provided or supported by Linden Lab, the makers of Second Life.

**This is an unofficial test build of a personal fork of Aurora Viewer.** The Aurora Viewer
project does not provide, review or support it. It is built from the branch `@REF@` at commit
`@COMMIT@`, which holds changes that are not part of any official Aurora release.

## Install

- **Windows (64-bit):** download the `windows-x64.zip`, extract it to a folder of its own (not the
  root of a drive, and not the folder of another Aurora install), then run `aurora-viewer.exe`. The
  build is unsigned, so Windows SmartScreen warns you before it runs.
- **Linux (x64):** download the `linux-x64.tar.gz`, extract it, and run `aurora-viewer` in the
  extracted folder.
- **macOS (Apple Silicon):** open the `.dmg` and drag Aurora Viewer to Applications. The app is not
  notarized: the first time, macOS refuses it. Open System Settings › Privacy & Security and choose
  **Open Anyway**.

Each file has a `.sha256` beside it to check the download.

## What may surprise you

- **No automatic updates.** This build never checks for updates and never replaces itself with an
  official Aurora release. New test builds appear on this Releases page.
- **Report problems here, not to Aurora.** Please don't use the viewer's crash window or bug-report
  button: they file issues on the official Aurora project, which doesn't support this build. Open an
  issue on this fork instead.
- **Settings are shared with official Aurora.** If you also use the official viewer on this
  computer, both read the same settings folder.

## Privacy

This fork runs no servers and collects no data. To use Second Life, the viewer sends your login
details and activity to Linden Lab's servers; Linden Lab's
[privacy policy](https://lindenlab.com/privacy) covers this. GitHub hosts this page and has its own
privacy policy.
