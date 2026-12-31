# Changelog

All notable changes to this project are documented in this file.

## Unreleased


## 0.27.2

* Add `SETUP.uninstall_load_version` to help tracking when an install is an update/repair. 
* Implement support for modify/repair on Windows setup.
    - Added `RegisterUninstallerConfig::{modify_installer, modify_args}`.
* Add `Wizard::begin_cmd_icon`.
* Add conversion from `ImageEntry` to `ImageSource`.
* Add `ImageEntry::self_and_descendants`.
* Add `ImageSource::{new_loading, new_error}` helpers for async image sources.
* Add Windows stock icons provider.
    - Added `zng-wgt-windows-icons` crate.
    - Added `zng::icon::windows` module.
    - Added `"windows_icons"` Cargo feature on the main crate.
* Implement scaled decoding for JPEG with downscale target size.
* Fix `SETUP::install_save` and `uninstall_load` error when targeting elevated path.
* Add `SETUP::{install_elevates, uninstall_elevates}` hints for UI indicators.

## 0.27.1

* Fix elevated setup not updating progress indicator.
* Add `is_disconnected` and `is_full` methods for `zng::task::channel::{Sender, Receiver}`.
* Add `WorkerClient::mux_channel` for lightweight multiplexing channels with worker processes.
    - Add `WorkerMuxSender` and `WorkerMuxReceiver`.
    - Fix limitations of side channels with elevated workers.

## 0.27.0

* Fix unsound casting helpers in `IpcBytesMut`.
    - **Breaking** `cast_reduce_in_place` and `cast_reduce_in_place_dyn` now restrict `T1: bytemuck::NoUninit`.
* Implement automatic elevated worker in `SETUP`.
    - When tasks need administrator rights the user is prompted and those tasks run elevated.
* Refactor `Worker` API into builder and spawned instance.
    - **Breaking** Removed all `Worker::start*` functions.
    - Moved worker process management methods to new `WorkerClient`.
    - Refactored `Worker` into builder.
    - **Breaking** Replace `run_worker` with `WorkerServer`.
    - Can now run headless app on the worker process.
* Refactor `SETUP` API to support running steps in elevated worker.
    - **Breaking** `SetupTask::InstallConfig` now also needs to be serializable.
    - **Breaking** `ExtractTarConfig` now only supports TAR files and SFX entries.
    - Can now send `SfxClient` over IPC channels.
* Add `RegisterUninstallerConfig::all_users`.

## 0.26.4

* Implement data source cleanup for `cargo zng res --tool sfx`.
    - `[[data]]` now has an optional `remove` value.
* Implement entry source cleanup for `cargo zng res --tool tar`.
    - `[[entry]]` now has an optional `remove` value.
    - Now supports `name = "/"` for dir path, same behavior as `"/*"` but source dir is removed.
* Add `zng::task::process::is_elevated`.
* Implement `Worker::start_elevated` to run worker process as root on Linux and macOS.

## 0.26.3

* Implement `Worker::start_elevated` to run worker process as admin on Windows.
* Define default value for `Wizard:pages` property. Enables `when` only assigns.
* Fix `cargo zng res --tool sfx` not finding icon defined with relative path.
* Implement support for local auth key for `zng-l10n-translator-local`.
* Fix `Request::body_json` content type.
* Fix `HttpError` alternate display not including body text.

## 0.26.2

* Add `zng::app::crash_handler::force_exit` to exit with an error code without triggering the crash handler.
* Crash dialog process now does not use stdout to message the crash handler process.
* Add `zng::setup::exit_code`.
* Add `SETUP.install_save` and `uninstall_load`.
* Add `zng::setup::SelfUninstallArgs`.
* Add `RegisterUninstallerConfig::new_su` helper.
* Add `SetupTaskError::push*` API.
* `UninstallConfig::save` now uses non destructive transaction.
* Add `CreateShortcutConfig::new_desktop`.
* Add `SfxClient::read_deferred`.
* Add `SfxRead::into_blocking`.
* Add `OptionalTasksPage::columns` to split larger lists of tasks.

## 0.26.1

* Fix border/fill not updating when corner radius or shape updates.

* Add `zng::widget::corner_shape`.
    - Added `BORDER.corner_shape`, `zng_app::widget::border::CORNER_SHAPE_VAR`.
    - Implemented clipping in `clip_to_bounds` and `fill_node` based properties like `background*`.
    - Implemented hit-testing, added `FrameBuilder::push_clip_shaped_rect`.
    - Added `zng::layout::Superellipse`.

* Add buffer IO helpers for `WATCHER` types.
    - Added `WatchFile::{buf, into_buf, into_file}` and implement conversions.
    - Added `WriteFile::buf`.

## 0.26.0

* Fix incorrect text baseline after slow font loading in inlined text.
* Fix text line decorators issues.
    - Underline not matching text vertical alignment when any `UnderlineSkip` is active.
    - Decorators out of viewport in texts with more than two lines.
    - Fix decorators not rendering after a slow font load.
* Implement support for variable font style, weight and stretch.
* **Breaking** `FONTS.generics` fonts are now defined as lists.
    - Defined better defaults across many languages for the supported systems.
* Fix `FONTS.find`, now also resolves `"system-ui"`.
* Add `zng::fs_watcher::WatchDir`.
    - **Breaking** `WATCHER.read_dir` closure now uses this type.
    - Gives access to the path and multiple ways of iterating the entries.
* Add `zng::fs_watcher::FileNameSortKey` for sorting by file name using the system order.
* Add `zng::fs_watcher::{glob, glob_builder}` with support for advanced glob patterns.

* Add `zng::task::{Stream, StreamExt}` traits.

* **Breaking** Replaces hyphenation backend.
    - Removed `hyphenation_embed_all` Cargo feature.
    - Added `hypher_full` Cargo feature.
    - Removed `HYPHENATION.init_data_source` and related types.
    - Renamed `HYPHENATION` methods that reference the backend language.

* **Breaking** Remove `zng::app::RunOnDrop`.
    - Use the new `std::mem::DropGuard`.

* `WATCHER.debounce` and `sync_debounce` are now awaited by `read_status` and `sync_status` before returning to idle status.

* **Breaking** Upgrade `parking_lot`.
    - Breaks `zng::task::parking_lot` reexport.
    - Breaks all APIs that return a lock guard, like `AppLocal` and other app context types.

* Fix `Markdown!` parser issues.
    - Fix converting strikethrough to bold.
    - Fix images not inlining.
    - Fix nested list items out of order.

* **Breaking** `FrameBuilder::push_border` and view-process API now requires a shape.
    - Add `zng::widget::CornerShape` and `zng::layout::Superellipse`.
    - No surface API to use this yet, a `corner_shape` property will be added in a subsequent non-breaking release.

* **Breaking** Removed `ReferenceFrameId`, `SpatialFrameId`.
    - Removed from view-process API and from `FrameBuilder`.
    - To upgrade render that uses `push_reference_frame` just remove the id, no longer needed.

* **Breaking** Upgrade Webrender to `zng-webrender 0.71`.
    - Only breaks `zng-view` extensions API.

## 0.25.7

* Replace avif native decoder with a pure Rust implementation, making it easy to support in normal builds.
    - Added `image_avif` feature on zng crate.
* `WATCHER.read*` methods now coalesces slow reads.
    - Fixes `read_dir` overwhelming the UI with updates when a large amount of files changes.
* Add test constructors for `CrashArgs`, `CrashError` and `PanicInfo`.
* Fix `AnyVar::var_eq` comparing contexts for `contextual_var`.

## 0.25.6

* Fix contextual var maps sometimes not updating.
* Add thread pool API to `zng::task::rayon` reexport.
* Changes to `zng::task::set_spawn_panic_handler`.
    - Does not panic on multiple calls, subsequent calls override the handler.
    - `APP` builder noes sets a handler that resumes panic in the app thread by default.

## 0.25.5

* Fix `Text!` render sometimes not invalidating after reshaping.
* Change how `FocusScopeOnFocus` operates. Does not move focus if it is already inside the scope.
* Optimization. Fix `Text!` reshaping lines every layout. 
* Fix `Text!` auto scrolling to caret without caret changing index.
* Fix `cargo zng l10n` not detecting outdated files, add missing translations.
* Add `OptionalTask::new_create_desktop_shortcut`.
* Fix tab navigation in `Markdown!` with `txt_selectable` enabled.
    - Selectable texts in rich text contexts now are only focusable on direct request.
    - Add `FocusInfoBuilder::current_focusable`.

## 0.25.4

* Fix `l10n!` scrapper formatting for multi-line messages.
* Localize `OptionalTasksPage` default pages.
* Add `OptionalTasksPage::new_additional_shortcuts` default.
* Fix `CreateShortcut` setup task.
* Fix `OptionalTasksPage::build`.
* Add `SfxClient::setup_test` helper for testing setup apps.
    - Add `"test_util"` feature for `zng-ext-setup`. Main crate enables it when the general `"test_util"` is enabled.
* Fix `TaskPanicError::panic_str` always returning `None`.
* Implement `--translate-existing` in `cargo zng l10n`, generate machine translations when there is a manual translation too.
* You can now name the model for `zng-l10n-translator-local`.

## 0.25.3

