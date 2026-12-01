plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
}

android {
    namespace = "tw.withmi.p0"
    compileSdk = 36

    defaultConfig {
        applicationId = "tw.withmi.p0"
        // 規格要求：minSdk 24（Android 7.0）、targetSdk 36
        minSdk = 24
        targetSdk = 36
        versionCode = 1
        versionName = "0.1-p0"
    }

    buildTypes {
        debug {
            isMinifyEnabled = false
            // 雛形用 debug 簽章就夠（adb install 不需要正式簽章）
            isDebuggable = true
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    kotlinOptions {
        jvmTarget = "17"
    }

    sourceSets {
        getByName("main") {
            // 接收端網頁與 iOS 殼共用同一份 —— 不複製，直接把 shared-web 掛成 assets 來源。
            // 這樣改 shared-web 不必記得同步兩份（D-06 要求頁面從 App 內資源載入，
            // 所以這些檔案會被打包進 APK，由 WebViewAssetLoader 以
            // https://appassets.androidplatform.net/assets/... 提供）。
            assets.srcDirs("src/main/assets", "../../shared-web")
        }
    }

    packaging {
        resources.excludes += setOf("META-INF/*.kotlin_module")
    }
}

dependencies {
    implementation("androidx.core:core-ktx:1.13.1")
    implementation("androidx.appcompat:appcompat:1.7.0")
    // WebViewAssetLoader：取得 secure context 的關鍵（見 D-06）
    implementation("androidx.webkit:webkit:1.12.1")
    // 原生層的 WebSocket client（見 D-09：信令不走網頁，避開 mixed content）
    implementation("com.squareup.okhttp3:okhttp:4.12.0")
}
