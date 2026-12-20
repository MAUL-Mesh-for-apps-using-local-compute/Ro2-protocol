# MAUL product specification

**MAUL** (Mesh for Agents Using Local compute) turns the AI hardware a person already owns into one private AI team that any app can use. The wire protocol is **Rule of Two**: a *master* device (a hub, usually a Mac) and *apprentice* devices (phones, tablets, laptops) share each agent's work.

Tagline: **The AI you already own, working together, for you.**

---

## 1. The promise

| To | MAUL promises |
| --- | --- |
| Consumers | Faster, more private AI in the apps you already use, with no extra cost and one minute of setup |
| Developers | Local-first agents with a one-line model change; most AI calls cost nothing; works on Apple and Android |
| Families and teams | One good Mac powers AI for everyone you approve, with limits you control |

## 2. Product principles (every decision is checked against these)

1. **Zero thinking for consumers.** No model names, no ports, no IP addresses, no settings that need explaining. If a screen needs a tooltip, redesign it.
2. **One line for developers.** Adopting MAUL must not require restructuring an app. The default does the right thing.
3. **Never break the app.** If no hub is reachable, the call falls back per policy within the latency budget. MAUL being down must never make an app fail.
4. **Private by construction.** MAUL servers cannot read prompts. Nothing is logged by default. Open source, so anyone can verify.
5. **Consent for everything.** No device, app or person uses anything without an explicit, visible, revocable approval.
6. **Honest numbers.** Show users and developers what ran where and what it saved. Never inflate.
7. **Neutral and cross-platform.** Apple, Android, Mac, Windows and Linux are first-class over time. No lock-in.

## 3. Personas

| Persona | Who | Wants | Success looks like |
| --- | --- | --- | --- |
| Priya, consumer | iPhone 16 and a MacBook Pro at home | Apps that feel instant and don't send her data away | Paired once, never thinks about it again |
| Raj, parent | Mac mini at home, family on mixed iPhones and Androids | Kids' and parents' apps get good AI without subscriptions | Shares his Mac with 4 people, sees usage, sets limits |
| Sam, indie iOS developer | Building an AI journaling app | Cut a $2,000/month API bill without losing quality | Adds MAUL in 10 minutes, bill drops by more than half |
| Lena, Android developer | Shopping assistant app | Gemini Nano for simple steps, something stronger for planning | Same router on Android, one SDK |
| Office admin | 10-person clinic with 2 Mac Studios | Private AI for staff without patient data leaving the building | Team plan, audit log, devices-only policy |
| AI enthusiast | Runs local models already | Use them from the phone and inside apps | Installs hub, loads a 32B model, shares with friends |

## 4. Consumer experience

### 4.1 Surfaces

