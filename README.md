# hexawaker

An alarm clock that watches your bed. A fixed camera points at the bed and a
computer vision model, running locally, checks whether you are lying down when
you are supposed to be awake. If you are, an alarm sounds until you get up. If
you lie down again, so does the alarm.

Written in Rust with [Burn](https://burn.dev). No image leaves the device.

> **Status: work in progress.** The program around the model is in place, but the
> current model does not perform well enough on real footage to be useful. It is
> going to be replaced.

## How it works

```
             ┌─ sleep hours ──> camera closed, alarm off, no inference
every cycle ─┤
             └─ awake hours ──> grab frame ──> model ──> alarm logic ──> on / off
```

| Situation during awake hours | Alarm |
| --- | --- |
| Someone lying down for 30 s | Turns on |
| Nobody lying down for 10 s | Turns off |
| Detection lost for less than 10 s | No change |
| Camera disconnected or sending corrupt frames | No change; the camera is reopened when it comes back |

Lying down awake counts as sleeping, on purpose.

The last row means that unplugging the camera does not silence an alarm that is
already sounding. It stops once the camera is back and sees nobody lying down, or
when sleep hours begin.

### Planned: three postures

The current model has a single class, so sitting up can silence the alarm. The next
one should tell three postures apart:

| Posture | Alarm was off | Alarm was on |
| --- | --- | --- |
| Lying | Turns on after 30 s | Keeps sounding |
| Sitting | Stays off | Keeps sounding |
| Standing, or nobody in bed | Stays off | Turns off after 10 s |

Pets must not trigger the alarm.

## Hardware

The target is a B866V2 TV box (Amlogic S905X2, 2 GB of RAM) running minimal Debian,
with a USB webcam and a Bluetooth speaker. Any Linux machine with a V4L2 camera that
can output MJPG should work.

## Building

### Requirements

| Requirement | Why |
| --- | --- |
| Rust 1.92 or later | Minimum supported by Burn 0.21. Tested with 1.100.1 |
| C compiler | Linking |
| `libclang` and the kernel headers | Generating the V4L2 bindings. Tested with libclang 18 |
| About 10 GB of free disk space | Burn and its dependencies are large |
| Internet access | Downloading the dependencies on the first build |

System packages on Debian:

```sh
sudo apt install build-essential curl git libclang-dev linux-libc-dev
```

On Fedora:

```sh
sudo dnf install gcc curl git clang-devel kernel-headers
```

Rust, through [rustup](https://rustup.rs), on either of them:

```sh
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

Open a new terminal afterwards so that `cargo` is in the `PATH`.

### Compiling

```sh
git clone https://github.com/mirko-geno/hexawaker.git
cd hexawaker
cargo build --release
```

The binary is `target/release/hexawaker`. The first build takes several minutes; it
took about 8 on a 4-core laptop. Use `--release`: inference in debug builds is very
slow.

The model is converted from ONNX to Rust code at build time and embedded in the binary,
so `model/` is needed to compile but not to run. `dataset/` and `train.ipynb` are not
needed for either.

### Cross-compiling for the TV box

An optimized build is likely too much for 2 GB of RAM, so build on another machine. On
top of the requirements above you need
[cargo-zigbuild](https://github.com/rust-cross/cargo-zigbuild) and Zig, which acts as
the ARM64 linker. Tested with Zig 0.13.0, installed here in a Python virtual environment
(on Debian that needs the `python3-venv` package):

```sh
rustup target add aarch64-unknown-linux-gnu
cargo install --locked cargo-zigbuild
python3 -m venv ~/.venvs/zig
~/.venvs/zig/bin/pip install ziglang==0.13.0
```

Then, from the project directory:

```sh
export CARGO_ZIGBUILD_ZIG_PATH=$(echo ~/.venvs/zig/lib/python3*/site-packages/ziglang/zig)
cargo zigbuild --release --target aarch64-unknown-linux-gnu.2.31
```

The `.2.31` suffix is the oldest glibc supported, which is the one in Debian 11. Then
copy `target/aarch64-unknown-linux-gnu/release/hexawaker`, `hexawaker.toml` and the
alarm sound to the box.

### Troubleshooting

- **`Unable to find libclang`**: install the packages above. If it is in an unusual
  place, set `LIBCLANG_PATH` to the directory that contains `libclang.so`.
- **`'stddef.h' file not found`**: libclang cannot find the compiler's own headers. Run
  `export BINDGEN_EXTRA_CLANG_ARGS="-I$(gcc -print-file-name=include)"` and try again.
- **The build is killed or runs out of memory**: limit the parallel jobs with
  `cargo build --release -j 1`, or cross-compile from a machine with more RAM.

## Running

```sh
./target/release/hexawaker                      # reads ./hexawaker.toml
./target/release/hexawaker /etc/hexawaker.toml  # or any other path
```

The user running it needs access to the camera, which usually means belonging to the
`video` group.

Running it also needs an audio player. The default is `aplay`, from the `alsa-utils`
package on both Debian and Fedora.

You have to provide the alarm sound: put a WAV file at the path set in `alarm.sound`.

## Configuration

Everything lives in [`hexawaker.toml`](hexawaker.toml). All keys are required unless
noted, and unknown keys are rejected.

| Key | Meaning |
| --- | --- |
| `schedule.sleep_start`, `schedule.sleep_end` | Sleep hours, in local time. The range may cross midnight |
| `camera.device` | V4L2 device, such as `/dev/video0` |
| `camera.width`, `camera.height` | Requested resolution. The driver may pick the closest one it supports |
| `detection.interval_ms` | Pause between one analysis and the next |
| `detection.debug_image` | Optional. If set, every analyzed frame is saved there with its detections drawn |
| `alarm.sound` | Audio file to loop |
| `alarm.player` | Command used to play it. The file is added as the last argument |
| `alarm.trigger_seconds` | Time lying down before the alarm turns on |
| `alarm.release_seconds` | Time without anyone lying down before it turns off |

Relative paths are resolved from the working directory.

## Project layout

| Path | Contents |
| --- | --- |
| `src/main.rs` | Main loop |
| `src/config.rs` | Configuration file and sleep hours |
| `src/camera.rs` | Frame capture over V4L2 |
| `src/model.rs` | Preprocessing, inference and non-maximum suppression |
| `src/alarm.rs` | Alarm logic and audio playback |
| `build.rs` | ONNX to Burn conversion |
| `model/` | Fine-tuned ONNX model |
| `dataset/` | Training dataset |
| `train.ipynb` | Training and export notebook, for Google Colab |

Run the tests with `cargo test`.

## Current model

YOLO26n fine-tuned on 738 images (101 for validation, 21 for testing) with a single
class, `people`, that marks a sleeping person. Input is 640x640 and output is
`(1, 5, 8400)`: box center, size and confidence for each candidate.

It scores 0.947 mAP50 on the test split yet fails on real footage, so that split does
not represent the conditions the camera actually sees.

## Credits

The dataset is based on
[sleeping-person-models-ver2](https://universe.roboflow.com/smartlight/sleeping-person-models-ver2/dataset/1)
by smartlight, from Roboflow Universe, licensed under
[CC BY 4.0](https://creativecommons.org/licenses/by/4.0/), with negative images added.
