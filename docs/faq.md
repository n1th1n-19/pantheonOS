# Questions

## Will this work on my phone?

Not yet on any phone. The Galaxy F13 is the first target. Other phones need a port; open a device
request issue with the facts the template asks for.

## Can I go back to Android?

Yes, if you made an Isis backup first: restore it partition by partition with `odin4`. On phones
where stock firmware is published you can also flash that.

## Does it need the internet?

No. Models are downloaded once; after that the assistant, speech and vision run on the phone. Cloud
models, accounts and web lookups are optional and off by default.

## Can my PC or other devices use the phone's models?

Yes, through Hermes, an OpenAI-compatible API on your home network, once you turn it on and create a
token. Those devices can ask questions; they cannot control the phone.

## Why the god names?

Every component has one so it can be named in a sentence ("Isis backs it up, Osiris installs it")
without long descriptions. The list is in [names.md](names.md).

## Why not postmarketOS or a mainline kernel?

Mainline Linux has no audio driver for the Exynos 850, and many old phones are in the same position.
Reusing the phone's own Android drivers through Halium keeps the microphone, speaker, Wi-Fi,
Bluetooth and camera working.
