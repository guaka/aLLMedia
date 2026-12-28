plugins {
    id("com.android.application") version "8.7.3"
    id("org.jetbrains.kotlin.android") version "2.0.21"
    id("org.jetbrains.kotlin.plugin.compose") version "2.0.21"
}

android {
    namespace = "org.allmedia.mobile"
    compileSdk = 35
    defaultConfig {
        minSdk = 26
        targetSdk = 35
        versionCode = 1
        versionName = "0.1"
        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
    }
    buildFeatures { compose = true }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    kotlinOptions { jvmTarget = "17" }
    sourceSets["androidTest"].assets.srcDir("../../build/fixtures")
    if (providers.gradleProperty("assistant").isPresent) {
        sourceSets["main"].jniLibs.srcDir("../../../.local/assistant")
    }
    if (providers.gradleProperty("kokoro").isPresent) {
        sourceSets["main"].jniLibs.srcDir("../../../.local/speech/android")
    }
}

val readerFixtures by tasks.registering(Exec::class) {
    commandLine("python3", "../../../scripts/reader_fixtures.py", "../../build/fixtures")
}
val rustCore by tasks.registering(Exec::class) {
    if (providers.gradleProperty("assistant").isPresent) environment("AM_ASSISTANT", "1")
    if (providers.gradleProperty("kokoro").isPresent) environment("AM_KOKORO", "1")
    commandLine("sh", "../build-core.sh")
}
if (providers.gradleProperty("assistant").isPresent) {
    val modelPlugin by tasks.registering(Exec::class) {
        commandLine("python3", "../../../plugins/assistant/build.py", "android")
    }
    tasks.named("preBuild") { dependsOn(modelPlugin) }
}
if (providers.gradleProperty("kokoro").isPresent) {
    val speechPlugin by tasks.registering(Exec::class) {
        commandLine("python3", "../../../plugins/speech/prepare.py", "android")
    }
    tasks.named("preBuild") { dependsOn(speechPlugin) }
}
tasks.named("preBuild") { dependsOn(rustCore) }
tasks.matching { it.name == "mergeDebugAndroidTestAssets" }.configureEach { dependsOn(readerFixtures) }

dependencies {
    implementation(platform("androidx.compose:compose-bom:2024.12.01"))
    implementation("androidx.activity:activity-compose:1.9.3")
    implementation("androidx.compose.material3:material3")
    implementation("androidx.media3:media3-exoplayer:1.5.1")
    implementation("androidx.media3:media3-ui:1.5.1")
    implementation("androidx.media3:media3-session:1.5.1")
    androidTestImplementation(platform("androidx.compose:compose-bom:2024.12.01"))
    androidTestImplementation("androidx.compose.ui:ui-test-junit4")
    androidTestImplementation("androidx.test:runner:1.6.2")
    androidTestImplementation("androidx.test.ext:junit:1.2.1")
}
