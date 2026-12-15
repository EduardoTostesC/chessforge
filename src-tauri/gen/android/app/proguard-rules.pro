# Regras ProGuard / R8 do ChessForge Android (Tauri 2 + Jackson + WebView + JNI)
# Corrige o crash fatal de inicializacao (ExceptionInInitializerError / NoSuchMethodException:
# com.fasterxml.jackson.databind.SerializationFeature.values []) causado pela remocao de metodos
# sinteticos de enum e classes usadas por reflexao no PluginManager do Tauri 2.

# Preserva informacoes necessarias para reflexao, anotacoes e diagnostico de falhas
-keepattributes Signature,InnerClasses,EnclosingMethod,RuntimeVisibleAnnotations,AnnotationDefault,SourceFile,LineNumberTable

# Obrigatorio para reflexao de enums (Enum.enumValues / Class.getEnumConstants) usados pelo Jackson e Kotlin
-keepclassmembers enum * {
    public static **[] values();
    public static ** valueOf(java.lang.String);
}

# Jackson Databind/Core/Annotations usado internamente por app.tauri.plugin.PluginManager
-keep class com.fasterxml.jackson.** { *; }
-dontwarn com.fasterxml.jackson.**

# Runtime Android do Tauri 2, Wry e plugins nativos (dialog, etc.)
-keep class app.tauri.** { *; }
-keep class app.chessforge.android.** { *; }
-keep @app.tauri.annotation.TauriPlugin class * { *; }
-keep @app.tauri.annotation.InvokeArg class * { *; }
-keepclassmembers class * {
    @app.tauri.annotation.Command <methods>;
}

# Interfaces JavaScript expostas ao Android System WebView
-keepclassmembers class * {
    @android.webkit.JavascriptInterface <methods>;
}

# Metadados Kotlin e ciclo de vida AndroidX
-keep class kotlin.Metadata { *; }
-keep class androidx.lifecycle.** { *; }
-keepclassmembers class * implements androidx.lifecycle.LifecycleObserver {
    <methods>;
}
