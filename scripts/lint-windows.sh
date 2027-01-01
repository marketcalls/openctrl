#!/usr/bin/env bash
# Lets a Mac find the mistakes in the code for Windows that the compiler can see, in all crates of the app. Nothing is linked and
# nothing runs, so it says nothing about what the app does there. Parts in C are not compiled: stand-ins write empty files instead.
# Usage: lint-windows.sh [CRATE ...]
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
target=x86_64-pc-windows-msvc
stand_ins=${CARGO_TARGET_DIR:-$PWD/target}/stand-ins
mkdir -p "$stand_ins/by-name"

# A compiler, an archiver and a compiler for resources that only leave an empty file where a real one would leave its result. Only
# the last one is found by its name: the programs that build for this Mac need the real "cc".
cat > "$stand_ins/cc" << 'END'
#!/usr/bin/env bash
for word in "$@"; do
  # A list of resources is read by the stand-in below, which wants nothing to be in it.
  case "$word" in *.rc) exit 0 ;; esac
done
for word in "$@"; do
  # What is asked about the compiler itself gets a real answer.
  case "$word" in -E | --version | -v | -print-*) exec /usr/bin/cc "$@" ;; esac
done
while [ $# -gt 0 ]; do
  case "$1" in
    -o) shift; : > "$1" ;;
    -Fo* | /Fo*) : > "${1:3}" ;;
  esac
  shift
done
END
cat > "$stand_ins/ar" << 'END'
#!/usr/bin/env bash
for word in "$@"; do
  case "$word" in
    *.a | *.lib) : > "${word#[-/]out:}"; exit 0 ;;
  esac
done
END
cat > "$stand_ins/by-name/llvm-rc" << 'END'
#!/usr/bin/env bash
while [ $# -gt 0 ]; do
  case "$1" in
    /fo | -fo | /FO) shift; : > "$1" ;;
    /fo*) : > "${1#/fo}" ;;
  esac
  shift
done
END
chmod +x "$stand_ins/cc" "$stand_ins/ar" "$stand_ins/by-name/llvm-rc"

rustup target add "$target" > /dev/null 2>&1
export CC_x86_64_pc_windows_msvc=$stand_ins/cc CXX_x86_64_pc_windows_msvc=$stand_ins/cc AR_x86_64_pc_windows_msvc=$stand_ins/ar
export AWS_LC_SYS_PREBUILT_NASM=1 PATH=$stand_ins/by-name:$PATH
crates=()
if [ $# -eq 0 ]; then
  set -- openctrl openctrl-agent openctrl-bench openctrl-cloud-speech openctrl-core openctrl-desktop openctrl-drivers \
    openctrl-picture openctrl-slides openctrl-speech openctrl-ui openctrl-update
fi
for crate in "$@"; do crates+=(-p "$crate"); done
cargo clippy --locked --target "$target" "${crates[@]}" --all-targets -- -D warnings
