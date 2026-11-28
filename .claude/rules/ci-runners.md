---
paths:
  - ".github/workflows/ci.yml"
  - "e2e/package.json"
---

# CI runner images — Playwright jobs are pinned to ubuntu-24.04 (#391)

On 2026-11-28 GitHub's `ubuntu-latest` became Ubuntu 26.04 and every job
running `npx playwright install --with-deps` (`e2e`, `smoke-dev`,
`smoke-prod`) died in ~1 min with `Playwright does not support chromium on
ubuntu26.04-x64` (Playwright 1.59). It looks like an E2E failure but no test
ran — read the install step first. Those three jobs now say
`runs-on: ubuntu-24.04`; unpin them only together with a Playwright upgrade
whose release notes list 26.04. The Rust jobs stay on `ubuntu-latest`.

The same day `cargo deny check advisories` (Supply-Chain job) went red on
advisories published since the last run, unrelated to the diff: it is a
gate on the whole lockfile, so expect it on any push after a quiet month.
`cargo update -p <crate>` (lockfile only, no compile) fixes most; an
advisory with no resolvable fix gets a `deny.toml` ignore WITH the exposure
reasoning, never a bare id.
