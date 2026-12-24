SHELL := /usr/bin/env bash
PROGRAM ?= init_proc
LOG_LEVEL ?= error
.PHONY: check users build run user-elf clean
check:
	@../scripts/check-env.sh
users: check
	@../scripts/build-user.sh
	@../scripts/generate-progs.sh
build: users
	@LAB6_PROGRAM="$(PROGRAM)" cargo osdk build --target-arch=riscv64
run: users
	@test -f "user/$(PROGRAM).c" || { echo "未知 PROGRAM=$(PROGRAM)" >&2; exit 2; }
	@LAB6_PROGRAM="$(PROGRAM)" cargo osdk run --target-arch=riscv64 --kcmd-args="ostd.log_level=$(LOG_LEVEL)"
user-elf: users
	@../scripts/show-user-elf.sh "$(PROGRAM)"
clean:
	@cargo clean
	@rm -f qemu.log
