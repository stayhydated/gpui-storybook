"""Linux integration: a single gallery, Kit over a socket and MCP over stdio."""
import json
import os
from pathlib import Path
import socket
import subprocess
import sys
import tempfile


def verify(host, folder):
    path = str(folder / "kit.sock")
    env = dict(os.environ, GPUI_KIT_DRIVER="socket:" + path, GPUI_STORYBOOK_HEADLESS="1",
               GPUI_STORYBOOK_MCP_ALLOW_INTERACTION="1", GPUI_STORYBOOK_MCP_STDIO="1",
               GPUI_KIT_DRIVER_SIZE="1440x1000", GPUI_STORYBOOK_ARTIFACTS=str(folder))
    for name in (
        "GPUI_STORYBOOK_PREVIEW", "FRAME_CAPTURE_ROUTE", "FRAME_CAPTURE_PATH",
        "WGPU_CAPTURE_ROUTE", "WGPU_CAPTURE_PATH",
    ):
        env.pop(name, None)
    proc = subprocess.Popen([host], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, env=env)
    serial = 0

    def rpc(method, params):
        nonlocal serial
        serial += 1
        request = dict(jsonrpc="2.0", method=method, params=params)
        if method != "notifications/initialized":
            request["id"] = serial
        print(json.dumps(request), file=proc.stdin, flush=True)
        if "id" not in request:
            return
        while True:
            reply = json.loads(proc.stdout.readline())
            if reply.get("id") == serial:
                return reply["result"]

    def call(tool, reject=False, **args):
        result = rpc("tools/call", {"name": "storybook_" + tool, "arguments": args})
        assert bool(result.get("isError")) == reject, (tool, result)
        return result["structuredContent"]

    def workshop(action, **args):
        return call("workshop", request=dict(action=action, **args))

    try:
        rpc("initialize", dict(protocolVersion="2026-07-28", capabilities={},
                               clientInfo=dict(name="workshop-smoke", version="1")))
        rpc("notifications/initialized", {})
        stories = {s["story_name"]: s["key"] for s in call("list_stories")["stories"]}
        button, table = stories["ButtonStory"], stories["TableStory"]
        wait = [dict(type="wait_frames", count=1)]
        call("open_story", story_key=button)
        call("run_steps", reject=True, story_key=table, controls={"invalid": dict(type="boolean", value=True)}, steps=wait)
        assert call("current_story")["story"]["key"] == button
        call("run_steps", reject=True, story_key=button + "/missing", steps=wait)
        assert call("current_story")["story"]["capture_route_id"] == button
        call("run_suite", reject=True, story_keys=[table])
        snap = folder / "control.png"
        call("capture_current_story", width=800, height=601, output_path=str(snap))
        result = call("compare", expected_path=str(snap), actual_path=str(snap))
        assert result["passed"] and result["different_pixels"] == 0
        call("open_story", story_key=stories["InteractionStory"])
        with socket.socket(socket.AF_UNIX) as sock:
            sock.settimeout(15)
            sock.connect(path)
            stream = sock.makefile()

            def driver(cmd):
                sock.sendall((cmd + "\n").encode())
                reply = json.loads(stream.readline())
                assert reply["ok"], (cmd, reply)
                return reply

            driver("frame 3")
            workshop("start_recording", name="sample")
            driver("frame 3")
            driver("type hello")
            driver("frame 2")
            driver("click id:pointer-target")
            driver("frame 2")
            recorded = workshop("stop_recording")
            steps = [s["step"]["type"] for s in recorded["recording"]["steps"]]
            assert steps == ["text", "click_target"], recorded
            assert "StoryScenario" in recorded["rust"]
            workshop("replay_recording")
            driver("frame 15")
            state = call("read_value", value_key="fixture-state")["semantic_value"]["value"]
            assert state["input"] == "hello" and state["clicks"] == 1
            workshop("debug", scenario_key="type-click-and-dispatch")
            driver("frame 10")
            assert workshop("status")["paused_at"] == 0
            workshop("step")
            driver("frame 4")
            assert workshop("status")["paused_at"] == 1
            workshop("resume")
            driver("frame 15")
            assert workshop("status")["status"] == "passed"
            changes = call("watch", after=0)
            assert {"selection", "step", "paused", "completed"} <= {e["kind"] for e in changes["events"]}
            previous = set(folder.glob("failure-*/failure.json"))
            call("run_steps", reject=True, steps=wait, postconditions=[dict(
                value_key="fixture-state", json_pointer="/clicks", expected=999, max_frames=2)])
            [bundle] = set(folder.glob("failure-*/failure.json")) - previous
            assert bundle.with_suffix(".png").read_bytes().startswith(b"\x89PNG")
            assert json.loads(bundle.read_text())["error"]["steps_dispatched"] == 1
        proc.stdin.close()
        assert proc.wait(timeout=10) == 0
    finally:
        if proc.poll() is None:
            proc.kill()
            proc.wait()


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as directory:
        verify(sys.argv[1], Path(directory))
