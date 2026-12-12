# syntax=docker/dockerfile:1

# Builds the example module with a Rust toolchain, then runs the Ansible level
# tests against it with a real ansible-core. Two stages so the module binary
# always matches the runtime's libc, whatever the host uses.
#
# Build from the repository root:
#   podman build -f tests/ansible/Dockerfile -t ansible-utils-test .
#   podman run --rm ansible-utils-test

FROM rust:1-slim-bookworm AS builder

WORKDIR /build

COPY Cargo.toml Cargo.lock ./
# Only the crate sources: `src/config/` and `src/cli/` are experiments that are
# not part of the library and are not compiled.
COPY src/*.rs ./src/
COPY examples ./examples

RUN cargo build --locked --release --example hello


FROM python:3-slim

ARG ANSIBLE_CORE_SPEC="ansible-core>=2.16,<3"

RUN pip install --no-cache-dir "${ANSIBLE_CORE_SPEC}"

ENV ANSIBLE_LIBRARY=/opt/ansible/library \
    ANSIBLE_HOST_KEY_CHECKING=False \
    ANSIBLE_RETRY_FILES_ENABLED=False \
    ANSIBLE_LOCALHOST_WARNING=False \
    ANSIBLE_INVENTORY_UNPARSED_WARNING=False \
    PY_COLORS=0 \
    ANSIBLE_FORCE_COLOR=0

# The module is a plain executable, so the controller picks it up as a binary
# module (no shebang) and hands it the arguments file as `argv[1]`.
COPY --from=builder /build/target/release/examples/hello /opt/ansible/library/hello
COPY tests/ansible/playbook.yml tests/ansible/inventory.ini /opt/ansible/

WORKDIR /opt/ansible

# Print the versions under test; they end up in the CI log.
RUN ansible --version

CMD ["ansible-playbook", "-i", "inventory.ini", "playbook.yml"]
