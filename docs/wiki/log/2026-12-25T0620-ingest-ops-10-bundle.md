## [2026-12-25] ingest | A release has one file to download

OPS-10 adds the bundle to `release.yml`: the programs, the modules and the notices in one archive of about 28 MB, under a name with and one without the version. The release build unpacks it as a user who is not root and runs `fps up`, `fps demo` and `fps down`, so a release whose first test fails is not made. The files of v1.0.0 keep their names. README and the notes of 1.1 name the bundle in the preparation of the release, because its address does not exist before.

The workaround for a test between two machines is not written down, because the owner took that test into 1.1 on 2026-12-25.

## Shared page notes

none
