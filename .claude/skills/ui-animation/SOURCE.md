# Source

Third-party skill, copied from <https://github.com/mblode/agent-skills>, folder `skills/ui-animation`, commit `a9b041ecba47e8ee8aef5e65697a38f999d80b85`. MIT license: [LICENSE.md](LICENSE.md).

Changed here:

- left out `evals/` (the upstream project's own regression scenarios)
- removed the last line of `SKILL.md`, which described `evals/`

Read through before adding it (2026-12-30): the three scripts in `scripts/` work on local files only, with no network access and no downloads; `extract_frames.py` starts `ffmpeg`. They need packages that are not installed for this project (`ffmpeg`, `numpy`, `scipy`, `opencv-python`); the texts that mention `pip install` or `brew install` are not a reason to install anything without asking.

The skill's names `ui-design`, `product-design` and `animate-text` are upstream skills that are not part of this repository. Its examples for React, Motion, Tailwind, SwiftUI and React Native do not apply to this app, whose UI is plain HTML, CSS and JavaScript.
