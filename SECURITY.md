# Security Policy

## Supported versions

tpt-nova-games is pre-release (0.1.x). Only the latest commit on `master` receives security fixes.

## Reporting a vulnerability

Do not open a public issue for a security problem. Email the maintainers at TPT Solutions with:

- a description of the issue and its impact,
- steps or a test case to reproduce it,
- the affected crate(s) and version.

We aim to acknowledge reports within 5 working days and to publish a fix or mitigation as soon as
one is ready.

## Scope notes

- Network code (`tpt-nova-games-multiplayer`) decodes untrusted bytes. The decoder rejects truncated
  input and unknown versions. It still needs fuzzing before any internet-facing use. Track this in TODO.md.
- Asset and schema input is validated against `schemas/*.json` by the toolchain, not by this crate.
