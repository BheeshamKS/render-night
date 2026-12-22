"""
Render Night - Headless Blender Render Runner
Invoked by Render Night:
  blender -b "<file.blend>" -P render_runner.py -- "<payload.json>"

Applies render settings, overrides diff and device configuration purely in memory.
NEVER calls bpy.ops.wm.save_mainfile.
Periodically inspects control.json sentinel channel between frames.
Emits structured RN_EVENT JSON lines on stdout.
"""

import json
import os
import re
import sys
import time

try:
    import bpy
except ImportError:
    bpy = None


def emit_event(event_dict):
    """Emit a structured event line with RN_EVENT prefix."""
    print(f"RN_EVENT {json.dumps(event_dict, default=str)}", flush=True)


def check_control(control_file):
    """Check the sentinel control file for continue / pause / stop commands."""
    if not control_file:
        return "continue"
    candidates = [control_file]
    p = os.path.dirname(control_file)
    for _ in range(4):
        if p:
            candidates.append(os.path.join(p, "control.json"))
            p = os.path.dirname(p)
    is_paused = False
    for cand in candidates:
        if os.path.exists(cand):
            try:
                with open(cand, "r", encoding="utf-8") as f:
                    data = json.load(f)
                    cmd = data.get("command", "continue")
                    if cmd == "stop":
                        return "stop"
                    if cmd == "pause":
                        is_paused = True
            except Exception:
                pass
    if is_paused:
        return "pause"
    return "continue"


def resolve_foreign_windows_path(raw_pattern, blend_filepath=None):
    """Map Flatpak /app/blender/D:/... or Windows drive paths on POSIX to the local host via .blend ancestors."""
    if not raw_pattern:
        return raw_pattern

    cleaned = raw_pattern.strip()
    flatpak_match = re.match(r"^/app/blender/([A-Za-z]:[/\\].*)$", cleaned)
    if flatpak_match:
        cleaned = flatpak_match.group(1)

    has_trailing_slash = cleaned.endswith(("/", "\\"))

    if cleaned.startswith("//") and blend_filepath:
        blend_dir = os.path.dirname(os.path.abspath(blend_filepath))
        rel = cleaned[2:].replace("\\", "/").lstrip("/")
        joined = os.path.join(blend_dir, rel) if rel else blend_dir
        return f"{joined}{os.sep}" if has_trailing_slash and not joined.endswith(os.sep) else joined

    if os.name != "nt" and re.match(r"^[A-Za-z]:[/\\]", cleaned) and blend_filepath:
        without_drive = re.sub(r"^[A-Za-z]:", "", cleaned)
        segments = [seg for seg in re.split(r"[/\\]+", without_drive) if seg]
        blend_dir = os.path.dirname(os.path.abspath(blend_filepath))

        ancestors = []
        cur = blend_dir
        for _ in range(12):
            ancestors.append(cur)
            nxt = os.path.dirname(cur)
            if nxt == cur:
                break
            cur = nxt

        # Longest existing suffix match first
        for start_idx in range(len(segments)):
            suffix = segments[start_idx:]
            for ancestor in ancestors:
                joined = os.path.join(ancestor, *suffix)
                if os.path.exists(joined):
                    return f"{joined}{os.sep}" if has_trailing_slash else joined

        # Fallback: longest suffix whose parent directory exists (uncreated output dir/file)
        for start_idx in range(len(segments)):
            suffix = segments[start_idx:]
            if len(suffix) <= 1:
                continue
            for ancestor in ancestors:
                joined = os.path.join(ancestor, *suffix)
                parent = os.path.dirname(joined)
                if parent != ancestor and os.path.exists(parent):
                    return f"{joined}{os.sep}" if has_trailing_slash else joined

    return cleaned


RN_TOKENS = ("{project}", "{scene}", "{camera}")


def expand_output_tokens(raw, blend_filepath, scene_name, camera_name):
    """Expand Render Night's path tokens.

    Blender 5 reads `{...}` in an output path as its own template expression and
    fails the frame with "Unknown variable referenced in template expression".
    Render Night expands these in Rust before launch; this keeps the runner
    correct on its own too.
    """
    if not raw:
        return raw
    project = os.path.splitext(os.path.basename(blend_filepath))[0] if blend_filepath else "project"
    out = raw.replace("{project}", project)
    out = out.replace("{scene}", scene_name or "Scene")
    out = out.replace("{camera}", camera_name or "Camera")
    return out


