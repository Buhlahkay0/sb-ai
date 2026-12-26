import json
import subprocess
from pathlib import Path
from threading import Lock

PROGRAMS = Path(__file__).parent.parent / "rust" / "target" / "release"


class RustProgram:
    """A Rust program that stays open and answers each line of JSON with another one."""

    def __init__(self, path, *arguments):
        if not path.exists():
            raise RuntimeError("Build the Rust programs first: cargo build --release --manifest-path rust/Cargo.toml")
        self.process = subprocess.Popen([path, *arguments], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                        stderr=subprocess.PIPE, text=True)
        # Only one question at a time, so nobody gets someone else's answer
        self.lock = Lock()

    def ask(self, message):
        with self.lock:
            try:
                self.process.stdin.write(json.dumps(message) + "\n")
                self.process.stdin.flush()
            except BrokenPipeError:
                pass  # It already stopped, so there won't be an answer either
            answer = self.process.stdout.readline()
            if answer == "":
                raise RuntimeError(f"The Rust program stopped: {self.process.stderr.read()}")
        return json.loads(answer)

    def stop(self):
        self.process.kill()
        with self.lock:
            self.process.communicate()  # Closes its pipes, because the computer only allows so many open at once
