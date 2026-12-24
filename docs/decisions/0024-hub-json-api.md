# 0024: A JSON API for programs that run the hub

## Context
A program that runs `maul-hubd` could only read its web page or its output.
A new pairing link for the owner's own device needed a restart.

## Decision
- `maul-hubd` serves `/api/status`, `/api/invite`, `/api/answer` and
  `/api/revoke` on the web page's loopback port. They do what the page and
  the CLI already do, and nothing more.
- The page's token goes in an `Authorization` header and is checked before the
  body is read.
- An invite without a guest is a link for the owner's own device. The pairing
  rules are unchanged: one use, five minutes, approval on the hub.
- `exit_with_stdin` stops the hub when the program that started it goes away,
  even if that program crashed.

## Alternatives
Linking the hub into the program as a library: a second FFI surface, and a
crash in one takes down both.

## Consequences
Whoever holds the token can approve devices, as with the page. It is in
`web-url`, readable only by the owner, and changes at each start.
Screens and notifications built on this belong to MAUL (ADR 0005).
