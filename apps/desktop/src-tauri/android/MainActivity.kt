// Pelickan's own copy of the activity that `tauri android init` generates. The
// Android workflow copies it over the generated one (gen/android isn't kept in git).
//
// The generated activity draws the app edge to edge, under the status and
// navigation bars, and Android's WebView doesn't reliably tell the page how big
// those bars are, so the clock and icons covered the page's header. Here the
// bars, any camera cutout and the on-screen keyboard are kept out of the page:
// the web view sits between them, on the app's own background colour.
package io.github.drksci.pelickan

import android.content.res.Configuration
import android.os.Bundle
import android.view.View
import androidx.activity.enableEdgeToEdge
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat

class MainActivity : TauriActivity() {
  override fun onCreate(savedInstanceState: Bundle?) {
    enableEdgeToEdge()
    super.onCreate(savedInstanceState)
    val content = findViewById<View>(android.R.id.content)
    paintBackground(content, resources.configuration)
    ViewCompat.setOnApplyWindowInsetsListener(content) { view, insets ->
      val bars = insets.getInsets(
        WindowInsetsCompat.Type.systemBars() or
          WindowInsetsCompat.Type.displayCutout() or
          WindowInsetsCompat.Type.ime()
      )
      view.setPadding(bars.left, bars.top, bars.right, bars.bottom)
      WindowInsetsCompat.CONSUMED
    }
  }

  override fun onConfigurationChanged(newConfig: Configuration) {
    super.onConfigurationChanged(newConfig)
    paintBackground(findViewById(android.R.id.content), newConfig)
  }

  // The strips behind the bars match the page (ui/index.html: --bg).
  private fun paintBackground(view: View, config: Configuration) {
    val night = (config.uiMode and Configuration.UI_MODE_NIGHT_MASK) == Configuration.UI_MODE_NIGHT_YES
    view.setBackgroundColor(if (night) 0xFF09090B.toInt() else 0xFFFFFFFF.toInt())
  }
}
