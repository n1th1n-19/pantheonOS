# Licensing

PantheonOS code is GPL-3.0 ([LICENSE](../LICENSE)).

## What we combine with

| Component | License | Fits GPL-3.0 |
|---|---|---|
| libhybris, droidmedia, halium-boot, sherpa-onnx, A2UI, odin4 | Apache-2.0 | yes (GPL-3.0 accepts Apache-2.0) |
| libgbinder | BSD-3-Clause | yes |
| gst-droid, pulseaudio-modules-droid, qt hwcomposer plugins | LGPL-2.1 | yes |
| wlroots, cage | MIT | yes |
| Piper (piper1) | GPL-3.0 | yes |
| Slint (Ra) | GPL-3.0, or Slint's royalty-free or commercial licenses | yes, used under GPL-3.0 |
| Inter font (Eos, Ra) | SIL Open Font License 1.1 | yes; the license ships next to the font in `crates/ra/ui/` |
| Linux kernel | GPL-2.0 | separate program; its source is published per phone |

## Rules

- Do not link GPL-2.0-only code into the same program as Apache-2.0 code. For example,
  droidian-camera (GPL-2.0) is not reused; Horus is our own.
- Vendor firmware and Android vendor libraries are never distributed. PantheonOS loads the copies
  already on the phone's `vendor` partition.
- Kernel source for every phone PantheonOS ships for is published alongside the release.
- Models are downloaded by the user through Mimir, with the license shown, and are never bundled.
- Contributions are accepted under the Developer Certificate of Origin (`git commit -s`); there is
  no CLA.
