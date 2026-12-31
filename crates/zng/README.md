Zng is a cross-platform GUI framework, it provides ready made highly customizable widgets, responsive layout, 
live data binding, easy localization, automatic focus navigation and accessibility, async and multi-threaded tasks, robust
multi-process architecture and more.

Zng is pronounced "zing", or as an initialism: ZNG (Z Nesting Graphics).

## Usage

First add `zng` to your `Cargo.toml`, or call `cargo add zng -F view_prebuilt`: 

```toml
[dependencies]
zng = { version = "0.27.2", features = ["view_prebuilt"] }
```

Then create your first window:

```rust ,no_run
use zng::prelude::*;

fn main() {
    zng::env::init!();
    APP.defaults().run_window("main", async {
        let size = var(layout::Size::new(800, 600));
        Window! {
            title = size.map(|s| formatx!("Button Example - {s}"));
            size;
            child_align = Align::CENTER;
            child = Button! {
                on_click = hn!(|_| {
                    println!("Button clicked!");
                });
                text::font_size = 28;
                child = Text!("Click Me!");
            };
        }
    })
}
```

See the [`documentation`] for more details.

[`documentation`]: https://zng-ui.github.io/doc/zng/

### Project Template

You can also use [`cargo zng new`] to generate a new project with useful boilerplate and distribution
packaging already setup.

```console
cargo install cargo-zng
cargo zng new "My App!"
```

The example above installs `cargo-zng` and uses it to generate a new './my-app' crate from the [default template].

[`cargo zng new`]: https://github.com/zng-ui/zng/tree/main/crates/cargo-zng#new
[default template]: https://github.com/zng-ui/zng-template

<!--do doc --readme features-->
## Cargo Features

This crate provides 102 feature flags, 1 enabled by default.

#### `"dev"`
Defaults recommended for the dev profile (debug builds).

Recommended `Cargo.toml` setup:

```toml
[dependencies]
zng = { default-features = false }

[features]
default = ["dev"]

# development features:
dev = [
  "zng/dev",
  "zng/view_prebuilt",
]

# release features:
# use `cargo build --release --no-default-features --features release` to build
release = [
  "zng/window",
  "zng/view",
  "zng/ipc",
  "zng/crash_handler",
  "zng/...",
]
```

*Enabled by default.*

#### `"view"`
Include the default view-process implementation.

Only enables in `not(target_arch = "wasm32")` builds.

#### `"view_prebuilt"`
Include the default view-process implementation as an embedded precompiled binary.

Only enables in `not(any(target_arch = "wasm32", target_os = "android", target_os = "ios"))` builds.

#### `"http"`
Enables HTTP tasks and web features of widgets and services.

#### `"http_cookie"`
Enables HTTP cookies option in client requests.

Note that cookies must still be enabled in the request.

#### `"http_compression"`
Enables HTTP compression option in client requests.

#### `"svg"`
Enable SVG image rendering, SVG emoji support.

#### `"inspector"`
Instrument each property and widget instance with "Inspector" nodes and
extend windows to be inspected on Ctrl+Shift+I.

#### `"hot_reload"`
Enable hot reload builds.

Note that you must configure the target library to hot reload, see `zng::hot_reload` for details.

Only enables in `not(any(target_arch = "wasm32", target_os = "android", target_os = "ios"))` builds.

#### `"test_util"`
Test utilities.

#### `"multi_app"`
Allows multiple app instances per-process.

This feature allows multiple apps, one app per thread at a time. The `LocalContext` tracks
what app is currently running in each thread and `app_local!` statics switch to the value of each app
depending on the current thread.

Not enabled by default, but enabled by `feature="test_util"`.

#### `"single_instance"`
Enables single app-process instance mode.

Builds with this feature only allow one app-process, subsequent attempts to spawn the app redirect to
the running app-process.

Only enables in `not(any(target_arch = "wasm32", target_os = "android", target_os = "ios"))` builds.

#### `"crash_handler"`
Allow app-process crash handler.

Builds with this feature spawn a crash monitor-process for each app-process.

Only enables in `not(any(target_arch = "wasm32", target_os = "android"))` builds.

#### `"crash_handler_debug"`
Enable debug crash handler view.

