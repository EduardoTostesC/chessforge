package app.chessforge.android

import android.graphics.Color
import android.os.Bundle
import android.system.Os
import android.util.Log
import androidx.activity.SystemBarStyle
import androidx.activity.enableEdgeToEdge

class MainActivity : TauriActivity() {
  override fun onCreate(savedInstanceState: Bundle?) {
    try {
      Os.setenv("CHESSFORGE_ANDROID_NATIVE_LIB_DIR", applicationInfo.nativeLibraryDir, true)
    } catch (err: Throwable) {
      // Fallback seguro: o runtime Rust também inspeciona /proc/self/maps no Android.
      Log.w("ChessForge", "Fallback para descoberta de nativeLibraryDir: ${err.message}")
    }
    try {
      enableEdgeToEdge(
        statusBarStyle = SystemBarStyle.dark(Color.TRANSPARENT),
        navigationBarStyle = SystemBarStyle.dark(Color.TRANSPARENT),
      )
    } catch (_: Throwable) {
      enableEdgeToEdge()
    }
    super.onCreate(savedInstanceState)
  }
}
