# Release checklist

For Zach, in order. State of GitHub as of 21 December 2026.

## Decide first

- [ ] **What is in the release.** The branches to merge into `main`, and whether several moons and the new visuals wait for the next one.
- [ ] **The version.** `version` in [Cargo.toml](../Cargo.toml), now `0.1.0`. The zip's name follows it.
- [ ] **Remote branches.** Going public shows every branch on GitHub with its history. Besides `main` there are three. Keep them, or delete them on GitHub first (local copies stay):

  | Branch | Commits not in `main` on GitHub | Content |
  |---|---:|---|
  | `claude/exp-046-gpu` | 8 | GPU runs of the lane depth study |
  | `claude/exp-049-wrap-fix` | 7 | The wrap fix that was not adopted |
  | `codex/exp-046` | 3 | Evaluator of the lane depth study, before its results |

- [ ] **Home folder names.** 91 tracked files contain `C:\Users\zachd` or the Mac equivalent, mostly in the research archive. They show a user name, no secret. The archive is sealed, so I suggest leaving them.

## Build and try

- [ ] Merge, then run the usual checks on `main` (see [AGENTS.md](../AGENTS.md)).
- [ ] Run the GPU tests with `COSMOS_REQUIRE_GPU=1`, so that none is skipped, and the two long ones that are ignored by default: `cargo test --release -p cosmos-gpu --test compact -- --ignored`.
- [ ] With a clean working tree, build the zip into `target\package`:

  ```powershell
  powershell -NoProfile -ExecutionPolicy Bypass -File scripts\package-windows.ps1
  ```

- [ ] Extract it somewhere new, open `cosmos-engine.exe`, throw the moon, save, replay.
- [ ] If you can, try it on another PC, best one with an Intel card or an AMD one, and no developer tools.

## Publish

- [ ] Push `main`. Check that the README reads well on GitHub.
- [ ] Settings → General → Danger Zone → **Change visibility** → Public. Copies others make in the meantime stay out there if you change it back.
- [ ] Look at the repo page signed out. The licence should show as MIT.
- [ ] Releases → **Draft a new release**. New tag `v0.1.0` on `main`, upload the zip, tick **Set as a pre-release**, publish.
- [ ] In the release text, give the SHA-256 the script printed, the tested hardware (from [PLAYING.md](PLAYING.md)), and this warning:

  > Windows may say "Windows protected your PC" because the program is not signed. If you downloaded it from this page, choose **More info**, then **Run anyway**.

- [ ] Download the zip from the release page in a browser and open it once, to see what others see.

## Later

- **Signing.** A code signing certificate puts your name in the warning instead of "Unknown publisher". It costs money every year, and the warning can still appear until enough people have downloaded the program.
