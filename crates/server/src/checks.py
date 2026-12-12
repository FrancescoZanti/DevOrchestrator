"""Fixed build profiles executed only inside the disposable offline container."""
import os
import pathlib
import shutil
import subprocess
import sys
import unittest

shutil.copytree("/src", "/tmp/build", symlinks=True, ignore=shutil.ignore_patterns(".git"))
os.chdir("/tmp/build")
os.environ["HOME"] = "/tmp"
if pathlib.Path("Cargo.toml").exists():
    subprocess.run(["cargo", "build", "--workspace", "--locked", "--offline"], check=True)
    subprocess.run(["cargo", "test", "--workspace", "--locked", "--offline"], check=True)
elif pathlib.Path("package.json").exists():
    subprocess.run(["npm", "ci", "--offline", "--ignore-scripts"], check=True)
    subprocess.run(["npm", "run", "build"], check=True)
    subprocess.run(["npm", "test"], check=True)
else:
    subprocess.run([sys.executable, "-m", "compileall", "-q", "."], check=True)
    sys.path.insert(0, os.getcwd())
    suite = unittest.defaultTestLoader.discover("tests" if os.path.isdir("tests") else ".")
    if not suite.countTestCases():
        raise SystemExit("No tests discovered")
    if not unittest.TextTestRunner().run(suite).wasSuccessful():
        raise SystemExit(1)

# A preloaded frontend toolchain lets mixed Rust/Vite repositories check both halves.
web = pathlib.Path("web")
cache = pathlib.Path("/opt/build")
if (web / "package-lock.json").is_file() and (cache / "node_modules").is_dir():
    if (web / "package-lock.json").read_bytes() != (cache / "package-lock.json").read_bytes():
        raise SystemExit("Refresh the offline web dependencies before testing this lockfile")
    shutil.copytree(cache / "node_modules", web / "node_modules", symlinks=True)
    for tool, args in [("tsc", ["--noEmit"]), ("eslint", ["src", "vite.config.ts"]), ("vite", ["build"])]:
        subprocess.run(["node_modules/.bin/" + tool, *args], cwd=web, check=True)
