# Contributing to ORIN

Thanks for your interest in ORIN. The project is in its early foundation stage, so clear and focused changes are especially valuable.

## Before contributing

- Read the [architecture](ARCHITECTURE.md), [roadmap](ROADMAP.md), and [data contracts](DATA_CONTRACTS.md).
- For a substantial change, open an issue first to discuss scope and design.
- Keep pull requests focused; avoid combining unrelated refactors and features.

## Development principles

- Prefer small, reviewable changes.
- Preserve clear module boundaries in the modular monolith.
- Keep Windows-specific APIs behind platform adapters.
- Include tests for domain logic, sampling behavior, and data transformations.
- Treat missing, stale, unsupported, and failed measurements distinctly.
- Measure performance impact for collector and sampling changes.
- Do not introduce telemetry upload or disruptive system actions without an explicit product and privacy review.

## Pull requests

A useful pull request description includes:

1. What changed and why.
2. How the change was tested.
3. Any Windows-specific assumptions or limitations.
4. Screenshots for meaningful UI changes.
5. Migration or compatibility notes for data-contract changes.

## Licensing

A repository license has not yet been selected. Until one is added, do not assume that contributions or repository contents are available for unrestricted reuse.
