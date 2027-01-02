## Summary

<!-- Describe what changed and why. -->

## Linked Issue

<!-- Closes # / Refs # (or state N/A with reason). -->

## Verification

- [ ] `cargo fmt --all -- --check`
- [ ] `cargo clippy --workspace --all-targets -- -D warnings`
- [ ] `cargo test --workspace`
- [ ] `cargo build --release --target wasm32-wasip3 -p stonyobelisks-pumpkin`
- [ ] `./scripts/check-wasm-size.sh`
- [ ] `shellcheck scripts/*.sh`
- [ ] `python3 -B -m unittest discover -s scripts -p 'test_*.py' -v`
- [ ] `./scripts/smoke-test.sh` (when plugin runtime behavior changed)

## Risk & Unverified Blind Spots

<!-- Call out anything not verified here, such as live Java/Bedrock client harnesses, Chest GUI / Sign Editor / Bedrock Forms interaction, cross-dimension travel with ridden vehicles, or skipped checks. -->

## Release / Tag Reminder

- Do **not** push version tags manually with one-line annotations. Cut releases only with `scripts/tag-release.sh <vX.Y.Z> <notes-file>` (see `docs/RELEASING.md`).
- Do **not** include AI or tool-attribution trailers in commits.
