plugins {
    id("org.jetbrains.kotlin.jvm")
}

kotlin { jvmToolchain(17) }

dependencies {
    api("com.squareup.okhttp3:okhttp:4.12.0")
    api("org.jetbrains.kotlinx:kotlinx-coroutines-core:1.9.0")
    // 只用 JsonElement 手動組／拆，不需要 serialization 編譯器外掛
    api("org.jetbrains.kotlinx:kotlinx-serialization-json:1.7.3")
    testImplementation(kotlin("test"))
}

tasks.test {
    // ProtocolTest 讀 packages/protocol/fixtures；AgentIntegrationTest 找 target/debug/withmi-agentd
    systemProperty("withmi.repo", rootDir.resolve("../..").canonicalPath)
    testLogging { events("passed", "skipped", "failed"); showStandardStreams = true }
}
