# Changelog

The five crates of Concord share one version and one changelog: [CHANGELOG.md](https://github.com/gqsnt/concord_api/blob/main/CHANGELOG.md).

## Unreleased

The HTTP transport leaves delivery unknown for reqwest failures, including failed connections. Use `request_not_sent()` only when the transport or middleware has evidence of non-delivery.

## 5.0.0-rc.1

The first release candidate of Concord 5.
