package club.werk.app

import android.app.Application
import club.werk.app.logs.AppLog
import java.io.File

class App : Application() {
    override fun onCreate() {
        super.onCreate()
        // Before anything else runs, services included.
        AppLog.open(File(filesDir, "logs"))
        Crashes.install(this)
    }
}
