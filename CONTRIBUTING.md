# Contributing

Thanks for your interest! This project follows a **decisions-first** workflow:

1. **Discuss**: open an issue describing the feature or problem.
2. **Design UI first** (if it touches UI): HTML mockups in [docs/ux/](docs/ux/).
3. **Write an ADR**: [docs/adr/template.md](docs/adr/template.md), status `Proposed`.
4. **Implement** once the ADR is `Accepted`: code + tests, and update the ADR's implementation
   checklist and the [ADR index](docs/adr/README.md) in the same PR.

Details: [docs/process/workflow.md](docs/process/workflow.md).

## Pull requests

- Branch from `main`; never push to `main` directly. PRs are squash-merged.
- Use [Conventional Commits](https://www.conventionalcommits.org/) (`feat:`, `fix:`, `docs:` …).
- Formatting, linting (warnings are errors) and tests must pass; CI enforces them.
- Fill in the PR template, including the security checklist.
- New dependencies need a short justification (maintenance, license compatible with MIT, size).

## Hardware and protocol work

Never send firmware-update, bootloader or factory-reset commands to a keyboard while developing.
Protocol captures go in `docs/research/protocol/`; strip anything personal before committing.

## Code of conduct

See [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md).
