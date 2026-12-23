## [2026-12-23] ingest | IMG-08 management port and first boot data on VMware, Hyper-V and Azure

- **Port.** `fps-mgmt-net` skips a virtual function under a synthetic adapter, takes a VMBus adapter before any other, and among VMBus adapters the lowest interface index. PCI is unchanged. It runs after `cloud-init-local`, whose Azure datasource does DHCP on `eth0`.
- **Data.** The datasource list of the image never took effect: `90_dpkg.cfg` of the Ubuntu cloud image sorts after `90-fps.cfg`. The file is now `99-fps.cfg` with NoCloud, ConfigDrive, Azure, VMware, OpenStack, None. The other datasources of Ubuntu's list (Ec2, GCE, Oracle and more) are no longer enabled.
- **linux-modules-extra** stays out (image README).
- **Boot test.** Profiles `virtio`, `secureboot`, `vmware-vmxnet3`, `vmware-e1000`.
- **Not shown.** Nothing ran on VMware, Hyper-V or Azure. No platform is supported on the strength of this package.

### Shared page notes

- Testing page: `make test-img` now includes `image/tests/mgmt-port-test.sh` and `image/tests/ds-identify-test.sh` (the second prints a NOTE without cloud-init).
- `mk/img.mk`: add `image/tests/mgmt-port-test.sh image/tests/ds-identify-test.sh` to `IMG_SHELL_FILES`.
- `.github/workflows/image.yml`, optional: add `ovmf` to the package list of "Install the host packages" and `FPS_TEST_PROFILES: virtio secureboot vmware-vmxnet3 vmware-e1000` to the boot step. Without it, `boot-test.sh` does both by itself when `GITHUB_WORKFLOW` is `image`.
