# Tasks only the maintainer can do

The agent adds detailed, numbered steps here whenever a gate is `WAITING_HUMAN`. This list is what is known in advance, so you can start early. Costs are approximate; check current prices.

## Before you start (recommended now)
- [ ] **A Mac with 16 GB or more for benchmarks.** Development works on any Apple silicon Mac, but benchmark numbers and the demo should come from a 16 GB+ machine.
- [ ] **An iPhone on iOS 27** with Apple Intelligence (iPhone 15 Pro or later) for real-device gates. A second, older iPhone is useful to test `MAULClient`.
- [ ] **GitHub organization** named for the project (for example `maul-dev`, check availability), private repo until launch.
- [ ] **Trademark search** for "MAUL" and "Rule of Two" in your target countries (India, US) before the public launch. Consult a lawyer before raising money.
- [ ] **Domain** for site, invite links and universal links (for example `maul.dev`; check availability).

## Needed by level
| Gate | What you need to do | Why |
| --- | --- | --- |
| G2.5 | Run the two-machine test script on two computers | Real network behaviour |
| G3.6 | Join the Apple Developer Program (paid yearly), create a Developer ID Application certificate, create an app-specific password or API key for notarization | Ship a Mac app that opens without warnings |
| G4.5, G4.6 | Run the device checklists on your iPhone | Real iOS permissions and network |
| G5.x | Configure Associated Domains for universal links on your domain | App authorization hand-off |
| G6.3 | Run the benchmark on real hardware | Honest numbers for launch and YC |
| G7.4 | Make the repo public, publish TestFlight link, post launch | Agent never posts for you |
| G8.2, G8.4 | Use a Gemini Nano supported phone (Pixel 9+ or Galaxy S25+) | On-device Android AI |
| G8.5 | Google Play Console account (one-time fee), upload signing key | Android release |
| G9.2 | APNs authentication key, Firebase project for FCM | Push notifications |
| G9.3, G9.4 | Cloud account (Fly.io, Hetzner or AWS), DNS access, budget alert | Relays and services |
| G13.1 | Stripe account, tax settings, bank details | Payments |
| G13.2 | Decide with legal advice how iOS subscriptions are sold | App Store rules |
| G14.1 | Engage an external security auditor before 1.0 | Trust |
| G14.5 | Submit to App Store and Play Store | Release |
| G15.3 | Choose venue, get arXiv endorsement, submit the paper | Research credibility |

## Waiting now
<!-- The agent writes current asks here with exact steps -->
