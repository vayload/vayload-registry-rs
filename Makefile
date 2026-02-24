.PHONY: all dev build run gen-keys clean

CARGO := cargo
CRATE := plug-backend

UNAME_S := $(shell uname -s)
UNAME_M := $(shell uname -m)

TARGET := x86_64-unknown-linux-gnu

ifeq ($(UNAME_S),Darwin)
	ifeq ($(UNAME_M),arm64)
		TARGET := aarch64-apple-darwin
	else
		TARGET := x86_64-apple-darwin
	endif
endif

ifeq ($(OS),Windows_NT)
	TARGET := x86_64-pc-windows-msvc
endif


RUSTFLAGS :=

ifeq ($(UNAME_S),Linux)
	RUSTFLAGS += -C target-cpu=x86-64-v3
endif

all: dev

dev:
	cargo watch -x "run -p $(CRATE)"

run:
	$(CARGO) run -p $(CRATE)

build:
	@echo "Building $(CRATE) for target: $(TARGET)"
	RUSTFLAGS="$(RUSTFLAGS)" \
	$(CARGO) build --release -p $(CRATE) --target $(TARGET)

gen-keys:
	bash ./scripts/gen-key-pairs.sh

fmt:
	cargo fmt --all -- --check

lint:
	cargo clippy --all-targets --all-features -- -D warnings

test:
	cargo test --all-targets --all-features

clean:
	$(CARGO) clean
