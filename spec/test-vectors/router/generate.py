# Writes spec/test-vectors/router/vectors.json. The expected orders are stated
# by hand here, from ARCHITECTURE.md §6, not computed by the router.
import json

def step(kind="other", tokens=500, privacy="any_cloud", needs=None, locality=None, out=100):
    s = {"kind": kind, "est_prompt_tokens": tokens, "max_output_tokens": out,
         "privacy": privacy, "latency_budget_ms": 5000, "trace_id": "t"}
    if needs: s["needs"] = needs
    if locality: s["data_locality"] = locality
    return s

def target(kind, name, ctx=32000, supports=(), size=0, **extra):
    return {"kind": kind, "name": name, "context_window": ctx,
            "supports": list(supports), "model_size_params": size, **extra}

def hub(name, ctx=32000, supports=(), size=7_000_000_000, **health):
    h = {"presence_stale": False, "thermal": "nominal", "queue_depth": 0,
         "quota_exceeded": False, "network_path": "lan", "on_power": True,
         "recent_p50_latency_ms": 50, **health}
    return target("hub", name, ctx, supports, size, model="m", health=h)

phone = target("on_device", "phone", 8000)
cloud = target("cloud", "acme", 128000)
desk = hub("desk")
mesh = [cloud, desk, phone]
P, H, C = "on-device:phone", "hub:desk/m", "cloud:acme"

cases = []
def case(name, s, m, expect, allowed=("acme",)):
    cases.append({"name": name, "step": s, "allowed_cloud_providers": list(allowed),
                  "mesh": m, "expect": expect})

for kind in ["classify", "extract", "tool_choice", "verify", "rewrite"]:
    case(f"short {kind} stays close", step(kind), mesh, [P, H, C])
    case(f"long {kind} is treated as other", step(kind, 2000), mesh, [H, P, C])
for kind in ["plan", "write", "summarize", "reason"]:
    case(f"{kind} goes to the hub first", step(kind), mesh, [H, P, C])
case("other prefers the hub", step(), mesh, [H, P, C])
case("a very long prompt goes to the hub first", step("classify", 7000), mesh, [H, P, C])
case("short means under a thousand tokens", step("classify", 999), mesh, [P, H, C])
case("a thousand tokens is not short", step("classify", 1000), mesh, [H, P, C])
case("phone data beats the step kind", step("plan", locality="phone"), mesh, [P, H, C])
case("a relayed hub still comes before cloud", step(), [cloud, hub("desk", network_path="relay")], [H, C])
case("an empty mesh means unavailable", step(), [], [])
case("devices only drops the cloud", step(privacy="devices_only"), mesh, [H, P])
case("no allowed provider drops the cloud", step(), mesh, [H, P], allowed=())
case("apple cloud keeps only allowed providers", step(privacy="apple_cloud"), mesh, [H, P, C])
case("another provider is not allowed", step(), mesh, [H, P], allowed=("other",))
case("phone data goes to the phone first", step(locality="phone"), mesh, [P, H, C])
case("a missing capability drops a target", step(needs=["tool_calling"]),
     [hub("desk", supports=["tool_calling"]), phone, cloud], [H])
case("prompt and output must fit", step(tokens=7950, out=100), [phone, desk], [H])
for name, health in [("stale", {"presence_stale": True}), ("hot", {"thermal": "serious"}),
                     ("critical", {"thermal": "critical"}), ("busy", {"queue_depth": 5}),
                     ("over quota", {"quota_exceeded": True})]:
    case(f"a {name} hub is dropped", step(), [hub("desk", **health), phone], [P])
case("a warm hub is kept", step(), [hub("desk", thermal="fair")], [H])
case("a queue of four is kept", step(), [hub("desk", queue_depth=4)], [H])
for name, better, worse in [
    ("same network beats remote", {}, {"network_path": "direct"}),
    ("direct beats relayed", {"network_path": "direct"}, {"network_path": "relay"}),
    ("power beats battery", {}, {"on_power": False}),
    ("shorter queue first", {}, {"queue_depth": 1}),
    ("faster hub first", {"recent_p50_latency_ms": 10}, {"recent_p50_latency_ms": 90}),
]:
    case(name, step(), [hub("b", **worse), hub("a", **better)], ["hub:a/m", "hub:b/m"])
case("larger model first", step(), [hub("b", size=1), hub("a", size=2)], ["hub:a/m", "hub:b/m"])
case("nothing left means unavailable", step(privacy="devices_only"), [cloud], [])

with open("spec/test-vectors/router/vectors.json", "w") as f:
    json.dump(cases, f, indent=1)
    f.write("\n")
print(len(cases))
