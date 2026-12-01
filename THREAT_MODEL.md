# Facets threat model

This document defines the security model and trust boundaries for the Facets client.

## What Facets promises

1. **Infrastructure sees ciphertext only.** Anyone who controls the relay, the storage provider, or the network (including us) gets no plaintext and no keys. Facets uses industry-standard encryption and best practices, not whatever is convenient for us to implement.
2. **Facets is never the way into a device.** Nothing the relay, the storage provider, the network or another member sends can take over the client. Every byte from outside is untrusted input.
3. **People own their data.** It lives on their devices, syncs with exactly the people they share it with, and is never abandoned.
4. **We can never sell anyone's data.** This is a property of the design, not a policy: we cannot read it.
5. **It stays easy to use.** Security never shows the user technical machinery.
6. **Relay records build no social graph.** Keeping the relay's records, or handing them to anyone who asks for them, gives Facets or that requester nothing reasonable to build a social graph from or to correlate accounts with each other or with Spaces. A record that links them is kept only where the small amount of data costs less than hiding it would; the Space owner's billing link, which replaced seat tokens, is the accepted case.

## In scope

- A relay operator or attacker who controls the relay: may read, drop, delay, reorder or replay anything it stores or forwards. Must not learn plaintext or keys, forge content, grant or keep access, or cause lasting damage once it behaves again.
- The storage provider: same as the relay, for stored file bytes.
- The network: same as the relay.
- A removed member: they lose access the moment the removal is recorded, and what they already saw stays with them. Anything a member creates after their device knows about the removal never reaches the removed person. The short window before a member's device hears about a removal is exposed only if the relay itself colludes with the removed person.
  - For what a device of a person sends to a Space, that window lasts until any device of that person's account has synced after the removal. A member-return request sent in that window can expose only metadata to the removed member colluding with the relay: the account, device identifiers and a KeyPackage. It never exposes keys or content and never grants admission.
  - The relay confirms a removal, and every other membership change, only after the database log holding it is archived off-site. A restore of the relay goes only to the latest archived point, so an honest restore never brings back a member whose removal any device saw confirmed. While the archive is down, membership changes wait and keep retrying; typing and document saves do not wait. Other devices can read a change in the seconds before its author sees it confirmed; if the relay loses it in that time, those devices are ahead of the relay and the posture below applies to them. The author's device never saw the change confirmed, so it keeps sending it.
- Bytes from any of these reaching the client: must never become code execution, a crash that corrupts local data, or a way around Lock.
  - On iPhone, Lock guards the screen. Facets keeps its data open behind Lock so it can sync and keep reminders current, as Signal does; leaving Lock always needs Face ID or the passcode.
- Facets itself, or anyone who obtains the relay's stored records or logs, by breach or by request: must not be able to build a social graph or correlate accounts and Spaces from them.

## Out of scope (accepted)

- A compromised device: malware on the user's computer, or a stolen unlocked device. Facets cannot protect a user whose operating system is owned, and must not make it worse.
- Breaking modern cryptography.
- Changing the primitives Facets builds on: Yjs writer IDs and clocks (random 53-bit writer IDs are the accepted collision defence; canonical hashed writer IDs break Yjs), OpenMLS internals. A finding whose only fix alters these is not a Facets defect.
- A hostile current member. Facets assumes every member a user invited is honest; it does not vet who people invite. The protection is that once someone finds out, they can revoke that member instantly. A finding that needs a current member to misuse access their role already grants is out of scope.
- Future direction, not a promise: make what each member does more visible, so people can spot misuse sooner.
- The relay keeps each account's verified email readable, because it sends that account's mail; encrypting it under a key the relay holds would protect nothing against the relay.
- An invite to someone without an account is emailed through Facets' email provider, which sees the recipient's address with the inviter's display name and keeps them under its own retention.
- On iPhone, Facets keeps a second wrap of its local root under a random key held in a this-device-only keychain item that is readable after the phone's first unlock since it started, so it can open its data behind Lock to sync and keep reminders current. Someone who can pull after-first-unlock keychain items and the app's files from a locked phone gets the data. Signal accepts the same. Data opened this way always starts behind Lock, and leaving Lock still needs Face ID or the passcode.
- A locked iPhone keeps renewing its login so it keeps syncing. Signing it out from another device, or deleting the account, ends that at its next sync.
- To wake iPhones, the relay keeps each phone's Apple push token under an anonymous wake address that names no account, device or Space, with the last day the phone registered. Wake requests are not kept or logged. Apple sees when Facets wakes each phone, and phones woken by one edit are woken around the same time, as with Signal.
- Everyone who holds a person's profile key, including someone removed from a shared Space, keeps that person's wake address and can wake their iPhone with an empty push: a silent wake at most three times an hour, or an alert that shows Facets' generic "New activity" banner. Same gap as the profile key.
- Everyone a person invites learns that person's wake address from the sealed invite, even if the invite is revoked or never accepted, and can wake the inviter's iPhone the same way.
- An iPhone keeps its push token and wake address in a this-device-only keychain item that is readable after the phone's first unlock since it started, so that after the phone is signed out it can still remove its registration from the relay on a later launch or wake. Someone who can pull after-first-unlock keychain items from a locked phone can wake that phone until the removal reaches the relay. Signal accepts the same for its own keychain items.
- When a person removes one of their devices, the device that removes it replaces the account's wake secret and retires the old wake address on the relay, so a copy of the old secret taken from the removed device registers nothing while members may still send to the old address (the relay refuses it there for 30 days), and after that no member sends to it, so the copy is never woken. The relay sees the same Apple push tokens move from the old address to the new one, so it learns that the two addresses belong to the same unnamed person. It learns no account, device or Space, and nothing that links accounts to each other.
- The relay keeps only the day a device session expires, so it accepts that session until the end of that day, up to a day longer than the device uses it.
- Each person has one profile key, made from their master key and never rotated, so someone removed from a Space keeps seeing that person's later name and picture changes, as in Signal.

## Posture against the relay

Facets matches what Signal guarantees against its server, and no more. A relay can withhold or delay delivery, and that is accepted. The relay is a mirror, not the authority. Each device holds a fencing token for every stream it reads: the stream's history generation, the position it has accepted, and the identity of the row at that position, plus the commit of each epoch it holds. A device served history that is older than or different from what it holds, or a second commit for an epoch it holds, stops that Space by name and keeps the stop across restarts instead of silently diverging. Once any device has shown the relay that it holds more of a stream than the relay does, the relay refuses that stream, so devices that were behind never write into the stale copy. Beyond that, no design, fix or review finding is built around a relay that withholds, reorders or rewrites history on purpose. The relay cannot forge group state: MLS commits are signed. That stays non-negotiable, as do end-to-end encryption, removed members never receiving new keys, and secrets never leaving Rust. Effort goes into keeping the relay from being controlled (operations and infrastructure security), not into surviving a controlled relay. An honest relay that loses data in an incident must still never leave a device stuck: the device says so by name for that Space, keeps local data readable, and never moves its read position backwards.
