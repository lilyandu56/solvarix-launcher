@echo off
set JAVA_HOME=C:\Program Files\Eclipse Adoptium\jdk-25.0.3.9-hotspot
cd /d "C:\Users\Lilyan\SolvarixLauncher\solvarix-tauri\src-tauri\sync\skins\neoforge-26.2"
"%JAVA_HOME%\bin\java.exe" -classpath ..\fabric-26.2\gradle\wrapper\gradle-wrapper.jar org.gradle.wrapper.GradleWrapperMain runClient --console=plain > run.log 2>&1