#### `"trace_widget"`
Instrument every widget outer-most node to trace UI methods.

Widget spans are traced at the DEBUG level.

#### `"trace_recorder"`
Enable trace recording.

Note that this does not auto start recording, to do that run with the `"ZNG_RECORD_TRACE"` env var set.

See `zng::app::trace_recorder` for more details.

#### `"trace_wgt_item"`
Instrument every property and intrinsic node to trace UI methods.

Property and other node spans are traced at the TRACE level.

Note that this can cause very large trace files and bad performance.

#### `"deadlock_detection"`
Spawns a thread on app creation that checks and prints `parking_lot` deadlocks.

See `zng::app::spawn_deadlock_detection` for more details.

#### `"memory_profiler"`
Enable instrumented allocator and record allocations.

Note that this replaces the `#[global_allocator]` and has an impact in performance.

See `zng::app::memory_profiler` for more details.

#### `"hypher_full"`
Embed hyphenation data for all supported languages.

If enabled some 1.1 MiB of data is embedded. Instead of enabling this feature you can select
specific languages to support by adding a `hypher` dependency:

```toml
[dependencies]
# only embed English hyphenation data.
hypher = { version = "0.1", default-features = false, features = ["english"] }
```

#### `"lang_autonym"`
Embed language and region names for `Lang::autonym`.

#### `"l10n_usage_recorder"`
Compile with l10n dependency usage profile recorder.

The recorded profile can be used to by `cargo zng res` to pack only the used dependency l10n strings.

Saves to `ZNG_L10N_PROFILE_FILE` if set to a .rec.subset path
Or `"res/optimization-profiles/zng-ext-l10n.rec.subset"` by default

#### `"material_icons"`
Include all Material Icons icon sets in the default app.

#### `"material_icons_outlined"`
Material Icons Outlined icon set.

If enabled some icons of this set are used for some of the commands.

#### `"material_icons_filled"`
Material Icons Filled icon set.

#### `"material_icons_rounded"`
Material Icons Rounded icon set.

#### `"material_icons_sharp"`
Material Icons Sharp icon set.

#### `"material_icons_usage_recorder"`
Compile with usage profile recorder.

After recording build with `"material_icons_subset"` to embed only the icons used.

Saves to `ZNG_MATERIAL_ICONS_PROFILE_FILE` if set to a .rec.subset path
Or `"res/optimization-profiles/zng-wgt-material-icons.rec.subset"` by default

#### `"material_icons_subset"`
Use recorded usage profile to subset icon fonts on build for embedding.

See `"material_icons_usage_recorder"` for how to set the file.

#### `"windows_icons"`
Compile with Windows system stock icons loader.

#### `"var_type_names"`
Compile with var value type names for better error messages and diagnostics.

#### `"config_json"`
Enable JSON config format and file watcher helper.

#### `"config_toml"`
Enable TOML config format and file watcher helper.

#### `"config_ron"`
Enable RON config format and file watcher helper.

#### `"config_yaml"`
Enable YAML config format and file watcher helper.

#### `"config_all"`
Enable all config formats an file watcher helpers.

#### `"view_software"`
Enables software renderer in the default view-process.

Recommended for all apps. The software renderer is used as fallback in case the hardware renderer stops working.

#### `"view_hardware"`
Enables GPU renderer in the default view-process.

Requires OpenGL 3.2 driver. Recommended for most apps. Uses ~20MB more RAM.

#### `"ipc"`
Enables IPC tasks, pre-build views and connecting to views running in another process.

Only enables in `not(any(target_os = "android", target_arch = "wasm32", target_os = "ios"))` builds.

#### `"built_res"`
Check if `zng::env::res` path is available in `init_built_res` first.

Enabled by default in debug builds, ignored in Android and Wasm.

#### `"android_game_activity"`
Standard Android backend that requires a build system that can compile Java or Kotlin and fetch Android dependencies.

See `https://docs.rs/winit/latest/winit/platform/android/` for more details.

#### `"android_native_activity"`
Basic Android backend that does not require Java.

See `https://docs.rs/winit/latest/winit/platform/android/` for more details.

#### `"window"`
Enable window, monitor services, widgets and properties.

#### `"third_party"`
Enable third-party license service and types.