1. **MAUL Hub for Mac**: menu bar app. Serves models, shows status and usage, handles pairing and sharing.
2. **MAUL for iPhone and Android**: a small companion app to manage your mesh (devices, sharing, usage, privacy settings). Apps using the SDK work without it, but it is where people manage everything and it holds the device identity shared by all MAUL apps on the phone where the platform allows (App Groups on iOS for the developer's own apps; otherwise each app pairs through a one-tap hand-off to the companion app).
3. **In-app moments**: the SDK's built-in sheets (pair a hub, approve, status chip) that developers can show in their apps.
4. **Web account page**: sign in, see devices, revoke, billing (phase with services).

### 4.2 Key flows (each must be tested end to end)

**F1. First-time Mac setup (target: under 2 minutes, including model download start)**
1. Download MAUL Hub from the website, drag to Applications, open.
2. Welcome screen: one sentence on what it does, one button "Set up".
3. MAUL checks the Mac's memory and recommends a model ("Good for this Mac: Balanced, 4.7 GB"). One button "Download". Advanced choice hidden behind "Other models".
4. While downloading, show the pairing QR code: "Scan with your phone to connect."
5. Done screen: "Your Mac is now an AI hub." Menu bar icon shows a filled dot when serving.

**F2. Pair a phone (target: under 30 seconds)**
1. Open the MAUL companion app (or an app that uses MAUL) and tap "Connect a Mac".
2. Camera opens, scan the QR on the Mac. On the same Wi-Fi, the phone can also see nearby hubs in a list with one-tap pairing; the Mac shows "Allow Priya's iPhone?" with Allow/Deny.
3. Success: "Connected to Priya's MacBook Pro". Both devices show each other.

**F3. Use an app**
- Nothing to do. A small optional status chip ("Running on your Mac") can be shown by the app. Tapping it shows where the last request ran and why.

**F4. Away from home**
- Works automatically through peer-to-peer or the encrypted relay. If the hub is asleep or off, the app falls back per its policy. The companion app shows "Mac asleep, using fallback" and a tip to enable "Wake for network access".

**F5. Share with someone**
1. On the Mac or phone: Sharing → "Invite someone". Choose: which hub, what they can use (Everyday or All models), limit per day, expiry (7 days, 30 days, no expiry).
2. Send the invite link through any messenger. The invitee opens it, installs the companion app if needed, and requests access.
3. Owner gets a notification "Rahul wants to use your Mac", Approve or Decline.
4. Owner can see each guest's usage and revoke with one tap. Revocation takes effect within seconds.

**F6. See what's happening**
- Mac menu: today's requests, by app and by device, tokens served, cloud cost avoided (estimated, labelled as such), current model, temperature state.
- Privacy screen: "Prompts stay on your devices. MAUL's servers only help your devices find each other." Link to the open-source code and the security page.

**F7. Remove a device or stop everything**
- One tap to remove a device; one switch "Pause MAUL" on the Mac that makes all apps fall back immediately.

### 4.3 Consumer copy rules
- Words to use: "your Mac", "your phone", "connected", "sharing", "private".
- Words never shown by default: model parameter counts, quantization, tokens, QUIC, node ID, relay, pass. Advanced screens may show them.

## 5. Developer experience

### 5.1 Time-to-first-success targets
- iOS: from `Add Package` to a working local response in under 10 minutes, including installing the hub.
- Android: under 15 minutes.
- Any language via the hub's OpenAI-compatible endpoint: under 5 minutes.

### 5.2 Surfaces
1. **Swift package `MAUL`** (iOS 27+/macOS 27+ for the Foundation Models provider) plus **`MAULClient`** (iOS 17+/macOS 14+) for apps that cannot require OS 27 or want a plain async API.
2. **Kotlin library `dev.maul:maul-android`** wrapping Gemini Nano (ML Kit GenAI Prompt API) plus MAUL hubs.
3. **OpenAI-compatible local endpoint** on each hub (`http://localhost:11500/v1`, port to be confirmed free) for scripts, Python agents, LangChain, MCP clients, IDEs.
4. **JS/TS and Python clients** for the mesh (phase after Android).
5. **`maul` CLI** for pairing, testing, routing explanations and benchmarks.
6. **Docs site** with quick starts, recipes, API reference, protocol spec, security model.
7. **Developer dashboard** (with services): apps registered, aggregate anonymous stats (share local, fallback rate, estimated savings), no prompts.

### 5.3 The API in one glance

```swift
import FoundationModels
import MAUL

let maul = try await MAUL.connect()
let session = LanguageModelSession(model: maul.auto())        // sensible defaults
let reply = try await session.respond(to: "Plan my week from these notes")
```

With options:

```swift
let model = maul.auto(
    prefer: .local,                 // .local | .fastest | .cheapest
    privacy: .devicesOnly,          // .devicesOnly | .appleCloud | .anyCloud
    fallback: PrivateCloudComputeLanguageModel(),   // any Foundation Models LanguageModel
    maxCostPerCall: .cents(1))
```

Step hints (optional): `session.respond(to: prompt, options: .maul(step: .plan))`. Placement trace: `model.lastTrace`.

### 5.4 Developer promises
- Defaults never send data to a cloud the developer did not configure.
- Every placement decision is explainable (`maul route --explain`, `lastTrace`).
- Semantic versioning; the protocol is versioned separately and negotiated.
- Works in the Simulator and in unit tests with `MAUL.simulated(...)`.

## 6. What makes MAUL different (keep these true)
1. A shared hub serving every MAUL app on a person's devices, not one app's private server.
2. Step-level placement for agents: small steps where the data lives, heavy steps on the hub, cloud last.
3. Cross-vendor: Apple Intelligence, Gemini Nano, open models, Apple PCC and frontier APIs behind one router.
4. A consent graph: scoped, revocable, offline-verifiable passes between people.
5. Open protocol (Rule of Two) with a public spec.

## 7. Business model (implemented in the billing level)

| Tier | Price idea (to validate) | Includes |
| --- | --- | --- |
| Free, open source | $0 | SDKs, hub, same-network and peer-to-peer use, community relay with fair-use limits |
| Personal | About $4/month | Priority relay, unlimited devices, history and insights |
| Family | About $8/month | Up to 6 people, guest passes, per-person limits |
| Teams | Per seat | Admin console, audit log, SSO, policy enforcement |
| Developer cloud | Usage-based | Hosted fallback billing, analytics, priority support |

## 8. Success metrics
- Activation: share of hub installs that pair at least one phone within 24 hours (target above 60%).
- Local share: share of agent steps served on device or hub across opted-in apps (target above 70%).
- Fallback health: share of calls that needed fallback and still met their latency budget (target above 95%).
- Developer adoption: apps in production using the SDK; GitHub stars as a secondary signal.
- Retention: weekly active hubs after 4 weeks.

## 9. Out of scope
- Selling compute to strangers or any marketplace (revisit after Teams).
- Training or fine-tuning models.
- Splitting one model's layers across devices (exo does this; integrate later if useful).
- Serving Apple's or Google's built-in models to other devices, until the vendor confirms it is allowed.