* Replace `append-only-vec` dependency to avoid [RUSTSEC-2026-0262](https://rustsec.org/advisories/RUSTSEC-2026-0262.html).

    If you compiled zng with feature `"multi_app"` or `"test_util"` enabled from 2026-08-20T07:37:49Z to 2026-08-20T09:25:24Z (107 minutes)
    follow [these instructions](https://blog.rust-lang.org/2026/08/20/supply-chain-attack-on-arrayref/#what-you-need-to-do).

    Note that these features are not enabled by default.

## 0.25.2

* Implement Server-Sent Events (SSE) support for `zng::task::http`.
    - Add `Request::sse`.
    - Add `Response::on_sse`, `SseArgs` and `SseDisconnected`.
* Implement direct streaming support for `zng::task::http`.
    - Add `Response::{take_stream, stream_decode}`.

## 0.25.1

* Replace YAML backend to fix [RUSTSEC-2025-0068](https://rustsec.org/advisories/RUSTSEC-2025-0068.html).
    - **Breaking** The `WatchFile::yaml` error changes, the new error has the same API as the previous.
* Add `zng::setup::page::OptionalTasksPage` and related types.
* Add `zng::setup::task::RegisterFileTypes` and related types.
* Fix `cargo-zng` glob patterns not matching empty braced alternate.

## 0.25.0

This release contains minor breaking changes on the API that are trivial to fix.

* **Breaking** `zng::fs_watcher` API now uses `globset` adding support for braced alternate patterns.
* **Breaking** All `zng::config` config types are now `#[non_exhaustive]` and use `Txt` strings.

* **Breaking** `zng-l10n-translator-local` now connects to local port 9931 by default.

* Add `L10nTarData::extract` helper.
    - Surface type in `zng::l10n::L10nTarData`.

* `L10N.load_tar` now supports data in `.tar.zst` format.
* `zng_tp_licenses` now uses `zstd` for compression.

* Implement `From<IpcBytes> for Arc<dyn std::convert::AsRef<[u8]> + Send + Sync>` that casts the inner reference.
    - This helps integration with new `harfrust` crate.

### CLI

This release contains breaking changes to the `cargo zng res` packaging command.

* **Breaking** Changed syntax for `cargo zng res` tools.
    - `.zr-*` becomes ` '*`, e.g. `foo.zr-copy` becomes `foo 'copy`.
    - Tool recursion now resolve from start to end, e.g. `foo.tar.zr-tar.zr-rp` becomes `foo.tar 'rp'tar`.
    - Added `cargo zng res --upgrade-zr <DIR>` command to automatically convert to new syntax.

* **Breaking** Remove "on-final=" support from `cargo zng res`.
    - Added ` 'z` meta tool that skips passes, e.g.: `run 'z'sh` runs the script after all files are staged.
    - Removed `'shf` and `'sfxf`.
    - An error message suggests `cargo zng res --upgrade-zr .` that fixes these issues.
    - Note that the `.zr-apk` tool used to run on final, now it must be defined as `'z'apk`.

* Implement alternate braces (e.g.: "*.{txt,md}") for all `cargo zng res` tools that accept glob patterns.

* Fix `cargo zng res --tool tar` double nesting the root dir when `source = "dir", name = "dir"`.

* `cargo zng --verbose` is now a global argument.

To upgrade run:

```console
cargo install cargo-zng
cargo zng res --upgrade-zr .
```

In a project created with `cargo zng new` you may want to also patch the file associations
for VsCode, you can copy the new definitions from [.vscode/settings.json](https://github.com/zng-ui/zng-template/blob/main/.vscode/settings.json).

## 0.24.7

* Recursive `cargo zng res` tools now apply immediately.
* Add support for local translators.
    - New adapter `zng-l10n-translator-local` can connect to local llama.cpp servers.
    - Updated `docs/machine-translation.md` guide.
* Add `zng::setup::SfxClient::can_connect`.
* Fix `cargo zng res --tool sfx` generating two `windows_subsystem` attributes.
* Fix `cargo zng res --tool sfx` requiring arguments with default values.
* Fix `cargo zng res --tool tar` support for entry name `"/*"`.
* `cargo zng res --tools` now have a `"ZR_VERBOSE"` env variable when running with `--verbose`.
* Fix builds with `"material_icons_subset"` feature always rebuilding.

## 0.24.6

* Add `setup::page::FailedPage`.

* Add `zng::env::process_path` and related types.
    - Unique identifier for "app instance" and child process chain.

* Fix window not respawning when a view-process crashes while opening it.

* `cargo zng l10n` now validates same key declared with different messages.

## 0.24.5

* Add `setup::page::FinishPage`.

* Fix `Var::set_bind` and related methods when the source variable is contextual representing a const var.

* Add `WIDGET.push_any_handle` to hold arbitrary handle types.

* Change `Var::var_eq` and `VarEq` to now compare values when both variables are const.

* Add `WIZARD` contextual service.
    - Calls commands.
    - Tracks selected page.
    - Set custom pages.

* Refactor `wizard::FINISH_CMD`.
    - Now only represents the "exit wizard" action.
    - Added `BEGIN_CMD` and related properties that better represents 
      the "transition to progress page" action.

## 0.24.4

* Implement disabled visual state for `Toggle!` styles.
    - `RadioStyle!`, `SwitchStyle!` and `CheckStyle!`.

* Fix `zng::wizard::Page::{can_back, can_next}` not affecting commands.

* Fix `Command::{is_enabled, has_handlers}` sometimes entering wrong state.

* Change `zng::task::block_on` to never run tasks in the app context.
    - Now logs a warning and removes the app context.
    - Fixes deadlock when blocking on `zng::task::deadline`.
    - Added docs explaining how to run async tasks in the app.

* `Scroll::child_align` can now also `FILL` on scrollable dimensions.

* Add `zng::task::io::Unblock`.

* Add `zng::setup` module.
    - Add `"setup"` and `"setup_save"` Cargo features.
    - Add `SfxClient` and related types.
    - Add `task::CopyCurrentExe` and config type.
    - Add `SetupWidget!` and related types.
    - Add `zng-wgt-setup` crate.
    - Add `page::EulaPage` and related types.
* Improve `.zr-sfx` tool.
    - Generated executable now can now serve manifest of data entries.
    - Now identifies files already compressed by magic number, not extension.

* Implement direct support fot context vars as `l10n!` args. 

* Add glob tar builder tool for `cargo zng res`.
    - Adds `.zr-tar`. Produces .tar, .tar.gz or .tar.zst fully compatible with `.zr-sfx`.
    - See `cargo zng res --tool tar` for features.

## 0.24.3

* Fix ANSI code block not formatting in `Markdown!`.
    - Add `AnsiText::alternate_esc` property.
    - Now parses `r"\x1b"` as `'\x1b'` by default.

* Implement better HTTP error handling.
    - Add `Response::error` to convert to a Rust error.
    - Add `HttpError` type.
    - Fix `IMAGES` and `AUDIOS` not handling HTTP errors.
    - Fix helper functions like `get_txt` not handling HTTP errors.

* Implement better support for Windows shell integrations.
    - Add `zng::env::About::windows_aumid`.
    - View-process now explicitly associates the AUMID with the GUI process.

* Fix `command_property!` generated *can_cmd* not implementing for widget when requested.
* Add `zng-wgt-wizard` and `zng::wizard` with the `Wizard!` widget.
* Add `zng-ext-setup` crate for creating (un)installers.

* Improve `zng::task::io::Metrics`.
    - `Display` now hides the total estimated length when read/write overshoots it.
    - `Measure::metrics` is now `&self`.

## 0.24.2

* Add self-extracting executable builder tool for `cargo zng res`.
    - Files with `.zr-sfx` or `.zr-sfxf` build a SFX.
    - See `cargo zng res --tool sfx` for features.
* Fix `zng-res::on-final=` not working when the request originates from a nested tool call.
* On Windows, always use '/' separators in `cargo zng res` paths env vars.
* Improve "unknown format" image error by including the first 24 bytes.
* Fix renderer requesting texture ID from error images.

## 0.24.1

* Fix Unix compilation error caused by a dependency, see [#1178](https://github.com/zng-ui/zng/pull/1178).

## 0.24.0

* Fix `BacktraceFrame::parse` panicking in crash dialogs.
* **Breaking** Change `zng::task::Progress::msg` into a `Var<Txt>` to support localized messages.
* **Breaking** Refactor `MergeVarBuilder` to avoid cloning all input values.
* **Breaking** Remove `zng::app::crash_handler::{BacktraceFrame, CrashPanic}`.
    - Unified with `zng::task::process::tap::PanicInfo` and related types.
* **Breaking** Remove deprecated `ProcessStartArgs::yield_until_app`.
* Replace unmaintained font parsing and shaping dependencies.
    - **Breaking** Removed `harfbuzz` and `ttf` methods from `FontFace`.
    - **Breaking** Removed `Font::harfbuzz`.
    - **Breaking** Removed `FontFaceMetrics` and `FontFace::metrics`.

## 0.23.5

* Fix `Markdown!` parser including Fluent bidi markers in URIs.
* Fix measure metrics use not tracking for invalidation.
    - Fixes grid cells width sometimes getting stuck.
* Fix `Markdown!` default link handling on Windows.
* Fix panics on `zng::task::process::tap::PanicInfo::find` parser.
* Fix crash dialog crash logging stdio with ANSI escape sequences.

## 0.23.4

* Fix `Markdown!` default link handling.
    - "Reveal in File Manager" now never opens the file.
    - "Open in Browser" no longer used for some rooted paths.
    - No longer shows popup if the file/dir does not exist.
* Add focus highlight indicator for `Scroll!` with no focusable children.
* Change `Button::cmd` defaults.
    - No longer sets `on_disabled_click`.
* Change `toggle::RadioStyle!`.
    - Align mark to top in multi-line content.
* Change `toggle::CheckStyle!`.
    - Highlight hover when is already checked.
    - Align check mark box to top in multi-line content.
* Fix keyboard focus navigation not entering `Scroll!` automatically.
* Implement add/sub operations from `u32` for `TabIndex`.
* Add `TabIndex::FIRST`.
* Change auto mnemonic key to be selected by tab index order.

## 0.23.3

* Add `list_presenter_from_node`.
    - Add `present_list_from_node` extension method to all vars.
    - Surface present extension traits in `zng::var`.
* Fix `l10n!` args not supporting all `T: Display`.
* Surface `zng::button::cmd_child_fn` standalone property.
* Add `MergeVarBuilder::build_bidi` and `build_bidi_modify`.
* Add `zng::var::AnyMergeVarBuilder`.

## 0.23.2

* **Deprecated** `yield_until_app` in `on_process_start!` args.
* Fix `ContextMenu!` in `Markdown!` and `AnsiText!` having the parent text font and size.
* View-process crash respawn now logs panic location and message extracted from stderr.
* Add `WorkerCrashError::stderr` and helper methods.
* Add `zng::task::process::tap::PanicInfo` for parsing panic printouts from captured stderr.
* Fix `zng::task::process` not included when `"ipc"` feature is not enabled.
    - Now only `zng::task::process::worker` is `"ipc"` conditional, as intended.
* Add `zng::task::process::tap` for capturing and propagating child process output.
* Optimized crash-handler-process stdout/err capture.
* Add `MergeVarBuilder::join_txt`.

## 0.23.1

* Fix shader cache not invalidating after driver update.
* Fix view-process not reporting as connected after a respawn.

* Fix window `save_state` not always restoring position and size.
    - When `size` is set and config is already loaded on open.
    - When the window was closed in a second monitor.
    - When window was closed minimized.

## 0.23.0

* **Breaking** Remove window `enabled_buttons` and related types.
    - Added `can_maximize`, `can_minimize`, `can_fullscreen` and `can_close`.
* Split `LayoutMask::CONSTRAINTS` into `CONSTRAINTS`, `INLINE_CONSTRAINTS` and `Z_CONSTRAINTS`.
* **Breaking** Rename `TextSegmentKind::can_merge` to `can_merge_bidi`.
* **Breaking** `ParallelIteratorExt` and related types moved to `zng::task::rayon`.
* **Breaking** `zng::task::rayon` now only reexports primary traits.
* **Breaking** `zng::task::parking_lot` now only reexports primary types.
* **Breaking** `Label!` no longer inherits `FocusableMix`.
* Add `WINDOW_Ext as _` to `zng::prelude_wgt`.
* Add `Label!` to `zng::prelude`.
* Add `VarEq` to `zng::prelude`.
* **Breaking** Remove deprecated feature `"bundle"` from `zng-tp-licenses`.
* **Breaking** Remove deprecated feature `"bundle_licenses"` from `zng-view`.
* **Breaking** Remove deprecated feature `"view_bundle_licenses"` from `zng`.
* **Breaking** Remove deprecated `ImageEntry::with_best_reduce`.
* **Breaking** Remove deprecated `FontNames::system_ui` and related functions.
* **Breaking** Remove deprecated `RAW_SCALE_FACTOR_CHANGED_EVENT`.
* **Breaking** Remove deprecated `VIEW_PROCESS.pending_frames`.

## 0.22.10

* Optimize renderer for binary size.
    - Saves up to 1.8MB with a trade-off of slightly slower shader compilation on first use.
    - Added `"optimized_shaders"` feature to `zng-view` to avoid this.
    - Minimal impact due to shader cache.
* Optimize `build_cli_com_proxy` for binary size.

* **Deprecated** `zng-tp-licenses` feature `"bundle"`, renamed to `"embed"`.
    - `write_bundle` renamed to `write_embedding`.
    - `include_bundle` renamed to `decode_embedding`.
    - `zng-view` feature `"bundle_licenses"` renamed to `"embed_licenses"`.
* **Deprecated** `zng` feature `"view_bundle_licenses"`, not needed.

## 0.22.9

* Fix `cargo zng res` infinite recursion when a res script also calls `cargo zng`.
* Add `cargo zng l10n --release-langs PATH` for packaging tools.
* Fix fullscreen toggle from maximized restoring window to normal.
    - Add `restore_state_fullscreen`.
    - Change how `restore_state` operates.
* Fix invalid window state after changing Normal -> Maximized -> Fullscreen -> Normal.

## 0.22.8

* Optimize `collect_cargo_about` license collection.
    - Skips optional dependencies not being compiled.
    - Skips local crates (version `#.#.#-local`).
* Add `collect_cargo_about_for` for workspaces where a local crate collects the licenses, but it is not the executable entry crate.

* Add `.zr-l10n` tool for `cargo zng res`.
    - Skip dependencies for langs not translated in the local resources.
    - Skip resources for test langs (pseudo* and template). 
    - Strip comments.
    - Optional dependency subsetting.  Added `"l10n_usage_recorder"` feature.

* Implement subsetting for embedded icon fonts.
    - Added `"material_icons_usage_recorder"` and `"material_icons_subset"` features.
    - Added tutorial in docs for `zng::icon::material`.

## 0.22.7

* Add `"image_fast_downscale"` Cargo feature.
    - Enabled in the prebuilt view-process, and in `"dev"` of the main crate.
    - When removed saves ~1MB of compiled code.
* Add `try_unwrap_vec` and `unwrap_or_to_vec` for `IpcBytes` and `IpcBytesMut`.
* Compile size optimizations and dependency trimming, ~8MB reduction in release builds.

## 0.22.6

* Fix `start_position` issues.
    - Avoid opening with title bar out of monitor bounds.
    - Fix `CenterParent` when child window is larger.
* Generate optimized shaders for Windows when using native OpenGL.
* Fix markdown table alignment in right-to-left contexts.
* Fix layout issues when using a `Wrap!` as a `Grid!` cell.
    - Fixes markdown default table layout.
* Fix ANGLE license attribution in `zng_view_angle::register_license`.

## 0.22.5

* Implement compiled shader caching, enabled by default.
    - Add `WINDOWS.default_cache_shaders` and `Window::cache_shaders`.

* Fix view-process window extension calls from inside the same window.

* Fix panic on trace recorder init when a tracing subscriber is already set.
    - Add `zng::app::trace_recorder::is_enabled` helper to coordinate logging init.

* Fix ANGLE backend and add helper crate.
    - Patched Webrender to fix shader compile error.
    - Added `zng-view-angle` crate to acquire ANGLE DLLs and enable it in the view-process.
    - Fix frame after resize not filling window.
    - Fix ClearType distortion and other blend leaking issues.

* Fix `WINDOW_EXTENSIONS.view_extensions_init` for an existing window after respawn.

## 0.22.4

* Fix warning (panic in debug builds) using embedded tar localization resources.
* Fix menu item label underlined in menus with scroll active.
* Fix large submenu dropdown covering the header.

## 0.22.3

* Implement mnemonic access keys.
    - Add `mnemonic_scope`, `mnemonic` and `mnemonic_txt` properties.
    - Integrated with `Menu!`, `SubMenu!` and `Label!` widgets.

* Add `WidgetBuilder::push_pre_build_action` helper for derived widgets affect build state before base widget build.
* Add `zng::widget::bind_state_info` helper.

* Fix closing sub menu by header by click not returning focus.
* Fix multiple fonts in the same word only rendering glyphs from one font.
* Fix `Var::set_from` contextual var.
* Fix missing space in rich text copy when component texts are spaced by layout only.
* Fix text wrap breaking word segment sequences.
* Fix `Var::cow` issues.
    - Now is contextualized when source is contextual.
    - Now does not force update on source value update.
* Fix command metadata init sometimes not initing for the app scope.
    - Fixes sporadic localized command names not translating.

## 0.22.2

* Fix text selection not extending when pressed pointer is outside the viewport.
* Fix `SELECT_ALL_CMD` auto scrolling text to end.
    - Add `SCROLL.ignore_next_scroll_to_focused` for widgets that implement custom scrolling and also use auto scroll to focus.
* Add default context menu for `Markdown!` and `AnsiText!` when `txt_selectable = true`.
* Add `Event::with_new` shorthand to avoid a `Event::var` clone in widget updates that do non standard event matching.
* Pointer text selection implemented for rich text widgets.
    - Now works for mouse and touch events at any position in `rich_text = true; txt_selectable = true;` widgets area.
* Fix `cursor` not applying when a child widget captures the pointer.
* The `UpdateDeliveryList` and `WidgetUpdates` types can now be cloned and extended.
    - Added `clone_insert_wgt`, `clone_insert_all` and `clone_insert_any` helpers.
* Fix `rich_text` causing repeated updates.
* Debug builds now detect incorrect repeated updates and logs an error.

## 0.22.1

* Better default markdown link popup.
* Change default `Scroll::auto_hide_extra` to a fixed 50dip.
* Optimize RAM usage of gigapixel images at full scale.
* Fix widget scoped commands only matching ancestors when direct match is disabled.
* Fix builds with inspector notifying INSPECT_CMD every frame.

## 0.22.0

This release contains only advanced API breaking changes, it should not affect most use cases. The changes
improve IPC performance and security.

* Fix `WATCHER` panics on read error.
* **Breaking** Change `ByteLength` inner type to `u64`.
* Add `IpcReadHandle` and related types.
    - **Breaking** View-process API now reads image and audio files directly.
* **Breaking** Remove `IpcBytesMut` constructors from `IpcBytes`.
    - Removed `new_mut` and `new_mut_blocking` from `IpcBytes` and `IpcBytesCast`. 
* Refactor `IpcBytes` memory map backend.
    - More robust and safe implementation using `IpcFileHandle`.
    - **Breaking** Removed `zng_task::channel::cleanup_memmap_storage`, no longer needed.
* Add `zng::task::channel::IpcFileHandle` for sending file handles across IPC channels.
* **Breaking** Upgrade IPC dependencies.
    - Upgrade `ipc-channel`.
    - Replace `bincode` with `postcard`.
* **Breaking** `CursorImg` is now `non_exhaustive`.
* **Breaking** Upgrade `VideoMode::refresh_rate` to use `Frequency` unit type.
* **Breaking** Add `use FrequencyUnits as _` in preludes.
* Internal features (image_any, audio_any) are now named with underscore prefix and hidden from docs.

## 0.21.13

* Fix `AnyVar::try_set_from_map` panic when the other variable is const.
* Fix `IMAGES` and `AUDIOS` extensions not always applying.
* Fix `IMAGES.limits` and `AUDIOS.limits` not filtering paths and uris.
* Image widget now does not render large images when a better reduced alternate is loading.
    - **Deprecated**`ImageEntry::with_best_reduce`.
    - Added `ImageEntry::best_reduce`.
    - Image widget now tracks loading state of the best sized entry and only presents that entry.

* Change impl `Mul<i32>` and `Mul<f32>` for `Px` to be saturating to match other operations.
* Better cleanup of leftover memmap files after crash.
    - Now crash-handler-process runs the cleanup after spawning the app-process.
    - Now app-process runs cleanup on view-process respawn.
    - Add `zng_task::channel::cleanup_memmap_storage` for manual cleanup in advanced scenarios where the crash-handler is not used.
* Fix `is_mouse_active` stops updating.
* Change `IpcBytes` to not block on IO when deserializing named memmap.
    - Memmap reconnection now runs in parallel, only blocks on first read if not ready yet.
    - Reconnection errors are now panic on first read.
* Fix view-process not responding when handling memory pressure event.
* Add `Image::on_load_size_layout`.
* Fix panic on raw image and audio events without handle.

## 0.21.12

* Fix Malay and Uzbek languages defaulting to RTL when no script tag is given.
* Fix non-spacing marks rendering disconnected in text width ligatures disabled.
    - Non-spacing marks now are merged with previous segment, always uses segment level ligatures.
    - `TextSegmentKind::NonSpacingMark` can now only appear at the start of texts and may be removed in future releases.
* Add `"system-ui"` font names for: hi, bn, te, as, gu, kn, mr, ta, ne, or, pa, si, ta.
    - In macOS and Ubuntu also adds font names for: ar, fa, he, hy, ka, ps, ur.
    - All supported desktop platforms now cover the full range of languages that have a defined `Lang::autonym`.
* Fix panic in `Text!` when an incorrect `render_update` happens before first `render` after view-process respawn.

## 0.21.11

* Implement `Window::movable`.
    - Disabling now works in all windowed platforms except Wayland.

* Add `cargo zng l10n --translate` to generate machine translations.
    - Added `docs/machine-translation.md` guide.
    - Added machine translated l10n resources for many languages.

* Fix http task response parsing.
* Fix http post task hanging.
* Fix panic when http task response is missing code.
* Surface http task API `CacheMode` in `zng::task::http`.

## 0.21.10

* Define autonym for pseudo (test) locales.
* Fix `cargo zng l10n --pseudo` issues.
    - Now handles terms correctly.
    - Now also replaces literal strings.
    - Fixes function call arguments.
* Upgrade `cargo zng l10n --pseudo` to current directory format.
    - Generates pseudo localization for dependencies too.

* Fix `Text!` widget not refreshing on `LANG_VAR` changes.

* Add `FontName::system_ui` with value `"system-ui`.
    - **Deprecated** `FontNames::system_ui` and related methods.
    - Add `GenericFonts::system_ui` and related methods.
    - Fixes Chinese, Japanese and Korean UI fonts not loading.

## 0.21.9

* Force update `tar` dependency to avoid vulnerability.
* Add machine translated l10n resources for German, Spanish, French, Italian, Japanese, Korean and Simplified Chinese.
* Add `ImageEntry::format_name`.
* Change `Image::on_load_layout` to await window load.
* Fix scoped command state variables disconnecting.
* Fix `can_<command>` properties holding command handle after deinit.

## 0.21.8

* Fix view-process image format magic number matching any empty pattern.
* Fix AVIF image format magic number.

## 0.21.7

* Add `ImageSource::Entries` for generating multi entry images.
    - SVG renderer now uses this to generate downscaled samples if requested.
* Add `ImageEntry::icc_profile` that provides a copy of the ICC Profile metadata used for decoding.
    - Adds `"image_meta_icc"` feature, not enabled by default.
* Add `ImageEntry::exif` that provides a copy of the EXIF metadata used for decoding.
    - Adds `"image_meta_exif"` feature, not enabled by default.
* Add support for CUR cursor images.
    - Adds `ImageEntry::cur_hotspot`.
    - Adds `"image_cur"` feature.
    - Integrated with `cursor` property `WindowVars::cursor`.
* Add support for extensions metadata in audio and image APIs.
* Add `ImageFormat::magic_numbers`.
* Add `HeadlessApp::doc_test_deadline` so spawn a timeout task in doctests.

## 0.21.6

* Fix `zng` build with `"view_bundle_licenses"` feature.
    - Fix `zng-view` build with `"bundle_licenses"`.

## 0.21.5

* Fix images decoded from RGBf32 crashing the view-process.
* Implement image encoding for GIF, PNM, TGA, HDR, OpenEXR and Farbfeld.
* Optimize image encoding, now is faster and uses less memory.
* Add `IpcBytesMut::from_bytes` and `from_bytes_blocking`.
* Add `IpcBytesMut::from_slice_blocking`.
* Fix Inspector screenshot save dialog suggesting formats that do not implement encoding.

## 0.21.4

* Fix build with `"image_tiff"` and `"view"` features.

* Add `Lang::autonym`, name of language and region in own language.
    - Adds `"lang_autonym"` Cargo feature, not enabled by default.

* Add `Lang::is_machine_translation`.
    - Adds support for `machine` variant, as in `en-machine` to indicate a resource that was machine translated.
    - `LangMap` gives priority for human translations of different regions over machine translations.

* Improve `cargo zng l10n --check`.
    - Check the Fluent syntax of localization files.
    - Check if localized messages match the template.
    - Add `--check-strict` to also check for missing messages.

## 0.21.3

* Fix window updating scale factor before updating other parameters when moving to another monitor.

* Fix, `is_mouse_active` and `is_pointer_active`.

* Fix window moving back to start position on view-process respawn.

* Use display device name as monitor name in Windows.

* Fix monitor not detected in Wayland.
* Fix window restore by command not returning to same position.
* Fix `WindowVars::monitor` changes not moving window to new monitor.
    - Added demonstration in `window` example.

* Add `Frequency` unit.

* Automatically set animation timer to match monitor refresh rate.
    - Add `WINDOWS.frame_duration_from_monitor`, enabled by default.
    - Add `MonitorInfo::refresh_rate` and related values.

* Fix `cargo zng trace` ignoring custom `thread` args in task spans.

* App-process now only blocks on view-process busy when another frame is in the buffer.
    - Increases parallelization during sporadic slow frames, builds next frame while current is rendering.
    - Input latency is doubled during slow frames.
    - Latency from idle and during fast frames is not affected.
* Fix scroll commands not receiving params.
* Fix `ImageEntry::flat_entries` var force updating.

## 0.21.2

* Add `APP.wait_view_process`.
* Add `zng_env::windows_subsystem` (also in `zng::env`) to support hybrid CLI and GUI apps in Windows.
* Change `HeadlessApp::renderer_enabled` to block until the view-process is connected, if running with renderer.
* Fix `command_property!` not generating full property for `can_*`.

## 0.21.1

* Fix `command_property!` syntax requiring preview property declaration.

## 0.21.0

This release contains breaking changes in the surface API that are trivial to fix and more extensive
breaking changes in the app extensions API only affect custom app service implementers.

* Add `zng::audio` with `AUDIO` service and related types for loading, decoding, mixing and playing audio files.
    - Currently only supports audio files.
    - API already defined to support live streaming in a subsequent non-breaking release.
    - Added `cargo do run audio` example.

* Add `DIALOG.notification` and related types for showing local notifications.
    - The `window` example now demonstrates notifications.

* Add support for multi entry image containers.
    - Added `img_entries_mode` property and related types.
    - **Breaking** Replaced `ImageDownscale` with `ImageDownscaleMode`.
    - Added `encode_with_entries` and related methods.
* Add `original_color_type` image metadata.
* Mipmap generation for gigapixel images must now be manually enabled using `ImageDownscaleMode::mip_map`.
    - Generated alternates can be accessed using the new image entries API.

* **Breaking** Windows open methods now require an explicit ID.

    To migrate, change:

    ```rust
    app.run_window(async { Window!() });

    WINDOWS.open(async { Window!() });
    ```

    To:

    ```rust
    // using a named ID
    app.run_window("main", async { Window! {} });

    // generating an ID
    WINDOWS.open(WindowId::new_unique(), async { Window!() });
    ```

    This change was made as part ot a `WINDOWS` service refactor to reduce API complexity, it also
    enables giving the first window in `run_window` an ID.

* **Breaking** Removes `"dyn_app_extension"` Cargo feature, no longer needed.

* **Breaking** Refactor `Event<A>` to just be a specialized `Var<EventUpdates<A>>`.
    - Events now use the same reactor as var bindings and updates.
    - Better performance, many event updates now can notify in the same update pass, just like vars.
    - Latest events can be mapped directly to other vars, see `*_EVENT.var_map(...)` and related methods.
    - No breaking changes in the surface API, if you implement custom events and commands see the *App Extension API* section.

* Refactor `zng::env::About`.
    - Added non-default feature `"parse"` for `zng-env` crate.
    - **Breaking** The `parse_manifest` function is now optional.
    - **Breaking** Replaced `qualifier` and `crate_name` fields with methods.
    - Added `app_id` field, for fully qualified unique name.
    - Added `meta` map field with any other custom metadata.
    - Added `is_test` to detect when process was inited in a test.
    
    Note that these changes are non breaking for `cargo zng`, projects started with the old template
    will still work with the new `cargo zng`. New projects will not work with previous.

    Migration to new explicit `app_id` is recommended, having the ID defined in full in a single place facilitates integration
    with package managers and Android in particular. Simply search for "qualifier" and "ZR_QUALIFIER"
    to find all places where an app ID is being generated. Note that if the project is already published you must ensure the ID
    does not actually change as that would cause the packages to lose continuity.

* Fix `Var::on_(pre_)new` notifying multiple times if the variable is modified multiple times in the same update.

* Fix file dialog tasks never responding if the view-process crashes while the dialog is showing.
* **Breaking** `FileDialogFilters::push_filter` now accepts any `IntoIterator<Item=str>`.
* **Breaking** Removed `HeadlessApp::block_on*` methods. Use the `run_task` and new `run_task_deadline` for tests.
* **Breaking** Accessibility event args now contain the full path to target widget.
* **Breaking** Frame ready events (`on_frame_image_ready`) now only notify when frame capture was requested.
    - Now provides a weak reference to the frame image to avoid retaining it in the latest event var.
* Optimized `Txt`, now it is 24 bytes.
    - **Breaking** `Txt::from_string` is no longer const.
* **Breaking** Length units `max`, `min` and `abs` now take by value.
* Fix memory leak in `Var::flat_map_vec` when the returned item var is a retained clone.
* **Breaking** Renamed `CLIPBOARD.file_list` to `paths`.

* Fix `cargo zng l10n --clean-template` removing custom template localization files.
* Fix `cargo zng l10n` not including entries of local dependencies targeting the same localization file.

<details>
<summary>App Extension API</summary>
Changes that only affect custom app service, events and node implementers.

* **Breaking** Remove `AppExtension` trait and related types, refactor events and services to be *var* based.

    The `AppExtension` API was designed back when this project was pursuing zero cost static event dispatch, 
    that turned out to be prohibitive expensive to compile and too inflexible so the API was adapted for more dynamic dispatching. 
    As the project matured the dynamic *var* system and batched parallelized widget updates proved to be highly performant, flexible
    and faster to compile. This refactor replaces all app systems (events and services) with a single var based system.

    Migrating to the new way of implementing extensions requires some work, but most of the code can be reused it just
    needs to be hooked differently. See the git changes for any `zng-ext-*` crate for ideas of how to proceed.

* Added `APP.on_init` and `APP.on_deinit`.
    - **Breaking** Removed `on_app_start`.
    - Use `on_process_start!` with `yield_until_app` to set an `APP.on_init` handler from extension crates.
* Added `UPDATES.once_update`, `once_next_update`, `EVENTS.notify` and `VARS.modify` for scheduling custom closures to run during var binding/hook updates.

* **Breaking** `command!` macro syntax changed.
    - `FOO_CMD = { ... }` changed to `FOO_CMD { .. }`.
    - Custom init is now just another metadata, `init: |cmd| { },` and can be mixed with other named metadata and
      the `l10n!: true` macro meta.

* **Breaking** Replaced syntax of `event_property!` to allow custom nodes.
    - **Breaking** Replaced syntax of `command_property!` too.
    - See docs for these two, syntax is now more similar to a property node declaration.
    - **Breaking** Removed `on_event`, `on_command` and related helper functions.
    - Added `EventNodeBuilder` and `VarEventNodeBuilder` as flexible replacements.

* **Breaking** Removed `UiNode::event` and related types.
    - Events now updates with vars in `UiNode::update`.

* **Breaking** Variable `subscribe_when` and related methods now have access to the full `VarHookArgs`.

* **Breaking** Rename `Img` to `ImageEntry` and refactored it to be a normal value.
    - Removed interior mutability.
    - Fixes `ImageVar` sometimes not updating correctly in complex bindings.
    - **Breaking** Replaced `ViewImage` with `ViewImageHandle`.
    - **Breaking** Multiple changes in the methods.
    - All image loading now is managed by the `IMAGES` service in the app-process.
* Refactor `IMAGES` service extending.
    - **Breaking** Removed `ImageCacheProxy` API.
    - Added similar `ImagesExtension` API.
    - All *proxy* behavior can be easy converted to new API.
    - SVG image extension now fully integrated.
    - **Breaking** Grouped image config into a struct.

* Unify view-process capabilities info.
    - **Breaking** Removed `IMAGES.available_encoders/decoders`.
    - Added `IMAGES.available_formats` with `ImageFormat`.
    - **Breaking** View-process API event inited now has an `ViewProcessInfo` that contains implementation details.
    - **Breaking** Added `VIEW_PROCESS.info` and removed methods for specific capabilities.
    - Added `WINDOWS.available_operations` with what window operations the view-process implements.
    - Added `DIALOG.available_native_dialogs` with what native dialogs the view-process implements.
    - Added `CLIPBOARD.available_types` with what data types can be read/write by the view-process implementation.

</details>

<details>
<summary>View-Process API</summary>
Changes that only affect custom view-process implementers.

* Prebuilt view-process now has access to the `zng::env::about`.

* **Breaking** Add system tray icon and app menu to the view API.
    - Service not implemented yet, this will happen in a future non breaking release.

* **Breaking** Added local notifications API.

* **Breaking** Refactor clipboard API to support multi data.

</details>

## 0.20.5

* Upgrade dependencies to fix Linux build with `"view"` feature.

## 0.20.4

* Fix high CPU usage when idling in Ubuntu and macOS.
* Fix memory pressure watcher not working in Ubuntu and macOS.

## 0.20.3

* Fix image encoding with premultiplied alpha.
* Fix BGRA image tagged as mask.
* Add `Length::simplify` and automatically apply it to parsed expressions.
* Add `zng::text::txt` standalone property. It sets the child node of the widget to `Text!`.
* Better `SettingsEditor!` screen when no item matches search.
* Change `presenter` and `presenter_opt` nodes to become the inner node if it is an widget.
* Fix `force_size` layout causing an error log.
* Fix `Scroll!` child alignment fill. Remove non standard layout, now only applies in dimensions without scrolling.
* Fix panic on view-process respawn when a window is initing.

## 0.20.2

* Add `Image::on_load_layout` event fired after new image is loaded and layout.
* Optimize image decoding, faster and less memory use.
    - Decodes directly to the IPC memory map.
    - Optimized EXIF orientation transforms.
    - Optimized conversion to BGRA8 or A8 display formats.
* Add `IpcBytesMut::reverse_chunks` and related methods for reversing chunks.
* Add `IpcBytesMut::reduce_in_place` and related methods for reusing allocation for chunked conversion when output chunks are smaller.
* Add `IpcBytesMut::truncate` for truncation and shrinking on finish.
* Add `IpcBytes::cast` and `IpcBytesMut::cast` for bytemuck safe casting.
* Fix missing image formats in the view-process encoder and decoder lists.

## 0.20.1

* `UiNode::init_widget` and `into_widget` anonymous widget now uses detailed hit-test mode.
    - Fix issues with `LAYERS.insert_node` blocking all interaction with window.

* Improve `Scroll::min_zoom`.
    - Now minimum possible scale is `0.01.pct()`.
    - A value under `0.01.pct()` indicates the scale needed to fit the content in the viewport.
    - New default value is `0.fct()`.

* Add `WINDOW.try_info` and `WIDGET.try_info` to get contextual info without panic if widget has not built info yet.

## 0.20.0

* Add support for gigapixel images.
    - Now decoded image length can exceed i32::MAX.
    - Now is only limited by the codecs (~4 gigapixels for JPEG).

* Improve view-process image downscaling implementation.
    - Higher quality and faster using specialized resizer.
    - Implemented downscaling for already decoded image buffers.
    - Renderer now also generates a lazy loaded mipmap when rendering downscaled images.

* **Breaking** Refactor `ImageSource`.
    - `Data` now holds `IpcBytes` directly.
    - Removed `Static` because it is always converted to `IpcBytes` anyway.

* **Breaking** Refactor view-process API image display item.
    - Removed `AlphaType` and relates items. Images are always premultiplied BGRA8 or A8 masks.

* **Breaking** Refactor `zng::task::http` into a backend agnostic API.
    - Removed unmaintained `isahc` dependency.
    - Most of the surface API remains the same, the `Request` type is its own builder now.

* **Breaking** Refactor `zng::task::io::ReadLimited`.
    - No longer generic over the error function.
    - Now also implements `BufRead`, `Read` and `AsyncBufRead`.
    - Add constructor with default error.
* **Breaking** Refactor `zng::task::io::Measure`.
    - Now uses `Var<Metrics>` to track and notify progress.
    - Now also implements `BufRead`, `Read`, `Write` and `AsyncBufRead`.

* Refactor `WhiteSpace` merging to better integrate with basic paragraph spacing.
    - `Merge` now also merges multiple line breaks into a single one.
    - **Breaking** Added `MergeParagraph`. Merges spaces and trim lines. Removes single line breaks. Merge multiple line breaks.

* **Breaking** Remove `img_scale_factor` and `img_scale_density` properties.
    - Added `img_auto_scale` property and related `ImageAutoScale` enum.

* **Breaking** Remove `Animation::sleep_restart`. Add restart flag to `Animation::sleep`.

* Unify channel types.
    - **Breaking** Removed `AppChannelError`, `EventReceiver`.
    - **Breaking** Removed `bytes_channel` and related types. Use an IPC channel with `IpcBytes` messages.
    - **Breaking** Removed `AppEventSender` *extension* channels. Simply create a wrapper that sends the message and awakes the app.

* Refactor IPC and worker process API.
    - **Breaking** Remove `zng::task::ipc`.
    - Add `zng::task::channel::ipc_channel` and related types.
    - Add `zng::task::process::worker` with the same worker process types.
    - IPC types are now also available in builds without `"ipc"` feature, internally patched to use normal channels.
    - **Breaking** Remove `zng::task::channel::{UnboundSender, UnboundReceiver}`.
    - **Breaking** Unified channel error types.
    - **Breaking** Remove conversions from underlying channel types.
    - **Breaking** Remove public `duct` crate types.

* Add blocking API for `zng::task::channel` sender and receiver.
* Fix `Window!` config properties trying to use `CONFIG` in builds without `"config"` feature.

## 0.19.2

* Implement workaround deadlocks caused by the `notify` crate.
* Improve advanced animation API. 
    - Add `EasingTime::seg` helper for segmenting an animation overall time for sub-animations.
    - **Deprecated** `Animation::restart_count` renamed to `count`.
    - Add `Animation::set_count`.
    - Add `Animation::sleep_restart`.
* Change `mask_image` to apply to the borders too.
* Add `zng::process::CircularStyle`.

## 0.19.1

* Implement basic paragraph support in base `Text!` widget.
    - Added `paragraph_break` property that defines how the text is split in paragraphs.
    - Added `paragraph_spacing` property to `Text!`.
    - Added `paragraph_indent` property for inserting space on the first line or hanging other lines.

* Show layout metrics used in the Inspector.
* Fix `ProgressView!` default style not showing indicator.
* Improve `save_state` properties and node.
    - Now restores state as soon as config is loaded, ideally before window is loaded.
    - This fixes issue when window presents one frame at restored size and then maximizes.
* Image widget now ignores `img_scale_factor` when `img_scale_density` is enabled.
* Implement `FromStr` for `PxDensity`. Fixes regression, the previous density units implemented parse.

## 0.19.0

* Add `"view_hardware"` feature to make hardware rendering optional.
    - On Windows the `"view_software"` renderer uses ~20MB less RAM than Nvidia OpenGL drivers.
    - Only recommended for small apps with simple UIs.
    - If you hand pick features (recommended for release builds) you **must enable** this to retain hardware acceleration.

* Optimize system fonts memory use.
    - **Breaking** Removed `FontDataRef`.
    - Added `FontBytes` that can efficiently reference bytes in various formats, including memory maps.
    - **Breaking** View API `add_font_face` now receives a `IpcFontBytes`.
    - Refactored `ColorGlyphs` and `ColorPalettes` to parse on demand.
    - Windows builds with default fonts now uses ~20MB less memory.

* Inherit `StyleMix` for `Window` to facilitate theme implementation.
    - See `zng::window` documentation for theming tips.

* Unify pixel density units.
    - **Breaking** Removed `zng::{layout::{Ppi, Dpi, ResolutionUnits}, image::ImagePpi}`.
    - Added `zng::layout::{PxDensity, PxDensity2d, PxDensityUnits}`.
    - **Breaking** Renamed all *ppi* to *density*.

* Unify `MixBlendMode` type with view API.
    - **Breaking** Remove `zng::color::RenderMixBlendMode`.
    - **Breaking** `zng::color::MixBlendMode` is now non-exhaustive and has a new variant `PlusLighter`.

* **Breaking** Task functions that capture panic now return `zng::task::TaskPanicError`.
* Fix gradient stops with midway adjustment.
* Impl of `Add` and `Sub` for `layout::Vector` is now generic over any type that converts to vector.
* Add `Var::chase_begin` to begin a deferred chase animation.
* Add `zng::app::memory_profiler` for recording DHAT heap traces.
* Add `zng::task::set_spawn_panic_handler` for apps to optionally handle panics in spawn and forget tasks.
* Refactor `toggle::{select_on_init, deselect_on_deinit}` to ignore reinit (quick deinit/init).
* Token data package for custom property assign attributes is now documented.
* `#[property]` argument `widget_impl` now accepts multiple widget targets.
* Task worker process timeout is now configurable with ZNG_TASK_WORKER_TIMEOUT env var.
* View process timeout is now configurable with ZNG_VIEW_TIMEOUT env var.
* Fix view-process recover when it stops responding.

## 0.18.2

* Fix `async_hn!` handlers in the app scope unsubscribing after first event.
* Fix layout dependent on `LayoutMetrics::screen_ppi` not updating on change.
* Add `Var::flat_map_vec` for mapping `Var<Vec<T>>` to `Var<Vec<O>>` where `T` projects a `Var<O>`.
* Default setting editor reset button is now localizable in the `zng-wgt-settings` l10n resources.
    - Also surface it in `zng::config::settings::editor::reset_button` for use in custom editors.
* Implement `FromStr` for resolution units.
* Implement more Option conversions for response vars.
    - You can now `map_into` from `ResponseVar<Option<T>>` to `Var<Option<T>>`.
* Add `flat_expr_var!`, a helper for declaring an expression var that flattens.
* Fix EXIF metadata reading to define `ppi`.

## 0.18.1

* Implement color management in `zng-view`, supports ICC profiles and PNG gamma, chromaticities.
* Update default inspector watchers. Root widget now watches some general stats. All widgets now show *actual_size*.
* Fix layout unit display print issues, precision propagation.
* Implement image `ppi` metadata in `zng-view` for JPEG, PNG and TIFF.
* Add pixels-per-centimeter support in `ImagePpi`.

## 0.18.0

* Refactor child insert properties (`child_top`, `child_start` and others).
    - **Breaking** Removed `spacing` input from each property.
    - Add `child_spacing` and `child_out_spacing` properties that now configures the spacing.

    To migrate remove the second input, and if it was not zero set it in the new spacing properties.

* Refactor handlers to enable args type inference.
    - Added unified `Handler<A>` type.
    - **Breaking** Removed `WidgetHandler` and `AppHandler` trait.
    - **Breaking** Removed `FilterWidgetHandler` and `ArcWidgetHandler` struct.
    - **Breaking** Removed `app_hn!`, `app_hn_once!`, `async_app_hn!` and `async_app_hn_once!`.
    - App scoped handler are just normal handlers now, with an `APP_HANDLER` contextual service to unsubscribe from inside.

    To migrate app handlers remove `app_` prefix with normal. To migrate custom event property declarations replace `impl WidgetHandler<A>` with `Handler<A>` and execute the async task is needed. Other use cases will continue working, you can now omit the args type in most handlers. 

* Add build action properties.
    - Properties that modify the widget build, with the same access level as a widget build action.
    - `#[property]` now accepts functions with signature `fn(&mut WidgetBuilding, ...)`.
    - **Breaking** Removed `capture` from `#[property]`, migrate to an empty mixin property.
    - **Breaking** Renamed old "property build action" to "property attributes". This is a more accurate name and avoids confusion.

* Refactor how the default style is declared.
    - **Breaking** Removed `style_base_fn`.
    - **Breaking** `impl_style_fn!` macro now also requires the default style name.

* **Breaking** `Length` and `LengthExpr` are now `non_exhaustive`.

* **Breaking** Rename *logo* to *super* in `ModifiersState`. This was missed in a previous breaking refactor.

* Detect and recover from view-process not responding.
    - **Breaking** Added `Api::ping` and related items to the view-process API.
    - Only breaking for custom view-process implementers.

* Fix menu not appearing in Inspector Window.

## 0.17.4

* Fix misaligned icons in `Menu!`.

* Named styles now can also be modified in context.
    - Add `style::impl_named_style` macro and associated items.
    - Add `button::{light_style_fn, primary_style_fn, link_style_fn}`.
    - Add `dialog::{ask_style_fn, confirm_style_fn, error_style_fn, info_style_fn, warn_style_fn}`.
    - Add `menu::{context::touch_style_fn, icon_button_style_fn}`. 
    - Add `progress::simple_bar_style_fn`.
    - Add `text_input::{search_style_fn, field_style_fn}`.
    - Add `toggle::{combo_style_fn, check_style_fn, radio_style_fn, light_style_fn, switch_style_fn}`.

* Add `"deadlock_detection"` to default `"dev"` feature.
* Style more widgets inside `Menu!` root.
    - Add `menu::{TextInputStyle, ComboStyle}`.

## 0.17.3

* Fix default accent color and color scheme not using system values in Ubuntu.
* Fix default accent color and color scheme not updating on Windows settings change.
* Default `Window!` now uses `base_color` to define the background color.
* Implement `ByteUnits` for `f64` and add associated functions `ByteLength::from_*_f64`.
* Implement `FromStr` for unit types, parses the primary `Debug` and `Display` formats.
* Fix unrecoverable crash in respawned view-process not reaching the crash-handler-process.
* Fix respawn when a view-process panic happens during window creation.

## 0.17.2

* Add `zng::gesture::is_pointer_active` and related properties.
    - Allows implementing media player like controls, that vanish after a while without cursor movement.
* Fix `cargo zng fmt` for very long `when` expressions.
* Add `zng::rule_line::collapse_skip` property.
* Add `Menu::has_open` state property.
* Fix `zng::rule_line::CollapseMode::MERGE` not applying.

## 0.17.1

* Optimize read-only variables, now all var kinds are zero-cost.
* Fix `VarCapability::is_const` for contextual read-only variables.
* Fix `IMAGES.reload` panic on error.
* Add `IMAGES.watch` for auto reloading image that is modified.
    - Implemented in `zng::fs_watcher::IMAGES_Ext` and imported in the prelude.
* Add `Length::has_default` that inspects `Expr` values.
    - Method also added to all `Length` based composite units.
* Fix `length::replace_default` not considering `Expr` values.
* Fix `Length::Default` having a layout effect in exact size properties.
    - This default value now *disables* the properties, the required behavior for integration with `when` blocks in widgets.
    - Changed properties: `layout::{size, max_size, force_size}` and related properties.
* Fix buttons at the top-level of `Menu!` not returning focus on click.
* View-process now tries to guess image format in case of header decode error for an extension or mime defined format.
* Fix `cargo zng fmt` wrap instability inside macros.

## 0.17.0

This release contains breaking changes that affect the build and app startup.

* **Breaking** Removed deprecated crate features and deprecated items.

    To migrate, first update to latest `0.16` version and build, since `0.16.3` building with deprecated features print
    a warning message with fix suggestions. The `0.16.3` release notes also contains details about the changes.

* **Breaking** Change `APP.is_running` to only be `true` when the app is actually running.
    - Add `APP.is_started` to track app lifetime start, during the app extensions setup.
    - Services that require an app extension to function now assert this on first use.

    These changes are **runtime breaking**, trying to use app services after build starts and before run now panics.
    To migrate move all init code that is not app extension setup to inside `APP.run*`. This change affects users of `cargo zng new`
    with the default `zng-template`.

* **Breaking** Renamed `ModifiersState` LOGO -> SUPER that was missed from a previous rename.
* **Breaking** Syntax of the advanced `font_variations!` macro changed to better integrate with `cargo zng fmt`.
* **Breaking** Advanced Window API crate `zng-ext-window` now has feature `"image"` for optionally compiling image API.
* **Breaking** Renamed `UiNodeOpMethod` to `UiNodeMethod` and added list methods, to support tracing list nodes.

* Fix feature `zng/config` not enabling required `zng/fs_watcher`.

* Add `read` associated function for `zng::config::{JsonConfig, RonConfig, TomlConfig, YamlConfig}`.
    - This is a more efficient alternative to wrapping `sync` with `ReadOnlyConfig`.

## 0.16.6

* Fix focus scope `Popup!` widgets not focusing first descendant in some cases. 

* Add `ShortcutText!` widget for displaying keyboard shortcuts.
    - Add `zng-wgt-shortcut` crate and `zng::shortcut_text` module.
    - Also provides localization for key names.
    - Widget used in menu command shortcut styles and command button tooltip.

* Improve `zng::fs_watcher`, resolve config desync issues.

* Implement superscript/subscript styling in default `Markdown!`.
* Fix `Markdown!` whitespace merging.

* Add `zng::rule_line::collapse_scope` for auto *collapsing* multiple separators that are adjacent due to collapsed siblings.

* Improve `Menu!` default contextual styles.
    - `Vr!()` height is now `1.em()`, making it visible in the menu `Wrap!` panel.
    - Add `zng::menu::sub::{ButtonStyle, ToggleStyle}`, these are the same *menu item* styles, they are now applied in the `SubMenu!` widget.
    - Refactor `zng::menu::{ButtonStyle, ToggleStyle}` to apply to only widgets in the `Menu!` root, as a sort of *toolbar item* look.
    - Add `zng::menu::IconButtonStyle`, an optional style for buttons in menu root that only shows the command icon.

* Add `zng::rule_line::{hr::width, vr::height}` for contextually configuring the separator line length.

## 0.16.5

* Fix race condition in `zng::task::SignalOnce`.

* Event/command notify requested during a layout pass now all run before the next render pass.
    - After a layout pass the app does an updates pass (unchanged) and then does an app events pass (new).
    - See the `zng::app` module docs for more details.

* Fix command event properties notifying twice when set on the `Window!` widget and raised by shortcut press.

* Refactor `UiNode::trace` to work with widget and list nodes too.

* Refactor `actual_size` and related `actual_*` properties to get the size on layout.
    - Before the size was sampled on render, now it is sampled before.
    - This change means any state hooked to the actual size will now update before the new size is visible on the next frame.

* Improve scroll widget's `ZOOM_TO_FIT_CMD`.
    - Add `zng::scroll::cmd::ZoomToFitRequest` for configuring if the scale change is animated.
    - Add `Scroll::zoom_to_fit_mode` property for configuring if smaller content scales up to fit.

* Add `zng::mouse::ctrl_scroll` contextual property.
    - Also strongly associated with `Scroll!` widget as `Scroll::ctrl_scroll`.
    - When enabled inverts priority of mouse wheel gesture so that it zooms when no modifier is pressed and scrolls when `CTRL` is pressed.

## 0.16.4

* Fix bitflags serialization error in RON configs.
* Add `Window::parallel` and `WINDOW.vars().parallel` that has the same effect as the standalone property plus it also applies
  to window *root extensions*.
  - Fixes window with disabled parallel still running in another thread when built with the inspector extension.
* Changed `zng::widget::parallel` property to apply for all nodes in an widget, not just context nodes and inner.
* Fix `UiVec::render_update` applying twice to some children when parallel is enabled.

* Add `is_inner` in the layout constraints API.
    - **deprecated** `PxConstraints::fill` field and `fill_pref` method.
    - Added `PxConstraints::is_fill`, `is_inner` and `with_inner` methods.
    - This is an advanced API for custom layout implementers only. The normal align/fill API remains the same.

* Fix `Grid!` layout.
    - Exact size columns/rows now are sized correctly.
    - Columns `min/max_width` and rows `min/max_height` are now respected in auto sized or leftover sized columns/rows.
    - Default sized columns are now proportionally downsized in case of overflow.

## 0.16.3

* Improve UI parallelization, now can also parallelize smaller lists if the child nodes are *heavy*.
    - Custom list nodes now should use `dyn UiNodeImpl::parallelize_hint` together with `PARALLEL_VAR` to enable parallelization.

* Add `UiNode::try_for_each_child`.
    - Custom list nodes must implement `UiNodeImpl::try_for_each_child`.

* In main crate add `"dev"` feature, replaces `"debug_default"`.
    - Feature is enabled by default, recommended setup of dev/release feature pair, see [docs](https://github.com/zng-ui/zng/tree/main/crates/zng#dev).
    - `"debug_default"` is now deprecated, it was an attempt to auto enable debug features in debug builds that causes issues in downstream release builds.
* In all component crates the `"debug_default"` now has all the default features and is deprecated.
    - Advanced users targeting component crates directly must select each feature actually needed.
    - Next breaking release will remove all deprecated features, making component crates have no features by default.

* Deprecated feature `"dyn_closure"`, no longer needed.
* Deprecated feature `"dyn_node"`, no longer needed.
* Add `Var<VarEq<T>>::flatten` method.

## 0.16.2

* Fix image request made before view-process init never loading.
* Improve view-process crash detection for respawn.
* x86_64-apple-darwin prebuilt view-process is now cross-compiled in the GitHub ARM runner.
    - Removed support for AVIF images in the prebuilt for this target.
    - Follow the `docs/avif-setup.md` guide to build view-process with AVIF support.

## 0.16.1

* Multiple improvements for `cargo zng fmt`.
    - Now only reformats modified files when running in crates/workspaces.
    - Add `--edition` option, 2024 is the default. This fixes inconsistency between workspace run and single file run.
    - Add support for `static ref` style macro syntax, like `lazy_static!`.
    - Add support for `command!`, `event_property!` syntaxes.
    - Add support for struct declaration, init style macro syntax, like `cfg_aliases!`.
    - Add support for `bitflags!` syntax.
    - Add support for simple ident list syntax.
    - Add support for `widget_impl!` syntax.
    - Reimplemented support for widget macros, now covers full syntax.
    - Add support for `when_var!` syntax.
    - Add support for Rust code blocks in Markdown files.
    - Add support for doctest code blocks.

* Fix missing mouse move events when cursor is captured and leaves the window in Windows.
* Implement `IntoUiNode` for `std::iter` iterators of `UiNode` items.
    - You can now omit `.collect::<UiVec>()` in code that generates widget lists from iterators.

## 0.16.0

This release contains breaking changes that affect the normal surface API. All changes are trivial to fix, its mostly a job for find & replace.

These changes where necessary to fix the rampant code bloat issue. Release builds of the example projects are now 55% smaller on average. 
Optimized release builds (following the `./docs/optimized-release.md` guide) are now 30% smaller.

* **Breaking** Refactor `zng::widget::node` API.

    Unified UI node (and list) types into a new `UiNode` struct, most node types are implemented using `match_node` and not affected,
    custom node types now must implement `UiNodeImpl`, it is a simplified version of the previous API. The main motivation
    for this refactor is reduction of generics code bloat, the usage of `-> impl UiNode` scales extremely bad as the anonymous
    type is monomorphised for each generic input, this combined with node nesting causes an explosion of code copies.

    To migrate UiNode:

    - Replace output `-> impl UiNode` with just `UiNode`.
    - Replace input `_: impl UiNode` with `_: impl IntoUiNode`.
    - Replace `NilUiNode` with `UiNode::nil()`.
    - Custom nodes now must implement `UiNodeImpl`.
    - Replace `#[ui_node]` impls with manual impl of `UiNodeImpl`. The proc-macro attribute was removed, the new 
      `UiNodeImpl` provides default impls for methods.

    To migrate UiNodeList:

    - Replace output `-> impl UiNodeList` with just `UiNode`.
    - Replace input `_: impl UiNodeList` with `_: impl IntoUiNode`.
    - Replace `EditableUiNodeList` with `EditableUiVec`.

    UI nodes and lists are the same thing now, panel widgets use `UiNode::is_list` to distinguish, normal nodes are layout and rendered
    as a list with a single item. You can also set lists directly on single child widgets, the multiple nodes will be Z-stacked.

* Fix `accepts_enter` and `accepts_tag` in text editor widgets. 
* Fix zero sized gradients causing render panic.

* **Breaking** Refactor `zng::var` API.
    
    Unified var types to new `Var<T>` and `AnyVar` structs. Variables still behave the same 
    and everything that could be done before can still be done with the new API. The main motivation
    for this refactor is reduction of generics code bloat, and since a breaking change is already happening
    some poorly named methods and functions where also renamed.

    To migrate:

    - Replace `impl Var<T>` and other var structs with `Var<T>`.
    - Replace `impl AnyVar` with `AnyVar`.
    - Replace `LocalVar(_)` with `const_var(_)`.
    - Replace `ContextualizedVar::new(_)` with `contextual_var(_)`.
    - Replace `Var::wait_value` with `Var::wait_match`.
    - Replace `Var::map_ref` with `Var::map`, `map_ref_bidi` with `map_bidi` or new `map_bidi_modify` in cases where
      the mapped value is a subset of the source value.
    - Now always use `Var::capabilities` to inspect *kind* of var.
    - Modify methods `Var::{set, update, modify}` now simply DEBUG log if the variable is read-only, 
      use `try_set, try_update, try_modify` to get the error.

* **Breaking** `zng::command_property::command_property!` now also generates contextual property and var that enable/disable the handlers.
    - Adds `zng::clipboard::{can_cut, can_copy, can_paste}`.
    - Adds `zng::config::settings::can_settings`.
    - Adds `zng::app::{can_new, can_open, can_save, can_save_as}`.
    - Will not generate this if `enabled:` is set.

* **Breaking** Refactor `MONITORS` state reporting to use variables.

* Fix deserialization of `PxConstraints` failing when the `max` field is not set and format is "human readable".

* **Breaking** Refactor `zng::config::SyncConfig` to use a map of `RawConfigValue` directly.
    - Removed `ConfigMap` trait, now use `SyncConfigBackend` to implement custom formats.
    - All provided formats work the same on the surface, this is only breaking for custom format implementers.

* **Breaking** Refactor `zng::config::RawConfigValue` to represent the full serde data model.
   - Removed default JSON support, use the new `"config_json"` feature to enable JSON config files.
   - Remove conversion implementations and related error types, can now (de)serialize directly to `RawConfigValue`.

* **Breaking** Refactor how view-process config events notify.
    - Initial non default config state now reported as events on init.
    - All config and monitors info removed from `ViewProcessInitedArgs` and related API.
* Fix `VARS.animations_enabled` not updating when it is not set and the `sys_animations_enabled` changes. 

* **Breaking** Refactor how raw device events are enabled on the view-process.
    - Now can dynamically enable/disable and with more precision of what kind of events.
    - Removed `enable_input_device_events` and all related API from view-process controller.
    - Added `APP.device_events_filter` variable that can be set to enable/disable device events.

* **Breaking** Remove all deprecated items.

* **Breaking** Refactor `zng::slider` API.
    - Removed direct support to std range type, use `Selector::many` with two values.
    - Selector `value_with` and `many_with` now expects `Sync` closures.
    - Thumb args now uses a variable to track the position.
* Fix `Slider!` not reacting to value changes.
* Fix inherited widget properties not showing in documentation.

* **Breaking** Add unimplemented audio decoding and playback to the view-process API in preparation of a future release.

## 0.15.11

* Fix `DIALOG.confirm` always cancelling.
* Fix auto scroll on text caret move, only apply if the `Text!` or rich text context has focus.
* Fix auto scroll on focus change, ignore focus change due to entire `Scroll!` disabling.
* Fix `Button!` inside `SubMenu!` not filling horizontal space when the sub-menu header is wider them the button.
* Change `Scroll!` child layout to act the same as a `Container!` in the dimensions scrolling is not enabled. 
* Add `InteractionPath` methods for checking if the path contains an widget with the given interactivity.
    - **Deprecated** multiple event args methods that reimplemented this feature.
* Fix disabled `SubMenu!` opening.

## 0.15.10

* **Deprecated** Zng features "ron", "toml" and "yaml" renamed to "config_ron", "config_toml" and "config_yaml".
* **Deprecated** the view-process API "raw devices", it is replaced by "raw input devices", distinct from audio or any other devices.
    - This change mostly renames types and adds `InputDeviceInfo` with device metadata.
    - This change is mostly advanced API only, only some renamed types and events surface in `zng`.
    - The normal processed window input events are not affected.
* Add audio devices to the view-process API in preparation for a future release.
* Add extension methods for generating node lists from vars, `present_list` and `present_list_from_iter`.
    - Implemented by `zng_wgt::node::VarPresentList` and `VarPresentListFromIter` traits that are reexported as `_` in the preludes.
* Add extension methods for generating nodes from vars, `present`, `present_opt` and `present_data`.
    - Implemented by `zng_wgt::node::VarPresent`, `VarPresentOpt` and `VarPresentData` traits that are reexported as `_` in the preludes.
* Add `zng::widget::node::list_presenter_from_iter`.
    - Reexported by the `prelude_wgt`.

## 0.15.9

* Add `ImageSource::linear_vertical` and `linear_horizontal` for generating fast gradient masks.
* Implement `Eq` and `Hash` for `Length`, `LengthExpr`, `Size`, `Line`, `Point`, `Factor2d`, `GridSpacing`, `FactorSideOffsets`, `Rect`, `SideOffsets`, `Vector`, `LinearGradientAxis`, `ColorStop`, `GradientStop`, `GradientStops`.
* Add background and foreground image properties.
    - An alternative to using the `Image!` widget as `background` or `foreground`.
    - Properties implemented in `zng-wgt-image` and surfaced in `zng::widget`.
    - `background_img`, `background_img_align`, `background_img_crop`, `background_img_fit`, `background_img_offset`, `background_img_opacity`, `background_img_repeat`, `background_img_repeat_spacing`.
    - `foreground_img`, `foreground_img_align`, `foreground_img_crop`, `foreground_img_fit`, `foreground_img_offset`, `foreground_img_opacity`, `foreground_img_repeat`, `foreground_img_repeat_spacing`.
* Fix `"http"` feature including the image widget crate in `zng`.
* Remove warnings about `touch_config` not being implemented in Linux, macOS and Windows.
* Fix localization resources fallback going to different file name (take 2).

## 0.15.8

* Implement `LOW_MEMORY_EVENT` for macOS, all supported platforms covered now.
* Fix view-process config in Linux not reading default values that are only defined in schema.
* Implement `LOW_MEMORY_EVENT` for Linux.
* Fix log printing in prebuilt view-process.
* Handle incorrect localization file name normalization.
    - Assertion panic in debug builds.
    - Warning logged and normalization in release builds.
* Fix duplicate localization caching.
* Fix localization resources fallback going to different file name.
* Fix localization showing resource as loaded after load error.

## 0.15.7

* Add `"dyn_node"` to `zng` default features to avoid build issues in release builds.
  - GitHub workflow runners can't handle building with all the generics inlining that happens without this feature.
  - This is a better default for test release builds, the performance hit is negligible.
  - Production builds should disable default features and configure depending on need, see [`docs/optimize-release.md`] for details.
* Fix release builds with default features.
* Fix `zng-wgt-inspector` builds without `"live"` feature.

[`docs/optimize-release.md`]: ./docs/optimize-release.md

## 0.15.6

* Add `cargo zng trace` subcommand for recording and post processing traces.
* Add `zng::env::process_name` and name the Zng processes.
* Add `zng::app::trace_recorder` and the `"trace_recorder"` feature.
* Fix `cargo zng l10n` handling of repeated sections.
* Fix `cargo zng new` removing already existing target.

## 0.15.5

* Add support for `CLIPBOARD.file_list` in Linux and macOS.
* `LocalContext::with_context_blend` now also overrides the tracing dispatcher if it captures a dispatcher.
* Better error handling in `zng::env::migrate_config`.
* Fix `zng::env::init_cache` setting the config path instead cache.
* Fix `LayoutMetricsSnapshot` not comparing all fields.
* Fix `Transform` interpolation.
* Fix division between different kinds of `Length` not creating a Div expression.
* Fix `PxConstraints::with_more` not saturating on overflow.
* Fix `Transitionable::lerp` implementation for `Align`. 
* Fix `Align` equality not considering the `x_rtl_aware` field.
* Implement `PartialOrd` for `PreMulRgba`, `Hsla`, `Hsva`, `Rgba`, `InlineSegmentPos`, `Ppi`, `Ppm`, `AngleRadian`, `AngleGradian`, `AngleDegree`, `AngleTurn`.
* Implement `Ord` for `FontStretch`, `FontWeight`, `Factor`, `PreMulRgba`, `Hsla`, `Hsva`, `Rgba`, `InlineSegmentPos`, `Ppi`, `Ppm`, `AngleRadian`, `AngleGradian`, `AngleDegree`, `AngleTurn`.
  - *Deprecated* custom `max`, `min` and `clamp` methods of `Factor`,  `Ppi`, `Ppm`, use the Ord equivalent. 
* Implement `Eq` for `Factor`, `FactorPercent`, `Align`, `ColorMatrix`, `PreMulAlpha`, `Hsla`, `Hsva`, `FontStretch`, `FontWeight`, `Ppi`, `Ppm`, `AngleRadian`, `AngleGradian`, `AngleDegree`, `AngleTurn`, `Rgba`, `AngleGradian`.
* Implement `Hash` for `AngleRadian`, `AngleGradian`, `AngleDegree`, `AngleTurn`, `Align`, `Ppm`.
* Fix hash equality for `f32` based unit types.
  - Refactor `zng_layout::unit::about_eq` to compare finite values by *bucket granularity*.
  - Refactor `about_eq_hash` to hash the same *bucket*.
  - *Deprecated* `EQ_EPSILON` and `EQ_EPSILON_100` renamed to `EQ_GRANULARITY` and `EQ_GRANULARITY_100`.
  - These are the types that incorrectly implemented hashing and are now fixed: `ColorMatrix`, `Rgba`, `PreMulRgba`, `Hsla`, `Hsva`, `FontStretch`, `FontWeight`, `InlineSegmentPos`, `Ppi`, `Factor` and `FactorPercent`.
  - In practice direct equality comparisons between two values has no significant change, the previous *epsilon distance* based
    equality was correct, it just was not compatible with hashing.
  - Refactor `about_eq_ord` to enforce `-inf < finite < inf < NaN` using the new equality *bucket* value for the finite values.
* Fix `TimeUnits::ms` impl for `f32`.
* Fix `Txt::split_off` when the `Txt` is backed by `&'static str`. 

## 0.15.4

* Fix interactive carets in rich texts losing pointer capture when crossing over leaf texts.
* Fix interactive insert caret appearing in non editable text.
* Update renderer dependencies.

## 0.15.3

* Inspector properties panel is now a selectable rich text.
* Rich text selection operations that apply to lines now ignore wrap line breaks.
* Add `zng::window::inspector::INSPECTOR` and associated types for configuring the live inspector (ctrl+shift+i).
  - In this release: custom watchers and the internal data model is made public, root type `InspectedTree`.
* Fix rich selection not highlighting all text components with focused style.
* Add `EventUpdate::custom` to create a custom event delivery from an existing one.
  - Somewhat equivalent to `Event<A>::new_update_custom`, but without needing to know the event type. 
* Fix panic on explicit disabled `rich_text`.
* Enable rich text selection in default third-party licenses screen. 
* Enable rich text selection in debug crash dialog, removed "plain" stdio panels.
* Rich text copy now includes line breaks between *vertically stacked* texts in non-wrap panels.

## 0.15.2

* Fix build of version 0.14 users. See #650 and #649 for details.

## 0.15.1

* Fix release.

## 0.15.0

This release contains many small breaking changes, almost all on advanced API, the normal surface API is mostly untouched.
All changes are trivial to fix, they are either a rename or types that are now non-exhaustive. 

* **Breaking** Renamed view-process "online" to "connected".
  - `zng_view_api::Controller::online` to `is_connected`.
  - `zng_view_api::Request::must_be_online` to `must_be_connected`.
  - `VIEW_PROCESS.is_online` to ` is_connected`.
  - `zng_app::view_process::EncodeError::ViewProcessOffline` to `Disconnected`.
  - `ClipboardError::ViewProcessOffline` to `Disconnected`.
  - `ClipboardError::ViewProcessOffline` to `Disconnected`.
* **Breaking** `EventReceiver::try_recv` now returns `Result<Option<A>, AppChannelError>`.
* **Breaking** Normalized error types.
  - Replaced `AppExtSenderDisconnected` with `AppChannelError::Disconnected`.
  - Replaced `AppDisconnected` with `AppChannelError::Disconnected`.
  - Many error enums marked `non_exhaustive`.
  - Renamed `WindowNotFound` to `WindowNotFoundError`.
  - Replaced `zng_view_api::ipc::Disconnected` with `zng_view_api::ipc::ViewChannelError::Disconnected`.
  - Replaced `zng_view_api::ViewProcessOffline` with`zng_view_api::ipc::ViewChannelError::Disconnected`.
* **Breaking** Many structs marked `non_exhaustive`.
  - All are supposed to only be read or have construction associated functions.
* **Breaking** Upgrade `ron` from 0.8 to 0.10.
  - `zng_ext_config::RonValueRawError` changed.
  - `zng_ext_config::TomlValueRawError` changed.
  - `zng_ext_fs_watcher::WriteFile::write_ron` now uses new format.
  - `zng_ext_fs_watcher::WatchFile::ron` now uses new format.
* **Breaking** Upgrade `encoding` dependency to 2.
  - `zng_tp_licenses::encode_licenses` format changes. Not an issue for the recommended usage of encoding licenses at build time.
  - `zng_view_api::ApiExtensionPayload` internal format changed.
  - `zng_view_api::ApiExtensionPayload::serialize` return error type changed.
  - `zng_view_api::ApiExtensionRecvError::Deserialize` associated value changed.
  - `zng_task::RunError` changed.
* Add text `get_selection` getter property, works for local texts.
* Add text `has_selection` getter property, works for local and rich texts.
* **Breaking** Add `Command::new_update` that automatically uses the correct `CommandArgs`.
  - To create an update with custom args now use `cmd.event().new_update(args)`.
* Rich text contexts now handle scoped `SELECT_CMD` and `SELECT_ALL_CMD`.

## 0.14.4

* `Markdown!` is not a rich text context, enable `txt_selectable` to provide simple selection and copy.
* Add `zng::text::txt_selectable_alt_only` to coordinate click events with rich text selection gestures.
  - `Button!` widgets enable this by default, any button or derived widget is now clickable inside rich texts.

## 0.14.3

* Enable basic text selection and copy for `Markdown!` and `AnsiText!`.
* Add rich text context, `TEXT.rich` and associated API.
  - Implemented most text gestures for rich text.
  - Missing: proper line selection, touch carets across text runs.
* Add `Command::new_update_param` helper method. 
* Add `WidgetBoundsInfo::inner_rects` and associated methods.
* Add `WidgetInfo::nearest_rect` and associated methods.
* Add `WidgetInfo::cmp_sibling_in` method for fast ordering between widget infos.
* Text now clears selection on `Key::Escape`.
* Implement all `FromIterator` and `Extend` that `String` implements for `Txt`.
* Fix Alt focus scope navigation from inside nested focus scopes.
* Implement `From<WidgetFocusInfo> for WidgetInfo`.
* Surface `zng::text::txt_selectable` property.
* Fix incorrect `Wrap!` debug validation with negative spacing.
* Fix shift+arrow key gestures not starting text selection until next arrow key press.
* Update dependencies.

## 0.14.2

* Fix build error in Rust 1.86. [See details](https://github.com/zng-ui/zng/pull/633#issuecomment-2777515702)

## 0.14.1

* Add functions `all`, `all_ok`, `all_some`, `any`, `any_ok`, `any_some` in `zng::task`. These functions are dynamic versions of the
* Task macros `all!`, `all_ok!`, `all_some!`, `any!`, `any_ok!` and `any_some` now accept `IntoFuture` inputs.

## 0.14.0

* Upgrade all crates to Rust 2024 edition.
* **Breaking** Many return impl Trait changed lifetimes slightly, some replaced with doc hidden types. In practice all code should still just compile, but these are breaking changes.
* **Breaking** Some public `hashbrown::{HashMap, HashSet}` API replaced with the `std::collections` equivalent.
* **Breaking** Remove deprecated `zng::text::justify` that was replaced with `justify_mode` in 0.13.11.

## 0.13.12

* Implemented text justify for *rich text* composed of `Wrap!` and `Text!`.

## 0.13.11

* Implement text fill/justify.
* Deprecate `justify`, add `justify_mode`.
* Fix `#[deprecated]` usage in `#[widget]` structs.
* Fix `#[deprecated]` usage in `#[property]` functions.
* Fix text overflow truncate not applying in most texts.
* Fix misaligned hyphenation split points.
* Fix missing lang region in hyphenation query.

## 0.13.10

* Fix regression, some `Text!` in `Wrap!` not rendering.

## 0.13.9

* Fix `Text!` measure incorrect size after a previous layout.
* Add `scroll::zoom_size_only` property that disables scaling in `Scroll!` descendants and resizes them instead.
* Fix small `Text!` in a `Wrap!` not starting a new line.

## 0.13.8

* Fix `cargo zng fmt` for widgets with more than one `when` block.
* Fix `Wrap!` ignoring child `Text!` that is only a line-break.
* Fix soft/hard breaks in `Markdown!`.
* Improve cache of font data to use less memory.

## 0.13.7

* More feature optimization.

## 0.13.6

* Fix compilation of `zng-var` without features in debug mode.
* Add features for each sub-module of the `zng`. This enabled compile size optimization.

## 0.13.5

* Various optimizations to reduce code bloat.

## 0.13.4

* Fix crash handler creating a temp file in the executable directory.

## 0.13.3

* Fix hang rendering some text with image emojis.

## 0.13.2

* Fix deadlock in release builds (introduced in 0.13.1).

## 0.13.1

* Add `L10N.load_tar` to support embedded localization resources.
* Changed `ByteLength` to display unit symbols.
* Ignore not found error on `cargo zng l10n` cleanup.

## 0.13.0

* Add `zng::drag_drop`, with limited support drag&drop gestures.
* Add missing `zng::var::OnVarArgs`.
* **Breaking** Implemented drag&drop on the view-process API.
* **Breaking** `Event::visit_subscribers` and `Command::visit_scopes` visitor closures now must return `ControlFlow`.
* **Breaking** Refactored drag&drop in the view API to be general purpose.
* The view API `ReferenceFrameId` type now reserves some IDs for the view process.
* Add `border_img` and other related properties and types.
* **Breaking** Moved `zng::render::RepeatMode` to `zng::widget`.
* **Breaking** Add `zng_app::render::Img::size` for the renderer image interface trait.
* **Breaking** Changed default image filter to only allow images in `zng::env::res`, replacing the current exe dir filter.
* **Breaking** Add missing inputs in 9-patch border rendering methods in `FrameBuilder` and `DisplayListBuilder`.

## 0.12.10

* Fix `zng_tp_licenses::collect_cargo_about` call in Powershell.

## 0.12.9

* Fix EXIF orientation not applying to images.

## 0.12.8

* Properties `size` and related now have a default value allowing conditional assign.
* Add `zng::slider` with `Slider` widget.
* Fix `force_size` returning the parent's constraint min size.
* Fix hit-test in rounded rectangles with too large corner radius.
* Fix headless rendering in Wayland. Property `needs_fallback_chrome` now is `false` for headless windows.

## 0.12.7

* Revert `fs4` dependency upgrade to fix build. It was yanked.

## 0.12.6

* Add debug validation of capture only property use in widgets that don't capture it.
* Fix Wayland custom chrome breaking window padding.
* Fix window text properties affecting the Wayland fallback chrome text.
* Fix `swgl` build error.
* Changed how relative lengths are computed in `offset`, `x` and `y`, now uses the maximum bounded length from constraint, the same as `size` properties.
* Fix display print of `FactorPercent` not rounding.
* `ChildInsert::{Over, Under}` now allows insert to affect layout size, like other inserts.
    - Use `background` and `foreground` properties as *layout passive* alternatives for `child_under` and `child_over`.
* Add `zng::container::child`.
* **Breaking** `zng_wgt_container::child` can now be used as a standalone property that behaves the same as `child_under`.
    - Note that this is only a breaking change for direct dependents of `zng-wgt-container`.
* Fix warning on `flood` with 0 area.
* Add `zng::task::Progress` value type for reporting a task progress status.
* Add `zng::progress` with `ProgressView` widget for displaying a task progress status.

## 0.12.5

* Fix `cargo zng fmt` and `cargo zng l10n` on files that start with `#!`.
* Fix layers anchored to the root widget never rendering in some windows.

## 0.12.4

* Export `LOW_MEMORY_EVENT` on the surface API in `zng::app`.
* Fix `LOW_MEMORY_EVENT` not notifying in Android.
* Implement `LOW_MEMORY_EVENT` in Windows.
* Fix window not updating state after restore in Wayland.
* Add `FrameBuilder::render_widgets` and `render_update_widgets` to `FrameBuilder` and `FrameUpdate` to inspect external render requests.
* Implement support for raster and svg emojis.
* Add `FontFace::ttf` to quickly access the full parsed TTF data.
* Add `has_raster_images` and `has_svg_images` method to `FontFace` and `ShapedText`.
* Add software render in macOS.
* Fix software render in Wayland.

## 0.12.3

* Fix close button icon in Wayland instances without any close icon available
* Add `IMAGES.image_task` to load async image sources.
* Implement support for SVG images.
    - Add `zng-ext-svg`.
    - Add non default `"svg"` feature on the `zng` crate.
* Fix `view_process_extension!` not running in same-process mode.
* **Breaking** `WindowExtension` now also instantiated for headless surfaces.
    - Note that this is only a breaking change for direct dependents of `zng-view` extensions API.
* **Breaking** Add `as_any` casting method for `RendererExtension` and `WindowExtension`.
    - Note that this is only a breaking change for direct dependents of `zng-view` extensions API.
* Add `"zng-view.prefer_angle"` window extension to support enabling ANGLE EGL over WGL on Windows.

## 0.12.2

* Add `widget_impl:` directive for `command_property!`.
* Allow missing trailing comma in `event_property!`.
* Fix visibility and transform events losing track of a widget after info rebuild.
* Add visibility changed event properties, `on_visibility_changed`, `on_show`, `on_collapse` and others.
* Add `VisibilityChangedArgs` helper methods for tracking changes for a specific widget.
* Fix doc links in inherited properties fetched from redirected original pages.
* Fix `cargo zng res` not getting explicit metadata from lib crates.
* Implement `--verbose` for `cargo zng res`.
* Localize settings search box placeholder text.

## 0.12.1

* Fix panic trying to use font index on macOS.
* Fix default UI font in Apple systems.
* **Breaking** Update webrender dependency.
    - Note that this is only a breaking change for direct dependents of `zng-view` extensions API.
* Fix `--clean-deps` in `cargo zng l10n`.
* Implement `--verbose` for `cargo zng l10n`.

## 0.12.0

* Log warning when property is not used because it has no default value.
* Define default `max_size`, `max_width` and `max_height` so these properties can now be only set by when conditions.
* Fix `sticky_size`, `sticky_width` and `sticky_height` properties when dynamically disabled and re-enabled.
* Fix `sticky_height` using *x* constraint.
* Fix fill align in `Scroll!` dimensions that do not scroll.
* Implement alternate `SettingsEditor!` layout for narrow width (mobile).
* Implement equality and comparison for `Dip` and `Px` to `i32` (and `f32` for `Dip`).
* **Breaking** Move `IS_MOBILE_VAR` to `zng-wgt` and `zng::widget`.
* **Breaking** Move `is_mobile` and `force_mobile` to `zng-wgt` and `zng::widget`.
    - These properties are no longer strongly associated with `Window`.
* Add `SettingsEditor::panel_fn` for customizing the full editor layout.
* **Breaking** Remove previous deprecated `UiNodeVec`.
* **Breaking** Remove unused renderer param in `FrameUpdate::new`.

## 0.11.8

* Add `cargo zng l10n --clean`.
    - Add `cargo zng l10n --clean-deps` to remove previously copied localization before new copy.
    - Add `cargo zng l10n --clean-template` to remove previously scraped files.
* Add `cargo zng l10n --no-pkg` to skip scraping the target package, only copy localization from dependencies.
* Don't show keyboard shortcuts in mobile menus.
* Fix incorrect `TouchInputArgs::position` in nested windows.

## 0.11.7

* Fix OpenGL version check.
* Fix window receiving a cursor move event while cursor is not over (on x11).
* Remove end punctuation from command `info` fields
* Add better custom chrome for GNOME+Wayland.
* Add `zng::widget::node::bind_state_init` helper.
* Add `Window::needs_fallback_chrome` and `Window::prefer_custom_chrome` property.
* **Breaking** Add `ChromeConfig` and related events to the view API.
    - Note that this is only a breaking change for direct dependents of `zng-view-api` and `zng-app`.

## 0.11.6

* Fix breaking change in 0.11.5, `UiNodeVec` is only deprecated, but was removed from preludes and re-exports.

## 0.11.5

* Monitor query now falls back to largest screen when there is no primary monitor.
* Fix monitor query not updating for new window before first layout. Fixes window size in Ubuntu without GPU.
* Fix touch event targeting in nested windows.
* Fix `MOUSE.position` not tracking nested windows.
* Fix context menu not opening in nested windows.
* Fix focus not clearing from nested window when parent window loses focus on the system.
* Fix context menus of child and parent opening at the same time.
* Add missing `zng::event::AppCommandArgs`, command app level event handling is part of the surface API.
* Fix nested window render update flickering.
* *Deprecated* Renamed `UiNodeVec` to `UiVec`, old name is now a deprecated type alias.
* Fix focus not returning to main window after nested window closes.
* **Breaking** View API focus now returns a new `FocusResult`.
    - Note that this is only a breaking change for direct dependents of `zng-view-api` and `zng-app`.
* Fix app context in nested windows.
* Add `CaptureFilter::app_only` and `ContextValueSet::insert_app`.

## 0.11.4

* Add `zng::container::{child_out_*, child_under, child_over}` properties.
* Implement window nesting, primarily as an adapter for mobile platforms.
    - Add `WINDOWS.register_open_nested_handler`.
    - Add `WindowVars::is_nesting`.
    - Add `nested_window` and `nested_window_tree` helper methods for `WidgetInfo` and focus info.
    - Add default nesting handler on platforms that only support one window (Android).
* Add `LAYERS_INSERT_CMD` for inserting layer widgets from outside the window context.
* Add `LAYERS_REMOVE_CMD` for removing layer widgets from outside the window context.
* Fix hang opening a popup from another closing popup.
* Define oldest supported macOS prebuilt. Only supported >=11, now this is documented.
* Fix `"view_prebuilt"` linking on macOS.
* Fix panic on old macOS (<11). Color scheme and accent is only supported >=11.
* Fix `cargo zng fmt` of widgets with multi value property assigns.

## 0.11.3

* Add `IS_MOBILE_VAR`, `is_mobile` and `force_mobile` context var and properties.
* Add `WindowVars::safe_padding` and implement it for Android.
* **Breaking** Add `WindowOpenData::safe_padding` and `WindowChanged::safe_padding` to the view API.
    - Note that this is only a breaking change for direct dependents of `zng-view-api` and `zng-app`.
* Fix text input moving caret on focus.
* Fix interactive caret touch causing loss of focus on the text input.
* Implemented keyboard support for Android (no IME).
* Add `--cfg=zng_view_image_has_avif` for `zng-view` to support building AVIF.
    - See [docs/avif-setup.md] for more details.
* `Markdown!` now supports definition lists.

## 0.11.2

* Implement initial `ColorScheme` for Android.
* Support `RUSTFLAGS` "deny warnings" in cargo zng.
* Warn when `.zr-copy` does not find the directory or file.
* Refactor `.zr-apk` to not require to be inside the staging dir.
* Refactor `Impl Future` parameters into `impl IntoFuture`. 
* Implement `IntoFuture for ResponseVar<T>`.
* Remove `.zr-apk` requirement of extension on the folder name.

## 0.11.1

* Add `zng::env::android_install_res` helper.
* Add `zng::env::android_external`.
* Add `zng_env::android_internal`.
* Add `zng::view_process::default::android`.
* Implement Android suspend/resume cycle using the existing "respawn" API.
* Add `APP.is_suspended` var.
* Add `VIEW_PROCESS_SUSPENDED_EVENT`.
* `VIEW_PROCESS_INITED_EVENT` now notifies a "respawn" on resume after suspension.
* **Breaking** Add `Event::Suspended`.
    - Note that this is only a breaking change for direct dependents of `zng-view-api`.
* Add `ViewExtension::suspended/resumed`.
* Implement system fonts query for Android.
* Implement conversions from `FontStyle`, `FontWeight` and  `FontStretch` to the `ttf-parser` equivalent types.
* Implement `PartialOrd, Ord` for `FontName`.
* Add `zng_view::platform`.
* Implemented Android `run_same_process` entry point.
* Fixed Android build errors.
* Fix gradient stops that mix positional stops with offset stops. 
* Fix build in platforms without `AtomicU64`.
* Fix `zng::env::bin` in Wasm builds.

## 0.11.0

* **Breaking** Remove `OutlineHintingOptions` and change `Font::outline` signature.
* **Breaking** Remove `FontFace::font_kit`, `Font::advance`, `Font::origin` and `Font::typographic_bounds`.
* Fix crash window summary tab when there are no localization resources.
* Replace `breakpad-handler` with `minidumper` + `crash-handler`.
    - This removes dependency on native breakpad, a common cause of compilation issues.
* Fix large rendered window icon resize.
* Fix Emoji color palette panic (Windows 11 Emoji).
* **Breaking** Remove `0.10.5` deprecated items.
* Fix `FONTS` matching obsolete Type1 fonts when there is an OpenType alternative.
* **Breaking** `FONTS.system_fonts` now returns a `ResponseVar`.
* **Breaking** Replaced harfbuzz backend, `font::Face::harfbuzz` and `font::Font::harfbuzz` are the new accessors.
* The `"wasm-unknown-unknown"` target now compiles without error.
    - `zng::time` works.
    - `zng::env::on_process_start!` and `init!` works with a small JS setup requirement.
    - `zng::app::print_tracing` and panics log to browser console.
    - View-process is **not implemented**, only headless without renderer apps can run on this release.
    - Unfortunately many dependencies compile without actually supporting Wasm and panic during runtime, these will be fixed gradually.

## 0.10.5

* Add `cargo zng fmt` that formats normal code with `cargo fmt` + Zng and other macros.
    - See [`cargo-zng/README.md`](./crates/cargo-zng/README.md#fmt) for details on IDE integration.
* Fix named `Align` deserialization from human readable formats.
* Fix `SelectableText!` shorthand syntax.
* Fix layer `AnchorSize::Window` not filling the window space by default.
* Fix `ContextCapture::NoCapture` excluding popup config.
* Add `ResponseVar::map_response`.
* Add `Dialog!` widget, `DIALOG` service and related types.
* *Deprecated* `http::get_text`, ` http::Client::get_text` and `Var::get_text`.
    - Renamed to `get_txt`.
* *Deprecated* `zng::window::native_dialog` module.
    - The new `zng::dialog` is the new surface API for all dialogs.
    - The underlying native dialogs will not be removed, just the surface API.

## 0.10.4

* `DInstant` addition now also saturates like subtraction.
    - Fixes crash in systems without caret blink animation.
* Add `return_focus_on_deinit`.
* Add a copy button to the markdown links popup.
* Add warning for slow event handlers in debug builds.
* Add in memory "clipboard" for headless tests that use `CLIPBOARD`.
* Fix `tooltip` showing instead of `disabled_tooltip` in contexts that disable the widget after a slight delay.
* Fix tooltip opened by `ACCESS.show_tooltip` closing immediately on mouse leave.

## 0.10.3

* Fix view-process sometimes never connecting in slow machines.
* Fix `#.#.#-local` localization not matching the app resources.

## 0.10.2

* Localization now scraps `#.#.#-local` workspace dependencies.
* Add `Var::hold`, `AnyVar::hold_any`.
* Add `AnyVar::perm`, `VARS::perm`.

## 0.10.1

* Fix race condition in command metadata init when parallel widgets read the same metadata.
* Fix `cargo zng l10n` not generating a .gitignore file for deps.
* Implement serialization for l10n types.

## 0.10.0

* **Breaking** Removed support for `{lang}.ftl` localization files, now is named `{lang}/_.ftl`.
* **Breaking** Removed `L10N.localized_message`, use `L10N.message(..).build_for(lang)`.
* **Breaking** `cargo zng l10n` CLI refactor.
    - Now requires arg name for input and output.
    - Pseudo arg values now define a dir and lang to generate pseudo from.
* Add `cargo zng l10n --package/--manifest-path` for scrapping from lib crates for publishing.
* Fix localization scrapper only adding section comments to main file.
* Add localization helper for commands.
    - Set `l10n!: true` in `command!` declarations to localize metadata.
    - Use `cargo zng l10n` to scrap metadata.
* **Breaking** Use HashSet for `EVENTS.commands`.
* Impl `std::hash::Hash` for `AppLocal<T>`, `AnyEvent` and `Command`.
* Add `zng::button::PrimaryStyle`.
* **Breaking** View API now groups color scheme with a new accent color config.
* **Breaking** Refactored "color pair".
    - Now named `LightDark`.
    - Removed helper methods for declaring vars, now `IntoVar<Rgba> for LightDark` is contextual.
    - Add `light_dark` helper function and `LightDarkVarExt` helper methods.
* **Breaking** Removed `BASE_COLORS_CAR` form specific widgets, now use the unified `zng::color::BASE_COLOR_VAR`.
* Add `TextEditOp::clear`.
* Add `button::LightStyle!()` and `toggle::LightStyle!()`.
* Fix when expr not recognized.
* Fix `WINDOWS.is_loading`.
* Add `WINDOWS.wait_loaded`.
* **Breaking** Refactored `Button::cmd_param` to accept any type var.
* Fix `SelectionBy::Mouse` never being set on mouse selection.
* Add auto-selection on click, when the action does not disrupt the user.
* **Breaking** Refactored `AutoSelection` into bitflags that implement more features.
* Add  `CONFIG.insert`.
* **BReaking** `Config::get` and `AnyConfig::get_raw` now also receives an `insert` boolean.
* **Breaking** `CONFIG.get` and `Config::get` now receive a default value, not a closure.
    - The closure was immediately evaluated by most config backends.
* **Breaking** Refactored `zng_wgt_window::SaveState`.
    - Is now in `zng::config::SaveState`.
    - Does not define window load wait time.
        - A new `Window::config_block_window_load` property handles blocking for all configs on window.
    - Add `zng::config::save_state_node` helper for declaring state persistency properties for other widgets.
    - Automatic config keys now require an ID name.
* Fix "child_insert" layouts when the children end-up having a single full widget and other non-widget nodes.
* Add `TextInput::placeholder`.
    - Add `TextInput::placeholder_txt`.
* Add `Container::child_under/over`.
    - Add `ChildInsert::Under/Over`.
* Add `zng::text_input::SearchStyle`.
* **Breaking** Refactored `zng::icon::material*` modules and `zng-wgt-material-icons`.
    - Removed consts for each icon.
    - Modules renamed to `zng::icon::material::*`.
    - Now uses a `phf` map from string names.
        - To convert an old const name, lowercase + replace '_' with '-' and strip 'N' prefix if the next char is a number.
          Example: `N1K_PLUS` -> `"1k-plus"`.
    - Now registers `ICONS` for each name.
* **Breaking** Moved `CommandIconExt` from `zng-wgt-text` to `zng-wgt`.
* `Icon!` now auto-sizes by default.
* Add `zng::widget::ICONS`.
* Add `zng::widget::WeakWidgetFn`.
* Add `zng::widget::EDITORS`.
* Add `dyn AnyConfig::get_raw_serde_bidi`.
* Add `AnyVarValue::eq_any`.
* Add `zng::config::settings`.

## 0.9.1

* Sanitize file names in `cargo zng new`.
    - Also add `f-key-f` and `f-Key-f` for templates to interpolate sanitized file names.
* Fix `cargo zng new` values cleanup.
* Add more :case conversion functions in `.zr-rp`.
    - Add alternative longer names for all cases.
    - Add `:clean` that only applies cleanup.
    - Add `:f` or `:file` that sanitizes for file name.
* Support multiple :case functions in `.zr-rp`.
    - Pipe separator, `:T|f` applies `:Title` them `:file`.

## 0.9.0

* **Breaking** Remove `L10N.load_exe_dir`, use `zng::env::res` with `L10N.load_dir`. 
* **Breaking** `.zr-rp` now trims the values.
* **Breaking** `.zr-rp` now cleans the values for some cases.
* Fix `WINDOW.position().set` not moving the window.
* Add `ZR_LICENSE` in `cargo zng res`.
* **Breaking** Add `zng::env::About::license`.
* Implement (de)serialize for `zng::env::About`.
* **Breaking** `.zng-template` moved to `.zng-template/keys`.
* **Breaking** `.zng-template-ignore` moved to `.zng-template/ignore`.
* Add `.zng-template/post`, an optional post template generation script or crate to run.
* `.zr-rp` now can read files using `${<file}`.
* `.zr-rp` now can read stdout of bash script lines using `${!cmd}`.
* **Breaking** `.zr-rp` now requires the colon in `:?else`.
* **Breaking** `.zr-rp` `:?else` is now only used if the source cannot be read or is not set. Empty values are valid.
* Fix cargo zng res not showing tools progress prints.
* Fix crash handler attaching to other non-app processes.
* Fix `.zr-copy` not merging folders.
* **Breaking** `.zr-sh` now automatically runs with `set -e`.
* `.zr-sh` now runs in `bash` if it is present, fallbacks to `sh`.
* **Breaking** Change default `zng::env::res` for Linux to `../share/{executable-name}`.
* **Breaking** Replace dir definition files in `zng::env` 
    - From `.zng_res_dir` to `.res-dir`.
    - From `zng_config_dir` to `config-dir`.
    - From `zng_cache_dir` to `cache-dir`.
    - Relative dirs are now resolved from where the file is defined.
* **Breaking** Remove deprecated "APP.about" and related types and macro.

## 0.8.2

* Implement some system config reading for macOS.
* Add `aarch64-pc-windows-msvc` view_prebuilt.
    - Without AVIF, not tested.
* Fix view_prebuilt in `x86_64-apple-darwin`.
* Fix `cargo zng res` in non-workspace crates.
* Fix zr-glob not printing copied paths in subdirectories.

## 0.8.1

* Fix align of search box in the Inspector window.
* Fix `l10n!` interpolation of non-var values.
* Allow missing authors field in `zng_env::About::parse_manifest`.
* Fix `cargo zng res` not finding any metadata.

## 0.8.0

* **Breaking** `get_font_use` now gets font references, not just names.
* Add `ZNG_NO_CRASH_HANDLER` env var to easily disable crash handler for special runs like for a debugger.
* Add `CrashConfig::no_crash_handler` for custom crash handler disabling.
* Add `zng::app::print_tracing_filter`.
* **Breaking** `cargo zng res` defaults changed from `assets` to `res`.
* **Breaking** Remove `FullLocalContext`, a type that is from an old version of the context API.
    - The type cannot be constructed, so this has no actual impact.
* [Updated Webrender](https://github.com/zng-ui/zng-webrender/pull/1)
* Fix unbalanced HTML text style tags in `Markdown!` leaking outside of their block.

## 0.7.1

* Fix integrated/dedicated render mode on Ubuntu.
* Fix build of zng-view-* without `"ipc"` feature.
* Prebuilt view-process now uses the same tracing context as the app-process.
    - Note that the tracing context must be set before `run_same_process`.
* Fix "GLXBadWindow" fatal error on Ubuntu.
* Fix ComboStyle arrow icon on Ubuntu.
* Now does not capture view-process stdout/err, inherits stdio from app-process.
* Fix view-process getting killed before exit request can finish.
* Fix windows not opening maximized in X11.
* Fix bold default UI font on Ubuntu.
* Fix multiple hot-reload bugs, now is tested on Windows and Ubuntu.
* **Breaking** Remove `crash_handler` feature from defaults of `zng-app`.
    - The feature ended-up activated by the numerous crates that depend on `zng-app`.
    - This is only a breaking change for direct dependents.

## 0.7.0

* Add `zng::env::on_process_start!` to inject custom code in `zng::env::init!`.
* Add `zng::env::on_process_exit` to register a handler for process exit.
* Add `zng::env::exit` to collaboratively exit the process.
* Add `zng::app::on_app_start` to register a handler to be called when the `APP` context starts.
* Implement `From<Txt>` for `std::ffi::OsString`.
* Add `KeyLocation`.
* Fix numpad shortcuts.
* **Breaking** Remove `zng_view::init`, `zng_view_prebuilt::init`, `zng::view_process::default::init`, `zng::view_process::prebuilt::init`.
    - Only `zng::env::init!()` needs to be called to setup the view-process.
* **Breaking** Remove `zng_view::extensions::ViewExtensions::new`.
    - Now use `zng_view::view_process_extension!` to declare.
* **Breaking** `zng_view_api::Controller::start` now requires the exe path and supports optional env variables to set.
    - This only affects custom view-process implementers.
* **Breaking** New default `zng::env::res`, was `./assets` now is `./res`.
* **Breaking** Renamed `zng_view_prebuilt::ViewLib::init` to `view_process_main`.
* **Breaking** Remove `is_single_instance`, `single_instance`, `single_instance_named`.
    - Single instance now enabled automatically just by setting `feature="single_instance"`.
* **Breaking** Add name requirement for `zng::task::ipc` workers.
    - Workers are no longer limited to a single entry with an enum switch.
    - Use `zng::env::on_process_start!` to declare the worker entry anywhere.
* **Breaking** Remove `zng::app::crash_handler::init` and `CrashConfig::new`.
    - Use `zng::app::crash_handler::crash_handler_config` to config.
* **Breaking** Methods of `HeadlessAppKeyboardExt` now require key location.

## 0.6.2

* Add `log` support in hot reloaded dylib.
* Add `cargo-zng`, a Cargo extension for managing Zng projects.
    - This replaces `zng-l10n-scraper` that is now deprecated and deleted.
    - See `cargo zng l10n --help` for its replacement.
* Add `zng-env` and `zng::env` as an API to get external directories and files associated with the installed process.
* Add `zng::hot_reload::{lazy_static, lazy_static_init}`. Very useful for implementing "zng-env" like functions.
* Implement `FromStr` for `zng::l10n::Langs`.
* `Lang` now parses empty strings as `und`.
* Fix `IMAGES.from_data` never loading in headless apps.
* Fix `Img::copy_pixels`.
* Fix `view_process::default::run_same_process` exit in headless runs.
* Fix `AutoGrowMode::rows` actually enabling Columns auto grow.
* Fix "unsafe precondition(s) violated" issue ([#242](https://github.com/zng-ui/zng/issues/242)).

## 0.6.1

* Add more hot reload `BuildArgs` helpers.
* Change default hot reload rebuilder to first try env var `"ZNG_HOT_RELOAD_REBUILDER"`.
    - This feature is used in the `zng-template`, releasing soon.
* Fix `tracing` in hot reloaded dylib.

## 0.6.0

* **Breaking** Remove deprecated `NilAnimationObserver`.
* Fix release build of `zng-wgt-scroll` running out of memory. (#203)
* Implement hot reloading UI nodes.
    - Add `zng-ext-hot-reload` and `zng-ext-hot-reload-proc-macros`.
    - Add `zng::hot_reload`.
    - Add `feature="hot_reload"` in `zng` and `zng-unique-id`.
    - Add `hot_reload` example.
* Implemented VsCode snippets for common Zng macros, see [`zng.code-snippets`].
* Fix view-process cleanup when app-process panics on init.
* **Breaking** Remove all `Static{Id}` unique ID static types.
    - Use `static_id!` to declare static IDs, the new way is compatible with hot reloading.
    - Removed `StaticWindowId`, `StaticMonitorId`, `StaticPropertyId`, `StaticAppId`, `StaticWidgetId`, `StaticDeviceId`, `StaticStateId`,  `StaticCommandMetaVarId`, `StaticSpatialFrameId`.
* Implemented equality/hash for `zng::task::SignalOnce`.
* Breaking `Window::on_close` now has args type `WindowCloseArgs`.
    - Add `on_pre_window_close` and `on_window_close`.
* Fix headless windows not receiving close events on app exit request.
* Add `std::env::consts::OS` to crash error.
* **Breaking** Refactored multiple system config variables to allow app override.
  - `VARS.animations_enabled` now is read-write. Added `VARS.sys_animations_enabled` read-only variable that tracks the system config.
  - `KEYBOARD.repeat_config` now is read-write. Added `KEYBOARD.sys_repeat_config`.
  - `KEYBOARD.caret_animation_config` now is read-write. Added `KEYBOARD.sys_caret_animation_config`.
  - `MOUSE.multi_click_config` now is read-write. Added `MOUSE.sys_multi_click_config`.
  - `TOUCH.touch_config` now is read-write. Added `TOUCH.sys_touch_config`.

[`zng.code-snippets`]: .vscode/zng.code-snippets

## 0.5.1

* Add `diagnostic::on_unimplemented` notes for multiple traits.
* Add `auto_scroll` in the `Scroll!` widget, enabled by default.
* Add `CaptureFilter` helper constructors.
* Add `LocalContext::extend`.
* Add `SCROLL.context_values_set`.
* Fix `WidgetInfo::new_interaction_path` always detecting change.
* Improve iterators in `InteractionPath`, `interaction_path` and `zip` are now double ended and exact sized.
* Add `ZOOM_TO_FIT_CMD`.
    - The `CTRL+'0'` shortcut is now used for this command, not `ZOOM_RESET_CMD`.
* Deprecate `NilAnimationObserver`, use `()` now.
* Add `ForceAnimationController` to force important animations to run when animations are disabled on the system.
* Fix crash handler passing app name twice as command line arguments.
* **Breaking** Implemented new syntax for the localization scrapper to separate standalone notes per file:
    - `// l10n-file-#### {note}` only adds the note to the `template/file.ftl`.
    - `// l10n-*-#### {note}` adds the note to all files that match the glob pattern (`template/*.ftl`).
    - The old syntax `// l10n-#### {note}` is still supported, but now it is equivalent to `// l10n--###` that
      matches the default `template.ftl` file only.
    - Note that this is only a breaking change for dependents of `zng-l10n-scraper`. Normal users (cargo install)
      must update the tool to scrap using the new syntax, comments with the new file pattern matcher are ignored
      by older scrappers.

## 0.5.0

* Add `OPEN_TITLE_BAR_CONTEXT_MENU_CMD` for windows.
* Add `DRAG_MOVE_RESIZE_CMD` for windows.
* **Breaking** View API changes:
    - Add `open_title_bar_context_menu`.
    - Rename `close_window` to `close`.
    - Rename `focus_window` to `focus`.
    - Add `set_enabled_buttons`.
    - Add `set_system_shutdown_warn`.
    - Note that this is only a breaking change for direct dependents of `zng-view-api`.
* Better "custom chrome" example in `examples/window.rs`.
* Add `OPEN_TITLE_BAR_CONTEXT_MENU_CMD` to window API.
* Fix `WIDGET.border().offsets()` not including the innermost border offset.
* Add `WindowVars::enabled_buttons` to window API.
* Add `WindowVars::system_shutdown_warn` to window API.
* **Breaking** Fix when/property assign expansion order.
    - When blocks now expand in the same declaration order, before they always expanded after all property assigns.
```rust
// code like this incorrectly builds in v0.4:
fn version_0_4() -> impl UiNode {
    let can_move = var(true);
    Container! {
        when *#{can_move} {
            mouse::cursor = mouse::CursorIcon::Move;
        }
        mouse::on_mouse_down = hn!(can_move, |_| {
            let _use = &can_move;
        });
    }
}
// now in v0.5 the value must be cloned before the last move:
fn version_0_5() -> impl UiNode {
    let can_move = var(true);
    Container! {
        when *#{can_move.clone()} {
            mouse::cursor = mouse::CursorIcon::Move;
        }
        mouse::on_mouse_down = hn!(|_| {
            let _use = &can_move;
        });
    }
}
```
* **Breaking** Rename `VarCapabilities` to `VarCapability`.
* **Breaking** Add window extension API in `zng-view`.
    - Add `ViewExtension::window`.
    - Add `OpenGlContext` and replace the `gl` fields with `context` in multiple extension API args.
    - Rename `is_config_only` to `is_init_only`.
    - Note that this is only a breaking change for direct dependents of `zng-view`.
    - Rename `ViewRenderExtensionError` to `ViewExtensionError`.
* Add window reference to args for `RendererExtension` when possible.
* Fix `zng::view_process::default::run_same_process` not propagating app panics.
* Add `WindowCloseRequestedArgs::headed/headless`.
* **Breaking** Fix tab nav when a focus scope with `FocusScopeOnFocus::LastFocused` is a child of
  another scope with `TabNav::Cycle`.
    - Breaking change has minimal impact:
        - Added input in `WidgetFocusInfo::on_focus_scope_move`.
        - Removed `FocusChangedCause::is_prev_request`.
* Add `FocusChangedCause::request_target` helper method.
* Add `WidgetPath::parent_id` helper method.
* Fix auto scroll to focused issues:
    - When the focused child does not subscribe to focus change events.
    - Scrolling when large widget is already visible.
    - Scrolling again to same widget when focus change event did not represent a widget change.
* Add `WidgetInfo::spatial_bounds`.
* Fix directional navigation cycling only inside viewport now full spatial bounds of scopes.
* Add better conversions for `CommandScope`. You can now scope on named widgets directly, `FOO_CMD.scoped("bar-wgt")`.
* Add `ContextualizedVar::new_value`.
* **Breaking** `SCROLL.scroll_*` methods now return contextual vars, not values.
* Fix panic on window move in Wayland.
* Fix minimize command removing maximized state from restore.
* Fix issue when parent widget's cursor can override child's cursor when the parent cursor var updates.
* **Breaking** Remove the `cursor_img` property and window var.
* **Breaking** The `cursor` property now has input type `CursorSource`.
    - Note that the `CursorIcon` type converts to `CursorSource`.
* Implement custom cursor images in the default view.

## 0.4.0

* Panics in `task::respond` are now resumed in the response var modify closure.
* Add `task::ipc` module, for running tasks in worker processes.
* **Breaking:** Remove `"bytemuck"` feature from `zng-unique-id`.
    - Now must use `impl_unique_id_bytemuck!` to generate the impls.
    - Note that this is only a breaking change for direct dependents of `zng-unique-id`.
* Add single app-process instance mode.
    - Adds `zng-ext-single-instance` crate re-exported in `zng::app` when non-default 
      Cargo feature `"single_instance"` is enabled.
* Implement `AsRef<std::path::Path>` for `Txt`.
* Implement `AsRef<std::ffi::OsStr>` for `Txt`.
* Add app-process crash handler.
    - Adds `zng::app::crash_handler`.
    - Can be used to easily implement crash reporting, stacktrace and minidump 
      collection, app restart on crash.
    - Call `zng::app::crash_handler::init_debug()` to quickly setup panic and minidump collection.
* Fix view-process kill by user not working after respawn.
* Fix view-process assuming any signal kill was requested by the user.
* Fix potential issue retrieving current_exe trough symbolic links.
* Fix view-process panic message.
* Add `APP.about`.
* Fix `AnsiText!` not resetting style.
* `Markdown!` widget now uses `AnsiText!` for ```console code block.
* Fix `auto_size` not using the min/max_size constraints.
* **Breaking:** Change return type of `SCROLL.vertical_offset`, `SCROLL.horizontal_offset` and `SCROLL.zoom_scale`.
    - Changed only from `ReadOnlyContextVar<Factor>` to `ContextVar<Factor>` so it has minimal impact.
* Add `vertical_offset`, `horizontal_offset` and `zoom_scale` properties in `Scroll!`.
    - Users should prefer using scroll commands over these properties, but they are useful for implementing features
      like binding two side-by-side scrolls, saving scroll state.

## 0.3.4

* Add Cargo feature documentation in each crate `README.md` and `lib.rs` docs.
* Add Screenshot function to the Inspector window.
* Fix `formatx!` causing futures to not be Send+Sync.
* `UiTask` now logs a warning if dropped while pending.
* Add `UiTask::cancel` to drop a pending task without logging a warning.
* Fix `WINDOWS.frame_image` capture with multiple windows capturing pixels from the wrong window.
* Fix `WINDOWS.frame_image` var not updating on load or error.
* Fix cursor not resetting on widget deinit.
* Add missing `zng::app::test_log`.
* **Breaking:** View API accessibility updates.
    - Added `Event::AccessDeinit`, access can now be disabled by the system.
    - Removed `WindowRequest::access_root`, no longer needed.
    - Note that this is only a breaking change for direct dependents of `zng-view-api`.
* Fix many doc broken links.

## 0.3.3

* Fix `zng-tp-licenses` build in docs.rs.
* You can now suppress license collection on build by setting `"ZNG_TP_LICENSES=false`.

## 0.3.2

* Fix docs.rs build for `zng` and `zng-wgt-material-icons`.
* Add AVIF support in prebuilt view.
* Implement prebuilt compression, prebuilt now depends on `tar`.
* Implement `PartialOrd, Ord` for `Txt`.
* Add crate `zng-tp-licenses` for collecting and bundling licenses.
* Add `third_party_licenses` on view API that provides prebuilt bundled licenses.
* Add `zng::third_party` with service and types for aggregating third party license info.
    - Includes a default impl of `OPEN_LICENSES_CMD` that shows bundled licenses.

## 0.3.0

* **Breaking:** Fix typos in public function names, struct members and enum variants.
* Fix cfg features not enabling because of typos.

## 0.2.5

* Fix docs.rs build for `zng-view-prebuilt`, `zng-app`, `zng-wgt`.
* Unlock `cc` dependency version.
* Remove crate features auto generated for optional dependencies.
* Add `zng::app::print_tracing`.
* In debug builds, prints info, warn and error tracing events if no tracing subscriber is set before the first call to `APP.defaults` or
`APP.minimal`.

## 0.2.4

* Fix `zng` README not showing in crates.io.

## 0.2.3

* Change docs website.

## 0.2.2

* Fix `"zng-ext-font"` standalone build.

## 0.2.1

* Fix build with feature `"view"`.

## 0.2.0

* Crates published, only newer changes are logged.
