
## Release policy

Until the first Dick Games portal beta, use pinned Git revisions for development. Keep existing releases. Do not publish new public packages or create release tags that trigger publication. Source changes, tests and ordinary commits may continue. Keep this project independently buildable and verify affected consumer contracts.

Follow [the multiplayer design](docs/multiplayer-design.md). Keep the match protocol independent of rendering, account providers and the host UI. Distinguish tested integrations from planned adapters.
