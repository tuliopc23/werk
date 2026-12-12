plugins {
    id("werk.android.library")
}

android {
    namespace = "club.werk.app.playback"
}

dependencies {
    implementation(project(":natives"))
    api(project(":logs"))
    api(libs.androidx.media3.common)
    api(libs.kotlinx.serialization.json)
}
