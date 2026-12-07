# Security policy

Hina can read and move files, run plugin tools (MCP servers) and send your messages to an AI
provider. Security issues matter, so please report them privately.

## Reporting a vulnerability

Use GitHub's **private vulnerability reporting**: the repository's *Security* tab →
*Report a vulnerability*. Please don't open a public issue.

Include what an attacker can do, the steps to reproduce, and the Hina version. You'll get an answer
as soon as possible; fixes are released before details are made public.

## What counts

Examples: reading or changing files outside the permission tier the user chose, getting around the
always-blocked folders (`~/.ssh`, `~/.config`, `/etc`, keyrings…), deleting without confirmation,
leaking API keys, running a plugin tool without the user's approval, or a document/web content
that makes Hina act against the user (prompt injection with real effects).

## Supported versions

Only the latest release gets security fixes.
