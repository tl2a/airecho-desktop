# Testing Linux packages in containers

Use Docker or Podman to install-test AirEcho's `.deb` and `.rpm` packages without
installing them on the host. The examples below use the minimum supported distro versions
and remove the container when the test finishes.

These are x86_64 package checks. The container verifies package installation, declared
dependencies, and installed files; it does not exercise the GTK user interface.

## Prerequisites

- Docker or Podman
- A package in `dist/` from a local build or the GitHub Actions workflow
- The package version from `Cargo.toml`

Set the version to match the package filename:

```sh
VERSION=0.6.4
```

Run the commands from the repository root. The `dist/` directory is mounted read-only,
while package installation happens inside the disposable container.

## Ubuntu `.deb`

```sh
podman run --rm \
    -v "$PWD/dist:/packages:ro" \
    -e VERSION="$VERSION" \
    ubuntu:26.04 bash -ec '
        apt-get update
        apt-get install -y --no-install-recommends \
            "/packages/AirEcho_Desktop-${VERSION}-amd64.deb"
        dpkg-query -W airecho
        test -x /usr/bin/airecho
        dpkg -L airecho
    '
```

This checks that APT can resolve the package's shared-library dependencies as well as the
declared GTK and libadwaita minimums. `dpkg-dev` is needed when building the `.deb` so
`cargo-deb` can discover shared-library dependencies; it is not needed for this install test.

## Fedora `.rpm`

```sh
podman run --rm \
    -v "$PWD/dist:/packages:ro" \
    -e VERSION="$VERSION" \
    fedora:45 bash -ec '
        dnf install -y "/packages/AirEcho_Desktop-${VERSION}-x86_64.rpm"
        rpm -q airecho
        rpm -V airecho
        test -x /usr/bin/airecho
        rpm -ql airecho
    '
```

`rpm -V airecho` verifies the installed files against the RPM metadata; no output and an
exit status of zero mean the files match.

## Docker and Podman notes

- Replace `podman` with `docker` to use Docker; these commands use options supported by
  both.
- On SELinux systems, if the container cannot read `dist/`, add `,Z` to the volume mount
  (for example, `-v "$PWD/dist:/packages:ro,Z"`).
- A successful package install does not test launching the GTK window. GUI testing needs
  display and desktop-session access; launch AirEcho on the host for that check.
- Keep the package mount read-only and avoid mounting system directories or the host's
  package-manager sockets. The container is intended to isolate package installation from
  the host.

For building the packages and the release CI configuration, see
[releasing.md](releasing.md#linux-native-packages).
