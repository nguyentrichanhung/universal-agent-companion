# Summary

WebKitGTK transparent WebView retains pixels from previously hidden or replaced content on Xorg

**Component:** WebKitGTK

## Environment

- WebKitGTK 2.50.4, GTK 3
- Ubuntu 22.04, GNOME on Xorg
- NVIDIA RTX A5000, NVIDIA driver 595.99.02 (open kernel module)

## Steps to reproduce

Use the attached `tools/repro/webkitgtk-transparent-ghost.py` script. It requires `/usr/bin/python3`, `python3-gi`, and the WebKit2 4.0 or 4.1 typelib. It creates a transparent, undecorated 320 × 320 GTK window containing a WebKitWebView; Tauri is not involved.

From a checkout containing the script, run each mode separately on the affected display:

```sh
/usr/bin/python3 tools/repro/webkitgtk-transparent-ghost.py layers
/usr/bin/python3 tools/repro/webkitgtk-transparent-ghost.py single
/usr/bin/python3 tools/repro/webkitgtk-transparent-ghost.py canvas
```

`layers` is also the default when no argument is supplied. It alternates two image layers using the `hidden` attribute; `single` changes the `src` of one image; `canvas` calls `clearRect` before drawing each image. Each mode cycles through five colored squares at different positions, approximately every 700 ms.

## Expected result

Only the current square should be visible; pixels belonging to earlier squares should become transparent.

## Actual result

On the environment above, earlier squares remain visible and accumulate in all three modes. In the original transparent overlay, previously hidden images remained visible where the new image was transparent. Once, the ghosting disappeared by itself after about a minute; the conditions are unknown.

## Experiments

| Experiment | Result |
| --- | --- |
| Temporary DOM probe in the original overlay | **Verified:** only one image layer was displayed. Removing `src` from the hidden layer still left a ghost (**observed**). |
| Standalone GTK/WebKitGTK script: `layers`, `single`, `canvas` | Ghosting in all three modes (**observed**). |
| Separate experiments outside the script: `opacity`, `will-change`, nearly transparent body background, window clearing its own background, hiding/showing the WebView, resizing | Ghosting persisted in all cases (**observed**). |
| Environment flags: `WEBKIT_DISABLE_COMPOSITING_MODE`, `WEBKIT_FORCE_COMPOSITING_MODE`, `WEBKIT_DISABLE_DMABUF_RENDERER`, `WEBKIT_SKIA_ENABLE_CPU_RENDERING`, `LIBGL_ALWAYS_SOFTWARE` | Flags were present in both the application process and WebKitWebProcess (**verified**); ghosting persisted (**observed**). |
| Control: plain GTK window drawing with cairo in the same session | No ghosting (**observed**). This points toward WebKitGTK but does **not** rule out an interaction with the NVIDIA driver or compositor. |

## Further experiments (2026-12-07)

Run with a cleaner harness that waits for the window and captures by window ID (`import -window <id>`):

| Experiment | Result |
| --- | --- |
| Disable the `PropagateDamagingInformation`, `UnifyDamagedRegions` and `AcceleratedCompositing` features with `webkit_settings_set_feature_enabled`, read back as disabled | Ghosting persists (**observed**) |
| `canvas` and `single` modes | Ghosting persists (**observed**) |
| Toplevel `draw` handler painting transparent with `CAIRO_OPERATOR_SOURCE`, with and without `queue_draw` every 100 ms | Ghosting persists (**observed**) |
| Capture by window ID instead of a root-window crop | The stale squares are in the window's own content, not only in the composited screen (**observed**) |

Application workaround: U2AC draws an opaque rounded backdrop behind the character on Linux. Nothing is left to show through, so no ghost is visible.

## Not tested

Wayland, Intel or AMD GPUs, and other WebKitGTK versions were not tested. Hiding and showing the entire application window around a content change, and using an optional opaque application window, were not tested as mitigations for this report.
