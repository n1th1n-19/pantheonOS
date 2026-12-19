# References

Projects PantheonOS learns from, and what it takes from each. Code is reused only where the license
allows; projects marked "ideas only" are not copied.

## Linux on Android hardware

| Project | What we take |
|---|---|
| [Droidian](https://github.com/droidian) and its [porting guide](https://github.com/droidian/porting-guide) | the base method: Debian with Halium and libhybris; rootfs builder; adaptation packages; kernel config fragments ([common_fragments](https://github.com/droidian-devices/common_fragments)); Samsung `vbmeta` settings |
| [FuriOS](https://furilabs.com/changelog/) | proof the method ships as a product on a 4.19 vendor kernel |
| [Ubuntu Touch on the Galaxy A50](https://github.com/sadatdaniel/a50-halium) | Exynos audio firmware built into the kernel, Bluetooth socket fix, audio and camera findings |
| [Linux on the Galaxy M21](https://github.com/KaranVish20/m21-mobile-linux) | Exynos display through the hwcomposer at 60 fps |
| [Ubuntu Touch on the SM-T510](https://github.com/zyhazz/ubuntu-touch-sm-t510) | a 32-bit vendor with a 64-bit kernel |
| [stone-ut Halium 14 roadmap](https://github.com/alpha-liu-01/stone-ut/blob/main/docs/roadmap-halium14.md) | Halium 14 on an untouched stock vendor; the `vndservicemanager` patch |
| [lenovo-m7-linux](https://github.com/brtwrs/lenovo-m7-linux) | `cage` on hybris with a single full-screen app, armhf |
| [physwizz/E135-U-s5](https://github.com/physwizz/E135-U-s5) | F13 kernel tree |
| [Samsung-Galaxy-A13-A135F-Development](https://github.com/Samsung-Galaxy-A13-A135F-Development) | Exynos 850 kernel and device trees |
| [exynos850-mainline](https://github.com/exynos850-mainline) | mainline status for the chip, for later |
| [libhybris](https://github.com/libhybris/libhybris), [bluebinder](https://github.com/mer-hybris/bluebinder), [pulseaudio-modules-droid-modern](https://github.com/droidian/pulseaudio-modules-droid-modern), [gst-droid](https://github.com/droidian/gst-droid), [droidmedia](https://github.com/sailfishos/droidmedia) | the hardware bridges |
| [Cheip OS](https://github.com/cheipstudio-cmyk/cheip-os) | one folder per phone, no device checks in shared code, per-phone release channels, porting with an AI agent |
| [postmarketOS](https://postmarketos.org) | headless phone servers; a mainline path for later |

## Tools

| Project | What we take |
|---|---|
| [odin4](https://github.com/Llucs/odin4) | flashing Samsung phones from Linux |
| [Slint](https://slint.dev) | the UI toolkit, including the `linuxfb` backend |
| [A2UI](https://a2ui.org) | the generative UI format |
| [llama.cpp](https://github.com/ggml-org/llama.cpp) | language models; router mode, slots, grammars |
| [sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx) | speech runtime |
| [Kiwix](https://kiwix.org) | offline encyclopedia files |

## AI on old phones

| Project | What we take |
|---|---|
| [PhoneBorg](https://github.com/dzaczek/phoneborg) | one OpenAI gateway in front of many phones; failover |
| [DistAi](https://github.com/PC267/DistAi), [smartphone-llm-cluster](https://github.com/The-Geek-Freaks/smartphone-llm-cluster) | splitting a model across phones; picking a build by CPU features |
| [android-llm-server](https://github.com/Cyclenerd/android-llm-server) | the API shape for a phone model server |
| Taku OS, OpenPhone (ideas only) | an assistant with system privileges, approvals and audit logs |
| [Apple: "Hey Siri" voice trigger](https://machinelearning.apple.com/research/hey-siri) | the two-pass wake phrase design |

## Lessons that changed the plan

- llama.cpp's RPC mode has no authentication and has had critical CVEs (for example
  CVE-2026-34159). Indra runs it only inside WireGuard between paired phones.
- Splitting a model across phones adds memory, not speed. Indra splits only when a model does not fit
  on one phone, and prefers USB links.
- Phones without dot-product instructions are much slower with llama.cpp. Metis picks the build per
  CPU. The F13 is one of them: its Cortex-A55 r0p1 cores lack the instructions in hardware.
- Old batteries swell when kept at full charge, so Thor's charge limit is on by default.