def unknown_output_token(text):
    """Return the first `{...}` token left in a path, or None."""
    if not text:
        return None
    match = re.search(r"\{[^{}]*\}|[{}]", text)
    return match.group(0) if match else None


def compute_frame_filepath(pattern, frame):
    """Expand #### tokens to zero-padded frame numbers."""
    if "#" in pattern:
        def repl(match):
            hashes = match.group(0)
            return f"{frame:0{len(hashes)}d}"
        return re.sub(r"#+", repl, pattern)
    if pattern.endswith(("/", "\\")):
        return f"{pattern}{frame:04d}"
    base, ext = os.path.splitext(pattern)
    return f"{base}_{frame:04d}{ext}"


def setup_devices(scene, device_prefs, threads=None):
    """Configure Cycles or EEVEE compute devices and return a device_report dict."""
    engine = getattr(scene.render, "engine", "BLENDER_EEVEE")
    if engine == "CYCLES":
        pref_type = device_prefs.get("deviceType") if device_prefs else None
        enable_gpu = device_prefs.get("enableGpu", True) if device_prefs else True
        selected_device_names = device_prefs.get("selectedDevices") if device_prefs else None

        cprefs = None
        devices_list = []
        enabled_gpu = False

        try:
            cprefs = bpy.context.preferences.addons["cycles"].preferences
            if enable_gpu and pref_type:
                try:
                    cprefs.compute_device_type = pref_type
                except Exception:
                    pass
            try:
                cprefs.get_devices()
            except Exception:
                pass

            for d in getattr(cprefs, "devices", []):
                use = False
                if enable_gpu and d.type != "CPU":
                    if selected_device_names:
                        use = d.name in selected_device_names
                    elif pref_type:
                        use = (d.type == pref_type)
                    else:
                        use = True
                elif not enable_gpu and d.type == "CPU":
                    use = True

                try:
                    d.use = use
                except Exception:
                    pass

                if use and d.type != "CPU":
                    enabled_gpu = True
                devices_list.append({"name": d.name, "type": d.type, "use": bool(use)})
        except Exception:
            pass

        fallback_to_cpu = False
        if enable_gpu and not enabled_gpu:
            fallback_to_cpu = True
            try:
                scene.cycles.device = "CPU"
            except Exception:
                pass
            mode = "CPU"
        elif enable_gpu and enabled_gpu:
            try:
                scene.cycles.device = "GPU"
            except Exception:
                pass
            mode = "GPU"
        else:
            try:
                scene.cycles.device = "CPU"
            except Exception:
                pass
            mode = "CPU"

        if threads:
            try:
                scene.render.threads_mode = "FIXED"
                scene.render.threads = int(threads)
            except Exception:
                pass

        return {
            "type": "device_report",
            "computeDeviceType": getattr(cprefs, "compute_device_type", "NONE") if cprefs else "NONE",
            "engine": engine,
            "mode": mode,
            "devices": devices_list,
            "requestedGpu": bool(enable_gpu),
            "fallbackToCpu": bool(fallback_to_cpu),
            "threads": getattr(scene.render, "threads", None)
        }
    else:
        mode = "GPU" if "EEVEE" in engine else "OPENGL"
        return {
            "type": "device_report",
            "computeDeviceType": "NONE",
            "engine": engine,
            "mode": mode,
            "devices": [],
            "requestedGpu": False,
            "fallbackToCpu": False,
            "threads": getattr(scene.render, "threads", None)
        }


def apply_overrides(scene, overrides):
    """Apply RNA overrides diff in memory and report applied vs skipped."""
    applied = []
    skipped = []
    for rna_path, value in overrides.items():
        try:
            parts = rna_path.split(".")
            if parts[0] == "scene":
                target = scene
                prop_parts = parts[1:]
            else:
                target = bpy.data
                prop_parts = parts

            for p in prop_parts[:-1]:
                target = getattr(target, p)
            prop_name = prop_parts[-1]
            setattr(target, prop_name, value)
            applied.append({"rnaPath": rna_path, "value": value})
        except Exception as exc:
            skipped.append({"rnaPath": rna_path, "reason": str(exc)})

    return {"type": "overrides_report", "applied": applied, "skipped": skipped}


