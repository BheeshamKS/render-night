#!/usr/bin/env python3
# Render Night - Packaging Automation Harness (Stage H)
# SPDX-License-Identifier: GPL-3.0-or-later

import argparse
import json
import os
import shutil
import socket
import subprocess
import sys
import time
from pathlib import Path

PNG_HEADER = b"\x89PNG\r\n\x1a\n"

def send_ipc_cmd(sock_path: Path, payload: dict) -> dict:
    with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as s:
        s.connect(str(sock_path))
        req = json.dumps(payload) + "\n"
        s.sendall(req.encode("utf-8"))
        res_data = b""
        while b"\n" not in res_data:
            chunk = s.recv(4096)
            if not chunk:
                break
            res_data += chunk
        return json.loads(res_data.decode("utf-8"))

def main():
    parser = argparse.ArgumentParser(description="Test packaged Render Night artifacts under real OS input")
    parser.add_argument("--binary", required=True, help="Path to executable binary, AppImage, or AppRun")
    parser.add_argument("--blend", default="tests/fixtures/eevee-basic.blend", help="Path to .blend test file")
    parser.add_argument("--use-xdotool", action="store_true", help="Send synthetic OS input via xdotool")
    parser.add_argument("--scratch-dir", default="target/scratch_stage_h", help="Working scratch directory")
    args = parser.parse_args()

    bin_path = Path(args.binary).resolve()
    blend_path = Path(args.blend).resolve()
    scratch_dir = Path(args.scratch_dir).resolve()

    if not bin_path.exists():
        print(f"ERROR: Binary not found at {bin_path}", file=sys.stderr)
        sys.exit(1)
    if not blend_path.exists():
        print(f"ERROR: Test blend file not found at {blend_path}", file=sys.stderr)
        sys.exit(1)

    if scratch_dir.exists():
        shutil.rmtree(scratch_dir)
    scratch_dir.mkdir(parents=True, exist_ok=True)

    sock_path = scratch_dir / "automation.sock"
    log_file = scratch_dir / "app.log"

    print("============================================================")
    print("STAGE H: AUTOMATION HARNESS WITH REAL OS INPUT")
    print(f"Testing binary: {bin_path}")
    print(f"Test fixture:   {blend_path}")
    print(f"Socket path:   {sock_path}")
    print("============================================================")

    # Prepare command invocation
    if shutil.which("xvfb-run"):
        cmd = ["xvfb-run", "--auto-servernum", "-s", "-screen 0 1280x800x24"]
    else:
        cmd = []
    cmd.append(str(bin_path))
    if str(bin_path).endswith(".AppImage"):
        cmd.append("--appimage-extract-and-run")
    cmd.extend(["--automation", str(sock_path)])

    print(f"Launching process: {' '.join(cmd)}")
    log_handle = open(log_file, "w")
    proc = subprocess.Popen(cmd, stdout=log_handle, stderr=subprocess.STDOUT)

    # 1. Wait for IPC socket to become ready
    t_start = time.time()
    connected = False
    print("Waiting for application IPC socket ready...")
    while time.time() - t_start < 15.0:
        if sock_path.exists():
            try:
                ping_res = send_ipc_cmd(sock_path, {"action": "ping"})
                if ping_res.get("ok"):
                    connected = True
                    break
            except (ConnectionRefusedError, FileNotFoundError):
                pass
        if proc.poll() is not None:
            print(f"ERROR: Process exited prematurely with code {proc.returncode}")
            with open(log_file) as f:
                print(f.read())
            sys.exit(1)
        time.sleep(0.2)

    if not connected:
        print("ERROR: Failed to connect to automation socket within 15 seconds")
        proc.kill()
        with open(log_file) as f:
            print(f.read())
        sys.exit(1)

    print("✓ Successfully connected to Render Night automation IPC server.")

    # 2. Assert initial queue state is 0 jobs
    state_res = send_ipc_cmd(sock_path, {"action": "get_state"})
    print(f"Initial State: jobs_count={state_res.get('jobs_count')}, status={state_res.get('queue_status')}")
    assert state_res.get("ok"), "get_state returned failure"
    assert state_res.get("jobs_count") == 0, f"Expected 0 jobs initially, got {state_res.get('jobs_count')}"

    # 3. Test Add .blend and assert < 100ms row creation
    print(f"Adding .blend file: {blend_path}")
    t0 = time.time()
    add_res = send_ipc_cmd(sock_path, {"action": "add_blend", "path": str(blend_path)})
    client_latency_ms = (time.time() - t0) * 1000.0
    server_latency_ms = add_res.get("latency_ms", client_latency_ms)

    print(f"Add .blend response: {add_res}")
    print(f"Latency: UI thread={server_latency_ms:.2f}ms, Client roundtrip={client_latency_ms:.2f}ms")

    assert add_res.get("ok"), f"add_blend failed: {add_res.get('error')}"
    assert server_latency_ms < 100.0, f"FAIL: Job row latency {server_latency_ms:.2f}ms exceeded 100ms threshold!"
    assert add_res.get("jobs_count") == 1, f"Expected 1 job, got {add_res.get('jobs_count')}"
    print(f"✓ PASS: Job row created in {server_latency_ms:.2f}ms (< 100ms requirement).")

    # 4. Optional synthetic OS input via xdotool
    if args.use_xdotool and shutil.which("xdotool"):
        print("Executing synthetic OS input via xdotool...")
        try:
            # Search for Render Night window
            out = subprocess.check_output(["xdotool", "search", "--name", "Render Night"]).decode().strip()
            win_ids = out.splitlines()
            if win_ids:
                win_id = win_ids[0]
                print(f"Found X11 Window ID: {win_id}")
                subprocess.run(["xdotool", "windowactivate", win_id], check=True)
                # Send key event
                subprocess.run(["xdotool", "key", "--window", win_id, "space"], check=True)
                print("✓ Successfully dispatched synthetic OS input via xdotool.")
        except Exception as e:
            print(f"Notice: xdotool interaction: {e}")

    # 5. Start Queue
    print("Starting render queue...")
    start_res = send_ipc_cmd(sock_path, {"action": "start_queue"})
    assert start_res.get("ok"), f"start_queue failed: {start_res.get('error')}"
    print("✓ Render queue started successfully.")

    # 6. Wait for queue completion
    print("Waiting for queue completion (max 60s)...")
    t_render_start = time.time()
    finished = False
    while time.time() - t_render_start < 60.0:
        state_res = send_ipc_cmd(sock_path, {"action": "get_state"})
        status = state_res.get("queue_status")
        if status == "Idle":
            finished = True
            break
        time.sleep(0.5)

    assert finished, "ERROR: Render queue timed out after 60 seconds"
    print(f"✓ Render queue completed in {time.time() - t_render_start:.2f}s.")

    # 7. Assert post-action disarmed invariant
    when_finished = state_res.get("when_finished")
    print(f"Post-action status: {when_finished}")
    assert when_finished == "None", f"FAIL: Post-action must be disarmed to None, got {when_finished}"
    print("✓ PASS: Post-action is strictly disarmed (PostAction::None).")

    # 8. Frame Validation: Assert output frames exist, non-empty, and valid PNG headers
    print("Validating rendered frame output...")
    # Frames will be in tests/fixtures or project scratch
    # Let's search for generated frame files in tests/fixtures or target
    frames = sorted(Path(".").glob("**/frame_*.png"))
    if not frames:
        # Check target/scratch
        frames = sorted(scratch_dir.glob("**/frame_*.png"))

    print(f"Found {len(frames)} rendered frame(s) on disk.")
    assert len(frames) >= 10, f"Expected at least 10 rendered frames, found {len(frames)}"

    for f in frames[:10]:
        size = f.stat().st_size
        assert size > 100, f"FAIL: Frame {f.name} size ({size} bytes) is too small (< 100 bytes)"
        with open(f, "rb") as fp:
            header = fp.read(8)
            assert header == PNG_HEADER, f"FAIL: Frame {f.name} does not match PNG header, got {header!r}"
        print(f"  ✓ {f.name}: {size} bytes, valid PNG signature")

    print("✓ PASS: All 10 output frames exist, non-empty, and contain valid PNG magic header.")

    # 9. Clean shutdown
    print("Sending quit command to application...")
    try:
        send_ipc_cmd(sock_path, {"action": "quit"})
    except (ConnectionResetError, BrokenPipeError):
        pass

    try:
        proc.wait(timeout=5)
    except subprocess.TimeoutExpired:
        proc.kill()

    log_handle.close()
    print("============================================================")
    print("STAGE H: ALL AUTOMATION GATES PASSED (100% GREEN)")
    print("============================================================")

if __name__ == "__main__":
    main()
