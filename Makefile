.DEFAULT_GOAL := help
.PHONY: help build release run shot test lint fmt check install uninstall release-x86_64 clean

BIN := deezmarkdown
FILE ?=
OUT ?= /tmp/claude/shot.png

help: ## Show this help
	@echo "usage: make <target> [FILE=path.md]"
	@echo
	@grep -E '^[a-zA-Z_0-9-]+:.*## ' $(MAKEFILE_LIST) | awk -F ':.*## ' '{printf "  %-16s %s\n", $$1, $$2}'

build: ## Debug build
	cargo build

release: ## Optimized build (target/release/deezmarkdown)
	cargo build --release

run: ## Run debug build, optionally opening FILE=path.md
	cargo run -- $(FILE)

shot: release ## Save a PNG of the app: make shot FILE=x.md OUT=/tmp/claude/out.png
	./target/release/$(BIN) --screenshot $(OUT) $(FILE)

test: ## Run unit tests
	cargo test

lint: ## Run clippy with warnings as errors
	cargo clippy --all-targets -- -D warnings

fmt: ## Format the code
	cargo fmt

check: ## Verify formatting, lint and tests (CI-style)
	cargo fmt --check
	$(MAKE) lint
	$(MAKE) test

install: release ## Install deezmarkdown into ~/.cargo/bin (reuses the target/ cache)
	install -d $(HOME)/.cargo/bin
	install -m 755 target/release/$(BIN) $(HOME)/.cargo/bin/$(BIN)

uninstall: ## Remove the installed binary
	rm -f $(HOME)/.cargo/bin/$(BIN)

release-x86_64: ## Optimized build for Intel macs
	cargo build --release --target x86_64-apple-darwin

clean: ## Remove build artifacts
	cargo clean
