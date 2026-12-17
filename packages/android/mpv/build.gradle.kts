plugins {
    id("werk.android.library")
}

android {
    namespace = "club.werk.app.mpv"
}

dependencies {
    implementation(project(":playback"))
    api(project(":libs"))
    implementation(libs.androidx.core)
    implementation(libs.kotlinx.coroutines.android)
}
