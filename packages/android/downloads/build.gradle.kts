plugins {
    id("werk.android.library")
}

// On the classpath through build-logic, which a plugins block can't name.
apply(plugin = "org.jetbrains.kotlin.plugin.serialization")

android {
    namespace = "club.werk.app.downloads"
}

dependencies {
    api(libs.kotlinx.serialization.json)
    implementation(libs.okhttp)
    implementation(project(":logs"))
}
