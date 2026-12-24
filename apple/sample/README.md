# Swift sample

```sh
scripts/build-xcframework.sh
cd apple/sample && swift run
```

It shows the hubs announced on the network, pairs with a pasted link and sends
"Hello". To try it on an iPhone, make an iOS app in Xcode, add `apple/sdk` as
a local package, copy `Sources/MaulSample/SampleView.swift` into it, show `ContentView()`,
and add `NSLocalNetworkUsageDescription` and `NSBonjourServices`
(`_maul._udp`) to its Info.plist. Not yet tried on a phone.
