# Generated OrthoConfig guides

This directory holds reader-facing copies of the five OrthoConfig documents
vendored under `docs/`. The copies keep the upstream filenames, so a link such
as `users-guide.md` or `v0-12-0-migration-guide.md` resolves to its generated
sibling. Links to upstream files this repository does not carry point at an
immutable commit in [`leynos/ortho-config`][ortho-config].

The pristine imports are never edited here:

- [`../ortho-config-users-guide.md`](../ortho-config-users-guide.md) is
  upstream `docs/users-guide.md` at tag `v0.12.0`, commit
  `00d273c3bf3fa0b8009195c67be354df907c4a41`.
- [`../ortho-config-v0-9-0-migration-guide.md`](../ortho-config-v0-9-0-migration-guide.md)
  is upstream `docs/v0-9-0-migration-guide.md` at tag `v0.9.0`, commit
  `9fba1ed061bbfaeecaa1fb0ea81881e55fbac474`. This import predates the
  byte-for-byte refresh and prefixes its users-guide link with `ortho-config-`;
  the generator maps that link to `users-guide.md`.
- [`../ortho-config-v0-10-0-migration-guide.md`](../ortho-config-v0-10-0-migration-guide.md)
  is upstream `docs/v0-10-0-migration-guide.md` at tag `v0.10.0`, commit
  `38812c563e3953a490e3efc202609f37e21a0517`.
- [`../ortho-config-v0-11-0-migration-guide.md`](../ortho-config-v0-11-0-migration-guide.md)
  matches upstream `docs/v0-11-0-migration-guide.md` at tag `v0.12.0`, commit
  `00d273c3bf3fa0b8009195c67be354df907c4a41`.
- [`../ortho-config-v0-12-0-migration-guide.md`](../ortho-config-v0-12-0-migration-guide.md)
  is upstream `docs/v0-12-0-migration-guide.md` at tag `v0.12.0`, commit
  `00d273c3bf3fa0b8009195c67be354df907c4a41`.

[`provenance.json`](provenance.json) records the upstream path, release tag,
commit, and SHA-256 digest for every import; the generated copies are checked
against that record. The digest of each pristine import is acceptance evidence:
changing even one byte breaks the record of which upstream release the file
contains.

## Regenerate and check

Regenerate all five copies after importing a new upstream release:

```sh
make ortho-config-guides
```

Verify that the pristine digests and the committed copies are current:

```sh
make check-ortho-config-guides
```

`make check-fmt` runs the same check before reporting success, and `make fmt`
verifies the pristine digests after it has formatted the tree. Generation reads
the pinned Markdown formatter, `mdtablefix` 0.6.0 or later, because the
generated paragraphs must match the repository's `check-fmt` gate exactly.

Each generated file opens with a note that identifies its pristine import. Edit
`scripts/ortho_config_guides.py`, the provenance manifest, or the upstream
text; do not edit a generated file by hand.

[ortho-config]: https://github.com/leynos/ortho-config
