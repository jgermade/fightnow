# Everyday commands. STACK.md has the ones that need MAME.

SHELL := bash
PORT ?= 8000
ROM ?= roms/sf2.zip
PYTHON ?= python3
EXE := $(if $(filter Windows_NT,$(OS)),.exe)

.DEFAULT_GOAL := help
.PHONY: help install i test up build build-native build-web clean

help: ## Show this list
	@awk -F':.*## ' '/^[a-z][a-z -]*:.*## / { printf "  make %-14s %s\n", $$1, $$2 }' $(MAKEFILE_LIST)

install i: ## Install the Rust toolchain of rust-toolchain.toml and the dependencies
	rustup target add wasm32-unknown-unknown
	cargo fetch --locked

test: ## Check format and lints, and run the tests (more of them if the ROM set is there)
	cargo fmt --check
	cargo clippy --locked --all-targets -- -D warnings
	cargo test --locked
	@if [[ -f "$(ROM)" ]]; then tools/check_web.sh "$(ROM)"; \
	else echo "SKIPPED: tools/check_web.sh, needs the ROM set in $(ROM)"; fi

up: build-web ## Serve the web version at http://localhost:8000 (PORT=...)
	$(PYTHON) -m http.server "$(PORT)" --bind 127.0.0.1 -d dist/web

build: build-native build-web ## Build everything in dist/

build-native: ## Build the programs for this computer in dist/bin
	cargo build --locked --release -p fightnow-viewer
	mkdir -p dist/bin
	cp target/release/fightnow-viewer$(EXE) LICENSE-ymfm.txt dist/bin/

build-web: ## Build the web version in dist/web
	tools/build_web.sh

clean: ## Delete everything that was built
	cargo clean
	rm -rf dist
