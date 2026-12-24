SHELL := /usr/bin/env bash

PROGRAM ?= hello_world
LOG_LEVEL ?= error

.PHONY: check build_user_programs generate_progs_rs build run user-elf clean

check:
	@bash scripts/check-env.sh

build_user_programs:
	@bash scripts/build-user.sh

generate_progs_rs: build_user_programs
	@bash scripts/generate-progs.sh

build: generate_progs_rs
	@LAB5_USER_PROGRAM="$(PROGRAM)" cargo osdk build --target-arch=riscv64

run: generate_progs_rs
	@test -f "user/$(PROGRAM).c" || { \
		echo "Unknown PROGRAM=$(PROGRAM); available programs:" >&2; \
		printf '  %s\n' $$(cd user && printf '%s\n' *.c | sed 's/\.c$$//'); \
		exit 2; \
	}
	@echo "Running user program: $(PROGRAM)"
	@LAB5_USER_PROGRAM="$(PROGRAM)" cargo osdk run \
		--target-arch=riscv64 \
		--kcmd-args="ostd.log_level=$(LOG_LEVEL)"

user-elf: build_user_programs
	@bash scripts/show-user-elf.sh "$(PROGRAM)"

clean:
	@cargo clean
	@rm -f qemu.log
