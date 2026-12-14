# Skoll — ᛊᚲᛟᛚᛚ

Lightning-fast, minimalist Wayland application launcher and calculator built in Rust. Designed for a distraction-free "zen" workflow.

## About the Name

In Norse mythology, **Skoll** is the wolf that chases the sun across the sky, swallowing it at Ragnarök. Skoll is a child of Fenrir (which give the name to my previous TUI launcher).

## UI preview

TODO <!-- ![Skoll Preview](screenshots/skoll.gif) -->

## About the project

Skoll is built around a single, distraction-free active line that dynamically switches between two core modes based on your input:

- **Application Launcher & Niri Opener:** Quickly searches and launches system applications. If a queried application already has active instances running in Niri, Skoll displays them alongside workspace indicators (e.g., `[ws 3]`), allowing you to instantly tab-cycle and focus an existing window or spawn a new one. The search is robust against typing errors.
- **Instant Calculator:** Automatically detects mathematical expressions as you type, computing and displaying results inline in real time.

There is one more feature, in the bottom line of the monitor:

- **Ratatoskr Metrics Display:** Features a clean system footer powered by Ratatoskr data, keeping vital resource usage and performance stats visible at a glance without cluttering your workflow.

That's all.

Resource data (such as CPU, RAM, and disk usage) is retrieved via a Unix socket from another of my projects, Ratatoskr, which is also available on [GitHub](https://github.com/vncnz/ratatoskr).

Ratatoskr **will be** optional: if you choose not to run it, Skoll will not display resource warnings (for example, high CPU/RAM usage).

Initially, I implemented the previous version of Skoll using the GTK toolkit, but it was consuming a lot of RAM and it was really slow to show up. So I made good use of what I learnt writing [Heimdallr](https://github.com/vncnz/heimdallr) (another project of mine) and [Fenrir](https://github.com/vncnz/fenrir) (my TUI launcher), and I rewrote skoll from stratch, communicating directly with Wayland and using cairo as graphical library. With this approach, memory usage dropped to approximately 35 MB on my laptop when layer is closed, 53 MB when layer is open.
The impact on average load is around... well, 0.01 tops with layer open and compulsive keyboard interaction, so really small. I measured the impact on average load as the ratio between the time spent with the Skoll process in "Running" or "disk-sleep" status and the total measurement time.

## Technical

### Tools / crates

Built on `wayland-rs` and `smithay-client-toolkit` using the Wayland Layer Shell protocol (`zwlr_layer_shell_v1`). Drawn with `cairo-rs`.

### Timings

On my personal laptop, application list loading takes about 60ms. It is done once as process starts and the result is cached, so it doesn't impact the launcher reactivity. Opening time of the layer is composed by three phases:

- Check which monitor has the focus (~20ms)
- Load Niri windows (~20ms)
- First draw after layer on-the-fly creation (~1ms)

So, on my laptop, I have something like **40ms of opening time** - two or three frames on a 60fps monitor. I'll work to reduce this time, but it depends on external interactions (outputs and Niri's IPC)

When I press a key, updating internal state and redraw the screen takes 1ms or less.

### Framerate

Skoll has a variable fps, because it redraws the layer only when it is triggered by two kind of events:

- user pressed a key, so internal state is changed
- two seconds are passed since last redraw, so information regarding computer health are obsolete

## Usage

There is no mouse interaction. When layer is open, Skoll react to the following keys:

- Letters and space: update the applications filter
- Numbers, round brackets, operation symbols, space: update the calculator input
- Tab: cycle over start/open options, if the candidate application counts active windows
- Enter: in launcher mode, launch or open an existing window of the candidate application, depending on your tab-selected option
- Esc: close the layer

If for some reason the layer loses the focus, it will be automatically closed.

### Screensaver commands

Skoll also supports screensaver commands. You can control the screensaver with the following commands:

- `screensaver on` / `screensaver enable`: open the overlay and start the animated bubble effect
- `screensaver off` / `screensaver disable`: close the bubble effect and overlay
- `screensaver` / `screensaver toggle`: toggle the bubble effect
- `bubbles on`, `bubbles off`, and `bubbles toggle` are accepted aliases

Press any key to dismiss the screensaver.

## Running instructions

You must start skoll and let it run in background. When you want to use it you can write a command on the PIPE file /tmp/skoll_cmds. There are three commands managed: `"open"`, `"close"`, `"toggle"`. Names are self-explanatory.

For example, with Niri you can put in its configuration the following lines:

```kdl
spawn-sh-at-startup "skoll"

binds {
    Mod+D { spawn-sh "echo toggle > /tmp/skoll_cmds"; }
}
```

## Configuration

You can configure colors with a json file in ```~/.config/skoll/config.json```:

```js
{
    "background_color": [red,green,blue,alpha] | "random" | null,
    "accent_color": [red,green,blue,alpha] | "random" | null,
    "ratatoskr_update_logic": number | "on_update" | "slow" | null
}
```

For example:

```js
{
    "background_color": [0.1, 0.2, 0.2, 0.9],
    "accent_color": [0.6, 0.1, 0.0, 1.0],
    "ratatoskr_update_logic": 5
}
```

- `background_color`: Accepts RGBA color values or `"random"`. When set to `"random"`, the color is automatically generated (Note: it is really random, at the moment, not a "nice random"). This is the color for the layer covering the entire screen when the launcher is visible.

- `accent_color`: Accepts RGBA color values or `"random"`. When set to `"random"`, the color is automatically generated (Note: it is really random, at the moment, not a "nice random"). This is the color of the selector of existing windows.

- `ratatoskr_update_logic`: Accepts a number, `"on_update"` or `"slow"`. When set to `"on_update"`, a new frame is drawn every time ratatoskr information is updated. When set on `"slow"`, a new frame is updated every 10 seconds. When set to a number X, a new frame is draw every X seconds. Whatever is set, a new frame is drawn if launcher/calculator requires it.

Default values are the following:

```js
{
    "background_color": [0.0, 0.0, 0.0, 0.85],
    "accent_color": [1.0, 0.2, 0.5, 1.0],
    "ratatoskr_update_logic": "slow"
}
```

## Screenshots

Visual studio code as candidate app, two instances on different workspaces, selected new launch:
![code, new launch selected](images/code_new.png)

Querying "fire", selected new instance launch over existing windows:
![querying fire, new selected](images/query_fire_new.png)

Querying "fire", but selected an existing instance of `Files` application
![querying fire, but existing files selected](images/querying_fire_but_files_opener_selecter.png)

Calculator mode, invalid expression
![calculator](images/calculator_incomplete.png)

Calculator mode, valid expression
![calculator](images/calculator_complete.png)

## TODOs

- ~~Cache app icons~~ Done!
- ~~Make Ratatoskr integration optional~~ Done!
- ~~Improve ratatoskr connection/disconnection management~~ Done!
- ~~Make accent color configurable~~ Done!
- ~~Make background opacity / color configurable~~ Done!
- ~~Reset query on activation~~ Done!
- ~~Don't close layer on KEY_ENTER if no selection is active~~ Done!
- ~~Add history to the calculator~~ Done!
- ~~Add capability of variable usage to the calculator~~ Done!
- ~~Lock the user in calc mode if a calculation is done and the current query starts with a letter valid for history recall~~
- ~~Cache app icons _before_ first opening (at daemon launch, for example)~~ Done!
- ~~Add a config parameter for Ratatoskr information updates? For example, a fixed time (like now, but configurable) or the string "on-update" or "never"/"next-tick"~~ Done!
- ~~Make ratatoskr data opacity depend on display brightness?~~ Done!
- ~~Make Niri integration optional~~ Done!
- Add a clock?
- Add capability of editing calc history entries?

## Known bugs

[13:05:00.863] PANIC
[13:05:00.863] panicked at src/niri.rs:53:35:
Failed to parse niri windows JSON: Error("invalid type: null, expected a string", line: 1, column: 33)
