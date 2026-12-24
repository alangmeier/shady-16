# Security policy

## Reporting a vulnerability

Please report vulnerabilities **privately**, not in a public issue, pull request or discussion.

Use GitHub's private reporting: open the [Security tab](https://github.com/alangmeier/shady-16/security) and choose **Report a vulnerability** ([direct link](https://github.com/alangmeier/shady-16/security/advisories/new)).

If you can't use GitHub, email [security@shady-16.com](mailto:security@shady-16.com) instead.

Include what you can: the version or commit (`/api/health` shows both), how Shady 16 runs (Docker, from source), the steps or a proof of concept, and what an attacker gains. Leave out real tokens, passwords and private photos.

## What happens next

- You get a first reply within 7 days.
- We confirm the problem, agree on a fix and a disclosure date with you, and publish a GitHub security advisory with the release that fixes it. You are credited unless you prefer not to be.

## Supported versions

Shady 16 is before 1.0. Fixes go into the latest release only; please update to it before reporting.

| Version | Supported |
|---|---|
| Latest `0.x` release | Yes |
| Older releases | No |

## Scope

Shady 16 is meant to run on a trusted home network or behind a reverse proxy with HTTPS. Set `auth_token` (see [configuration](docs/configuration.md)) whenever the server is reachable by anyone else. Reports about the server, its library adapters, edit storage, the web app and the Docker image are all in scope.
