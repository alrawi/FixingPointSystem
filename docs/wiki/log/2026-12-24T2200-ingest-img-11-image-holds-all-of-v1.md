## [2026-12-24] ingest | The image holds all of v1, in five formats that a release can carry (IMG-11)

- The image holds the modules of `tools/release/modules.sh`, the controller with the web UI and its version, and `/etc/fps-release`. `fps-modules.service` installs the modules into the controller registry on the first boot.
- The Ubuntu base image is fixed at `release-20261213` by address and SHA-256.
- `image/release-files.sh` writes the five formats compressed with zstd, each below 2 GiB, and their checksums. The workflow `image-release` builds, packs, and boots them.

## Shared page notes

none
