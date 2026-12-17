# PSP-Connect Pro

Part of PSP-Connect Pro. Copyright (C) 2026 Mahir Hassan. All rights reserved.
Not covered by the licence of the files outside this folder.

This folder is what the Pro version adds to PSP-Connect's PC programs: adding a friend first,
inviting friends, and the check of Raven Suite Pro's entitlement (`connect.friends`). Nothing
changes on the PSP: its files are the base version's, byte for byte.

| File | What it is |
|---|---|
| `app/entitlement.rs` | The module `pspconnect::pro`: reads the hub's `entitlement.json` and checks its signature, this PC and the dates, as Raven Suite's `docs/entitlement.md` says. Nothing in it goes online. |
| `app/friends_pro.rs` | Continues the friends worker of `pc/app/src/friends.rs`: `add_first` and `invite`, and the tests of two PCs becoming friends. |

## Building

With this folder in the tree, `.\build.ps1` builds and tests the Pro version (`out\PC`), and
`npm run bundle` in `desktop/` makes the Pro version for Linux and macOS. For the base version
from this tree set `RAVEN_BASE=1` first (`$env:RAVEN_BASE = '1'`). By hand:

```sh
(cd pc && cargo test --workspace --features pspconnect/pro)
(cd desktop/src-tauri && cargo test --features pro)
```

A plain `cargo build` here stops with a line that says which of the two to ask for. The
program names, the window, the folders and the release files are the same as the base
version's: Raven Suite puts one in the other's place. The Pro version shows its version as
"1.1.0 Pro".

## Releasing

After the base version's release `connect-vX.Y.Z` is in `ryukinouu/raven-suite-releases` (the
PSP's files come from it):

1. Build on Windows (`.\build.ps1 pc`) and sign `out\PC\PSP-Connect.exe`.
2. Make the release a draft in the private `ryukinouu/raven-suite-pro-releases`:
   `gh release create connect-vX.Y.Z out/PC/PSP-Connect.exe --repo ryukinouu/raven-suite-pro-releases --title "PSP-Connect X.Y.Z Pro" --notes-file release-notes/vX.Y.Z.md --draft`
3. Push the tag `vX.Y.Z` to this repository. `.github/workflows/pro-release.yml` builds and
   tests the Linux and macOS programs, adds them to the draft and publishes it. It needs the
   secret `RELEASES_TOKEN`: a fine-grained token that reads `ryukinouu/raven-suite-releases`
   and writes `ryukinouu/raven-suite-pro-releases` (Contents).

The programs carry aemu's PSP modules and its game server (GNU GPL, version 3), as separate
programs of their own. Their source is the public repository's, and the base release's source
zip has it.
