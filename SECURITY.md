# Security

## Reporting a vulnerability

Report it privately through GitHub: the **Security** tab of this repository,
then **Report a vulnerability**. Please don't open a public issue.

This is a one-person hobby project, so there is no response-time promise, but
reports are read and fixes go out on `main`. Only the latest commit is supported.

## What is in scope

- **The udev rule** (`70-ninjutso.rules`) gives the logged-in seat user read/write
  access to hidraw and USB nodes of the Ninjutso product IDs listed in it. Vendor
  ID `093a` is Pixart's and shared with other brands, so the rule matches product
  IDs too. Anything that lets it grant access to another device is a bug.
- **The firmware check** makes one HTTPS GET to `api.ninjaforce.co`. Its
  `Authorization` header is a public constant, not a secret. `--offline` skips it.
- **Parsing device replies.** Malformed or hostile reports from a device should
  fail cleanly, never crash or misbehave.

## What is not

- Firmware flashing: these tools never write firmware.
- NinjaForce's own web panel and API: report those to the vendor.
