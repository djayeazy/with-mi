// With Mi P0 / 0.4 — Android 最小殼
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
rootProject.name = "withmi-p0-android"
include(":app")
