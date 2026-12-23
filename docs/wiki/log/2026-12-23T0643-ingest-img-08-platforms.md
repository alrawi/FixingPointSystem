## [2026-12-23] ingest | IMG-08 management port and first boot data on VMware, Hyper-V and Azure

- **Port.** `fps-mgmt-net` skips a virtual function under a synthetic adapter, takes a VMBus adapter before any other, and among VMBus adapters the lowest interface index. PCI is unchanged. It runs after `cloud-init-local`, whose Azure datasource does DHCP on `eth0`.
- **Data.** The datasource list of the image never took effect: `90_dpkg.cfg` of the Ubuntu cloud image sorts after `90-fps.cfg`. The file is now `99-fps.cfg` with NoCloud, ConfigDrive, Azure, VMware, OpenStack, Ec2, GCE, None. Ec2 and GCE stay for the targets of the specification and are not tested. The other datasources of Ubuntu's list (Oracle and more) are no longer enabled. OVF is left out, because `convert.sh` declares no properties and no transport.
- **linux-modules-extra** stays out (image README). `gve` and `pci-hyperv`/`mana` are only there, so this departs from the Google (gVNIC) and Azure (accelerated networking) rows of the specification.
- **Boot test.** Profiles `virtio`, `secureboot`, `vmware-vmxnet3`, `vmware-e1000`.
- **Not shown.** Nothing ran on VMware, Hyper-V or Azure. No platform is supported on the strength of this package.

### Shared page notes

- Testing page: `make test-img` now includes `image/tests/mgmt-port-test.sh` and `image/tests/ds-identify-test.sh` (the second prints a NOTE without cloud-init).
- `mk/img.mk`: add `image/tests/mgmt-port-test.sh image/tests/ds-identify-test.sh` to `IMG_SHELL_FILES`.
- `.github/workflows/image.yml`: add `ovmf` to the package list of "Install the host packages", and set `FPS_TEST_PROFILES: virtio secureboot vmware-vmxnet3 vmware-e1000` for the boot step when the accelerator is KVM. Without it the boot test runs `virtio` only.