def remap_paths_in_memory(path_remaps=None, make_absolute=False):
    """Remap filepaths in memory only before render. NEVER saves mainfile."""
    if not bpy:
        return
    remaps = path_remaps or {}
    for coll in (getattr(bpy.data, "images", []), getattr(bpy.data, "libraries", []), getattr(bpy.data, "sounds", [])):
        for item in coll:
            try:
                fp = getattr(item, "filepath", "")
                if not fp:
                    continue
                abs_fp = bpy.path.abspath(fp)
                base = os.path.basename(abs_fp)

                new_path = remaps.get(fp) or remaps.get(abs_fp) or remaps.get(base)
                if new_path and os.path.exists(new_path):
                    item.filepath = new_path
                elif make_absolute and fp.startswith("//"):
                    item.filepath = abs_fp
            except Exception:
                pass


def run_pre_render_hook(scene, hook):
    """Run an optional per-job pre-render Python hook before rendering frames."""
    if not hook or not str(hook).strip():
        return
    emit_event({"type": "pre_render_hook_start"})
    try:
        hook_code = str(hook)
        if os.path.exists(hook_code) and os.path.isfile(hook_code):
            with open(hook_code, "r", encoding="utf-8") as f:
                hook_code = f.read()
        global_scope = {"bpy": bpy, "scene": scene, "__name__": "__main__"}
        exec(compile(hook_code, "<pre_render_hook>", "exec"), global_scope)
        emit_event({"type": "pre_render_hook_success", "hook": str(hook)})
    except Exception as exc:
        import traceback
        tb = traceback.format_exc()
        emit_event({"type": "pre_render_hook_error", "hook": str(hook), "error": str(exc), "traceback": tb})
        print(f"Pre-render hook error: {exc}\n{tb}", file=sys.stderr)
        raise exc


