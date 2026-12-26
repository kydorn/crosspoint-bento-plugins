# Changelog

## 0.1.0

- Native dessen + XPUI Firmware Downloader replacing the old web plugin:
  on-device Wi-Fi, Stable / Release candidate / Nightly channels, device
  picker for all ten site ids, editable download folder with the old
  `config.json` shape, direct downloads to the SD card with progress/error/
  cancel states, streaming metadata parsing, and the scrollable Nightly
  changelog.
- RoundedRaff-matched screen styling: solid black rounded-20 selected row
  cards with white text, 20 px side margins, 6 px row gaps, bold titles,
  clean white rows, an uppercase outlined Nightly changelog heading chip and
  small-face changelog text.
- Screen walks with fabricated network fixtures, goldens, and host unit tests
  for the pure parsing/config rules.
- Verified on the X4 Pro emulator with the RoundedRaff theme and live HTTPS:
  channel checks, the Nightly changelog (including scrolling), and a real
  nightly download saved to `/firmware/crosspoint-20261225-bc9d22c-x4pro.bin`
  (5,336,224 bytes). Emulator screenshots are in `screenshots/`.
