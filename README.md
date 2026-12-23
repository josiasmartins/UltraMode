# UltraMode

[![Tests](https://github.com/josiasmartins/UltraMode/actions/workflows/tests.yml/badge.svg)](https://github.com/josiasmartins/UltraMode/actions/workflows/tests.yml)

One click puts Windows in an **ultra performance mode**: only the essentials stay running, so your games and heavy
programs get the most out of the hardware. Another click puts everything back. A dark, modern interface shows a
**before and after** comparison of RAM, CPU, processes and services.

Written in Rust ([egui](https://github.com/emilk/egui)) with a PowerShell script that does the actual work.
Windows 10/11, administrator rights required (the program asks for them through the normal UAC prompt).

> The interface is in Brazilian Portuguese.

## What it does when you turn it on

| Area | Change |
|------|--------|
| Power | Creates and activates the **Ultimate Performance** plan (falls back to High Performance); no sleep, no monitor timeout on AC |
| CPU / disk / PCIe | In that plan: all cores unparked, no clock throttling, no PCIe link or disk power saving |
| Visuals | Turns off animations, transparency, Game DVR and background apps; turns on Game Mode |
| Services | Stops ~40 non-essential services (SysMain, Windows Search, telemetry, diagnostics, Windows Update, Xbox, print spooler, per-user sync services...) |
| Apps | Closes OneDrive, Teams, Widgets, Phone Link, Skype, Game Bar, Cortana and updaters |
| Memory | Trims the idle working set of every open program (each one pages back only what it really uses) |
| Disk | Deletes temporary files older than one day |

Critical services (network, audio, video, Defender, Explorer) are **never** touched.

### It is fully reversible

Before changing anything the script saves the original state (power plan, registry values, services that were running)
to `%ProgramData%\UltraDesempenho\estado.json`. Turning the mode off, or closing the program with *Restore Windows when
closing* ticked (the default), puts it all back. Each restore step runs on its own, so one failing step never stops the
others. If the program is closed with the mode on, it opens active the next time and one click restores everything.

### Before and after

When you turn the mode on, UltraMode measures the machine, applies the mode, lets Windows settle for a few seconds and
measures again. The **Antes e depois** tab shows RAM, CPU, process count and running services side by side, with the
difference in green when it improved, and how much RAM was freed. CPU and RAM vary with what you are doing, so treat the
numbers as an estimate.

### Limits worth knowing

- Closed apps (OneDrive, Teams...) are not relaunched on restore.
- With the print spooler stopped you cannot print; with Windows Update stopped nothing downloads. Edit the `$Services`
  list in [`scripts/ultramode.ps1`](scripts/ultramode.ps1) if you need them.
- Trimming the working set frees RAM right away, but part of it comes back as programs touch those pages again.
- Use at your own risk.

## Install

Download `UltraMode.exe` from the [latest release](https://github.com/josiasmartins/UltraMode/releases/latest) and run
it. There is nothing to install: the C runtime is linked into the executable, so no Visual C++ Redistributable is needed.

## Build

```powershell
cargo build --release
```

The executable is `target\release\ultramode.exe`. If the project path is long, the linker can fail with `LNK1104`;
use a short output folder:

```powershell
$env:CARGO_TARGET_DIR = "C:\ud"; cargo build --release
```

## Project layout

```
src/
  main.rs         entry point: asks for administrator rights, opens the window
  app.rs          the window (tabs, button, log) and the button-script driver hook
  controller.rs   what the button does: measure, run the script, measure again
  powershell.rs   runs the embedded script and captures its output
  metrics.rs      RAM / CPU / processes / services measurements and the diff maths
  state.rs        state shared by the UI thread and the worker thread
  ui.rs           colors and widgets (power button, log card, comparison table)
  icon.rs         window icon, drawn in code
  paths.rs        data folder, log file and the environment switches
  script.rs       ULTRAMODE_SCRIPT: presses buttons for the end-to-end tests
scripts/
  ultramode.ps1   the real work: power plan, services, apps, registry, restore
assets/           icon and Windows resources embedded in the executable
tests/            end-to-end tests (one file per area) + tests/common/mod.rs helpers
```

## Tests

```powershell
cargo test
```

The end-to-end tests (`tests/`, one file per area, helpers in `tests/common/mod.rs`) open the **real `ultramode.exe`**
with an isolated data folder, press the buttons from a script and check what the program logs (`debug.log`) and writes
(`estado.json`). They run in a **simulated mode** (`ULTRAMODE_DRYRUN`), so they never need administrator rights and
never change anything on the machine that runs them.

| File | Covers |
|------|--------|
| `tests/startup.rs` | opening inactive / active, empty comparison tab, tab switching, the *restore when closing* checkbox, everything stays in the data folder |
| `tests/activation.rs` | turning on: saved state, before/after measurements in order, script output in the log, comparison table, stale state, script re-extracted if deleted |
| `tests/deactivation.rs` | turning off: state removed, comparison kept, several on/off cycles, restoring a leftover state |
| `tests/exit.rs` | closing with *restore* on and off, closing while inactive, reopening a mode left on |
| `tests/failures.rs` | failed activation, failed restore, retrying after a failure, closing when the automatic restore fails |
| `tests/script_ps1.rs` | the PowerShell script on its own: syntax, state file lifecycle, usage, exit codes, injected failures |
| `src/**` (unit tests) | data folder rules, diff maths, script tokens, icon, status text, output parsing |

Environment switches (all optional, used only by the tests):

| Variable | Effect |
|----------|--------|
| `ULTRAMODE_DATA` | use this folder instead of `%ProgramData%\UltraDesempenho` |
| `ULTRAMODE_DRYRUN` | simulate: no UAC prompt, the script changes nothing |
| `ULTRAMODE_LOG` | write `debug.log` in the data folder |
| `ULTRAMODE_SCRIPT` | button script, e.g. `toggle,compare,close` (`toggle`, `panel`, `compare`, `exit-restore-on`, `exit-restore-off`, `wait`, `close`) |
| `ULTRAMODE_FAIL` | make the script fail: `activate`, `restore`, `activate-once`, `restore-once` |
| `ULTRAMODE_SKIP_GUI_TESTS` | skip the tests that open a window (set on CI, which has no graphics card) |

On every push GitHub runs format, lint and the tests that need no window. The windowed tests run on your computer.
Code style follows the Rust defaults: `cargo fmt` (see `rustfmt.toml`) and `cargo clippy`.

## License

MIT


