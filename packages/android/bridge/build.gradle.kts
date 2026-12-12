plugins {
    id("werk.android.library")
}

android {
    namespace = "club.werk.app.bridge"
}

dependencies {
    api(libs.kotlinx.serialization.json)
    implementation(libs.androidx.webkit)
}
