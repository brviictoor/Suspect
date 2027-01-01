# Changes in this fork

This is an unofficial fork of [Suspect](https://github.com/DKSus17/Suspect) by DKSus17. The number before the dash is the original version it is based on, and the one after it is the fork's own.

## v3.3.0-0.0.1

- **Library → Versions** can switch between the official SUSPECT NATIVE and **My version**, which is this fork's build or one you compiled and added with **Add program**. Both use the same saved games, settings and cache.
- This fork's SUSPECT NATIVE asks for DLSS again when the card refused it, as one whose memory was full for a moment does, up to five times with a longer wait each time. The original leaves it off until the size or the model changes.
- The launcher updates from this repository, through a list signed with the fork's key. SUSPECT CLASSIC, the news and the official SUSPECT NATIVE still come from the original repository.
- On NVIDIA cards, each session keeps the highest temperature and how long heat held the clock down. If the PC shuts down with the game open, the last reading is shown the next time the launcher starts.
- The Portuguese texts were rewritten.
- The launcher is violet and has a new opening animation.

The SUSPECT CLASSIC source in this repository retries the allocations that the card refused for lack of memory, but that engine is not compiled here.
