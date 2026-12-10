PREFIX ?= $(HOME)/.local

.PHONY: build test install uninstall kill-tests
build:
	cargo build --release --locked
test:
	cargo test && cargo clippy --all-targets -- -D warnings
install:
	PREFIX=$(PREFIX) ./install.sh
uninstall:
	PREFIX=$(PREFIX) ./install.sh --uninstall
# Needs root and a writable memory cgroup. Takes a few minutes.
kill-tests: build
	demo/build.sh
	WHYKILLED=$(CURDIR)/target/release/whykilled tests/run_kills.sh 20
