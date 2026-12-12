#!/usr/bin/env bash
#
# Run the Ansible level tests in a container, so the test environment never
# depends on what is installed on the host.
#
#   tests/ansible/run.sh                # build the image and run the playbook
#   tests/ansible/run.sh -- -vvv        # extra arguments for ansible-playbook
#
# The container runtime is taken from $CONTAINER_RUNTIME, otherwise podman is
# preferred and docker is the fallback.
set -euo pipefail

repository_root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)
image=${IMAGE:-ansible-utils-test:local}

runtime=${CONTAINER_RUNTIME:-}
if [[ -z ${runtime} ]]; then
    for candidate in podman docker; do
        if command -v "${candidate}" >/dev/null 2>&1; then
            runtime=${candidate}
            break
        fi
    done
fi
if [[ -z ${runtime} ]]; then
    echo "error: neither podman nor docker is available" >&2
    exit 1
fi

echo "==> using ${runtime}"

# `ANSIBLE_CORE_SPEC` pins the ansible-core requirement, e.g. "ansible-core~=2.19".
build_args=()
if [[ -n ${ANSIBLE_CORE_SPEC:-} ]]; then
    build_args+=(--build-arg "ANSIBLE_CORE_SPEC=${ANSIBLE_CORE_SPEC}")
fi

"${runtime}" build \
    --file "${repository_root}/tests/ansible/Dockerfile" \
    --tag "${image}" \
    ${build_args[@]+"${build_args[@]}"} \
    "${repository_root}"

# Arguments after a literal `--` are handed to ansible-playbook.
if [[ ${1:-} == "--" ]]; then
    shift
fi

echo "==> running the playbook"
"${runtime}" run --rm "${image}" "$@"
