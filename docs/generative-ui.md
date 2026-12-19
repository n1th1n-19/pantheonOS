# Generative UI

The assistant answers with interface, not only text. "What's on today?" returns a timeline card.
"Set a 10 minute timer" returns a running timer. "Pair my speaker" returns a device list with
buttons.

## Protocol

PantheonOS uses [A2UI](https://a2ui.org) v0.9, an open (Apache-2.0) format for agent-driven
interfaces. The model writes declarative JSON messages (`createSurface`, `updateComponents`,
`updateDataModel`) that may only name components from Ra's catalog. It never writes code or HTML.
Surfaces appear while the model is still writing them.

## Renderer

`a2ui-slint` (to be written in phase 5, as its own open-source crate) parses A2UI and draws each
component with native Slint widgets. No Slint renderer exists yet.

## The Pantheon catalog

About 15 components, because small models do better with a short list:

Card, Text, Image, Row, Column, List, Button, Toggle, Slider, TextField, Chips, Progress, Timer,
Chart (line, bar, sparkline), MediaPlayer, CameraView, Confirm.

Smaller catalogs can be switched in for weaker models or for guests.

## Getting good output from small local models

1. The output is constrained by a JSON schema grammar built from the catalog.
2. Common requests use prebuilt surface templates; the model only fills in the data.
3. The model designs a full layout only for new kinds of requests.
4. A cloud model, when the owner chose one, can design richer surfaces.

## Actions

Buttons call Apis methods. A tap is the user's own action, but it still passes through Anubis
permissions and the ask-first rules: a generated "Wi-Fi off" button still asks.

## Screens that are never generated

Lock screen, Gaia, permission prompts, confirmation dialogs, the kill switch screen, security
settings and the PIN pad are hand-built. They draw on a reserved layer that generated surfaces cannot
cover, so a generated screen cannot imitate them.

## Where surfaces come from

- The assistant.
- Plugins and connectors, through the Apis `ui.render` call (a sensitive permission).
- Devices using Hermes, which can only post to the notification inbox, never full screen.

## Home screen

The home screen is a generated "today" surface. Any generated surface can be pinned as a widget and
refreshes through its data bindings. Theme tokens style every generated component, so generated
screens match the hand-built ones. A developer mode shows the raw A2UI next to the result.
