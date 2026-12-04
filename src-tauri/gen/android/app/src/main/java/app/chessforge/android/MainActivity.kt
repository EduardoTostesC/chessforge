package app.chessforge.android

import android.os.Bundle
import android.system.Os
import androidx.activity.enableEdgeToEdge

class MainActivity : TauriActivity() {
  override fun onCreate(savedInstanceState: Bundle?) {
    try {
      Os.setenv("CHESSFORGE_ANDROID_NATIVE_LIB_DIR", applicationInfo.nativeLibraryDir, true)
    } catch (_: Throwable) {
      // Fallback seguro: Rust também inspeciona /proc/self/maps no Android.
    }
    enableEdgeToEdge()
    super.onCreate(savedInstanceState)
  }
}
