plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
}

android {
    namespace = "tw.withmi.app"
    compileSdk = 36

    defaultConfig {
        applicationId = "tw.withmi.app"
        // 原規劃 Android 7（API 24）；正式範圍待 Android 實機量測後定（D-13、D-17）
        minSdk = 24
        // Play 2026-08-31 起新 App 必須 target 36
        targetSdk = 36
        versionCode = 1
        versionName = "0.1.0"
    }

    // 上傳金鑰由 Wei 保管，透過環境變數傳入（CI 從 secrets 來）；沒設定時產出未簽章的 AAB，不能上傳但可驗證建置
    val keystore = System.getenv("WITHMI_UPLOAD_KEYSTORE")
    if (keystore != null) {
        signingConfigs.create("upload") {
            storeFile = file(keystore)
            storePassword = System.getenv("WITHMI_UPLOAD_STORE_PASSWORD")
            keyAlias = System.getenv("WITHMI_UPLOAD_KEY_ALIAS")
            keyPassword = System.getenv("WITHMI_UPLOAD_KEY_PASSWORD")
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = false
            signingConfig = signingConfigs.findByName("upload")
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
}

kotlin { jvmToolchain(17) }

/** packages/web 複製成 assets/web/（與 iOS App 的 web/ 同名）。網頁與 iOS 共用一份，不進版控的複本 */
abstract class CopyWeb : DefaultTask() {
    @get:InputDirectory abstract val source: DirectoryProperty
    @get:OutputDirectory abstract val output: DirectoryProperty

    @TaskAction
    fun run() {
        val out = output.get().asFile
        out.deleteRecursively()
        source.get().asFile.copyRecursively(File(out, "web"))
    }
}

androidComponents {
    onVariants { v ->
        val t = tasks.register<CopyWeb>("copyWeb${v.name.replaceFirstChar(Char::uppercase)}") {
            source.set(rootDir.resolve("../../packages/web"))
        }
        // WebViewAssetLoader 以 https://appassets.androidplatform.net/assets/web/index.html 提供（secure context，D-06）
        v.sources.assets?.addGeneratedSourceDirectory(t, CopyWeb::output)
    }
}

dependencies {
    implementation(project(":kit"))
    implementation("androidx.core:core-ktx:1.13.1")
    implementation("androidx.activity:activity-ktx:1.9.3")
    implementation("androidx.webkit:webkit:1.12.1")
    implementation("org.jetbrains.kotlinx:kotlinx-coroutines-android:1.9.0")
    // QR 掃描：ZXing（不依賴 Google Play 服務，舊機與無 GMS 的機子也能用）
    implementation("com.journeyapps:zxing-android-embedded:4.3.0")
}
