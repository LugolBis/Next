# kotlinx.serialization : conserver les sérialiseurs générés des modèles de l'app
-keepattributes *Annotation*, InnerClasses
-dontnote kotlinx.serialization.AnnotationsKt
-keepclassmembers class kotlinx.serialization.json.** { *** Companion; }
-keepclasseswithmembers class kotlinx.serialization.json.** { kotlinx.serialization.KSerializer serializer(...); }
-keep,includedescriptorclasses class com.next.app.**$$serializer { *; }
-keepclassmembers class com.next.app.** { *** Companion; }
-keepclasseswithmembers class com.next.app.** { kotlinx.serialization.KSerializer serializer(...); }
