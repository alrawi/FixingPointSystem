## [2026-12-23] decision | The owner signed off Gate 3, and asked for a plan to test the image on VMware, Hyper-V and Azure

- **Sign-off.** On 2026-12-23 the owner signed off Gate 3, the release gate of v1, on the report of the run of record at `79a805c8` (`tests/gates/gate3/results/2026-12-23-fps-qa06-record`, 46 of 46 checks). The readings listed in the report are part of it: throughput adds both directions, the bar runs send fill bytes and no HTTP/1.1 message, one agent carries both sides, and the images booted under QEMU with KVM only.
- **Machine names.** The owner keeps the machine names and the CPU model in the files of the repository.
- **Platforms.** The owner offered a VMware Workstation test and an Azure account. IMG-08 corrects the image first and needs nobody, IMG-09 tests the OVA on VMware, and IMG-10 tests the VHD on Azure and the VHDX on Hyper-V. They are not part of Gate 3. The vetting agent confirmed the three faults of IMG-08 in the code and changed the AF_XDP items, which as first written tested nothing.
- **Not decided here.** The release of v1 stays with the owner.

## Shared page notes

none
