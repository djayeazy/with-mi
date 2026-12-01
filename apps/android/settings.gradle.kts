// With Mi Android App（M1 1.4）
pluginManagement {
    repositories {
        google()
        mavenCentral()
        gradlePluginPortal()
    }
}
dependencyResolutionManagement {
    repositories {
        google()
        mavenCentral()
    }
}
rootProject.name = "withmi-android"
// kit：協定、配對 URI、pinning、連線、重連狀態機（純 Kotlin/JVM，單元測試不需要模擬器；對應 iOS 的 WithMiKit）
include(":kit")
include(":app")
