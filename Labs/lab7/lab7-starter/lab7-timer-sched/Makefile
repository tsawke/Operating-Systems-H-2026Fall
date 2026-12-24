SHELL := /usr/bin/env bash
PROGRAM ?= init_proc
SCHED ?= fifo
SLICE ?= 100
PROFILE ?= debug
LOG_LEVEL ?= error
ifeq ($(PROFILE),release)
PROFILE_FLAG := --release
else ifneq ($(PROFILE),debug)
$(error PROFILE 必须为 debug 或 release)
endif
ifeq ($(filter $(SCHED),fifo rr pid),)
$(error SCHED 必须为 fifo、rr 或 pid)
endif
export LAB7_PROGRAM := $(PROGRAM)
export LAB7_SCHED := $(SCHED)
export LAB7_SLICE := $(SLICE)
export LAB7_PROFILE := $(PROFILE)
.PHONY: check users build run user-elf clean
check:
	@../scripts/check-env.sh
	@python3 -c 'import os,sys; s=os.environ["LAB7_SLICE"]; sys.exit(0 if s.isdecimal() and 0<int(s)<=1000000 else 2)' || { echo "SLICE 应为 1..1000000 tick" >&2; exit 2; }
users: check
	@../scripts/build-user.sh
	@../scripts/generate-progs.sh
build: users
	@cargo osdk build --target-arch=riscv64 $(PROFILE_FLAG)
run: users
	@test -f "user/$(PROGRAM).c" || { echo "未知 PROGRAM=$(PROGRAM)" >&2; exit 2; }
	@cargo osdk run --target-arch=riscv64 $(PROFILE_FLAG) --kcmd-args="ostd.log_level=$(LOG_LEVEL)"
user-elf: users
	@../scripts/show-user-elf.sh "$(PROGRAM)"
clean:
	@cargo clean
	@rm -f qemu.log
