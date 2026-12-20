plugins {
    id("werk.android.application")
}

/** Copies the standalone web build under `web/`, beside the assets libraries bring. */
abstract class BundleWebApp : DefaultTask() {
    @get:InputDirectory
    abstract val source: DirectoryProperty

    @get:OutputDirectory
    abstract val output: DirectoryProperty

    @get:Inject
    abstract val files: FileSystemOperations

    init {
        // The web build replaces the folder, which Gradle's file-system watching can miss.
        outputs.upToDateWhen { false }
    }

    @TaskAction
    fun bundle() {
        val target = output.get().asFile.resolve("web")
        output.get().asFile.deleteRecursively()
        source.get().asFile.copyRecursively(target)
        // The app plays through mpv and ExoPlayer, so the browser's own players
        // and subtitle renderer are left out.
        listOf("static/webgpu-player", "static/wasm").forEach { target.resolve(it).deleteRecursively() }
        listOf("static/assets" to "jassub-worker", "static/font" to "default.").forEach { (dir, prefix) ->
            target.resolve(dir).listFiles { file -> file.name.startsWith(prefix) }?.forEach { it.delete() }
        }
    }
}

val bundleWebApp = tasks.register<BundleWebApp>("bundleWebApp") {
    source.set(rootDir.resolve("../web/dist-standalone"))
    output.set(layout.buildDirectory.dir("generated/webApp"))
}

val inspectable = providers.gradleProperty("werk.inspectable").map(String::toBoolean).getOrElse(false)

android {
    namespace = "club.werk.app"

    defaultConfig {
        applicationId = "club.werk.app"
        // CI names nightlies and counts builds; release-please keeps version.txt.
        versionName = providers.gradleProperty("werk.version")
            .orElse(providers.fileContents(rootProject.layout.projectDirectory.file("version.txt")).asText.map(String::trim))
            .get()
        versionCode = providers.gradleProperty("werk.versionCode").map(String::toInt).getOrElse(1)
        buildConfigField("String", "WEB_URL", "\"\"")
        val feed = providers.gradleProperty("werk.updateFeed")
            .getOrElse("https://github.com/tuliopc23/werk/releases/download")
        buildConfigField("String", "UPDATE_FEED", "\"$feed\"")
        resValue("string", "app_name", "Werk")
        buildConfigField("boolean", "INSPECTABLE", "$inspectable")
    }

    // One APK per processor: libmpv for all of them would quadruple the download.
    splits {
        abi {
            isEnable = true
            reset()
            include(*shippedAbis.toTypedArray())
            isUniversalApk = false
        }
    }

    packaging {
        // Android unpacks compressed ones beside the APK, so they take more room once installed.
        jniLibs.useLegacyPackaging =
            providers.gradleProperty("werk.compressLibs").map(String::toBoolean).getOrElse(false)
    }

    signingConfigs {
        create("release") {
            providers.environmentVariable("ANDROID_KEYSTORE").orNull?.let { keystore ->
                storeFile = file(keystore)
                storePassword = providers.environmentVariable("ANDROID_KEYSTORE_PASSWORD").get()
                keyAlias = providers.environmentVariable("ANDROID_KEY_ALIAS").get()
                keyPassword = providers.environmentVariable("ANDROID_KEY_PASSWORD").get()
            }
        }
    }

    buildTypes {
        debug {
            // Beside a released copy, which a differently signed build can't replace.
            applicationIdSuffix = ".debug"
            resValue("string", "app_name", "Werk Debug")
            val webUrl = providers.gradleProperty("werk.webUrl").getOrElse("")
            buildConfigField("String", "WEB_URL", "\"$webUrl\"")
        }
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
            signingConfig = signingConfigs.getByName("release").takeIf { it.storeFile != null }
            isProfileable = inspectable
        }
    }

    buildFeatures {
        buildConfig = true
        resValues = true
    }
}

androidComponents {
    onVariants { variant ->
        variant.sources.assets?.addGeneratedSourceDirectory(bundleWebApp, BundleWebApp::output)
    }
}

dependencies {
    implementation(project(":bridge"))
    implementation(project(":logs"))
    implementation(project(":playback"))
    implementation(project(":mpv"))
    implementation(project(":exoplayer"))
    implementation(project(":downloads"))
    implementation(project(":natives"))
    implementation(project(":renderer"))
    implementation(libs.androidx.activity)
    implementation(libs.androidx.core)
    implementation(libs.androidx.media3.datasource)
    implementation(libs.androidx.media3.session)
    implementation(libs.androidx.tvprovider)
    implementation(libs.androidx.webkit)
    implementation(libs.okhttp)
    implementation(libs.xz)
}
