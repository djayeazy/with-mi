// swift-tools-version:5.9
// WithMiKit — iOS App 的非 UI 核心：訊息協定、配對 URI、憑證 pinning、重連狀態機。
// 刻意做成 SwiftPM 套件：在 Mac 上 `swift test` 就能跑，不需要模擬器或實機。
import PackageDescription

let package = Package(
    name: "WithMiKit",
    platforms: [.iOS(.v17), .macOS(.v12)],
    products: [.library(name: "WithMiKit", targets: ["WithMiKit"])],
    targets: [
        .target(name: "WithMiKit"),
        .testTarget(name: "WithMiKitTests", dependencies: ["WithMiKit"]),
    ]
)