def main():
    if not bpy:
        print("Error: bpy module not available. Must run inside Blender.", file=sys.stderr)
        sys.exit(1)

    argv = sys.argv
    if "--" not in argv:
        print("Error: No payload passed after '--'", file=sys.stderr)
        sys.exit(1)

    payload_path = argv[argv.index("--") + 1]
    if not os.path.exists(payload_path):
        print(f"Error: Payload file '{payload_path}' not found", file=sys.stderr)
        sys.exit(1)

    with open(payload_path, "r", encoding="utf-8") as f:
        payload = json.load(f)

    # 1. Select Scene
    scene_name = payload.get("scene")
    scene = None
    if scene_name and scene_name in bpy.data.scenes:
        scene = bpy.data.scenes[scene_name]
    else:
        scene = bpy.context.scene

    # 2. Select Camera
    camera_name = payload.get("camera")
    if camera_name and camera_name in bpy.data.objects:
        scene.camera = bpy.data.objects[camera_name]

    # 3. View Layers
    view_layers = payload.get("viewLayers")
    if view_layers and hasattr(scene, "view_layers"):
        for layer in scene.view_layers:
            layer.use = (layer.name in view_layers)

    # 4. Overrides first: an engine override (EEVEE -> CYCLES) decides which
    # device path setup_devices must configure.
    overrides_report = apply_overrides(scene, payload.get("overrides", {}))
    emit_event(overrides_report)

    # 5. Device Configuration
    device_report = setup_devices(
        scene,
        payload.get("devicePreferences", {}),
        payload.get("threads")
    )
    emit_event(device_report)

    # 5b. In-memory path remapping (Locate missing files & Make paths absolute)
    path_remaps = payload.get("pathRemaps")
    make_absolute = payload.get("makePathsAbsolute", False)
    if path_remaps or make_absolute:
        remap_paths_in_memory(path_remaps, make_absolute)

    # 5c. Pre-Render Hook (trusted code)
    pre_render_hook = payload.get("preRenderHook")
    if pre_render_hook:
        run_pre_render_hook(scene, pre_render_hook)

    # 6. Job Start
    frames = payload.get("frames", [int(scene.frame_current)])
    emit_event({
        "type": "job_start",
        "totalFrames": len(frames),
        "frames": frames,
        "scene": scene.name,
        "camera": scene.camera.name if scene.camera else None,
        "engine": scene.render.engine
    })

    control_file = payload.get("controlFile")
    completed_count = 0
    failed_count = 0
    t_job_start = time.time()

    is_video = getattr(scene.render.image_settings, "file_format", "") in (
        "FFMPEG", "AVI_JPEG", "AVI_RAW", "THEORA", "QUICKTIME", "H264"
    )

    blend_filepath = payload.get("blendPath") or getattr(bpy.data, "filepath", "")
    resolved_pattern = expand_output_tokens(
        payload.get("outputPattern", scene.render.filepath),
        blend_filepath,
        scene.name,
        scene.camera.name if scene.camera else None,
    )
    resolved_pattern = resolve_foreign_windows_path(resolved_pattern, blend_filepath)

    # Fail fast with the real cause instead of letting Blender 5 print an
    # "Unknown variable" error and exit 0: that used to be reported as a crash.
    bad_token = unknown_output_token(resolved_pattern)
    if bad_token:
        message = (
            f"Unknown variable referenced in template expression '{bad_token}': "
            f"output path '{resolved_pattern}'. Remove the token from the output path."
        )
        print(f"Error: Parse errors in path '{resolved_pattern}': {message}", file=sys.stderr, flush=True)
        for failed_frame in frames:
            emit_event({"type": "frame_error", "frame": failed_frame, "message": message})
            failed_count += 1
        emit_event({
            "type": "job_done",
            "completedFrames": 0,
            "failedFrames": failed_count,
            "durationSeconds": round(time.time() - t_job_start, 2),
        })
        return

    if is_video:
        # Video animation rendering - atomic render without frame-by-frame pause
        scene.frame_start = frames[0]
        scene.frame_end = frames[-1]
        raw_pattern = resolved_pattern
        scene.render.filepath = raw_pattern
        try:
            bpy.ops.render.render(animation=True, scene=scene.name)
            completed_count = len(frames)
            abs_video_path = os.path.abspath(bpy.path.abspath(raw_pattern))
            actual_video = abs_video_path
            if not os.path.exists(actual_video):
                for ext in (".mp4", ".mkv", ".mov", ".avi", ".webm"):
                    if os.path.exists(abs_video_path + ext):
                        actual_video = abs_video_path + ext
                        break
            emit_event({
                "type": "frame_done",
                "frame": frames[-1],
                "scene": scene.name,
                "saved": actual_video,
                "timeSeconds": round(time.time() - t_job_start, 2)
            })
        except Exception as err:
            emit_event({"type": "frame_error", "frame": frames[0], "message": str(err)})
            failed_count = len(frames)
    else:
        # Still images - render frame by frame
        for idx, frame in enumerate(frames):
            # Check control channel before frame
            while True:
                cmd = check_control(control_file)
                if cmd == "stop":
                    break
                if cmd == "pause":
                    time.sleep(0.2)
                    continue
                break

            if cmd == "stop":
                break

            emit_event({
                "type": "frame_start",
                "frame": frame,
                "scene": scene.name,
                "frameIndex": idx,
                "totalFrames": len(frames)
            })

            scene.frame_set(frame)
            frame_filepath = compute_frame_filepath(resolved_pattern, frame)
            scene.render.filepath = frame_filepath

            t_frame_start = time.time()
            try:
                bpy.ops.render.render(write_still=True, scene=scene.name)
                dt = time.time() - t_frame_start
                # Resolve to real absolute filesystem path on the host
                abs_filepath = os.path.abspath(bpy.path.abspath(frame_filepath))
                actual_saved = abs_filepath
                if not os.path.exists(actual_saved):
                    for ext in (".png", ".jpg", ".jpeg", ".exr", ".tif", ".tiff", ".webp"):
                        if os.path.exists(abs_filepath + ext):
                            actual_saved = abs_filepath + ext
                            break

                # Frame success condition: file exists and is non-empty (>0 bytes)
                if os.path.exists(actual_saved) and os.path.getsize(actual_saved) > 0:
                    emit_event({
                        "type": "frame_done",
                        "frame": frame,
                        "scene": scene.name,
                        "saved": actual_saved,
                        "timeSeconds": round(dt, 2)
                    })
                    completed_count += 1
                else:
                    emit_event({
                        "type": "frame_error",
                        "frame": frame,
                        "message": f"Render output file missing or empty: {actual_saved}"
                    })
                    failed_count += 1
            except Exception as err:
                emit_event({"type": "frame_error", "frame": frame, "message": str(err)})
                failed_count += 1

    total_duration = time.time() - t_job_start
    emit_event({
        "type": "job_done",
        "completedFrames": completed_count,
        "failedFrames": failed_count,
        "durationSeconds": round(total_duration, 2)
    })


if __name__ == "__main__":
    main()
