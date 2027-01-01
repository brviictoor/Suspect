# Changes in this fork

This is an unofficial fork of [Suspect](https://github.com/DKSus17/Suspect) by DKSus17. The number before the dash is the original version it is based on, and the one after it is the fork's own.

## v3.3.1-0.0.2

Based on [Suspect v3.3.1](https://github.com/DKSus17/Suspect/releases/tag/v3.3.1).

SUSPECT NATIVE:

- Includes [pull request 70](https://github.com/DKSus17/Suspect/pull/70) by Exxxy, which no release of the original has yet: shorter mesh shaders, less waiting on the PCIe bus, and the picture's exposure handed to DLSS models J and K.
- The pull request also lowers the recording threads to the game's own 5 on NVIDIA cards, which turns on asynchronous compute. Here the default is still half of the processor's threads, 6 to 8. On an RTX 4060 Ti with a Ryzen 7 5800X3D at 1080p, the card waited 4.9 ms a frame for work with 5 threads and 2.8 ms with 8, in two short sessions. To try asynchronous compute, set **F1 → Advanced → Recording threads** to the game's own 5.
- On NVIDIA cards, two compute shaders after Tequila and vodka-continued replace the game's. On an RTX 4060 Ti at 1080p, with made-up inputs, the second filter of the reflections went from 1.17 to 0.91 ms and the sun's distant shadow from 0.70 to 0.31 ms. `SUSPECT_NATIVE_SHORT_PROGRAMS=0` turns them off.
- On Intel processors, the game's 19 `insertq` instructions, which only AMD's have, become plain code after LarpCity's larp. Each one used to raise an exception every time it ran. This has not been tried on an Intel processor yet. `SUSPECT_NATIVE_PATCH_INSERTQ=0` turns it off.
- The pull request builds the structures for ray tracing on a second queue of the card, beside the rest of the frame. Lights and walls in a shop flashed with it on an RTX 4060 Ti, so it is off here. `SUSPECT_NATIVE_PC_RENDER_BUILDS_BESIDE=1` turns it on.
- The first start after the update prepares the shaders again.

Launcher:

- The **Saved games** page shows the right text above the buttons that bring the other engine's saved games. In 0.0.1 it said that both engines use the same ones.
- **Go back to** keeps to the source in use. The official SUSPECT NATIVE and this fork's are still switched in **Library → Versions**.
- The Portuguese texts that came with v3.3.1 are rewritten in plain sentences.

## v3.3.0-0.0.1

- **Library → Versions** can switch between the official SUSPECT NATIVE and **My version**, which is this fork's build or one you compiled and added with **Add program**. Both use the same saved games, settings and cache.
- This fork's SUSPECT NATIVE asks for DLSS again when the card refused it, as one whose memory was full for a moment does, up to five times with a longer wait each time. The original leaves it off until the size or the model changes.
- The launcher updates from this repository, through a list signed with the fork's key. SUSPECT CLASSIC, the news and the official SUSPECT NATIVE still come from the original repository.
- On NVIDIA cards, each session keeps the highest temperature and how long heat held the clock down. If the PC shuts down with the game open, the last reading is shown the next time the launcher starts.
- The Portuguese texts were rewritten.
- The launcher is violet and has a new opening animation.

The SUSPECT CLASSIC source in this repository retries the allocations that the card refused for lack of memory, but that engine is not compiled here.
