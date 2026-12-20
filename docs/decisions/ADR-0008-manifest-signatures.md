# ADR-0008: Manifest and release metadata signatures with key rotation

- Status: Accepted
- Date: 2026-12-18

## Context

The launcher trusts release metadata and content manifests only after checking
an Ed25519 signature. The private seed belongs to the publisher and must never
reach a client; clients ship only the public verification key.

A single verification key with a fixed key ID (`release-key-1`) is enough to
start, but it cannot be replaced without shipping a new client: if the server
signs with a new key, the old clients reject it, and if the old key leaks it
cannot be retired while the clients only trust it.

## Decision

A signature names the key that produced it with a key ID. A client trusts a
set of verification keys, one per key ID, and verification picks the key by
the signature's key ID. An unknown key ID is rejected.

- Key IDs are 1–128 ASCII characters: letters, digits, `-`, `_` and `.`.
- The server signs release metadata with its configured signing key and key
  ID. The key ID defaults to `release-key-1` and is configured separately
  (`GTA6RP_RELEASE_SIGNING_KEY_ID`), so the seed can rotate without renaming
  the variable.
- Clients accept a key list in `GTA6RP_RELEASE_VERIFICATION_KEYS`, with
  `key_id:hex_public_key` entries separated by commas. The legacy single-key
  variable `GTA6RP_RELEASE_VERIFICATION_KEY` remains supported for the default
  key ID `release-key-1`; setting both variables is rejected.
- The manifest signature and the release metadata signature use the same
  Ed25519 keys and strict verification (`verify_strict`).
- Verification keys are public: shipping them in the client is intended.
  Signing seeds stay on the server and out of the repository, logs, and client
  binaries. No key material is ever sent from the server to a client.

### Rotation procedure

1. Generate a new key pair with a new key ID, for example `release-key-2`.
2. Ship a client configuration that trusts both keys:
   `GTA6RP_RELEASE_VERIFICATION_KEYS=release-key-1:<old>,release-key-2:<new>`.
   Existing launchers that read the key list from the environment pick it up
   without a new build; a build that embeds the list takes a normal release.
3. Switch the server to the new key ID and seed. Metadata signed with the new
   key is accepted by clients that trust both keys; the old key is no longer
   used for signing.
4. After the update window, remove the old key from the client trust list and
   destroy its seed.

A client that only trusts the old key rejects metadata signed with the new
key; that is why step 2 precedes step 3.

## Alternatives

- A single key ID and key: rejected because retiring a leaked or expired key
  would require every client to update first, which defeats rotation.
- Key ID derived from the key bytes (fingerprint): unambiguous, but it exposes
  no human-chosen rotation label and would change existing `release-key-1`
  signatures. The key ID stays an explicit, validated label.
- Embedding only one key per client release: rejected for the same reason as a
  single key; the trust list is small and does not complicate verification.

## Consequences and risks

- The trusted key set is a small list; key lookup is a linear scan, which is
  negligible for a handful of keys.
- A key ID collision or an unreviewed key added to the trust list would let a
  rogue key sign releases; the trust list is part of the client configuration
  and is reviewed like any other security setting.
- Removing a key from the trust list is what makes a retired key stop working;
  rotation is only complete after step 4.
- Key distribution and remote rotation of the trust list itself are out of
  scope: the list comes from the client configuration/environment.
- The rotation does not cover the updater binary or the installer; those are
  signed and updated by the platform installer work (MVP 8.3).
