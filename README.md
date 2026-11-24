stwe: The Shared Terminal Window Environment
============================================

stwe is a terminal multiplexer with SSH integration. Rather than logging into
multiple systems with ever more nested `tmux` or `screen` sessions, stwe allows
all shells/windows/terminals across multiple systems to be integrated into a
single view. It also integrates with SSH agent so that it can gain access to
SSH keys on multiple systems to have integrated sharing between systems.

Building and Installation
-------------------------

stwe is written in Rust and can be built using `cargo build`. For Debian or Ubuntu, a `.deb` package can be build with `cargo deb`. Installation will create the systemd units to automatically start a stwe.

Once installed, a user can have stwe start with:

    systemctl --user enable --now stwe.service

On headless systems, set systemd to run the services for that user without them logging in via:

    loginctl enable-linger

Usage
-----

stwe can be started from the command line via `stwe` and it will be installed in the applications menu under the same name. To make it useful, create `$HOME/.config/stwe/config.toml`:

    tiling = "single"

    [[remote]]
    host = "example.com"
    user = "jrhacker"
    port = 22

    [[remote]]
    host = "example.local"
    connect_on_start = true

The `tiling` sets the window layout mode where `single`, `horizontal`, and
`vertical` are available. Each `[[remote]]` section defines a remote server
that stwe can access via SSH. `host` sets the host name or IP address and is
mandatory. `user` sets the username on the remote system (or uses the local
username if omitted). `port` sets the SSH server's port (or uses 22 if
omitted). stwe can automatically connect to servers on start up when
`connect_on_start = true`; otherwise, they may be selected from the menu.

