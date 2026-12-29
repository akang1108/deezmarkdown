.DEFAULT_GOAL := help
.PHONY: help setup dev run build install uninstall test lint fmt check clean

help: ## Show this help
	@echo "usage: make <target> [FILE=path.md]"
	@echo
	@grep -E '^[a-zA-Z_0-9-]+:.*## ' $(MAKEFILE_LIST) | awk -F ':.*## ' '{printf "  %-12s %s\n", $$1, $$2}'

setup: ## Install JS dependencies
	npm install

dev: ## Hot-reloading dev app (frontend changes apply without a rebuild)
	npm run tauri -- dev

# The dev app's working directory is src-tauri, so a relative FILE has to be made absolute here.
run: ## Run the dev app on a file: make run FILE=path.md
	@file="$(FILE)"; case "$$file" in ""|/*|file:*) ;; *) file="$(CURDIR)/$$file" ;; esac; \
	npm run tauri -- dev -- -- $${file:+"$$file"}

build: ## Optimized app bundle (src-tauri/target/release/bundle)
	npm run tauri -- build

install: ## Copy the optimized binary into ~/.cargo/bin
	npm run tauri -- build --no-bundle
	install -d $(HOME)/.cargo/bin
	install -m 755 src-tauri/target/release/deezmarkdown $(HOME)/.cargo/bin/deezmarkdown

uninstall: ## Remove the installed binary
	rm -f $(HOME)/.cargo/bin/deezmarkdown

test: ## Run frontend and backend unit tests
	npm test
	cd src-tauri && cargo test

lint: ## Typecheck TypeScript and run clippy with warnings as errors
	npm run typecheck
	cd src-tauri && cargo clippy --all-targets -- -D warnings

fmt: ## Format the Rust code
	cd src-tauri && cargo fmt

check: ## Verify formatting, lint and tests (CI-style)
	cd src-tauri && cargo fmt --check
	$(MAKE) lint
	$(MAKE) test

clean: ## Remove build artifacts
	rm -rf dist
	cd src-tauri && cargo clean
