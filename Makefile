.PHONY: all clean build test test-ansible

all: build

clean:
	cargo clean

build:
	cargo build

test:
	cargo test --locked

# Ansible level tests: builds the example module and runs the playbook in a
# container with a real ansible-core (podman preferred, docker accepted).
test-ansible:
	tests/ansible/run.sh
