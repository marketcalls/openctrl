# The checks and the release move to CircleCI

Date: 2026-12-30. Status: done, every check, package and release runs there. The owner decided it, because a public
project gets few Macs at once on GitHub.
A check sometimes waited half an hour for one.

## What moves and what stays

| What | Where |
|---|---|
| All checks of a push, on macOS, Windows and Linux | CircleCI |
| The tests on a real Windows screen | CircleCI, in the same job as the checks on Windows |
| Building, trying, signing and publishing the packages | CircleCI |
| Pull requests from the copy of somebody else | GitHub, because CircleCI starts nothing for them here |
| Counting the downloads | GitHub, because the numbers are there and it needs no Mac |

## What it costs, measured on 2026-12-30

| Job | Time | Credits |
|---|---|---|
| Linux | 3 minutes | 60, from an allowance of its own |
| Mac | 4 minutes | 819 |
| Windows, with nothing kept from earlier | 32 minutes | 1,258 |

30,000 credits a month are free for macOS and Windows.

## Steps

- [x] The same steps as before, in `.circleci/config.yml`.
- [x] Two protected places for the keys. Only a version tag of this project opens them.
- [x] Green on Linux and on the Mac.
- [x] Green on Windows.
- [x] Both packages built, installed and spoken to.
- [x] The old files on GitHub removed, in the same commit that brings the new ones to `main`.
- [x] The keys put in by the owner, in one line each, because a service that keeps secrets may lose line breaks.

## What this found

Other computers showed three faults that the ones before had hidden. Two were in tests: they left connections open until a Mac
refused more, and one on Windows trusted that a letter is typed after a fixed time. The third was in the app: it could hand over a
newer list of app names than it meant to, which does no harm.
