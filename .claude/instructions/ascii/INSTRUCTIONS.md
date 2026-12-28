---
name: "ascii"
description: "Text-character visuals in terminals: banners, loaders, progress displays, ASCII art from images, and text animations. Use when a task adds or changes such visuals."
argument-hint: "a visual task, e.g. 'add a startup banner'"
labels: [ascii, terminal, animation, banner, progress]
---

# ASCII visuals

For banners, loaders, progress displays, ASCII art and text animations.

## Rules

- Follow the project's existing symbols and colors.
- Terminal cells are about twice as tall as wide. Correct the aspect ratio when converting images.
- Order brightness ramps by visual density and check them on dark and light backgrounds.
- Animate and color only when the output is a terminal. Pipes and logs get plain text. Respect `NO_COLOR`.
- Do not clear the screen or destroy scrollback. Restore cursor and terminal state on exit and on interrupt.
- Avoid tabs and double-width characters in committed art; they break alignment.
- With `charset` set to `ascii`, use printable ASCII only.
- Reuse existing dependencies before adding one.
- For full terminal user interfaces use the `opentui` instruction, if active.
- Use an installed skill for ASCII animation if there is one.
- Commits, branches and pull requests follow project-workflow and, if active, the git instruction.

## Steps

1. Look at how the project prints output today.
2. Show a small sample of the design before wiring it in.
3. Implement it, then check the real output in a terminal and through a pipe.

## Report

State what was added and where, show a sample, and say which outputs were checked.
