---
name: "opentui"
description: "Terminal user interfaces built with OpenTUI: layout, widgets, keymaps, focus, scrollback, themes and animations. Use for any work on an OpenTUI interface."
argument-hint: "a UI task, e.g. 'add a sidebar to the main view'"
labels: [opentui, tui, terminal, ui, layout]
---

# OpenTUI interfaces

For building or changing terminal user interfaces with OpenTUI.

## Rules

- Check the installed version and its official docs and examples before using an API. OpenTUI changes quickly.
- OpenTUI has a native core; bindings may need a native library and a minimum toolchain version. Check the install docs before building.
- Use the framework's widgets, layout and events instead of hand-written escape sequences.
- Start the interface only when attached to a terminal; keep plain output for pipes and scripts.
- Restore the terminal on exit, error and interrupt.
- Keep layouts compact and check small terminal sizes. Every action is reachable by keyboard.
- Follow the project's existing symbols and colors.
- Add no further UI library without asking.
- Use an installed skill for OpenTUI if there is one.
- Commits, branches and pull requests follow project-workflow and, if active, the git instruction.

## Steps

1. Read the existing UI code and the docs for the widgets involved.
2. Show a sample layout before wiring in a new view.
3. Implement it, test it headless where the binding allows, and try it in a real terminal.

## Report

State what was added, how to open it, what was tested and any native or toolchain requirements.
