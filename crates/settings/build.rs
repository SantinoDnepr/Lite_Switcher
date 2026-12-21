//! Fills the "Details" tab of the file properties (version, description, copyright) and embeds the
//! manifest: the common controls 6 (the look of the controls of Windows 10/11) and the DPI awareness.

const MANIFEST: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <dependency>
    <dependentAssembly>
      <assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0"
        processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*"/>
    </dependentAssembly>
  </dependency>
  <compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1">
    <application>
      <supportedOS Id="{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}"/>
    </application>
  </compatibility>
  <application xmlns="urn:schemas-microsoft-com:asm.v3">
    <windowsSettings>
      <dpiAware xmlns="http://schemas.microsoft.com/SMI/2005/WindowsSettings">true</dpiAware>
    </windowsSettings>
  </application>
</assembly>
"#;

fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut res = winresource::WindowsResource::new();
    res.set_icon("../../icons/lite-switcher.ico")
        .set("FileDescription", "Lite Switcher - settings")
        .set("ProductName", "Lite Switcher")
        .set("InternalName", "lite-switcher-settings")
        .set("OriginalFilename", "lite-switcher-settings.exe")
        .set("LegalCopyright", "Copyright (c) 2026 SantinoDnepr. MIT License")
        .set_language(0x0409)
        .set_manifest(MANIFEST);
    if let Err(e) = res.compile() {
        // the build must not fail only because the resource compiler is missing
        println!("cargo:warning=version info was not embedded: {e}");
    }
}