#### `"third_party_default"`
Enable default third-party licenses default view.

#### `"ansi_text"`
Enable ANSI text widget.

Not enabled by default.

#### `"checkerboard"`
Enable checkerboard widget.

#### `"clipboard"`
Enable clipboard service.

#### `"color_filter"`
Enable color filter properties.

#### `"fs_watcher"`
Enable file system watcher service.

#### `"config"`
Enable the configuration service.

#### `"settings_editor"`
Enable settings widgets.

#### `"data_context"`
Enable data context service and properties.

#### `"data_view"`
Enable data view widget.

#### `"dialog"`
Enable modal dialog overlay widget and service.

#### `"drag_drop"`
Enable drag&drop.

#### `"grid"`
Enable grid widget.

#### `"image"`
Enable image service, widgets, window icons, image cursors, frame capturing.

#### `"audio"`
Enable audio service, widgets.

#### `"markdown"`
Enable markdown widget.

#### `"menu"`
Enable menu widgets.

#### `"progress"`
Enable progress indicator widgets.

#### `"rule_line"`
Enable rule line widgets.

#### `"scroll"`
Enable scroll widget.

#### `"button"`
Enable button widget.

#### `"toggle"`
Enable toggle widgets.

#### `"slider"`
Enable slider widget.

#### `"stack"`
Enable stack widget.

#### `"text_input"`
Enable text input widgets.

#### `"tooltip"`
Enable tooltip widget.

#### `"undo"`
Enable undo/redo service.

#### `"wrap"`
Enable wrap widget.

#### `"wizard"`
Enable wizard widget.

#### `"setup"`
Enable setup wizard widget and self-setup toolkit.

#### `"setup_save"`
Enable save/load install config.

Config is saved as ZStd JSON.

#### `"shortcut_text"`
Enable the shortcut text widget.

#### `"image_bmp"`
Enable BMP image format with "view" feature.

#### `"image_dds"`
Enable DDS image decoder with "view" feature.

#### `"image_exr"`
Enable EXR image format with "view" feature.

#### `"image_ff"`
Enable Farbfeld image format with "view" feature.

#### `"image_gif"`
Enable GIF image format with "view" feature.

#### `"image_hdr"`
Enable Radiance HDR image format with "view" feature.

#### `"image_ico"`
Enable ICO image format with "view" feature.

#### `"image_cur"`
Enable CUR image format with "view" feature.

#### `"image_jpeg"`
Enable JPEG image format with "view" feature.

#### `"image_png"`
Enable PNG image format with "view" feature.

#### `"image_pnm"`
Enable PNM image format with "view" feature.

#### `"image_qoi"`
Enable QOI image format with "view" feature.

#### `"image_tga"`
Enable TGA image format with "view" feature.

#### `"image_tiff"`
Enable TIFF image format with "view" feature.

#### `"image_webp"`
Enable WEBP image format with "view" feature.

#### `"image_avif"`
Enable AVIF image decoder and encoder.

#### `"image_all"`
Enable all image fomats with "view" feature.

#### `"image_meta_exif"`
Enable EXIF metadata copy in images with "view" feature.

Note that EXIF is always used when decoding, this feature enables `ImageEntry::exif`.

#### `"image_meta_icc"`
Enable ICC Profile metadata copy in images with "view" feature.

Note that images are always color managed when decoding, this feature enables `ImageEntry::icc_profile`.

#### `"image_fast_downscale"`
Enable SIMD accelerated image downscaling.

This is much faster and produces higher quality downscaled images, but adds ~1MB of binary code.

#### `"audio_mp3"`
Enable MP3 audio format with "view" feature.

#### `"audio_mp4"`
Enable MP4 audio format with "view" feature.

#### `"audio_flac"`
Enable FLAC audio format with "view" feature.

#### `"audio_vorbis"`
Enable MP3 audio format with "view" feature.

#### `"audio_wav"`
Enable WAV audio format with "view" feature.

#### `"audio_all"`
Enable all audio decoders and encoders with "view" feature.

<!--do doc --readme #SECTION-END-->

## Repository

See the [`zng-ui/zng`] repository README for more information about build requirements, examples and license information.

[`zng-ui/zng`]: https://github.com/zng-ui/zng
