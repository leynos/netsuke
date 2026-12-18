# Package installation checks

The release rehearsal and pull-request packaging lane use
`.github/workflows/build-and-package.yml` to check the packages built by the
candidate. Unix install checks run before producer provenance is recorded and
before workflow artefacts are uploaded. Windows installs run in separate native
validation jobs consuming the uploaded MSI. An install check failure stops the
relevant target.

## Unix packages

Debian and RPM packages are installed in the validation images for their
architecture. The cross-architecture lane installs under QEMU when required.
The images provide Bash, Zsh, Fish, and manual-page tooling. The installed
binary must answer `--version`, and `man -w netsuke` must resolve a manual
page. The shared `verify-installed-manpage.sh` helper also requires that the
resolved manual belongs to the installed package prefix. The package metadata
must declare `ninja-build` even when it is already installed in the image.

The native macOS lane installs its built `.pkg` with `installer -pkg` under
`sudo`. It runs `/usr/local/bin/netsuke --version`, requires an installed
manual page, and resolves it through the same manual-page helper, using
`MANPATH=/usr/local/share/man man -w netsuke`. Homebrew supplies Bash and
`bash-completion@2`. The lane uses the system `/bin/zsh`. The job verifies the
SHA-256 digest of the upstream Fish 4.9.3 universal application archive and
uses its bundled command-line shell on both architectures. This avoids
compiling LLVM from source on Intel runners.

`.github/package-validation/verify-installed-shells.sh` is shared by the Linux
verifier and the native macOS lane. Its inputs are the package name,
installation prefix, and the distribution's Zsh search directory. Its scope is
checking installed Netsuke completions, and callers must install the package
before invoking it. Linux uses `/usr`, macOS uses `/usr/local`, and Debian uses
`zsh/vendor-completions` while RPM and macOS use `zsh/site-functions`.

The verifier requires every completion file, then starts clean shells. In the
distribution images, Bash loads the system bash-completion framework and asks
its loader for `netsuke`. Zsh uses the default `fpath`, and Fish searches its
standard vendor directories. The shared PRoot sandbox imports the Fish script
explicitly because Fish autoloading can fail under PRoot. On both Linux targets
the separate Podman install sets `NETSUKE_VERIFY_FISH_DISCOVERY=1`, requiring
default Fish discovery without an explicit import. On macOS the verifier uses a
clean home directory, loads the Homebrew Bash completion framework, and leaves
the system Zsh and Fish search paths unchanged. It never imports Netsuke's
scripts directly on that lane. A missing default registration fails the job.

All three shells must register the command and offer `--help` for
`netsuke --he`. Zsh must load `_netsuke` from the package directory. A private
pseudo-terminal checks that pressing Tab expands the word interactively.

After the positive checks, `verify-installed-removals.sh` runs only on the
disposable validation hosts. It moves the installed manual page and each
completion aside in turn, calls the same verifier, and requires a failure
naming the package and missing file. Each file is restored before the next
check. On macOS only the file moves require elevated privileges.

The workflow-contract suite removes each compressed and uncompressed manual
page in both installation prefixes while an ambient lookup still succeeds. The
manual-page helper must reject the missing payload. The suite also deletes each
required completion in turn and checks that the verifier names the missing
package payload. Where all three shells are available, it also replaces each
script with a non-registering payload and requires failure. These fixture tests
support the actual package install checks and do not provide release
installation sign-off.

## Standalone archives and cargo-binstall

After archive assembly, `scripts/verify_completion_archive.py` verifies the
archive's SHA-256 sidecar and extracts the executable and all five completion
scripts. Missing, empty, duplicated, and unexpected members fail before
extraction. Every target then installs that same archive with the real
`cargo binstall`, using the candidate's Cargo manifest. A temporary loopback
HTTP server replaces the public release URL for the unpublished candidate. Only
that installer process enables plaintext HTTP and disables install tracking.
The manifest's binary layout and archive format remain effective. Only the
`crate-meta-data` strategy is enabled, so a failed prebuilt installation cannot
fall back to compilation or another producer. The installed binary must match
the extracted binary byte for byte.

Native build runners execute both binaries with `--version`. On Linux x86-64,
the checker also starts an interactive Elvish process with a terminal, runs the
users' guide import command outside the extraction directory, and invokes the
registered argument completer. The completion must offer `build`. The `edit:`
namespace requires a terminal, so a non-interactive `elvish -c` invocation
cannot exercise this promise. Each tool has a five-minute deadline and streams
its output to the job log. The adapter owns the temporary installation and
loopback server and cleans up both before returning.

The adapter belongs to the archive packaging workflow. Its command catalogue
allows only each resolved executable, and its temporary server only binds the
loopback interface. The workflow-contract suite separately removes and empties
each of the six archive members, verifies checksum rejection, and installs a
small fixture archive using real cargo-binstall. These fixture tests validate
the checker. Release installation evidence comes from the built archives.

## Windows packages

The `validate-installed-windows` job downloads the MSI artefact built by the
candidate. The x64 lane uses `windows-latest`, and the Arm64 lane uses
`windows-11-arm`. `scripts/windows-installed-package-validation.ps1` verifies
the native architecture and the producer record's candidate SHA and package
SHA-256 digest, then installs the MSI with `msiexec`.

A fresh PowerShell process executes the marked users' guide import example. The
probe requires the installed binary version, generated full command help, the
about topic, and working tab completion. It removes and restores the
executable, module manifest and script, XML help, about help, and completer one
at a time. Every removal must fail with a diagnostic naming the payload.

The job uploads its JSON receipt and installation and removal logs under
`install-evidence-<artifact-name>-native-msi`.
